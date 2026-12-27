//! A check's logic as the map's dev mode shows it, top down (logic
//! layout spec, "Waterfall"): the ways into its place, the folders' and
//! rooms' links on the way to it, then its own rule, each with where it's
//! written. A rule shows here with no place to its words ([`tricks`]): the
//! cards that edit one read [`links_of`]. Also where each check's rule comes
//! from, which colours its pin.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::chips::{Chip, Needs};
use super::rooms::draw::link_both_ages;
use super::rooms::tree::is_baseline;
use super::rooms::{Ends, Link, Room, part_of, place_folder};
use super::switches::Switches;
use super::{Book, Origin, parse, tricks};
use crate::impossible::Mark;

/// Where a check's winning rule comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    /// A derived entry nothing settled: `guess = true`.
    Guess,
    /// A derived entry with evidence.
    Derived,
    /// One of your entries, over the derived one.
    Yours,
    /// A hand rule: a `derived = false` place's, or a check derive never
    /// places.
    Hand,
    /// Marked `impossible`.
    Impossible,
    /// No rule: the solver asks its place's obstacles in the game data.
    None,
}

/// Where a line is written: a data file's path under the data root, and
/// its 1-based line.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct At {
    pub path: String,
    pub line: u32,
}

impl From<&Origin> for At {
    fn from(o: &Origin) -> Self {
        At {
            path: o.path.clone(),
            line: o.line,
        }
    }
}

/// One rule as the card shows it.
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct RuleLine {
    /// What it is: `exit from <map>`, `link from room 3 by walk`.
    pub what: String,
    pub needs: String,
    pub why: String,
    pub evidence: Vec<String>,
    pub guess: bool,
    /// One of your entries, not derive's.
    pub yours: bool,
    pub at: At,
}

/// A room link into the check's part, and what names it for an override.
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct LinkLine {
    pub line: RuleLine,
    /// Its rule in two halves, for a card to edit.
    pub asks: Needs,
    /// Every switch and small key its rule names.
    pub names: Vec<Chip>,
    /// The leaf of the room it leaves from.
    pub leaf: String,
    /// The room it leaves from.
    pub from_room: u32,
    /// The part it leaves from, `a` for the main one.
    pub from: String,
    pub to: u32,
    pub to_part: String,
    pub via: String,
    /// Switched off: it loads as `never`, its rule kept.
    pub off: bool,
    /// Whether the other age's map has it too, one change for both: none
    /// where its ends aren't on both.
    pub both_ages: Option<bool>,
    /// Where its arrow starts and stops on the map, once placed.
    pub ends: Option<Ends>,
}

/// The check in one room or map that holds it.
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct RoomCopy {
    /// Its leaf's folder under the data root.
    pub leaf: String,
    /// The room's or map's name.
    pub name: String,
    /// Its place's derived files drive logic.
    pub live: bool,
    /// Your links files' rules in each folder from below the place down to
    /// the leaf: a variant map's, the adult maps'.
    pub ways: Vec<RuleLine>,
    /// The room links into the check's part. Only a live place's drive.
    pub links: Vec<LinkLine>,
    /// Its entry in the room, yours over derived.
    pub check: RuleLine,
    /// The derived entry yours replaced, struck through.
    pub replaced: Option<RuleLine>,
}

/// The check's place: a dungeon or an area.
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PlaceLine {
    pub name: String,
    /// Its folder under the data root.
    pub folder: String,
    pub derived: bool,
    pub at: At,
}

/// A check's `impossible` or `gap`.
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct MarkLine {
    pub impossible: bool,
    pub why: String,
    pub at: At,
}

/// A check's logic, top down.
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Waterfall {
    pub rule: Rule,
    pub place: Option<PlaceLine>,
    /// The ways into the place, from its root `links.toml`.
    pub area: Vec<RuleLine>,
    /// Each room or map holding it.
    pub copies: Vec<RoomCopy>,
    /// Its hand rule, when that's what drives it.
    pub hand: Option<RuleLine>,
    pub mark: Option<MarkLine>,
}

/// Whether `o` is in a file of yours, not derive's.
fn yours(o: &Origin) -> bool {
    !is_baseline(&o.path)
}

