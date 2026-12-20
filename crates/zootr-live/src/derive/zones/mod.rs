//! The clean slate's writer (shippable logic spec, "Step 2 in detail"):
//! a place whose `place.toml` says `zones = true` has its derived files
//! written from [`Parts`], in place of today's rooms. Every other place
//! stays with today's derive.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use anyhow::{Context, Result};
use ounce_formats::Romfs;

use self::hand::Hand;
use super::rooms::inputs::Whole;
use super::rooms::{Derived, Scope};
use crate::map::zone_links::{Parts, parts};
use crate::rules::rooms::{Key, MAIN, Place, Via, tree};
use crate::rules::{Book, quote};

mod checks;
mod hand;
mod links;
mod pulls;
mod spots;

/// Whether `scope` is written from zones: its place in `places` says so.
pub fn writes(scope: &Scope, places: &[Place]) -> bool {
    scope.place(places).is_some_and(|p| p.zones)
}

/// The derived files of `scope`, an area whose place derives from zones:
/// each map's parts, the links between them, its spots and its checks.
/// A check no written part holds is named in `roomless`.
pub fn derive(romfs: &Romfs, game: &Path, scope: &Scope, book: &Book) -> Result<Derived> {
    anyhow::ensure!(
        scope.is_area(),
        "{}: the zones writer writes an area's maps, not a dungeon's rooms",
        scope.label
    );
    let place = scope
        .place(&book.places)
        .with_context(|| format!("{}: no place holds it", scope.label))?;
    let whole = Whole::of(romfs)?;
    let mut out = Derived {
        place: place.path(),
        ..Derived::default()
    };
    out.kept = (place.zones_skip.iter())
        .filter_map(|m| place.map_leaf(m))
        .collect();
    let zoned = scope
        .maps
        .iter()
        .filter(|(m, _)| !place.zones_skip.contains(m));
    for (map, room) in zoned {
        let leaf = place
            .map_leaf(map)
            .with_context(|| format!("{}: no leaf for {map}", place.folder))?;
        let room = room.context("an area's map is one room")?;
        let mut parts = parts(romfs, game, map, None)?;
        let pulls = pulls::pulls(romfs, map, &parts)?;
        parts.links.extend(pulls);
        let hand = hand::links(book, &leaf, &parts)?;
        let pins = hand::pins(book, &leaf, &parts)?;
        let lettered = Lettered::of(&parts, &hand, &pins);
        let moves = links::moves(&parts.links, &parts.part, &lettered.key, &hand)?;
        let mut never = vec![];
        let taken = checks::checks(romfs, map, &parts, &lettered, &whole, &mut never)?;
        let held: Vec<(Key, u64)> = taken.iter().map(|t| (t.key, t.hash)).collect();
        let mut files = Files::new(room);
        let on = spots::On {
            romfs,
            scope,
            book,
            whole: &whole,
            map,
            parts: &parts,
            lettered: &lettered,
        };
        on.write(&moves, &held, &mut files, &mut out.exitless)?;
        for m in &moves {
            let mut fields: Vec<(&str, String)> = from(m.from).into_iter().collect();
            fields.extend([
                ("to", to(room, m.to)),
                ("needs", quote(&m.needs())),
                ("via", quote(m.via.word())),
                ("why", quote(&m.why())),
            ]);
            files.entry("link", &fields, m.guess());
        }
        for t in &taken {
            let mut fields = vec![
                ("hash", t.hash.to_string()),
                ("needs", quote(&t.needs)),
                ("why", quote(&t.why)),
            ];
            fields.extend(spots::part(t.key));
            files.entry("check", &fields, t.guess);
        }
        out.warnings.push(format!(
            "{map}: {} parts, {} written; {} links, {} checks, {} never",
            parts.count,
            lettered.at.len(),
            moves.len(),
            taken.len(),
            never.len()
        ));
        out.warnings.push(tally(&parts, &lettered, &moves));
        out.roomless.extend(never);
        out.warnings.extend(hand::moved(&leaf, &pins, &lettered));
        out.files.extend(files.at(&leaf));
    }
    out.files
        .sort_by(|(a, _), (b, _)| Path::new(a).cmp(Path::new(b)));
    Ok(out)
}

