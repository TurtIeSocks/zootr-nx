//! Zones that go, and where what they had goes: what stands in one, its
//! links and its heat go to another part, its home. A map cleared sends them
//! to its rooms ([`super::clear`]), and zones joined to the one kept
//! ([`super::join`]). Links that come to join the same two parts by one way
//! become one, by the easier rule, and so do copies of a check.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{Context, Result, ensure};

use super::drafts::unread;
use super::zones::{CHECK, in_file};
use super::{Edits, Fields, Files, drawn, far_end, standing};
use crate::lang::FLAG;
use crate::logic::Part;
use crate::rules::rooms::{Check, Key, LOCK, Link, MAIN, Room, part_of};
use crate::rules::set::quote;
use crate::rules::{ALWAYS, Book, Expr, NEVER, parse};

const LINK: &str = "[[link]]";
const HOT: &str = "hot-parts = ";

/// A map's rooms, and where what stands in each of its parts goes.
pub(super) struct Homes<'b> {
    pub rooms: Vec<&'b Room>,
    /// Each part that isn't its own home, with where it goes.
    pub homes: BTreeMap<Part, Part>,
    /// The map is cleared, not some of its zones joined. A small key or a
    /// switch asked on the way from a zone to its home is then asked by the
    /// links that leave it from there.
    pub clears: bool,
}

/// The rooms of map `node`, all of them moved.
pub(super) fn map_rooms<'b>(book: &'b Book, node: &str) -> Result<Vec<&'b Room>> {
    let rooms = (book.rooms.iter().filter(|r| r.node == node))
        .map(|r| drawn(book, &r.leaf))
        .collect::<Result<Vec<_>>>()?;
    ensure!(!rooms.is_empty(), "{node} has no rooms");
    Ok(rooms)
}

impl<'b> Homes<'b> {
    fn home(&self, part: Part) -> Part {
        self.homes.get(&part).copied().unwrap_or(part)
    }

    /// Where link `l` of room `n` leaves from and leads, once cleared.
    fn ends(&self, n: u32, l: &Link) -> (Part, Part) {
        (self.home((n, l.from)), self.home((l.to, l.to_part)))
    }

    /// Whether link `l` of room `n` ends up inside one part.
    pub fn within(&self, n: u32, l: &Link) -> bool {
        let (from, to) = self.ends(n, l);
        from == to
    }

    /// Whether link `l` of room `n` goes with the zones it joins. A draft
    /// no one has read says how to cross between two of them, so a clear
    /// takes it even between two rooms: sent home, it would loosen the rule
    /// of the door there.
    fn goes(&self, n: u32, l: &Link) -> bool {
        self.within(n, l) || (self.clears && unread(l))
    }

    /// The small keys and switches that stood between link `l` of `room`
    /// and where its two ends go, and that its own rule doesn't ask.
    fn asked(&self, room: &'b Room, l: &'b Link) -> BTreeSet<&'b str> {
        if !self.clears {
            return BTreeSet::new();
        }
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
    let own = |l: &&Link| l.to == room.file.room && !shut(l) && !unread(l);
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

impl Homes<'_> {
    /// `files`, which `book` was read from, with `edits` made and every zone
    /// that isn't its own home gone, what stood in it and its links sent
    /// there.
    pub fn send(&self, book: &Book, mut edits: Edits, files: Files) -> Result<Files> {
        let mut heat = vec![];
        for room in &self.rooms {
            let (n, f) = (room.file.room, &room.file);
            let gone = |key: Key| self.homes.contains_key(&(n, key));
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
                let to = self.home((n, key)).1;
                let landed = f.arrival.iter().find(|a| a.origin == *entry.0);
                if landed.is_some_and(|a| !there.insert((a.hash, to))) {
                    edits.take(entry.0, entry.1);
                } else if to != key {
                    edits.stand(book, room, entry, to)?;
                }
            }
            checks(&mut edits, book, room, self)?;
            links(&mut edits, room, self)?;
            if f.hot_parts.iter().any(|&p| gone(p)) {
                // A zone that takes a hot one is hot. The room says it itself.
                let hot = f.hot_parts.iter().map(|&p| self.home((n, p)).1);
                let hot: BTreeSet<Key> = hot.filter(|p| *p != MAIN).collect();
                heat.push((&room.leaf, hot));
            }
        }
        let mut files = edits.apply(files)?;
        for (leaf, hot) in heat {
            set_hot(&mut files, leaf, &hot);
        }
        Ok(files)
    }
}

/// Leaves `hot` as the parts the files over `leaf` call hot, and no line
/// with none.
pub(super) fn set_hot(files: &mut Files, leaf: &str, hot: &BTreeSet<Key>) {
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
fn checks(edits: &mut Edits, book: &Book, room: &Room, map: &Homes) -> Result<()> {
    let mut copies: BTreeMap<(u64, Key), Vec<&Check>> = BTreeMap::new();
    for c in &room.file.check {
        let part = (room.file.room, part_of(c.part));
        // It says how far a weapon goes from that zone, not from the room.
        if c.fetched && map.clears && map.homes.contains_key(&part) {
            edits.remove(in_file(c), CHECK)?;
            continue;
        }
        let home = map.home(part).1;
        copies.entry((c.hash, home)).or_default().push(c);
    }
    for ((_, home), mut copies) in copies {
        // It lies there now, whatever fetched it before.
        copies.sort_by_key(|c| c.fetched);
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
pub(super) struct Joined<'b> {
    from: Part,
    to: Part,
    pub links: Vec<&'b Link>,
}

impl<'b> Joined<'b> {
    /// The rule they make, by the easier one: the fields it changes on the
    /// first and the keys it drops. A small key or a switch asked on the
    /// way to one inside its room stays on it.
    pub fn rule(&self, map: &Homes<'b>, room: &'b Room) -> Result<(Fields, Vec<&'static str>)> {
        let needs: Vec<String> = (self.links.iter())
            .map(|l| waits(l, &map.asked(room, l)))
            .collect();
        match self.links[..] {
            [l] if l.needs == needs[0] => Ok((vec![], vec![])),
            [_] => Ok((vec![("needs", quote(&needs[0]))], vec![])),
            _ => {
                let rules = self.links.iter().zip(&needs).map(|(l, needs)| Ruled {
                    needs,
                    why: &l.why,
                    // Zones joined by hand: reviewed only if each of them was.
                    guess: l.guess || (!map.clears && self.links.iter().any(|l| l.guess)),
                    evidence: &l.evidence,
                });
                joined(rules)
            }
        }
    }
}

impl<'b> Homes<'b> {
    /// `room`'s links between two parts there still are, those that come
    /// to join the same two by one way together, and the ones that go: one
    /// left inside a part, and one never open beside another that is.
    pub fn joins(&self, room: &'b Room) -> (Vec<Joined<'b>>, Vec<&'b Link>) {
        let n = room.file.room;
        let mut between: BTreeMap<(Part, Part), Vec<&Link>> = BTreeMap::new();
        let mut gone = vec![];
        for l in &room.file.link {
            match self.goes(n, l) {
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
fn links(edits: &mut Edits, room: &Room, map: &Homes) -> Result<()> {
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
    use super::*;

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
}
