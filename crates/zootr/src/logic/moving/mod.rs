//! `zootr logic move`: a derived place made hand-owned without changing
//! what logic says of it (hand-owned places spec, A5). Its entries, hand
//! over derived as logic loads them, are written as drawn files; parts a
//! player walks between freely join, dead ends go, and a check's rule
//! that is only its kind's need gives way to it. The move is planned in
//! memory and proved there: nothing is written unless every check of the
//! place keeps its smallest item sets.

mod emit;
mod merge;
mod proof;
mod strip;

pub use proof::sets;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::Romfs;

use self::merge::{RoomId, Shape, Way};
use super::added;
use super::benchmark::whole::Side;
use crate::rules::data::pairs;
use crate::rules::halves::blocks;
use crate::rules::rooms::tree::{self, DERIVED, PLACE, is_derived_keys};
use crate::rules::rooms::{Check, Key, Link, MAIN, Room, SpotLink};
use crate::rules::{ALWAYS, Book, quote};

/// A move, planned.
pub struct Move {
    /// The place's folder under `areas/`.
    pub place: String,
    /// Each file it writes, by its path in the data folder, or removes.
    pub files: Vec<(String, Option<String>)>,
    pub before: Tally,
    pub after: Tally,
    /// Parts that joined another.
    pub merged: usize,
    /// Dead ends dropped.
    pub dropped: usize,
    /// Checks whose own rule gave way to their kind's need.
    pub kinds: usize,
    /// Checks whose sets the move changes, when proved: a move with any
    /// is refused.
    pub changed: Option<Vec<u64>>,
}

/// What a place's rooms hold.
#[derive(Default)]
pub struct Tally {
    pub parts: usize,
    pub links: usize,
    /// Checks with a rule of their own.
    pub own: usize,
    /// Links, checks and switches marked a guess.
    pub unreviewed: usize,
}

/// The folders of the places a move takes: live, and not drawn yet.
pub fn movable(book: &Book) -> Vec<String> {
    (book.places.iter())
        .filter(|p| p.derived && !p.drawn)
        .map(|p| p.folder.clone())
        .collect()
}

