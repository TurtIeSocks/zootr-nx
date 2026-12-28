//! A zone cut in two (auto paint spec, 4): the bigger half is the zone still,
//! and the other a new one, which takes what stands in it and the links
//! whose arrows end in it. Link walked between them until now, so the two
//! get a link each way with no rule.

use anyhow::{Context, Result, ensure};

use super::batch::Batch;
use super::heights::{carried, either};
use super::homes::set_hot;
use super::outline::{OnMap, Outline, Sorted, Stands, Thing};
use super::{AgeZone, Edits, drawn, far_end, link_lines};
use crate::rules::rooms::{Key, Link, MAIN, Part, Point, Via};
use crate::rules::set::quote;
use crate::rules::{ALWAYS, Book};
use crate::shape::{Rings, encloses, nearest_in};

/// What a link between the halves says for itself.
const WHY: &str = "one zone until it was cut";
/// How much nearer the smaller half has to be to take a link, in m: one that
/// is by both is the bigger's.
const NEARER: f32 = 0.05;

/// A zone's half, as cut.
pub struct Half {
    pub outline: Outline,
    /// A spot well inside it, on its floor.
    pub at: Point,
}

/// A map that sorts the entries of zone `of` alone, or none.
struct Only<'a, M> {
    map: &'a M,
    of: Option<Key>,
}

impl<M: OnMap> OnMap for Only<'_, M> {
    fn sorts(&self, part: Key) -> bool {
        self.of == Some(part)
    }
    fn stands(&self, thing: Thing) -> Option<Stands> {
        self.map.stands(thing)
    }
    fn floors(&self, at: [f32; 2]) -> Vec<f32> {
        self.map.floors(at)
    }
    fn label(&self, y: f32) -> Option<String> {
        self.map.label(y)
    }
}

/// How far `p` is from `rings`, in m.
fn off(rings: &Rings, p: [f32; 2]) -> f32 {
    let q = nearest_in(rings, p);
    (q[0] - p[0]).hypot(q[1] - p[1])
}

/// How far zone `part` is from `rings`, in m, by its spot when it has no
/// outline.
fn apart(rings: &Rings, part: &Part) -> f32 {
    if part.outline.is_empty() {
        let [x, _, z] = part.at.0;
        return off(rings, [x, z]);
    }
    let there = part.outline.iter().flatten().map(|p| off(rings, *p));
    let here = rings.iter().flatten().map(|p| off(&part.outline, *p));
    there.chain(here).fold(f32::MAX, f32::min)
}

/// Whether the end at `placed` of a link that goes on to `other` is the
/// smaller half's: the one it's placed in, else the one nearest the other
/// zone. The room itself is nowhere, so its links are the bigger's.
fn smalls([big, small]: [&Rings; 2], placed: Option<[f32; 2]>, other: Option<&Part>) -> bool {
    match (placed, other) {
        (Some(p), _) => encloses(small, p) || off(small, p) < off(big, p),
        (None, Some(part)) => apart(small, part) + NEARER < apart(big, part),
        (None, None) => false,
    }
}

/// Has the links of zone `from` that are the smaller half's leave or enter
/// `to` instead, and joins the two.
fn links(book: &Book, zone: &AgeZone, to: Key, halves: [&Rings; 2]) -> Result<Edits> {
    let n = drawn(book, &zone.leaf)?.file.room;
    let part = |(room, key): (u32, Key)| {
        let mut rooms = (book.rooms.iter()).filter(|r| r.node == zone.map && r.file.room == room);
        rooms.find_map(|r| r.file.part.iter().find(|p| p.key == key && key != MAIN))
    };
    let mut edits = Edits::default();
    for room in book.rooms.iter().filter(|r| r.node == zone.map) {
        for l in &room.file.link {
            let Link {
                from,
                to_part,
                to: far,
                ..
            } = *l;
            let ends = [(room.file.room, from), (far, to_part)];
            let ours = ends.map(|end| end == (n, zone.key));
            let mine = |i: usize| {
                let placed = l.ends.map(|e| e[i]);
                ours[i] && smalls(halves, placed, part(ends[1 - i]))
            };
            if ours == [true, true] {
                continue;
            }
            if mine(0) {
                let fields = vec![("from", quote(&to.to_string()))];
                edits.change(&l.origin, "[[link]]", fields, vec!["from-at"]);
            }
            if mine(1) {
                let fields = vec![("to", far_end(far, to))];
                edits.change(&l.origin, "[[link]]", fields, vec!["to-at"]);
            }
        }
    }
    for (a, b) in [(zone.key, to), (to, zone.key)] {
        let mut lines = link_lines(a, n, b, Via::Walk, ALWAYS, WHY);
        lines.push("guess = true".into());
        edits.add(&zone.leaf, "links", "[[link]]", lines);
    }
    Ok(edits)
}

