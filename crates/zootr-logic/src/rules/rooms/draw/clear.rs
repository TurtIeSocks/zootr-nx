//! Clearing a map of its zones (draw the logic spec, part 5): what stands
//! in one goes back to its room, and its links with it, so a link between
//! two rooms stays, from room to room. A zone that stands for a place of
//! its own is kept: a grotto under its hole, a house behind its door, and
//! any place a rule file names. With none, logic leads the hole nowhere,
//! and a rule names a place there isn't. A kept one loses its shape, so the
//! map it's cleared from is empty to draw on.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{Context, Result, ensure};

use super::zones::{CHECK, in_file};
use super::{Edits, Fields, Files, drawn, far_end, standing};
use crate::lang::FLAG;
use crate::logic::{Part, insides};
use crate::rules::rooms::{Check, Key, LOCK, Link, MAIN, Room, part_of, spots};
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
    /// The small-key doors inside one room, which open with its zones gone.
    pub locks: usize,
    /// How many of the zones kept have an outline, which goes.
    pub shapes: usize,
    pub kept: Kept,
}

/// The zones a clear leaves, each a place of its own ([`stays`]).
#[derive(Debug, Default, PartialEq)]
pub struct Kept {
    /// How many grottos, one a hole.
    pub grottos: usize,
    /// The other places a rule file names, by the name yours gives the
    /// zone, else by the region's.
    pub regions: Vec<String>,
}

impl Kept {
    /// The grottos and regions of `room`, a map's of the place in `folder`.
    fn of(room: &Room, folder: Option<&str>) -> Self {
        let f = &room.file;
        let names = f.part_names();
        let regions = (f.part.iter())
            .filter(|p| !f.grotto.iter().any(|g| g.parts.contains(&p.key)))
            .filter_map(|p| Some((names.get(&p.key), p.region.as_deref()?)))
            .map(|(name, region)| name.map_or_else(|| words(region, folder), |n| (*n).to_owned()))
            .collect();
        Self {
            grottos: f.grotto.len(),
            regions,
        }
    }
}

/// A region's name in words, less its place's: `Upriver` for
/// `zora-river-upriver`.
fn words(region: &str, folder: Option<&str>) -> String {
    let own = folder
        .and_then(|f| region.strip_prefix(f)?.strip_prefix('-'))
        .unwrap_or(region)
        .replace('-', " ");
    let mut chars = own.chars();
    (chars.next()).map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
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

    /// The small keys and switches that stood between link `l` of `room`
    /// and where its two ends go, and that its own rule doesn't ask.
    fn asked(&self, room: &'b Room, l: &'b Link) -> BTreeSet<&'b str> {
        let (from, to) = self.ends(room.file.room, l);
        let far = self.rooms.iter().find(|r| r.file.room == l.to);
        let mut out = asked(room, from.1, l.from);
        out.extend(far.map_or(BTreeSet::new(), |r| asked(r, l.to_part, to.1)));
        let own: BTreeSet<&str> = held(&l.expr).collect();
        out.retain(|w| !own.contains(w));
        out
    }
}

/// The small keys and switches every way inside `room` from part `from` to
/// part `to` asks for. The game's data puts a door's lock on such a link
/// where a zone stands in its doorway.
fn asked(room: &Room, from: Key, to: Key) -> BTreeSet<&str> {
    let own = |l: &&Link| l.to == room.file.room && !shut(l);
    let mut at = BTreeMap::from([(from, BTreeSet::new())]);
    loop {
        let mut moved = false;
        for l in room.file.link.iter().filter(own) {
            let Some(mut words) = at.get(&l.from).cloned() else {
                continue;
            };
            words.extend(held(&l.expr));
            let old = at.get(&l.to_part);
            if let Some(old) = old {
                words.retain(|w| old.contains(w));
            }
            if old != Some(&words) {
                at.insert(l.to_part, words);
                moved = true;
            }
        }
        if !moved {
            return at.remove(&to).unwrap_or_default();
        }
    }
}

/// The small keys and switches a whole rule waits on.
fn held(rule: &Expr) -> impl Iterator<Item = &str> {
    let parts = match rule {
        Expr::All(parts) => parts.as_slice(),
        _ => std::slice::from_ref(rule),
    };
    parts.iter().filter_map(|p| match p {
        Expr::Word(w) if w.starts_with(LOCK) || w.starts_with(FLAG) => Some(w.as_str()),
        _ => None,
    })
}