/// The move of place `folder` in `tree`, the data folder's files,
/// proved when `prove`.
pub fn plan(romfs: &Romfs, tree: &[(String, String)], folder: &str, prove: bool) -> Result<Move> {
    let book = Book::from_tree(&pairs(tree))?;
    let place = (book.places.iter())
        .find(|p| p.folder == folder)
        .with_context(|| format!("no place {folder}"))?;
    ensure!(!place.drawn, "{folder} is drawn already");
    ensure!(
        place.derived,
        "{folder} isn't live: it has nothing derived to move"
    );
    let root = place.path();
    let rooms: Vec<&Room> = (book.rooms.iter())
        .filter(|r| r.leaf == root || r.leaf.starts_with(&format!("{root}/")))
        .collect();
    let id = |r: &Room| -> RoomId { (r.node.clone(), r.file.room) };
    let shapes: BTreeMap<RoomId, Shape> = rooms.iter().map(|r| (id(r), shape(r))).collect();
    let remap = merge::remap(&shapes);
    let before = Side::new(romfs, &book)?;
    let owns = owns(&book, &before, &rooms, &remap, &id)?;
    let kinds = (owns.iter())
        .filter(|(_, o)| o.values().all(Option::is_none))
        .count();

    let notes = notes(tree, &root);
    let note = |o: &crate::rules::Origin| block_of(tree, o).and_then(|b| notes.get(&b).cloned());
    let hand = hand_links(&rooms);
    let mut next: BTreeMap<String, Option<String>> = BTreeMap::new();
    for r in &rooms {
        let top = top(tree, &r.leaf);
        let mut files = emit::Files::new(&top);
        let room = id(r);
        let links: Vec<Link> = r.file.link.iter().map(|l| played(l, &hand)).collect();
        for l in merge::links(&room, &links, &remap) {
            files.add("link", note(&l.origin), emit::link(r.file.room, &l));
        }
        for (c, own) in checks(r, &room, &remap, &owns) {
            let own = own.as_ref().map(|(n, w)| (n.as_str(), w.as_str()));
            files.add("check", note(&c.origin), emit::check(&c, own));
        }
        emit::rest(r, &mut files, |p| remap.at(&room, p), note);
        for (path, text) in files.paths(&r.leaf) {
            next.insert(path, Some(text));
        }
    }
    let edits = edits(&rooms, tree, &remap, &id);
    for (path, text) in tree
        .iter()
        .filter(|(p, _)| p.starts_with(&format!("{root}/")))
    {
        let name = path.rsplit('/').next().unwrap_or(path);
        if name == PLACE {
            next.insert(path.clone(), Some(drawn(text)?));
        } else if name.ends_with(DERIVED) && !is_derived_keys(name) {
            next.entry(path.clone()).or_insert(None);
        } else if let Some(kind) = name
            .strip_suffix(".toml")
            .filter(|_| !tree::is_baseline(name))
        {
            let none = strip::Edits::default();
            let left = strip::strip(kind, text, edits.get(path).unwrap_or(&none));
            if left.as_deref() != Some(text.as_str()) {
                next.insert(path.clone(), left);
            }
        }
    }
    let moved = laid(tree, &next);
    let keys = super::worst::files(romfs, &Book::from_tree(&pairs(&moved))?)?;
    for (path, text) in keys
        .into_iter()
        .filter(|(p, _)| p.starts_with(&format!("{root}/")))
    {
        next.insert(path, Some(text));
    }
    let moved = laid(tree, &next);
    let after = Book::from_tree(&pairs(&moved)).context("the moved place doesn't load")?;
    let scope = proof::scope(&book, folder)?;
    let hashes: BTreeSet<u64> = rooms
        .iter()
        .flat_map(|r| r.file.check.iter().map(|c| c.hash))
        .collect();
    let changed = prove
        .then(|| proof::changed(romfs, &before, &after, &scope, &hashes))
        .transpose()?;
    let files = (next.into_iter())
        .filter(|(p, t)| tree.iter().find(|(q, _)| q == p).map(|(_, t)| t) != t.as_ref())
        .collect();
    Ok(Move {
        place: folder.to_owned(),
        files,
        before: tally(rooms.iter().copied()),
        after: tally(
            after
                .rooms
                .iter()
                .filter(|r| r.leaf == root || r.leaf.starts_with(&format!("{root}/"))),
        ),
        merged: remap.merged(),
        dropped: remap.dropped(),
        kinds,
        changed,
    })
}

/// Writes `m`'s files under the data folder `dir`, once it's proved.
pub fn apply(dir: &Path, m: &Move) -> Result<()> {
    match &m.changed {
        None => bail!("{}: the move isn't proved", m.place),
        Some(c) if !c.is_empty() => bail!("{}: the move changes {} checks' sets", m.place, c.len()),
        Some(_) => {}
    }
    for (path, text) in &m.files {
        let at = dir.join(path);
        match text {
            Some(text) => {
                std::fs::create_dir_all(at.parent().context("a file's folder")?)?;
                std::fs::write(&at, text)?;
            }
            None => std::fs::remove_file(&at).with_context(|| at.display().to_string())?,
        }
    }
    Ok(())
}

/// `tree` with `next`'s files written over it and its removed ones gone.
fn laid(
    tree: &[(String, String)],
    next: &BTreeMap<String, Option<String>>,
) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = (tree.iter())
        .filter(|(p, _)| !next.contains_key(p))
        .cloned()
        .collect();
    out.extend(
        next.iter()
            .filter_map(|(p, t)| Some((p.clone(), t.clone()?))),
    );
    out.sort();
    out
}