impl Batch {
    /// Cuts zone `key` of the room at `leaf` in the two `halves`, the bigger
    /// first, and its match on the other age's map too if it's of both. The
    /// smaller is a new zone named `name`. `map` is each of its maps. Returns
    /// the new zone's key and what stands in it.
    pub fn cut<M: OnMap>(
        &mut self,
        leaf: &str,
        key: Key,
        name: &str,
        halves: &[Half; 2],
        map: impl Fn(&AgeZone) -> Result<M>,
    ) -> Result<(Key, Sorted)> {
        ensure!(key != MAIN, "the room itself isn't a zone");
        let zones = self.zones_of(leaf, key)?;
        for z in &zones {
            let names = drawn(self.book()?, &z.leaf)?.file.part_names();
            let taken = names.values().any(|n| *n == name.trim());
            ensure!(!taken, "There's a zone called {} already", name.trim());
        }
        let [big, small] = halves;
        let new = self.add(leaf, name, small.at, zones.len() > 1)?;
        let news = self.zones_of(leaf, new)?;
        let rings = [&big.outline.rings, &small.outline.rings];

        let mut stood = None;
        let mut hot = vec![];
        for (z, new) in zones.iter().zip(&news) {
            let book = self.book()?;
            let room = drawn(book, &z.leaf)?;
            let part = room.file.part.iter().find(|p| p.key == z.key);
            let part = part.with_context(|| format!("{} has no zone {}", z.leaf, z.key))?;
            // Its corners are as high as they were on this age's map.
            let had = carried(&part.outline, &part.corner_heights(), rings[1]);
            let outline = Outline {
                heights: either(&had, &small.outline.heights),
                ..small.outline.clone()
            };
            let links = links(book, z, new.key, rings)?;
            if room.file.hot_parts.contains(&z.key) {
                let parts = room.file.hot_parts.iter().copied();
                hot.push((z.leaf.clone(), parts.chain([new.key]).collect()));
            }
            // The zone is whole still, so what isn't on its own ground is
            // there by hand and stays.
            let its = Only {
                map: &map(z)?,
                of: Some(z.key),
            };
            let sorted = self.outline(&z.leaf, new.key, &outline, &its)?;
            stood.get_or_insert(sorted);
            self.also(links);
        }
        self.make()?;
        for (leaf, parts) in hot {
            self.rewrite(|files| set_hot(files, &leaf, &parts))?;
        }
        for (i, z) in zones.iter().enumerate() {
            let outline = Outline {
                keeps: i > 0,
                ..big.outline.clone()
            };
            let its = Only {
                map: &map(z)?,
                of: None,
            };
            self.outline(&z.leaf, z.key, &outline, &its)?;
        }
        Ok((new, stood.unwrap_or_default()))
    }
}

#[cfg(test)]
mod tests {
    use oot_api::Area;

    use super::super::outline::tests::{Fake, square};
    use super::super::tests::relinked;
    use super::super::{
        LinkEdit, NewLink, Rule, add_zone, load, outline_zone, recorded, set_check,
    };
    use super::*;
    use crate::known::map;
    use crate::rules::data;
    use crate::rules::rooms::edit::{LinkAt, room_at};
    use crate::rules::rooms::write::deku_scratch;
    use crate::rules::rooms::{Check, part_of};

    /// Hyrule Field's child map in a scratch folder, with a bank 4 m by 2 to
    /// cut down the middle and a zone by each end of it.
    struct Field {
        dir: scratch::Scratch,
        leaf: String,
        room: u32,
        bank: Key,
        /// By the bank's left half, which is the bigger.
        left: Key,
        right: Key,
        things: Fake,
        /// A check and an exit in the left half, then those and a switch in
        /// the right.
        stand: [Vec<Thing>; 2],
    }

