//! Clearing a map of its zones (draw the logic spec, part 5): what stands
//! in one goes back to its room, and its links with it, so a link between
//! two rooms stays, from room to room. A zone that stands for a place of
//! its own is kept: a grotto under its hole, a house behind its door, and
//! any place a rule file names. With none, logic leads the hole nowhere,
//! and a rule names a place there isn't.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{Context, Result, ensure};

use super::zones::{CHECK, in_file};
use super::{Edits, Fields, Files, drawn, far_end, standing};
use crate::logic::{Part, insides};
use crate::rules::rooms::{Check, Key, Link, MAIN, Room, part_of};
use crate::rules::set::quote;
use crate::rules::{ALWAYS, Book, Expr, NEVER, parse};

const LINK: &str = "[[link]]";
const HOT: &str = "hot-parts = ";

/// What clearing a map takes away.
#[derive(Debug, Default, PartialEq)]
pub struct Clears {
    pub zones: usize,
    /// How many of them have an outline drawn by hand.
    pub drawn: usize,
    /// The links inside one room.
    pub links: usize,
    /// How many of them were reviewed.
    pub reviewed: usize,
    /// The zones that stay, each a place of its own.
    pub kept: usize,
}

/// A map's rooms, and where what stands in each of its parts goes.
struct Map<'b> {
    rooms: Vec<&'b Room>,
    /// Each part that isn't its own home, with where it goes.
    homes: BTreeMap<Part, Part>,
}

impl<'b> Map<'b> {
    fn of(book: &'b Book, node: &str) -> Result<Self> {
        let rooms = (book.rooms.iter().filter(|r| r.node == node))
            .map(|r| drawn(book, &r.leaf))
            .collect::<Result<Vec<_>>>()?;
        ensure!(!rooms.is_empty(), "{node} has no rooms");
        let inside = insides(node, &rooms);
        let homes = (rooms.iter())
            .flat_map(|r| {
                let gone = r.file.part.iter().filter(|p| !stays(r, p.key));
                gone.map(|p| (r.file.room, p.key))
            })
            .map(|part| (part, inside.get(&part).copied().unwrap_or((part.0, MAIN))))
            .collect();
        Ok(Self { rooms, homes })
    }

    fn home(&self, part: Part) -> Part {
        self.homes.get(&part).copied().unwrap_or(part)
    }

    /// Where link `l` of room `n` leaves from and leads, once cleared.
    fn ends(&self, n: u32, l: &Link) -> (Part, Part) {
        (self.home((n, l.from)), self.home((l.to, l.to_part)))
    }

    /// Whether link `l` of room `n` goes with the zones it joins.
    fn within(&self, n: u32, l: &Link) -> bool {
        let (from, to) = self.ends(n, l);
        from == to
    }
}

/// Whether part `key` of `room` is a place of its own.
fn stays(room: &Room, key: Key) -> bool {
    let f = &room.file;
    (f.grotto.iter()).any(|g| g.parts.contains(&key))
        || (f.part.iter()).any(|p| p.key == key && p.region.is_some())
}

/// What clearing the map `node` would take away.
pub fn clears(book: &Book, node: &str) -> Result<Clears> {
    let map = Map::of(book, node)?;
    let mut out = Clears::default();
    for r in &map.rooms {
        let n = r.file.room;
        for p in &r.file.part {
            match map.homes.contains_key(&(n, p.key)) {
                true => {
                    out.zones += 1;
                    out.drawn += usize::from(!p.outline.is_empty());
                }
                false => out.kept += 1,
            }
        }
        for l in r.file.link.iter().filter(|l| map.within(n, l)) {
            out.links += 1;
            out.reviewed += usize::from(!l.guess);
        }
    }
    Ok(out)
}