/// Room `r` as the merge reads it.
fn shape(r: &Room) -> Shape {
    let f = &r.file;
    let at = |p: Option<Key>| p.unwrap_or(MAIN);
    let mut holds: BTreeSet<Key> = (f.check.iter().map(|c| at(c.part)))
        .chain(f.flag.iter().map(|x| at(x.part)))
        .chain(f.bean.iter().map(|x| at(x.part)))
        .chain(f.rupee.iter().map(|x| at(x.part)))
        .chain(f.level.iter().map(|x| at(x.part)))
        .chain(f.exit.iter().chain(&f.arrival).map(|x| at(x.part)))
        .chain(f.part_name.iter().filter_map(|n| f.part_named(n)))
        .collect();
    holds.extend(f.grotto.iter().flat_map(|g| g.parts.iter().copied()));
    let ways = (f.link.iter())
        .map(|l| Way {
            from: l.from,
            to: l.to,
            to_part: l.to_part,
            free: !l.off && l.needs.trim() == ALWAYS && l.via.tool().is_none(),
        })
        .collect();
    Shape {
        parts: f.parts(),
        pinned: f
            .part
            .iter()
            .filter(|p| p.region.is_some())
            .map(|p| p.key)
            .collect(),
        holds,
        ways,
    }
}

/// A check's own rule and why, by its part after the move: `None` where
/// it takes its kind's need.
type Owns = BTreeMap<(RoomId, Key), Option<(String, String)>>;

/// Each check's own rule after the move, by its hash. Before, a derived
/// place's check took its rule and the kind's word where the room didn't
/// measure it; a moved one takes its own rule alone, or its kind's need
/// alone. So a kind's word added before joins the rule, and a rule that
/// comes to the kind's need gives way to it, in every copy or none.
fn owns(
    book: &Book,
    side: &Side<'_>,
    rooms: &[&Room],
    remap: &merge::Remap,
    id: &impl Fn(&Room) -> RoomId,
) -> Result<BTreeMap<u64, Owns>> {
    let items: HashMap<u64, &crate::checks::ItemCheck> =
        side.bare.checks.iter().map(|c| (c.hash, c)).collect();
    let mut copies: BTreeMap<u64, BTreeMap<(RoomId, Key), Vec<&Check>>> = BTreeMap::new();
    for r in rooms {
        for c in &r.file.check {
            let Some(part) = remap.at(&id(r), c.part.unwrap_or(MAIN)) else {
                bail!(
                    "{}: check {} stands in a part the move dropped",
                    r.leaf,
                    c.hash
                );
            };
            copies
                .entry(c.hash)
                .or_default()
                .entry((id(r), part))
                .or_default()
                .push(c);
        }
    }
    let mut out = BTreeMap::new();
    for (hash, at) in copies {
        let item = items.get(&hash);
        let added = match item {
            Some(item) => added::kind(book, &side.bare.ctx, item, book.check(hash))?,
            None => None,
        };
        let kind =
            (item.and_then(|i| added::kind_need(book, i))).map_or(ALWAYS.to_owned(), |(w, _)| w);
        let own = |c: &Check| match added.as_ref().and_then(|a| a.word.as_deref()) {
            Some(k) if c.needs == ALWAYS || c.needs == k => k.to_owned(),
            Some(k) => format!("({}) and ({k})", c.needs),
            None => c.needs.clone(),
        };
        let at: Owns = (at.into_iter())
            .map(|(place, cs)| {
                let needs: Vec<String> = cs.iter().map(|c| own(c)).collect();
                let needs: Vec<&str> = needs.iter().map(String::as_str).collect();
                let whys: Vec<&str> = cs.iter().map(|c| c.why.as_str()).collect();
                (place, Some((merge::any_of(&needs), whys.join("; or "))))
            })
            .collect();
        let kinds = at.values().flatten().all(|(n, _)| *n == kind);
        out.insert(
            hash,
            at.into_iter()
                .map(|(p, o)| (p, o.filter(|_| !kinds)))
                .collect(),
        );
    }
    Ok(out)
}