/// A map's written moves and the engine's links by kind, and its written
/// parts by floor area, for the warnings.
fn tally(parts: &Parts, lettered: &Lettered, moves: &[links::Move]) -> String {
    let count = |vias: &mut dyn Iterator<Item = Via>| {
        let mut by: BTreeMap<&str, usize> = BTreeMap::new();
        vias.for_each(|v| *by.entry(v.word()).or_default() += 1);
        let words: Vec<String> = by.iter().map(|(w, n)| format!("{w} {n}")).collect();
        words.join(", ")
    };
    let areas = parts.areas();
    let written: Vec<f32> = (0..parts.count)
        .filter(|&p| lettered.key[p].is_some())
        .map(|p| areas[p])
        .collect();
    let under = |m2: f32| written.iter().filter(|&&a| a < m2).count();
    format!(
        "written moves by via: {}; the engine's links by via: {}; written parts under 1, 10, 100 m^2: {}, {}, {}",
        count(&mut moves.iter().map(|m| m.via)),
        count(&mut parts.links.iter().map(|l| l.via)),
        under(1.0),
        under(10.0),
        under(100.0)
    )
}

/// A table's `from` field for part `k`: none for the main part.
fn from(k: Key) -> Option<(&'static str, String)> {
    (k != MAIN).then(|| ("from", quote(&k.to_string())))
}

/// A link's `to` for part `k` of `room`: the room's number for its main
/// part, else the part's key.
fn to(room: u32, k: Key) -> String {
    match k == MAIN {
        true => room.to_string(),
        false => quote(&k.to_string()),
    }
}

/// The parts of a map that are written, each lettered by its floor area,
/// largest first, with a spot inside it: those Link reaches from a part he
/// arrives in, by any chain of the engine's moves and your spot links at
/// any price ([`reached`]), and each one of your entries pins by a spot
/// on its floor ([`hand::pins`]), reached or not. The engine's numbers
/// shift as its zones do, so a part is only ever named by its letter and
/// its spot.
struct Lettered {
    /// Each of the engine's parts' key, where it's written.
    pub key: Vec<Option<Key>>,
    /// Each written part's spot, by its key.
    pub at: Vec<[f32; 3]>,
    /// The written parts no way in reaches, by key: written for a pin.
    pub unreached: BTreeSet<Key>,
}

impl Lettered {
    pub fn of(parts: &Parts, hand: &[Hand], pins: &[hand::Pin]) -> Self {
        let starts = parts.starts.iter().map(|&z| parts.part[z]);
        let moves = (parts.links.iter()).map(|l| (parts.part[l.from], parts.part[l.to], l.via));
        let reached = reached(parts.count, starts, moves, hand);
        let pinned: BTreeSet<usize> = pins.iter().map(|p| p.part).collect();
        let graph = parts.floor.level.graph();
        let zones = &parts.floor.zones;
        // A part's spot: the middle of its largest zone whose own floor
        // lies there.
        let spot = |p: usize| {
            let mut own: Vec<usize> = (0..zones.len()).filter(|&z| parts.part[z] == p).collect();
            own.sort_by(|&a, &b| zones[b].area.total_cmp(&zones[a].area));
            let on = |z: &&usize| {
                let face = graph.locate(zones[**z].label);
                face.and_then(|s| parts.floor.zone[s.face]) == Some(**z)
            };
            let z = own.iter().find(on).or(own.first()).copied();
            z.map_or([0.0; 3], |z| zones[z].label)
        };
        let areas = parts.areas();
        let mut order: Vec<(usize, [f32; 3])> = (0..parts.count)
            .filter(|&p| reached[p] || pinned.contains(&p))
            .map(|p| (p, spot(p)))
            .collect();
        order.sort_by(|(a, sa), (b, sb)| {
            (areas[*b].total_cmp(&areas[*a]))
                .then(sa[0].total_cmp(&sb[0]))
                .then(sa[2].total_cmp(&sb[2]))
        });
        let mut key = vec![None; parts.count];
        let mut unreached = BTreeSet::new();
        for (i, &(p, _)) in order.iter().enumerate() {
            let k = Key(u16::try_from(i).expect("fewer parts than keys"));
            key[p] = Some(k);
            if !reached[p] {
                unreached.insert(k);
            }
        }
        Self {
            key,
            at: order.into_iter().map(|(_, at)| at).collect(),
            unreached,
        }
    }

    /// Whether a way in reaches written part `k`.
    pub fn reached(&self, k: Key) -> bool {
        !self.unreached.contains(&k)
    }

    /// The key of the part at `at`, where it's written.
    pub fn key_at(&self, parts: &Parts, at: [f32; 3]) -> Option<Key> {
        parts.at(at).and_then(|p| self.key[p])
    }
}