/// `files`, which `book` was read from, with the map `node` cleared.
/// Nothing is written.
pub fn clear(files: Files, book: &Book, node: &str) -> Result<Files> {
    let map = Map::of(book, node)?;
    let mut edits = Edits::default();
    let mut files = files;
    for room in &map.rooms {
        let (n, f) = (room.file.room, &room.file);
        let gone = |key: Key| map.homes.contains_key(&(n, key));
        for p in f.part.iter().filter(|p| gone(p.key)) {
            edits.take(&p.origin, "[[part]]");
        }
        for name in &f.part_name {
            if f.part_named(name).is_some_and(gone) {
                edits.take(&name.origin, "[[part-name]]");
            }
        }
        // An arrival may stand in several parts: one a part is left.
        let mut there = BTreeSet::new();
        for (key, entry) in standing(f) {
            let to = map.home((n, key)).1;
            let landed = f.arrival.iter().find(|a| a.origin == *entry.0);
            if landed.is_some_and(|a| !there.insert((a.hash, to))) {
                edits.take(entry.0, entry.1);
            } else if to != key {
                edits.stand(book, room, entry, to)?;
            }
        }
        checks(&mut edits, book, room, &map)?;
        links(&mut edits, room, &map)?;
        if f.hot_parts.iter().any(|&p| gone(p)) {
            let hot = f.hot_parts.iter().copied().filter(|&p| !gone(p));
            set_hot(&mut files, &room.leaf, &hot.collect::<Vec<_>>());
        }
    }
    edits.apply(files)
}

/// Leaves `hot` as the parts the files over `leaf` call hot, and no line
/// with none.
fn set_hot(files: &mut Files, leaf: &str, hot: &[Key]) {
    let hot: Vec<String> = hot.iter().map(|p| quote(&p.to_string())).collect();
    for (path, text) in files {
        let over = (path.rsplit_once('/')).is_some_and(|(dir, _)| Path::new(leaf).starts_with(dir));
        if !over {
            continue;
        }
        let lines = text.lines().filter_map(|l| match l.starts_with(HOT) {
            true if hot.is_empty() => None,
            true => Some(format!("{HOT}[{}]", hot.join(", "))),
            false => Some(l.to_owned()),
        });
        *text = lines.collect::<Vec<_>>().join("\n") + "\n";
    }
}

/// Sends `room`'s checks home. Copies of one that meet there become one,
/// by the easier rule.
fn checks(edits: &mut Edits, book: &Book, room: &Room, map: &Map) -> Result<()> {
    let mut copies: BTreeMap<(u64, Key), Vec<&Check>> = BTreeMap::new();
    for c in &room.file.check {
        let home = map.home((room.file.room, part_of(c.part))).1;
        copies.entry((c.hash, home)).or_default().push(c);
    }
    for ((_, home), copies) in copies {
        let (&stay, rest) = copies.split_first().context("a check with no copy")?;
        for c in rest {
            edits.remove(in_file(c), CHECK)?;
        }
        if part_of(stay.part) != home {
            edits.stand_check(book, room, stay, home)?;
        }
        // Logic takes its kind's need in every copy or in none.
        let several = rest.iter().any(|c| c.origin != stay.origin);
        if several && stay.own() {
            let (fields, drop) = joined(copies.iter().map(|c| Ruled {
                needs: &c.needs,
                why: &c.why,
                guess: c.guess,
                evidence: &c.evidence,
            }))?;
            edits.change(&stay.origin, CHECK, fields, drop);
        }
    }
    Ok(())
}