/// Room `r`'s checks after the move, one a part, each with its own rule
/// or none.
fn checks(
    r: &Room,
    room: &RoomId,
    remap: &merge::Remap,
    owns: &BTreeMap<u64, Owns>,
) -> Vec<(Check, Option<(String, String)>)> {
    let mut out: Vec<(Check, Option<(String, String)>)> = vec![];
    for c in &r.file.check {
        let Some(part) = remap.at(room, c.part.unwrap_or(MAIN)) else {
            continue;
        };
        let guess = c.guess || emit::derived(c);
        if let Some((o, _)) =
            (out.iter_mut()).find(|(o, _)| o.hash == c.hash && o.part == Some(part))
        {
            o.guess |= guess;
            for e in &c.evidence {
                if !o.evidence.contains(e) {
                    o.evidence.push(e.clone());
                }
            }
            continue;
        }
        let own = owns[&c.hash][&(room.clone(), part)].clone();
        let mut c = c.clone();
        (c.part, c.guess) = (Some(part), guess);
        out.push((c, own));
    }
    out
}

/// What derive writes as `confirmed: WHY` for a hand spot link: its why.
const CONFIRMED: &str = "confirmed: ";

/// The hand spot links of `rooms`, by their why.
fn hand_links<'r>(rooms: &[&'r Room]) -> HashMap<&'r str, &'r SpotLink> {
    (rooms.iter())
        .flat_map(|r| &r.spots.link)
        .filter(|l| !tree::is_baseline(&l.origin.path))
        .map(|l| (l.why.as_str(), l))
        .collect()
}

/// `l` as its maintainer's entry when derive wrote it from a hand spot
/// link (a confirmed link): that link's why, mark, evidence and origin,
/// so the move writes it reviewed and its note travels with it. The
/// move cuts the hand link itself.
fn played(l: &Link, hand: &HashMap<&str, &SpotLink>) -> Link {
    let mut out = l.clone();
    let spot = (l.why.strip_prefix(CONFIRMED))
        .filter(|_| tree::is_baseline(&l.origin.path))
        .and_then(|why| hand.get(why));
    if let Some(s) = spot {
        out.why.clone_from(&s.why);
        out.guess = s.guess;
        out.evidence.clone_from(&s.evidence);
        out.origin = s.origin.clone();
    }
    out
}

/// The keys at the top of `leaf`'s derived spots file: its room's number
/// in a map, and whether it's hot.
fn top(tree: &[(String, String)], leaf: &str) -> String {
    let path = format!("{leaf}/spots{DERIVED}");
    let Some((_, text)) = tree.iter().find(|(p, _)| *p == path) else {
        return String::new();
    };
    (text.lines())
        .take_while(|l| !l.starts_with('['))
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|l| format!("{l}\n"))
        .collect()
}

/// What the move does to each hand file's entries: its folded checks
/// and its part names re-pointed.
fn edits(
    rooms: &[&Room],
    tree: &[(String, String)],
    remap: &merge::Remap,
    id: &impl Fn(&Room) -> RoomId,
) -> BTreeMap<String, strip::Edits> {
    let mut out: BTreeMap<String, strip::Edits> = BTreeMap::new();
    for r in rooms {
        for c in r
            .file
            .check
            .iter()
            .filter(|c| !tree::is_baseline(&c.origin.path))
        {
            if let Some((path, start)) = block_of(tree, &c.origin) {
                out.entry(path).or_default().folded.insert(start);
            }
        }
        let mut named: BTreeSet<Key> = BTreeSet::new();
        let mut names: Vec<_> = (r.file.part_name.iter())
            .filter_map(|n| Some((n, r.file.part_named(n)?)))
            .collect();
        // A part's own name first, then those of the parts joined to it.
        names.sort_by_key(|(_, old)| remap.at(&id(r), *old) != Some(*old));
        for (n, old) in names {
            let new = remap.at(&id(r), old).filter(|k| named.insert(*k));
            if new == Some(old) && n.at.is_none() {
                continue;
            }
            let Some((path, start)) = block_of(tree, &n.origin) else {
                continue;
            };
            let text = new.map(|k| {
                format!(
                    "[[part-name]]\npart = {}\nname = {}\n",
                    quote(&k.to_string()),
                    quote(&n.name)
                )
            });
            out.entry(path).or_default().names.insert(start, text);
        }
    }
    out
}