    /// From `l` to `r`, 2 m deep.
    fn strip(l: f32, r: f32) -> Outline {
        Outline {
            rings: vec![vec![[l, 0.0], [r, 0.0], [r, 2.0], [l, 2.0]]],
            ..square(0.0, Some(100.0))
        }
    }

    impl Field {
        fn new(tag: &str, both: bool) -> Self {
            let dir = deku_scratch(tag, &[Area::HyruleField]);
            let book = Book::load_from(&dir).unwrap();
            let room = (book.rooms.iter())
                .find(|r| r.node == map::HYRULE_FIELD_CHILD.get())
                .unwrap();
            let f = &room.file;
            // Those in no zone yet.
            let free = |part: Option<Key>| part.is_none();
            let mut checks = f.check.iter().filter(|c| free(c.part));
            let mut exits = f.exit.iter().filter(|e| free(e.part));
            let mut stand = [(); 2].map(|()| {
                let check = Thing::Check(checks.next().unwrap().hash);
                vec![check, Thing::Exit(exits.next().unwrap().hash)]
            });
            let switch = f.flag.iter().find(|s| free(s.part)).unwrap();
            stand[1].insert(1, Thing::Switch(switch.hash, switch.at.map(|a| a.0)));
            let at = |i: usize| [[1.0, 100.0, 1.0], [3.5, 100.0, 1.0]][i];
            let placed = (0..2).flat_map(|i| stand[i].iter().map(move |t| (*t, at(i))));
            let things = Fake::with(placed.collect());

            let mut batch = Batch::load(&dir).unwrap();
            let zones = [
                ("Fake Bank", 0.0, 4.0),
                ("Fake Left", -3.0, 0.0),
                ("Fake Right", 4.0, 7.0),
            ];
            let keys = zones.map(|(name, l, _)| {
                let at = Point([l + 1.0, 100.0, 1.0]);
                batch.add(&room.leaf, name, at, both).unwrap()
            });
            for (key, (_, l, r)) in keys.into_iter().zip(zones) {
                for z in batch.zones_of(&room.leaf, key).unwrap() {
                    batch
                        .outline(&z.leaf, z.key, &strip(l, r), &things)
                        .unwrap();
                }
            }
            batch.write(&dir).unwrap();
            let [bank, left, right] = keys;
            Self {
                leaf: room.leaf.clone(),
                room: f.room,
                dir,
                bank,
                left,
                right,
                things,
                stand,
            }
        }

        fn at(&self, from: Key, to_part: Key) -> LinkAt<'_> {
            LinkAt {
                leaf: &self.leaf,
                from,
                to: self.room,
                to_part,
                via: Via::Walk,
            }
        }

        /// A walk between two of the zones, both ways, that asks `needs`.
        fn link(&self, from: Key, to_part: Key, needs: &str) {
            relinked(
                &self.dir,
                LinkEdit::Add(NewLink {
                    at: self.at(from, to_part),
                    needs,
                    why: "Fake way",
                    both: true,
                }),
            );
        }

        fn book(&self) -> Book {
            load(&self.dir).unwrap().1
        }

        /// The bank cut 2.5 m from its left end, and the new zone.
        fn cut(&self) -> Result<(Key, Sorted)> {
            let half = |l: f32, r: f32| Half {
                outline: strip(l, r),
                at: Point([(l + r) / 2.0, 100.0, 1.0]),
            };
            let mut batch = Batch::load(&self.dir)?;
            let halves = [half(0.0, 2.5), half(2.5, 4.0)];
            let map = |_: &AgeZone| Ok(Fake::with(self.things.stands.clone()));
            let made = batch.cut(&self.leaf, self.bank, "Fake Edge", &halves, map)?;
            batch.write(&self.dir)?;
            Ok(made)
        }

        fn part(&self, book: &Book, thing: &Thing) -> Key {
            let f = &room_at(book, &self.leaf).unwrap().file;
            part_of(match thing {
                Thing::Check(h) => f.check.iter().find(|c| c.hash == *h).unwrap().part,
                Thing::Switch(h, _) => f.flag.iter().find(|c| c.hash == *h).unwrap().part,
                Thing::Exit(h) => f.exit.iter().find(|c| c.hash == *h).unwrap().part,
            })
        }