/// Each check's rule's source, by hash, for the checks any rule or mark
/// names. One that none names has [`Rule::None`].
pub fn rules(book: &Book, marks: &BTreeMap<u64, Mark>) -> BTreeMap<u64, Rule> {
    let mut out = BTreeMap::new();
    for (hash, entry) in book.checks() {
        let rule = match entry.room {
            true => room_rule(book, hash),
            false => Rule::Hand,
        };
        out.insert(hash, rule);
    }
    for (hash, mark) in marks {
        if mark.impossible {
            out.insert(*hash, Rule::Impossible);
        }
    }
    out
}

/// A live room check's source: yours where any copy has one of yours,
/// else a guess where any copy guesses.
fn room_rule(book: &Book, hash: u64) -> Rule {
    let copies = (book.rooms.iter().filter(|r| r.live))
        .flat_map(|r| r.file.check.iter())
        .filter(|c| c.hash == hash);
    let mut rule = Rule::Derived;
    for c in copies {
        if c.confirmed {
            return Rule::Yours;
        }
        if c.guess {
            rule = Rule::Guess;
        }
    }
    rule
}

/// Check `hash`'s logic, top down. `rule` is its entry in [`rules`].
pub fn waterfall(book: &Book, marks: &BTreeMap<u64, Mark>, hash: u64) -> Waterfall {
    let entry = book.check(hash);
    let rule = match (marks.get(&hash), entry) {
        (Some(m), _) if m.impossible => Rule::Impossible,
        (_, Some(e)) if e.room => room_rule(book, hash),
        (_, Some(_)) => Rule::Hand,
        (_, None) => Rule::None,
    };
    let rooms: Vec<&Room> = (book.rooms.iter())
        .filter(|r| r.file.check.iter().any(|c| c.hash == hash))
        .collect();
    let folder = (rooms.first().map(|r| r.leaf.as_str()))
        .or(entry.map(|e| e.origin.path.as_str()))
        .and_then(place_folder);
    let place = folder.and_then(|f| book.places.iter().find(|p| p.folder == f));
    let area = place.map_or_else(Vec::new, |p| ways_at(book, &p.path()));
    let mut copies = vec![];
    for room in rooms {
        let root = place.map_or(String::new(), |p| p.path());
        let mut ways = vec![];
        let below = room.leaf.strip_prefix(&root).unwrap_or_default();
        let mut dir = root.clone();
        for step in below.split('/').filter(|s| !s.is_empty()) {
            dir = format!("{dir}/{step}");
            ways.extend(ways_at(book, &dir));
        }
        for check in room.file.check.iter().filter(|c| c.hash == hash) {
            let part = part_of(check.part);
            let links = match room.live {
                true => links_into(book, room, part),
                false => vec![],
            };
            copies.push(RoomCopy {
                leaf: room.leaf.clone(),
                name: room.file.name.clone(),
                live: room.live,
                ways: ways.clone(),
                links,
                check: check_line(check),
                replaced: check.replaced.as_deref().map(check_line),
            });
        }
    }
    let hand = entry.filter(|e| !e.room).map(|e| RuleLine {
        what: "hand rule".into(),
        needs: tricks::unscoped(&e.needs.to_string()),
        why: String::new(),
        evidence: vec![],
        guess: false,
        yours: true,
        at: At::from(&e.origin),
    });
    Waterfall {
        rule,
        place: place.map(|p| PlaceLine {
            name: p.name.clone(),
            folder: p.path(),
            derived: p.derived,
            at: At::from(&p.origin),
        }),
        area,
        copies,
        hand,
        mark: marks.get(&hash).map(|m| MarkLine {
            impossible: m.impossible,
            why: m.why.clone(),
            at: At::from(&m.origin),
        }),
    }
}

fn check_line(c: &super::rooms::Check) -> RuleLine {
    RuleLine {
        what: "check".into(),
        needs: tricks::unscoped(&c.needs),
        why: c.why.clone(),
        evidence: c.evidence.clone(),
        guess: c.guess,
        yours: c.confirmed,
        at: At::from(&c.origin),
    }
}