/// The file an entry from `o` is written in, and its table line there.
fn block_of(tree: &[(String, String)], o: &crate::rules::Origin) -> Option<(String, usize)> {
    let (_, text) = tree.iter().find(|(p, _)| *p == o.path)?;
    let lines: Vec<&str> = text.lines().collect();
    let line = usize::try_from(o.line).ok()?.checked_sub(1)?;
    let b = blocks(&lines)
        .into_iter()
        .find(|b| b.lines.contains(&line))?;
    Some((o.path.clone(), b.lines.start))
}

/// The comment lines over each entry of the hand files under `root`, by
/// the entry's file and table line (from 0), for the drawn file to keep.
fn notes(tree: &[(String, String)], root: &str) -> BTreeMap<(String, usize), String> {
    let mut out = BTreeMap::new();
    for (path, text) in tree
        .iter()
        .filter(|(p, _)| p.starts_with(&format!("{root}/")) && !tree::is_baseline(p))
    {
        let lines: Vec<&str> = text.lines().collect();
        let all = blocks(&lines);
        for (i, b) in all.iter().enumerate() {
            let said: Vec<&str> = lines[strip::note(&lines, &all, i)]
                .iter()
                .copied()
                .filter(|l| !l.trim().is_empty())
                .collect();
            if !said.is_empty() {
                out.insert((path.clone(), b.lines.start), said.join("\n"));
            }
        }
    }
    out
}

/// `place.toml`'s `text`, drawn.
fn drawn(text: &str) -> Result<String> {
    let line = "derived = true\n";
    ensure!(
        text.contains(line),
        "a live place's {PLACE} says `{}`",
        line.trim()
    );
    Ok(text.replacen(line, "derived = true\ndrawn = true\n", 1))
}

/// What `rooms` hold.
fn tally<'r>(rooms: impl Iterator<Item = &'r Room>) -> Tally {
    let mut out = Tally::default();
    for r in rooms {
        let f = &r.file;
        out.parts += f.parts().len();
        out.links += f.link.len();
        out.own += f.check.iter().filter(|c| c.own()).count();
        out.unreviewed += (f.link.iter().filter(|l| l.guess).count())
            + f.check.iter().filter(|c| c.guess).count()
            + f.flag.iter().filter(|x| x.guess).count();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_confirmed_link_moves_as_its_played_hand_link() {
        needs_names!();
        let book = Book::load().unwrap();
        let rooms: Vec<&Room> = (book.rooms.iter())
            .filter(|r| r.leaf.starts_with("areas/bottom-of-the-well/"))
            .collect();
        let hand = hand_links(&rooms);
        let derived = (rooms.iter())
            .flat_map(|r| &r.file.link)
            .filter(|l| tree::is_baseline(&l.origin.path) && l.why.starts_with(CONFIRMED));
        let moved: Vec<Link> = derived.map(|l| played(l, &hand)).collect();
        // The Dead Hand room's ladder, played 2026-11-29, keeps its playtest.
        let ladder = (moved.iter())
            .find(|l| l.why.contains("Land Well Ladder A 03"))
            .expect("the Dead Hand room's ladder link");
        assert!(!ladder.guess && !tree::is_baseline(&ladder.origin.path));
        assert!(ladder.evidence.iter().any(|e| e.starts_with("playtest")));
        assert!(moved.iter().all(|l| !l.why.starts_with(CONFIRMED)));
    }
}