/// Which of `count` parts Link reaches from `starts`, by any chain of the
/// engine's `moves` (from part, to part, via) and your links in `hand`:
/// one that needs `never` cuts the engine's moves its way.
fn reached(
    count: usize,
    starts: impl Iterator<Item = usize>,
    moves: impl Iterator<Item = (usize, usize, Via)>,
    hand: &[Hand],
) -> Vec<bool> {
    let cut: BTreeSet<(usize, usize, Via)> = (hand.iter())
        .filter(|h| h.never())
        .map(|h| (h.from, h.to, h.link.via))
        .collect();
    let mut next: BTreeSet<(usize, usize)> = (moves.filter(|m| !cut.contains(m)))
        .map(|(a, b, _)| (a, b))
        .collect();
    next.extend(hand.iter().filter(|h| !h.never()).map(|h| (h.from, h.to)));
    let mut reached = vec![false; count];
    let mut todo: Vec<usize> = starts.collect();
    todo.iter().for_each(|&p| reached[p] = true);
    while let Some(p) = todo.pop() {
        for &(_, b) in next.range((p, 0)..(p + 1, 0)) {
            if !reached[b] {
                reached[b] = true;
                todo.push(b);
            }
        }
    }
    reached
}

/// A leaf's derived files as they're written, by kind.
struct Files(BTreeMap<&'static str, String>);

impl Files {
    /// Its spots file, which every leaf has, with an area map's room.
    fn new(room: u32) -> Self {
        let mut spots = tree::header("spots");
        writeln!(spots, "room = {room}").expect("a string takes it");
        Self(BTreeMap::from([("spots", spots)]))
    }

    /// A `[[table]]` of `fields`, in its kind's file.
    fn entry(&mut self, table: &str, fields: &[(&str, String)], guess: bool) {
        let kind = tree::kind_of(table).expect("every table the writer writes has its kind");
        let out = self.0.entry(kind).or_insert_with(|| tree::header(kind));
        write!(out, "\n[[{table}]]\n").expect("a string takes it");
        for (k, v) in fields {
            writeln!(out, "{k} = {v}").expect("a string takes it");
        }
        if guess {
            out.push_str("guess = true\n");
        }
    }

    /// Each file by its path under the leaf `leaf`.
    fn at(self, leaf: &str) -> impl Iterator<Item = (String, String)> {
        (self.0.into_iter())
            .map(move |(kind, text)| (format!("{leaf}/{kind}{}", tree::DERIVED), text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up area of one map, its place derived from zones or not.
    fn fake_hill(zones: bool) -> (Scope, Place) {
        let scope = Scope {
            node: "FakeHill".into(),
            label: "Fake Hill".into(),
            maps: vec![("FakeHill_Child".into(), Some(1))],
            boss: None,
        };
        let place = Place {
            folder: "fake-hill".into(),
            name: "Fake Hill".into(),
            derived: true,
            drawn: false,
            zones,
            zones_skip: vec![],
            rooms: None,
            maps: vec![("map-child".into(), "FakeHill_Child".into())],
            water: None,
            keys: vec![],
            origin: Default::default(),
        };
        (scope, place)
    }

    /// A place that says `zones` goes to the zones writer, and every other
    /// scope, one no place holds too, to today's.
    #[test]
    fn a_zones_place_takes_the_zones_writer_and_every_other_todays() {
        let (scope, zoned) = fake_hill(true);
        assert!(writes(&scope, &[zoned]));
        let (scope, plain) = fake_hill(false);
        assert!(!writes(&scope, std::slice::from_ref(&plain)));
        assert!(!writes(&scope, &[]));
    }

    /// Kakariko's child map: every part Link arrives in is written, and
    /// each your links lead to from a written one, and each your entries
    /// pin; the letters run by floor area, largest first, and each part's
    /// spot lies in it. Every check today's derive lists there is written once
    /// at least, its need its holder's alone: no way's word.
    #[test]
    fn kakarikos_child_map_is_lettered_largest_first_and_its_checks_placed() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = Path::new(crate::game::DEV_DUMP);
        let map = crate::known::map::KAKARIKO_VILLAGE_CHILD.get();
        let parts = parts(&romfs, game, map, None).unwrap();
        let book = Book::load().unwrap();
        let leaf = "areas/kakariko-village/map-child";
        let hand = hand::links(&book, leaf, &parts).unwrap();
        let pins = hand::pins(&book, leaf, &parts).unwrap();
        assert!(!hand.is_empty() && !pins.is_empty());
        let lettered = Lettered::of(&parts, &hand, &pins);
        assert!(pins.iter().all(|p| lettered.key[p.part].is_some()));
        let led = |h: &Hand| lettered.key[h.from].is_none() || lettered.key[h.to].is_some();
        assert!(hand.iter().all(led));
        assert!(
            parts
                .starts
                .iter()
                .all(|&z| lettered.key[parts.part[z]].is_some())
        );
        let areas = parts.areas();
        let mut by_key: Vec<(Key, usize)> = (0..parts.count)
            .filter_map(|p| Some((lettered.key[p]?, p)))
            .collect();
        by_key.sort_unstable();
        assert!(by_key.windows(2).all(|w| areas[w[0].1] >= areas[w[1].1]));
        for (k, p) in by_key {
            let at = lettered.at[usize::from(k.0)];
            assert_eq!(parts.at(at), Some(p), "part {k} at {at:?}");
        }
        let whole = Whole::of(&romfs).unwrap();
        let mut never = vec![];
        let taken = checks::checks(&romfs, map, &parts, &lettered, &whole, &mut never).unwrap();
        let level = &parts.floor.level;
        let listed: BTreeSet<u64> = (whole.checks.iter())
            .filter(|c| (whole.placements(c.hash).into_iter()).any(|h| level.placement(h).is_ok()))
            .map(|c| c.hash)
            .collect();
        let written: BTreeSet<u64> = taken.iter().map(|t| t.hash).collect();
        assert_eq!(written, listed);
        let ways = ["hover-jump", "door-", "swim and", "lens", "hookshot and"];
        for t in &taken {
            assert!(
                !ways.iter().any(|w| t.needs.contains(w)),
                "{}: {}",
                t.hash,
                t.needs
            );
        }
        let skulltula = |t: &&checks::Taken| t.needs.starts_with("kill-gold-skulltula");
        assert!(taken.iter().filter(skulltula).count() >= 4);
    }

    /// Your link's far end is reached, the engine's moves carry on from
    /// it, and one that needs `never` cuts the move it names.
    #[test]
    fn reach_runs_through_your_links_and_stops_at_your_nevers() {
        let moves = [(0, 1, Via::Drop), (2, 3, Via::Walk), (4, 5, Via::Jump)];
        let drop = hand::fake("1,0,1", "2,0,1", "always", "climb");
        let cut = hand::fake("1,0,1", "2,0,1", "never", "drop");
        let links = [
            Hand {
                from: 1,
                to: 2,
                link: &drop,
            },
            Hand {
                from: 0,
                to: 1,
                link: &cut,
            },
        ];
        let reach = |hand: &[Hand]| reached(6, [0, 4].into_iter(), moves.into_iter(), hand);
        assert_eq!(reach(&links[..1]), [true, true, true, true, true, true]);
        assert_eq!(reach(&links), [true, false, false, false, true, true]);
    }

    /// A zones place's leaf left out keeps its derived files as they
    /// were, and every other leaf's are written anew.
    #[test]
    fn a_leaf_left_out_of_zones_keeps_its_derived_files() {
        let dir = std::env::temp_dir().join(format!("zones-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let hill = "areas/fake-hill/map-adult";
        let write = |rel: &str, text: &str| {
            let path = dir.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        let read = |rel: &str| std::fs::read_to_string(dir.join(rel)).ok();
        write(&format!("{hill}/spots.derived.toml"), "old adult");
        write(
            &format!("{hill}/map-burned/spots.derived.toml"),
            "burned as it was",
        );
        write(
            &format!("{hill}/map-burned/links.derived.toml"),
            "burned links as they were",
        );
        let derived = Derived {
            place: "areas/fake-hill".into(),
            files: vec![(format!("{hill}/spots.derived.toml"), "zones".into())],
            kept: vec![format!("{hill}/map-burned")],
            ..Derived::default()
        };
        crate::derive::rooms::files::put(&dir, &derived).unwrap();
        assert_eq!(
            read(&format!("{hill}/spots.derived.toml")).as_deref(),
            Some("zones")
        );
        let burned = read(&format!("{hill}/map-burned/spots.derived.toml"));
        assert_eq!(burned.as_deref(), Some("burned as it was"));
        let links = read(&format!("{hill}/map-burned/links.derived.toml"));
        assert_eq!(links.as_deref(), Some("burned links as they were"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A leaf's tables go to their kinds' files, each under its header,
    /// the spots file first with its room.
    #[test]
    fn a_leafs_tables_go_to_their_kinds_files() {
        let mut files = Files::new(3);
        files.entry("link", &[("to", "\"b\"".into())], true);
        files.entry("part", &[("key", "\"b\"".into())], false);
        let files: Vec<(String, String)> = files.at("areas/fake-hill/map-child").collect();
        let [(links, link), (spots, spot)] = &files[..] else {
            panic!("{files:?}");
        };
        assert_eq!(links, "areas/fake-hill/map-child/links.derived.toml");
        assert_eq!(spots, "areas/fake-hill/map-child/spots.derived.toml");
        assert!(
            link.ends_with("\n[[link]]\nto = \"b\"\nguess = true\n"),
            "{link}"
        );
        assert!(spot.starts_with(&tree::header("spots")), "{spot}");
        assert!(
            spot.ends_with("room = 3\n\n[[part]]\nkey = \"b\"\n"),
            "{spot}"
        );
    }
}