/// The hand rules in the `links.toml` of yours in folder `dir`: exits,
/// insides, alternatives and rides, each once.
fn ways_at(book: &Book, dir: &str) -> Vec<RuleLine> {
    let file = format!("{dir}/links.toml");
    let mut out: Vec<RuleLine> = vec![];
    let mut add = |what: String, needs: &str, origin: &Origin| {
        if origin.path != file || out.iter().any(|l| l.at == At::from(origin)) {
            return;
        }
        out.push(RuleLine {
            what,
            needs: tricks::unscoped(needs),
            why: String::new(),
            evidence: vec![],
            guess: false,
            yours: true,
            at: At::from(origin),
        });
    };
    for e in &book.exits {
        add(
            format!("exit from {} to {}", e.from, e.to),
            &e.needs,
            &e.origin,
        );
    }
    for i in &book.insides {
        add(format!("inside {}", i.place), &i.needs, &i.origin);
    }
    for a in &book.alternatives {
        add(format!("alternative {}", a.place), &a.needs, &a.origin);
    }
    for r in &book.rides {
        add(
            format!("ride from {} to {}", r.from, r.to),
            &r.needs,
            &r.origin,
        );
    }
    out.sort_by_key(|l| l.at.line);
    out
}

/// Every room link of `room`'s map into its `part`: from its other rooms,
/// and from its own other parts.
fn links_into(book: &Book, room: &Room, part: super::rooms::Key) -> Vec<LinkLine> {
    let rooms: Vec<&Room> = (book.rooms.iter())
        .filter(|r| r.node == room.node && r.live)
        .collect();
    let mut links = links_where(book, &rooms, |l| {
        l.to == room.file.room && l.to_part == part
    });
    for link in &mut links {
        link.line.needs = tricks::unscoped(&link.line.needs);
    }
    links
}

/// Every room link of `rooms`, which are one map's.
pub fn links_of(book: &Book, rooms: &[&Room]) -> Vec<LinkLine> {
    links_where(book, rooms, |_| true)
}

/// Each link of `rooms`, one map's, that `pick` takes, its rule's switches
/// by name.
fn links_where(book: &Book, rooms: &[&Room], pick: impl Fn(&Link) -> bool) -> Vec<LinkLine> {
    let place = (rooms.first()).and_then(|r| book.places.iter().find(|p| p.holds(&r.node)));
    let switches = Switches::of(book, place);
    let here: BTreeSet<u32> = (rooms.iter())
        .flat_map(|r| r.file.flag.iter().map(|f| f.hash))
        .collect();
    (rooms.iter())
        .flat_map(|from| from.file.link.iter().map(move |l| (from, l)))
        .filter(|(_, l)| pick(l))
        .map(|(from, l)| LinkLine {
            both_ages: link_both_ages(book, from, l),
            ..link_line(from, l, &switches, &here)
        })
        .collect()
}

