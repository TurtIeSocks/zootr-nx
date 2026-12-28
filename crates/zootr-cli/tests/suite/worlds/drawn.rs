//! The logic folder after an edit in the app's map editor: what logic then
//! gets, and the small-key counts a save works out again.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Mutex;

use anyhow::{Context, Result, bail};
use oot_api::Area;
use zootr_ids::dungeon::Dungeon;
use zootr_ids::vocab::Item;
use zootr_logic::rules::rooms::draw::{
    self, AgeZone, Batch, Half, LinkChange, LinkEdit, NewLink, OnMap, Outline, Stands, Thing,
    add_zone, set_switch,
};
use zootr_logic::rules::rooms::edit::LinkAt;
use zootr_logic::rules::rooms::write::scratch;
use zootr_logic::rules::rooms::{Link, MAIN, Point, Room, Via};
use zootr_logic::rules::{LOGIC_DIR, data};
use zootr_seed::bare::Bare;
use zootr_seed::{cleared, key_counts, links};

use super::*;

/// Every check `world` gets with `bare`'s everything in hand.
fn got(bare: &Bare, world: &World) -> BTreeSet<u64> {
    let play = world.play(&bare.everything, &Default::default());
    play.reached.into_iter().collect()
}

/// Clearing any map leaves logic that builds, and every check it got with
/// everything in hand before.
#[test]
fn a_cleared_map_keeps_every_check() {
    if no_names() {
        return;
    }
    let (files, book) = draw::load(Path::new(LOGIC_DIR)).unwrap();
    let bare = Bare::build(dump(), &book).unwrap();
    let before = got(&bare, &bare.world);
    assert!(before.len() > 1000, "{} checks", before.len());
    let nodes: BTreeSet<&str> = (book.rooms.iter().filter(|r| r.drawn))
        .map(|r| r.node.as_str())
        .collect();
    let lost = |node: &str| -> Result<Vec<String>> {
        let after = cleared::cleared(dump(), &files, &book, node)?;
        let after = Book::from_tree(&data::pairs(&after))?;
        let got = got(&bare, &built_by(&after, &bare.ctx, &bare.checks));
        Ok((before.difference(&got).copied())
            .map(|hash| book.check(hash).map_or("?", |c| &c.name).to_owned())
            .collect())
    };
    // Counting a dungeon's keys is slow, so the maps share the threads.
    let next = Mutex::new(nodes.into_iter());
    let work = || {
        loop {
            let Some(node) = next.lock().unwrap().next() else {
                return;
            };
            let lost = lost(node).with_context(|| node.to_owned());
            assert_eq!(lost.unwrap(), Vec::<String>::new(), "{node} loses these");
        }
    };
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(work);
        }
    });
}

/// A map where every other entry stands at `at`, in the half cut off there,
/// and the rest nowhere, which leaves them in the zone.
struct Halved {
    at: [f32; 3],
}

impl OnMap for Halved {
    fn stands(&self, thing: Thing) -> Option<Stands> {
        let id = match thing {
            Thing::Check(hash) => hash,
            Thing::Switch(hash, _) | Thing::Exit(hash) => hash.into(),
        };
        let (at, floor) = (self.at, None);
        (id % 2 == 0).then_some(Stands { at, floor })
    }
    fn floors(&self, _: [f32; 2]) -> Vec<f32> {
        vec![]
    }
    fn label(&self, _: f32) -> Option<String> {
        None
    }
}

/// Every zone of a river cut in two leaves logic that gets the same checks,
/// with everything in hand and with nothing.
#[test]
fn zones_cut_in_two_get_the_same_checks() {
    if no_names() {
        return;
    }
    let (_, book) = draw::load(Path::new(LOGIC_DIR)).unwrap();
    let bare = Bare::build(dump(), &book).unwrap();
    let river = |r: &&Room| r.leaf.contains(Area::ZoraRiver.word());
    let mut batch = Batch::load(Path::new(LOGIC_DIR)).unwrap();
    let mut cut = 0;
    for room in book.rooms.iter().filter(river) {
        for part in room.file.part.iter().filter(|p| !p.outline.is_empty()) {
            // One of both ages is cut on both maps at once.
            let zones = batch.zones_of(&room.leaf, part.key).unwrap();
            let first = zones.iter().map(|z| &z.leaf).min();
            if first != Some(&room.leaf) {
                continue;
            }
            let [x, _, z] = part.at.0;
            let around = [[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]];
            let outline = |rings| Outline {
                rings,
                floor: part.floor.clone().unwrap(),
                heights: vec![],
                keeps: false,
            };
            let spot = vec![around.map(|[dx, dz]| [x + dx, z + dz]).to_vec()];
            let mut halves = [part.outline.clone(), spot].map(|rings| Half {
                outline: outline(rings),
                at: part.at,
            });
            // The links go to one half or the other by which is the zone.
            if cut % 2 == 1 {
                halves.reverse();
            }
            let map = |_: &AgeZone| Ok(Halved { at: part.at.0 });
            let name = format!("Fake Half {cut}");
            (batch.cut(&room.leaf, part.key, &name, &halves, map)).unwrap();
            cut += 1;
        }
    }
    assert!(cut > 10, "{cut} zones");
    let after = built_by(batch.book().unwrap(), &bare.ctx, &bare.checks);
    for have in [&bare.everything, &Have::default()] {
        let got = |world: &World| world.play(have, &Default::default()).reached;
        let [was, is] = [&bare.world, &after].map(|w| got(w).into_iter().collect::<BTreeSet<_>>());
        assert!(!was.is_empty());
        assert_eq!(was, is);
    }
}