        /// Each link of the bank or of `new`: where from, where to, what it
        /// asks and whether it's a guess.
        fn ways(&self, new: Key) -> Vec<(Key, Key, String, bool)> {
            let book = self.book();
            let ours = [self.bank, new];
            let of = |l: &&Link| ours.contains(&l.from) || ours.contains(&l.to_part);
            let room = room_at(&book, &self.leaf).unwrap();
            let mut all: Vec<_> = (room.file.link.iter().filter(of))
                .map(|l| (l.from, l.to_part, l.needs.clone(), l.guess))
                .collect();
            all.sort();
            all
        }
    }

    /// Each check, switch and exit is in the half it stands in, but one put
    /// in the zone by hand from elsewhere, which stays.
    #[test]
    fn what_stands_in_a_half_is_in_it() {
        needs_names!();
        let mut f = Field::new("cut-stands", false);
        let book = f.book();
        let far = {
            let ours = |c: &&Check| f.stand.iter().flatten().any(|t| *t == Thing::Check(c.hash));
            let checks = &room_at(&book, &f.leaf).unwrap().file.check;
            let far = checks.iter().find(|c| c.part.is_none() && !ours(c));
            far.unwrap().hash
        };
        f.things
            .stands
            .push((Thing::Check(far), [90.0, 100.0, 1.0]));
        set_check(&f.dir, &f.leaf, far, MAIN, &Rule::Kind, f.bank).unwrap();
        let book = f.book();
        for thing in f.stand.iter().flatten() {
            assert_eq!(f.part(&book, thing), f.bank, "{thing:?}");
        }
        let (new, sorted) = f.cut().unwrap();
        let book = f.book();
        for (half, things) in [f.bank, new].into_iter().zip(&f.stand) {
            for thing in things {
                assert_eq!(f.part(&book, thing), half, "{thing:?}");
            }
        }
        assert_eq!(f.part(&book, &Thing::Check(far)), f.bank);
        assert_eq!(sorted.joined, f.stand[1]);
        let room = room_at(&book, &f.leaf).unwrap();
        let names = room.file.part_names();
        assert_eq!((names[&f.bank], names[&new]), ("Fake Bank", "Fake Edge"));
        let outline = |key| {
            &room
                .file
                .part
                .iter()
                .find(|p| p.key == key)
                .unwrap()
                .outline
        };
        assert_eq!(*outline(f.bank), strip(0.0, 2.5).rings);
        assert_eq!(*outline(new), strip(2.5, 4.0).rings);
    }

    /// A link goes with the half nearest the other zone, or the one its
    /// arrow is placed in, and the room's stay the bigger's. The halves get
    /// one each way with no rule, for her to review.
    #[test]
    fn a_link_goes_with_its_half() {
        needs_names!();
        let f = Field::new("cut-links", false);
        f.link(f.bank, f.left, "bow");
        f.link(f.bank, f.right, "bombs");
        f.link(MAIN, f.bank, "hookshot");
        let (new, _) = f.cut().unwrap();
        let way = |a, b, needs: &str| [(a, b, needs.into(), false), (b, a, needs.into(), false)];
        let halves = way(f.bank, new, ALWAYS).map(|(a, b, needs, _)| (a, b, needs, true));
        let mut all = [
            way(f.bank, f.left, "bow"),
            way(new, f.right, "bombs"),
            way(MAIN, f.bank, "hookshot"),
            halves,
        ]
        .concat();
        all.sort();
        assert_eq!(f.ways(new), all);
    }

    /// An arrow placed by hand says which half, wherever the other zone is.
    #[test]
    fn a_placed_arrow_says_its_half() {
        needs_names!();
        let f = Field::new("cut-placed", false);
        f.link(f.bank, f.left, "bow");
        let ends = [[3.0, 1.0], [-1.0, 1.0]];
        relinked(&f.dir, LinkEdit::Place(f.at(f.bank, f.left), Some(ends)));
        let (new, _) = f.cut().unwrap();
        let book = f.book();
        let room = room_at(&book, &f.leaf).unwrap();
        let link = |from, to| room.file.link((from, f.room, to, Via::Walk));
        assert_eq!(link(new, f.left).unwrap().ends, Some(ends));
        assert!(link(f.left, new).is_some());
        assert!(link(f.bank, f.left).is_none());
    }

    /// A zone of both ages is cut on both maps, and the halves are of both.
    #[test]
    fn a_zone_of_both_ages_is_cut_on_both() {
        needs_names!();
        let f = Field::new("cut-both", true);
        f.link(f.bank, f.right, "bombs");
        let (new, _) = f.cut().unwrap();
        let mut batch = Batch::load(&f.dir).unwrap();
        let there = batch.zones_of(&f.leaf, new).unwrap().remove(1);
        let right = batch.zones_of(&f.leaf, f.right).unwrap().remove(1);
        let outline = batch.outline_of(&there.leaf, there.key).unwrap();
        assert_eq!(outline.rings, strip(2.5, 4.0).rings);
        let book = f.book();
        let room = room_at(&book, &there.leaf).unwrap();
        let link = (there.key, room.file.room, right.key, Via::Walk);
        assert_eq!(room.file.link(link).unwrap().needs, "bombs");
    }

    /// The halves joined again are the zone as it was: the same places, with
    /// the same in them and the same rules.
    #[test]
    fn a_cut_then_a_join_is_the_zone_again() {
        needs_names!();
        let f = Field::new("cut-join", false);
        f.link(f.bank, f.left, "bow");
        f.link(f.bank, f.right, "bombs");
        let had = data::read(&f.dir).unwrap();
        let (new, _) = f.cut().unwrap();
        let mut batch = Batch::load(&f.dir).unwrap();
        let picked = [f.bank, new].map(|key| (f.leaf.clone(), key));
        batch.join(&picked, f.bank).unwrap();
        batch.write(&f.dir).unwrap();
        outline_zone(&f.dir, &f.leaf, f.bank, &strip(0.0, 4.0), &f.things).unwrap();
        assert!(data::read(&f.dir).unwrap() == had);
    }

    /// A hot zone's halves are both hot.
    #[test]
    fn a_hot_zone_cut_is_hot_in_both() {
        needs_names!();
        let dir = deku_scratch("cut-hot", &[Area::DeathMountainCrater]);
        let mut batch = Batch::load(&dir).unwrap();
        let rooms = &batch.book().unwrap().rooms;
        let room = rooms.iter().find(|r| !r.file.hot_parts.is_empty());
        let (leaf, had) = room
            .map(|r| (r.leaf.clone(), r.file.hot_parts.clone()))
            .unwrap();
        let whole = batch.outline_of(&leaf, had[0]).unwrap();
        let halves = [whole.clone(), whole].map(|outline| Half {
            outline,
            at: Point([0.0; 3]),
        });
        let map = |_: &AgeZone| Ok(Fake::default());
        let (new, _) = batch.cut(&leaf, had[0], "Fake Edge", &halves, map).unwrap();
        let hot = &room_at(batch.book().unwrap(), &leaf)
            .unwrap()
            .file
            .hot_parts;
        assert!(hot.contains(&new) && had.iter().all(|key| hot.contains(key)));
    }

    /// One undo puts every file back.
    #[test]
    fn a_cut_undone_leaves_no_trace() {
        needs_names!();
        let f = Field::new("cut-undone", true);
        f.link(f.bank, f.right, "bombs");
        let had = data::read(&f.dir).unwrap();
        let (_, undo) = recorded(&f.dir, |_| f.cut()).unwrap();
        assert!(data::read(&f.dir).unwrap() != had);
        undo.put_back(&f.dir).unwrap();
        assert!(data::read(&f.dir).unwrap() == had);
    }

    /// The new zone can't take a name the map has.
    #[test]
    fn a_name_taken_is_refused() {
        needs_names!();
        let f = Field::new("cut-name", false);
        add_zone(&f.dir, &f.leaf, "Fake Edge", Point([9.0, 100.0, 1.0])).unwrap();
        let why = f.cut().err().unwrap().to_string();
        assert!(why.contains("called Fake Edge already"), "{why}");
    }
}