/// Whether link `l` never opens.
fn shut(l: &Link) -> bool {
    l.off || l.needs == NEVER
}

/// Whether part `key` of `room` is a place of its own, which a clear keeps.
pub fn stays(room: &Room, key: Key) -> bool {
    let f = &room.file;
    (f.grotto.iter()).any(|g| g.parts.contains(&key))
        || (f.part.iter()).any(|p| p.key == key && p.region.is_some())
}

/// The small-key doors a rule names.
fn locks(needs: &str) -> impl Iterator<Item = String> {
    (needs.split(|c: char| c.is_whitespace() || "()\"".contains(c)))
        .filter(|w| w.starts_with(LOCK))
        .map(str::to_owned)
}

/// The parts of `room` a clear keeps that have an outline.
fn shaped<'b>(map: &Map, room: &'b Room) -> impl Iterator<Item = &'b spots::Part> {
    let n = room.file.room;
    (room.file.part.iter())
        .filter(move |p| !p.outline.is_empty() && !map.homes.contains_key(&(n, p.key)))
}

/// What clearing the map `node` would take away.
pub fn clears(book: &Book, node: &str) -> Result<Clears> {
    let map = Map::of(book, node)?;
    let place = book.places.iter().find(|p| p.holds(node));
    let folder = place.map(|p| p.folder.as_str());
    let mut out = Clears::default();
    let (mut had, mut has) = (BTreeSet::new(), BTreeSet::new());
    for r in &map.rooms {
        let n = r.file.room;
        for p in (r.file.part.iter()).filter(|p| map.homes.contains_key(&(n, p.key))) {
            out.zones += 1;
            out.drawn += usize::from(!p.outline.is_empty());
        }
        out.shapes += shaped(&map, r).count();
        let kept = Kept::of(r, folder);
        out.kept.grottos += kept.grottos;
        out.kept.regions.extend(kept.regions);
        for l in r.file.link.iter().filter(|l| map.within(n, l)) {
            out.links += 1;
            out.reviewed += usize::from(!l.guess);
        }
        had.extend((r.file.link.iter()).flat_map(|l| locks(&l.needs)));
        for j in map.joins(r).0 {
            let (rule, _) = j.rule(&map, r)?;
            let now = rule.iter().find(|(key, _)| *key == "needs");
            has.extend(locks(now.map_or(&j.links[0].needs, |(_, needs)| needs)));
        }
    }
    out.locks = had.difference(&has).count();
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
        for p in shaped(&map, room) {
            let shape = vec!["outline", "heights", "floor"];
            edits.change(&p.origin, "[[part]]", vec![], shape);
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

/// Links of a room that come to join the same two parts by one way, which
/// become one.
struct Joined<'b> {
    from: Part,
    to: Part,
    links: Vec<&'b Link>,
}

impl<'b> Joined<'b> {
    /// The rule they make, by the easier one: the fields it changes on the
    /// first and the keys it drops. A small key or a switch asked on the
    /// way to one inside its room stays on it.
    fn rule(&self, map: &Map<'b>, room: &'b Room) -> Result<(Fields, Vec<&'static str>)> {
        let needs: Vec<String> = (self.links.iter())
            .map(|l| waits(l, &map.asked(room, l)))
            .collect();
        match self.links[..] {
            [l] if l.needs == needs[0] => Ok((vec![], vec![])),
            [_] => Ok((vec![("needs", quote(&needs[0]))], vec![])),
            _ => joined(self.links.iter().zip(&needs).map(|(l, needs)| Ruled {
                needs,
                why: &l.why,
                guess: l.guess,
                evidence: &l.evidence,
            })),
        }
    }
}

impl<'b> Map<'b> {
    /// `room`'s links between two parts there still are, those that come
    /// to join the same two by one way together, and the ones that go: one
    /// left inside a part, and one never open beside another that is.
    fn joins(&self, room: &'b Room) -> (Vec<Joined<'b>>, Vec<&'b Link>) {
        let n = room.file.room;
        let mut between: BTreeMap<(Part, Part), Vec<&Link>> = BTreeMap::new();
        let mut gone = vec![];
        for l in &room.file.link {
            match self.within(n, l) {
                true => gone.push(l),
                false => between.entry(self.ends(n, l)).or_default().push(l),
            }
        }
        let mut out = vec![];
        for ((from, to), links) in between {
            let moved = |l: &&Link| (l.from, l.to_part) != (from.1, to.1);
            if !links.iter().any(moved) {
                out.extend(links.into_iter().map(|l| Joined {
                    from,
                    to,
                    links: vec![l],
                }));
                continue;
            }
            let (shut, open): (Vec<&Link>, Vec<&Link>) = links.into_iter().partition(|l| shut(l));
            let stay = if open.is_empty() {
                shut
            } else {
                gone.extend(shut);
                open
            };
            let mut by_way: BTreeMap<&str, Vec<&Link>> = BTreeMap::new();
            for l in stay {
                by_way.entry(l.via.word()).or_default().push(l);
            }
            out.extend(by_way.into_values().map(|links| Joined { from, to, links }));
        }
        (out, gone)
    }
}

/// Sends `room`'s links home, those that come to join the same two parts
/// by one way as one.
fn links(edits: &mut Edits, room: &Room, map: &Map) -> Result<()> {
    let (joins, gone) = map.joins(room);
    for l in gone {
        edits.remove(&l.origin, LINK)?;
    }
    for j in joins {
        let (from, (to, to_part)) = (j.from.1, j.to);
        let (stay, rest) = j.links.split_first().context("a way with no link")?;
        for l in rest {
            edits.remove(&l.origin, LINK)?;
        }
        if rest.is_empty() && (stay.from, stay.to_part) == (from, to_part) {
            continue;
        }
        let mut fields = vec![("to", far_end(to, to_part))];
        let mut drop = vec!["from-at", "to-at"];
        match from {
            MAIN => drop.push("from"),
            key => fields.push(("from", quote(&key.to_string()))),
        }
        let (rule, dropped) = j.rule(map, room)?;
        fields.extend(rule);
        drop.extend(dropped);
        edits.change(&stay.origin, LINK, fields, drop);
    }
    Ok(())
}

/// Link `l`'s rule, with the small keys and switches `asked` too.
fn waits(l: &Link, asked: &BTreeSet<&str>) -> String {
    if asked.is_empty() || shut(l) {
        return l.needs.clone();
    }
    let asked = asked.iter().copied().collect::<Vec<_>>().join(" and ");
    match &l.expr {
        _ if l.needs == ALWAYS => asked,
        Expr::Any(_) => format!("{asked} and ({})", l.needs),
        _ => format!("{asked} and {}", l.needs),
    }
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
    use oot_api::Area;

    use super::super::load;
    use super::*;
    use crate::rules::data;
    use crate::rules::rooms::write::deku_scratch;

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

    /// `files` as a book, the small-key counts left out: they name the
    /// parts there were.
    fn read(files: &Files) -> Book {
        let counts = |path: &str| crate::rules::rooms::tree::is_derived_keys(path);
        let tree: Files = files.iter().filter(|(p, _)| !counts(p)).cloned().collect();
        Book::from_tree(&data::pairs(&tree)).unwrap()
    }

    /// The Fire Temple's node, its book, and its book after a clear.
    fn cleared(tag: &str) -> (String, Book, Book) {
        cleared_after(tag, |_| {})
    }

    /// As [`cleared`], with `edit` made to the files first.
    fn cleared_after(tag: &str, edit: impl FnOnce(&mut Files)) -> (String, Book, Book) {
        let (mut files, _) = load(&deku_scratch(tag, &[Area::FireTemple])).unwrap();
        edit(&mut files);
        let book = read(&files);
        let of = format!("/{}/", Area::FireTemple);
        let room = book.rooms.iter().find(|r| r.leaf.contains(&of)).unwrap();
        let node = room.node.clone();
        let after = read(&clear(files, &book, &node).unwrap());
        (node, book, after)
    }

    /// A map clears to its rooms and the places kept, and loads. Every
    /// check, switch and exit is still there once, and every two rooms a
    /// link joined still are.
    #[test]
    fn a_map_clears_to_its_rooms() {
        needs_names!();
        let (node, book, after) = cleared("clear-map");
        type Things = BTreeSet<(u32, &'static str, String)>;
        let things = |book: &Book| -> Things {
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
        assert_eq!(things(&after), things(&book));
        let had = clears(&book, &node).unwrap();
        assert!(had.zones > 0, "{had:?}");
        let none = Clears {
            kept: had.kept,
            ..Clears::default()
        };
        assert_eq!(clears(&after, &node).unwrap(), none);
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

    /// A small-key door between two rooms stays locked, though its lock
    /// stood on a link inside one of them. One inside a room goes with
    /// the zones it stood between, and the count says so: the door to the
    /// mesh wall over the fire jet, once the block's ride up from there
    /// leaves from before it.
    #[test]
    fn a_door_between_two_rooms_stays_locked() {
        needs_names!();
        let (node, book, after) = cleared_after("clear-locks", |files| {
            let jet = "/room-21-block-push-room/links.drawn.toml";
            let (_, text) = files.iter_mut().find(|(p, _)| p.ends_with(jet)).unwrap();
            let ride = "from = \"b\"\nto = 4\n";
            assert!(text.contains(ride));
            *text = text.replace(ride, "to = 4\n");
        });
        // Each lock's word, with whether it's on a link between two rooms.
        let locks = |book: &Book| -> BTreeSet<(String, bool)> {
            let rooms = book.rooms.iter().filter(|r| r.node == node);
            let links = rooms.flat_map(|r| r.file.link.iter().map(|l| (l, l.to != r.file.room)));
            links
                .flat_map(|(l, two)| l.expr.words().map(move |w| (w.to_owned(), two)))
                .filter(|(w, _)| w.starts_with(LOCK))
                .collect()
        };
        let words = |locks: BTreeSet<(String, bool)>| -> BTreeSet<String> {
            locks.into_iter().map(|(w, _)| w).collect()
        };
        let (had, has) = (locks(&book), locks(&after));
        assert!(has.iter().all(|(_, two)| *two), "{has:?}");
        let (had, has) = (words(had), words(has));
        let gone = clears(&book, &node).unwrap().locks;
        assert_eq!(had.len(), has.len() + gone);
        assert_eq!((has.len(), gone), (7, 1));
    }

    /// What stays is told by what keeps it: the river's grottos by their
    /// holes, and the place its rules name by that name or yours.
    #[test]
    fn what_stays_is_named() {
        needs_names!();
        let (mut files, book) = load(Path::new(data::LOGIC_DIR)).unwrap();
        let of = format!("/{}/map-child", Area::ZoraRiver);
        let room = book.rooms.iter().find(|r| r.leaf.contains(&of)).unwrap();
        let kept = clears(&book, &room.node).unwrap().kept;
        let named = ["Bean Seller", "Zora Loop"].map(String::from).to_vec();
        assert_eq!((kept.grottos, kept.regions), (3, named));
        // With no name of yours, its region's.
        let folder = Some(Area::ZoraRiver.to_string());
        assert_eq!(words("zora-river-upriver", folder.as_deref()), "Upriver");
        let upriver = room.file.part.iter().find(|p| p.region.is_some()).unwrap();
        let name = format!(
            "\n[[part-name]]\npart = \"{}\"\nname = \"Fake Bank\"\n",
            upriver.key
        );
        let path = format!("{}/spots.toml", room.leaf);
        match files.iter_mut().find(|(p, _)| *p == path) {
            Some((_, text)) => text.push_str(&name),
            None => files.push((path, format!("# Fake note.\n{name}"))),
        }
        let kept = clears(&read(&files), &room.node).unwrap().kept;
        assert_eq!(kept.regions, ["Fake Bank", "Zora Loop"]);
    }

    /// A place the rules name stays with its name and what stands in it, and
    /// its shape goes: the map is empty to draw on.
    #[test]
    fn a_kept_place_loses_its_shape() {
        needs_names!();
        let (files, book) = load(Path::new(data::LOGIC_DIR)).unwrap();
        let of = format!("/{}/map-child", Area::ZoraRiver);
        let room = book.rooms.iter().find(|r| r.leaf.contains(&of)).unwrap();
        assert_eq!(clears(&book, &room.node).unwrap().shapes, 2);
        let after = read(&clear(files, &book, &room.node).unwrap());
        let left = after.rooms.iter().find(|r| r.leaf == room.leaf).unwrap();
        assert!(left.file.part.iter().all(|p| p.outline.is_empty()));
        let named = |r: &Room| -> BTreeSet<String> {
            r.file
                .part
                .iter()
                .filter_map(|p| p.region.clone())
                .collect()
        };
        assert_eq!(named(left), named(room));
        assert_eq!(clears(&after, &room.node).unwrap().shapes, 0);
    }
}