/// Each dungeon's `keys.derived.toml` is what the calculator makes of the
/// logic now, and every one it makes is read back as written.
#[test]
fn the_keys_files_are_fresh() {
    if no_names() {
        return;
    }
    let book = Book::built_in().unwrap();
    for (path, fresh) in key_counts::files(dump(), book).unwrap() {
        let at = Path::new(LOGIC_DIR).join(&path);
        let committed = std::fs::read_to_string(at).unwrap_or_default();
        assert!(
            committed == fresh,
            "{path} is stale: rewrite it with `zootr logic keys --write`"
        );
    }
}

/// `place`'s first room that `wanted` takes.
fn room(book: &Book, place: Area, wanted: impl Fn(&Room) -> bool) -> &Room {
    let mut rooms = book.rooms.iter().filter(|r| r.leaf.contains(place.word()));
    rooms.find(|r| wanted(r)).expect("the room")
}

/// The west door of Dodongo's Cavern's main hall opens by a switch on
/// a ledge across it. With a zone round the ledge holding the switch,
/// the staircase room behind the door waits for the way to that zone.
#[test]
fn a_door_waits_for_the_zone_its_switch_is_in() {
    if no_names() {
        return;
    }
    let dir = scratch("west-door");
    let book = Book::load_from(&dir).unwrap();
    let hall = room(&book, Area::DodongosCavern, |r| r.file.room == 9);
    let (ledge, switch) = (&hall.leaf, &hall.file.flag[0]);
    let zone = add_zone(&dir, ledge, "Fake Ledge", Point([0.0; 3])).unwrap();
    set_switch(&dir, ledge, switch.hash, &switch.needs, zone).unwrap();
    let way = LinkEdit::Add(NewLink {
        at: LinkAt {
            leaf: ledge,
            from: MAIN,
            to: 9,
            to_part: zone,
            via: Via::Walk,
        },
        needs: "hover-boots",
        why: "",
        both: false,
    });
    links::save(&dir, &way, || bail!("no key is asked")).unwrap();

    let bare = Bare::build(dump(), &Book::load_from(&dir).unwrap()).unwrap();
    let world: &World = &bare.world;
    let node = Dungeon::DodongosCavern.name().get().to_owned();
    let place = |region: &str| {
        let name = format!("{node}#{region}");
        (0..world.places.len())
            .filter(|&i| world.places[i].0 == name)
            .collect::<Vec<_>>()
    };
    // Only the hall's own way in counts: what the switch opens.
    let door = |boots: bool| {
        let mut have = bare.everything.clone();
        if !boots {
            have.items.remove(Item::HoverBoots.held().unwrap().get());
        }
        let play = world.play(&have, &Default::default());
        let (from, to) = (place("01"), place("10"));
        (world.edges.iter())
            .filter(|e| e.from.is_some_and(|f| from.contains(&f)) && to.contains(&e.to))
            .any(|e| e.need.met(&play.have, world.places[e.to].1))
    };
    assert!(!door(false), "the ledge's zone is out of reach");
    assert!(door(true), "the switch opens the door");
}

/// A small key's rule taken off a door counts its dungeon's keys again in
/// the same save, and put back counts them as they were.
#[test]
fn a_key_door_changed_counts_its_keys_again() {
    if no_names() {
        return;
    }
    let dir = scratch("key-door");
    let (files, book) = draw::load(&dir).unwrap();
    let locked = |l: &&Link| l.needs.starts_with("lock:");
    let hall = room(&book, Area::ForestTemple, |r| {
        r.file.link.iter().any(|l| locked(&l))
    });
    let door = hall.file.link.iter().find(locked).unwrap();
    let ask = |needs: &str| {
        let at = LinkAt {
            leaf: &hall.leaf,
            from: door.from,
            to: door.to,
            to_part: door.to_part,
            via: door.via,
        };
        let change = LinkChange {
            needs: Some(needs.to_owned()),
            ..Default::default()
        };
        let game = || dev_dump().context("the dump");
        links::save(&dir, &LinkEdit::Change(at, change), game).unwrap();
        data::read(&dir).unwrap()
    };
    let keys = |files: &draw::Files| {
        let of = |(path, _): &&(String, String)| {
            path.contains(Area::ForestTemple.word()) && path.ends_with("keys.derived.toml")
        };
        files.iter().find(of).unwrap().1.clone()
    };
    assert_ne!(
        keys(&ask("always")),
        keys(&files),
        "one door fewer asks a key"
    );
    assert_eq!(keys(&ask(&door.needs)), keys(&files), "as it was");
}