/// Sends `room`'s links home. One left inside a part goes. Of those that
/// come to join the same two parts, the ones by one way become one, by
/// the easier rule, and one never open goes when another is.
fn links(edits: &mut Edits, room: &Room, map: &Map) -> Result<()> {
    let n = room.file.room;
    let mut between: BTreeMap<(Part, Part), Vec<&Link>> = BTreeMap::new();
    for l in &room.file.link {
        match map.within(n, l) {
            true => edits.remove(&l.origin, LINK)?,
            false => between.entry(map.ends(n, l)).or_default().push(l),
        }
    }
    for ((from, (to, to_part)), links) in between {
        let shut = |l: &&Link| l.off || l.needs == NEVER;
        let moved = links
            .iter()
            .any(|l| (l.from, l.to_part) != (from.1, to_part));
        if !moved {
            continue;
        }
        let (shut, open): (Vec<&Link>, Vec<&Link>) = links.into_iter().partition(shut);
        let (stay, go) = match open.is_empty() {
            true => (shut, open),
            false => (open, shut),
        };
        for l in go {
            edits.remove(&l.origin, LINK)?;
        }
        let mut by_way: BTreeMap<&str, Vec<&Link>> = BTreeMap::new();
        for l in stay {
            by_way.entry(l.via.word()).or_default().push(l);
        }
        for links in by_way.into_values() {
            let (&stay, rest) = links.split_first().context("a way with no link")?;
            for l in rest {
                edits.remove(&l.origin, LINK)?;
            }
            let mut fields = vec![("to", far_end(to, to_part))];
            let mut drop = vec!["from-at", "to-at"];
            match from.1 {
                MAIN => drop.push("from"),
                key => fields.push(("from", quote(&key.to_string()))),
            }
            if !rest.is_empty() {
                let (rule, gone) = joined(links.iter().map(|l| Ruled {
                    needs: &l.needs,
                    why: &l.why,
                    guess: l.guess,
                    evidence: &l.evidence,
                }))?;
                fields.extend(rule);
                drop.extend(gone);
            }
            edits.change(&stay.origin, LINK, fields, drop);
        }
    }
    Ok(())
}

/// An entry's rule, as written.
struct Ruled<'a> {
    needs: &'a str,
    why: &'a str,
    guess: bool,
    evidence: &'a [String],
}

/// The rules of entries that become one, joined with `or`: the fields it
/// sets and the keys it drops. A rule another makes needless is left out
/// with its note, and so is one written twice. What the rules left were
/// proven by stays.
fn joined<'a>(entries: impl Iterator<Item = Ruled<'a>>) -> Result<(Fields, Vec<&'static str>)> {
    let mut rules: BTreeMap<(usize, &str), Vec<Ruled>> = BTreeMap::new();
    for e in entries {
        rules.entry((e.needs.len(), e.needs)).or_default().push(e);
    }
    if let Some(free) = rules.remove(&(ALWAYS.len(), ALWAYS)) {
        rules = BTreeMap::from([((ALWAYS.len(), ALWAYS), free)]);
    }
    let all: Vec<(usize, &str)> = rules.keys().copied().collect();
    // Longest first: what a shorter one makes needless is longer.
    for rule in all.into_iter().rev() {
        let or = |keys: &mut dyn Iterator<Item = &(usize, &str)>| -> Result<Option<Expr>> {
            let rules = keys.map(|(_, needs)| parse(needs)).collect::<Result<_>>()?;
            Ok(Expr::Any(rules).simplified())
        };
        let mut rest = rules.keys().filter(|&&r| r != rule);
        if rules.len() > 1 && or(&mut rest)? == or(&mut rules.keys())? {
            rules.remove(&rule);
        }
    }
    let needs: Vec<String> = match rules.len() {
        1 => rules.keys().map(|(_, needs)| (*needs).to_owned()).collect(),
        _ => (rules.keys())
            .map(|(_, needs)| match needs.contains(' ') {
                true => format!("({needs})"),
                false => (*needs).to_owned(),
            })
            .collect(),
    };
    let whys: Vec<&str> = rules.values().map(|same| same[0].why).collect();
    let proof: BTreeSet<&String> = rules.values().flatten().flat_map(|e| e.evidence).collect();
    let mut fields = vec![
        ("needs", quote(&needs.join(" or "))),
        ("why", quote(&whys.join("; "))),
    ];
    if rules.values().any(|same| same.iter().all(|e| e.guess)) {
        fields.push(("guess", "true".into()));
    }
    if !proof.is_empty() {
        let proof: Vec<String> = proof.into_iter().map(|e| quote(e)).collect();
        fields.push(("evidence", format!("[{}]", proof.join(", "))));
    }
    Ok((fields, vec!["guess", "evidence"]))
}