/// Link `l` of room `from`, as a card shows it: a switch by its name in
/// `switches`, and those of `here`, the map's, as chips.
fn link_line(from: &Room, l: &Link, switches: &Switches, here: &BTreeSet<u32>) -> LinkLine {
    let leaves = match (from.file.room == l.to, from.file.part_names().get(&l.from)) {
        (true, Some(name)) => format!("link from part {} ({name})", l.from),
        (true, None) => format!("link from part {}", l.from),
        (false, _) => format!("link from {}", from.file.name),
    };
    let known = |hash: u32| here.contains(&hash);
    let halves = Needs::of(&l.needs, known);
    // What it's kept as while it's off, when its rule reads `never`.
    let kept = parse(&l.needs).unwrap_or_else(|_| l.expr.clone());
    LinkLine {
        asks: Needs {
            rest: switches.show(&halves.rest),
            ..halves
        },
        names: Chip::named(&kept, known),
        line: RuleLine {
            what: format!("{leaves} by {}", l.via.word()),
            needs: switches.show(&l.needs),
            why: l.why.clone(),
            evidence: l.evidence.clone(),
            guess: l.guess,
            yours: yours(&l.origin),
            at: At::from(&l.origin),
        },
        leaf: from.leaf.clone(),
        from_room: from.file.room,
        from: l.from.to_string(),
        to: l.to,
        to_part: l.to_part.to_string(),
        via: l.via.word().to_owned(),
        off: l.off,
        both_ages: None,
        ends: l.ends,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::rooms::write;

    /// A live room's check with an entry of yours over a derived one.
    fn overridden(book: &Book) -> (&Room, u64) {
        (book.rooms.iter().filter(|r| r.live))
            .find_map(|r| {
                let c = r.file.check.iter().find(|c| c.replaced.is_some())?;
                Some((r, c.hash))
            })
            .expect("some live check of yours replaces a derived one")
    }

    /// Its subject is a check of a derived place overridden in a scratch
    /// copy, since every place in the data moves to drawn.
    #[test]
    fn yours_over_derived_keeps_the_derived_entry_to_strike_through() {
        needs_names!();
        let dir = write::derived_scratch("waterfall-yours");
        let book = Book::load_from(&dir).unwrap();
        let (leaf, hash) = (book.rooms.iter().filter(|r| r.live && !r.drawn))
            .find_map(|r| {
                let c = r.file.check.iter().find(|c| !c.confirmed)?;
                Some((r.leaf.clone(), c.hash))
            })
            .unwrap();
        write::override_check(&dir, &leaf, hash).unwrap();
        let book = Book::load_from(&dir).unwrap();
        let room = book.rooms.iter().find(|r| r.leaf == leaf).unwrap();
        let fall = waterfall(&book, &BTreeMap::new(), hash);
        assert_eq!(fall.rule, Rule::Yours);
        let copy = (fall.copies.iter()).find(|c| c.leaf == room.leaf).unwrap();
        assert!(copy.check.yours && !is_baseline(&copy.check.at.path));
        let replaced = copy.replaced.as_ref().unwrap();
        assert!(!replaced.yours);
        assert!(
            replaced.at.path.ends_with("checks.derived.toml"),
            "{replaced:?}"
        );
        let place = fall.place.unwrap();
        assert!(room.leaf.starts_with(&place.folder));
    }

    #[test]
    fn a_rooms_links_into_its_part_come_with_their_files() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let (room, hash) = overridden(book);
        let fall = waterfall(book, &BTreeMap::new(), hash);
        let copy = (fall.copies.iter()).find(|c| c.leaf == room.leaf).unwrap();
        assert!(!copy.links.is_empty());
        for l in &copy.links {
            assert_eq!(l.to, room.file.room);
            assert!(l.line.at.line > 0 && l.line.at.path.starts_with(&l.leaf));
        }
    }

    /// No line of a check that asks one of the items says a place, nor one
    /// its file writes out.
    #[test]
    fn a_line_says_an_items_word_with_no_place() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let scoped = |e: &crate::rules::Expr| e.words().any(|w| tricks::bare(w) != w);
        let mut lines = 0;
        for (hash, _) in book.checks().filter(|(_, c)| scoped(&c.needs)) {
            let fall = waterfall(book, &BTreeMap::new(), hash);
            let copies = (fall.copies.iter()).flat_map(|c| {
                let links = c.links.iter().map(|l| &l.line);
                (links.chain(&c.ways).chain(&c.replaced)).chain([&c.check])
            });
            for line in copies.chain(&fall.area).chain(&fall.hand) {
                assert_eq!(line.needs, tricks::unscoped(&line.needs));
                lines += 1;
            }
        }
        assert!(lines > 0);
    }

    #[test]
    fn the_area_is_its_places_root_links() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let place = (book.places.iter()).find(|p| p.rooms.is_some()).unwrap();
        let root = format!("{}/links.toml", place.path());
        let ways = ways_at(book, &place.path());
        assert!(!ways.is_empty(), "{root}");
        assert!(ways.iter().all(|w| w.at.path == root));
        let mut lines: Vec<u32> = ways.iter().map(|w| w.at.line).collect();
        lines.dedup();
        assert_eq!(lines.len(), ways.len(), "each rule once");
    }

    #[test]
    fn a_pins_colour_follows_its_rules_source() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let (_, yours) = overridden(book);
        let hand = (book.checks()).find(|(_, e)| !e.room).unwrap().0;
        let mut marks = BTreeMap::new();
        marks.insert(
            hand,
            Mark {
                impossible: true,
                why: "fake".into(),
                origin: Origin::default(),
            },
        );
        let all = rules(book, &BTreeMap::new());
        assert_eq!(all[&yours], Rule::Yours);
        assert_eq!(all[&hand], Rule::Hand);
        assert_eq!(rules(book, &marks)[&hand], Rule::Impossible);
        assert!(all.values().any(|r| *r == Rule::Derived));
        assert!(all.values().any(|r| *r == Rule::Guess));
        assert_eq!(waterfall(book, &marks, hand).rule, Rule::Impossible);
        assert!(waterfall(book, &BTreeMap::new(), hand).hand.is_some());
    }
}