#[cfg(test)]
mod tests {
    use super::super::load;
    use super::super::save::{Undo, save};
    use super::*;
    use crate::rules::data;
    use crate::rules::rooms::write::scratch;

    fn ruled<'a>(needs: &'a str, why: &'a str, evidence: &'a [String]) -> Ruled<'a> {
        Ruled {
            needs,
            why,
            guess: evidence.is_empty(),
            evidence,
        }
    }

    fn field(fields: &Fields, key: &str) -> Option<String> {
        let found = fields.iter().find(|(k, _)| *k == key)?;
        Some(found.1.trim_matches('"').to_owned())
    }

    /// Rules that become one are joined with `or`. One another makes
    /// needless goes with its note, and `always` leaves no other.
    #[test]
    fn rules_that_become_one_are_joined_with_or() {
        let played = ["Fake play".to_owned()];
        let rules = [
            ruled("hookshot and bow", "both", &[]),
            ruled("bow", "a shot", &played),
            ruled("hammer or bombs", "a wall", &[]),
            ruled("bow", "a shot again", &[]),
        ];
        let (fields, _) = joined(rules.into_iter()).unwrap();
        let said = |key| field(&fields, key);
        assert_eq!(said("needs").as_deref(), Some("bow or (hammer or bombs)"));
        assert_eq!(said("why").as_deref(), Some("a shot; a wall"));
        assert_eq!(said("guess").as_deref(), Some("true"), "the wall is one");
        assert_eq!(said("evidence").as_deref(), Some("[\"Fake play\"]"));

        let free = [
            ruled("bow", "a shot", &[]),
            ruled("always", "open", &played),
        ];
        let (fields, _) = joined(free.into_iter()).unwrap();
        assert_eq!(field(&fields, "needs").as_deref(), Some("always"));
        assert_eq!(field(&fields, "why").as_deref(), Some("open"));
        assert_eq!(field(&fields, "guess"), None, "proven");
    }

    /// Every moved map's data after a clear, by its node.
    fn cleared() -> (Files, Book, Vec<(String, Files)>) {
        let (files, book) = load(Path::new(data::LOGIC_DIR)).unwrap();
        let nodes: BTreeSet<String> = (book.rooms.iter().filter(|r| r.drawn))
            .map(|r| r.node.clone())
            .collect();
        let each = (nodes.into_iter())
            .map(|node| {
                let after = clear(files.clone(), &book, &node).unwrap();
                (node, after)
            })
            .collect();
        (files, book, each)
    }

    /// `files` as a book, the small-key counts left out: they name the
    /// parts there were.
    fn read(files: &Files) -> Book {
        let counts = |path: &str| crate::rules::rooms::tree::is_derived_keys(path);
        let tree: Files = files.iter().filter(|(p, _)| !counts(p)).cloned().collect();
        Book::from_tree(&data::pairs(&tree)).unwrap()
    }

    /// Any map clears to its rooms and the places kept, and loads. Every
    /// check, switch and exit is still there once, and every two rooms a
    /// link joined still are.
    #[test]
    fn every_map_clears_to_its_rooms() {
        needs_names!();
        let (_, book, each) = cleared();
        type Things = BTreeSet<(u32, &'static str, String)>;
        let things = |book: &Book, node: &str| -> Things {
            let rooms = book.rooms.iter().filter(|r| r.node == node);
            rooms
                .flat_map(|r| {
                    let (n, f) = (r.file.room, &r.file);
                    let checks = f.check.iter().map(|c| ("check", c.hash.to_string()));
                    let flags = f.flag.iter().map(|c| ("flag", c.word()));
                    let exits = f.exit.iter().map(|c| ("exit", c.hash.to_string()));
                    let lands = f.arrival.iter().map(|c| ("arrival", c.hash.to_string()));
                    let ways =
                        (f.link.iter().filter(|l| l.to != n)).map(|l| ("link", l.to.to_string()));
                    let all = checks.chain(flags).chain(exits).chain(lands).chain(ways);
                    all.map(|(what, id)| (n, what, id)).collect::<Vec<_>>()
                })
                .collect()
        };
        for (node, files) in &each {
            let after = read(files);
            assert_eq!(things(&after, node), things(&book, node), "{node}");
            let left = clears(&after, node).unwrap();
            let kept = clears(&book, node).unwrap().kept;
            let none = Clears {
                kept,
                ..Clears::default()
            };
            assert_eq!(left, none, "{node}");
            for r in after.rooms.iter().filter(|r| r.node == *node) {
                let mut held = BTreeSet::new();
                for c in &r.file.check {
                    assert!(held.insert((c.hash, part_of(c.part))), "{}", c.origin);
                }
            }
        }
    }

    /// A check with an entry of yours over a drawn one goes back to the
    /// room with it, and neither names the zone that's gone.
    #[test]
    fn a_check_of_yours_goes_home_with_the_drawn_one() {
        needs_names!();
        let (mut files, book) = load(Path::new(data::LOGIC_DIR)).unwrap();
        let (room, c) = (book.rooms.iter().filter(|r| r.drawn))
            .flat_map(|r| r.file.check.iter().map(move |c| (r, c)))
            .find(|(r, c)| c.replaced.is_none() && c.part.is_some_and(|p| !stays(r, p)))
            .expect("a check in a zone that goes");
        let (path, hash) = (format!("{}/checks.toml", room.leaf), c.hash);
        let entry = format!("\n[[check]]\nhash = {hash}\nneeds = \"bow\"\nwhy = \"Fake shot\"\n");
        match files.iter_mut().find(|(p, _)| *p == path) {
            Some((_, text)) => text.push_str(&entry),
            None => files.push((path, format!("# Fake note.\n{entry}"))),
        }
        let book = read(&files);
        let after = read(&clear(files, &book, &room.node).unwrap());
        let room = drawn(&after, &room.leaf).unwrap();
        let c = room.file.check.iter().find(|c| c.hash == hash).unwrap();
        assert_eq!((part_of(c.part), c.needs.as_str()), (MAIN, "bow"));
        assert_eq!(part_of(c.replaced.as_ref().unwrap().part), MAIN);
    }

    /// A clear's undo puts every file back as it was, and is refused once
    /// one of them changed again.
    #[test]
    fn a_clear_is_undone_until_the_next_edit() {
        needs_names!();
        let dir = scratch("clear-undo");
        let (before, book) = load(&dir).unwrap();
        let room = (book.rooms.iter())
            .find(|r| r.drawn && r.node.contains("Deku") && !r.file.part.is_empty())
            .expect("a room with a zone");
        let after = clear(before.clone(), &book, &room.node).unwrap();
        let wrote = save(&dir, &before, &after).unwrap();
        assert!(wrote.len() > 1 && data::read(&dir).unwrap() == after);
        let undo = Undo { before, after };
        let text = std::fs::read_to_string(&wrote[0]).unwrap();
        std::fs::write(&wrote[0], format!("{text}# Fake edit.\n")).unwrap();
        let err = undo.put_back(&dir).unwrap_err().to_string();
        assert!(err.contains("changed since"), "{err}");
        std::fs::write(&wrote[0], text).unwrap();
        undo.put_back(&dir).unwrap();
        assert!(data::read(&dir).unwrap() == undo.before, "as it was");
    }
}
