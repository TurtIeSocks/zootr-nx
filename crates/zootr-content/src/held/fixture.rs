//! What a mod's gets hold up, read back for the tests here and above.

use ounce_romfs::{ActorPack, ModBuilder, Romfs, pack_file};
use roead::sarc::Sarc;

use super::{PERFORMER, PRIORITY, SETTING, write};
use crate::actors::{self, Tables, row};
use crate::copies::chest_drop;
use crate::known::field;

const BIND: &str = "EventTriggerModelBindForItemGetDemo";
const GRAPH: &str = "EventUniqueAin";
/// The system setting that calculates an actor after the rest.
const AFTER: &str = "GameActorAfter";

/// The event graph `pack`'s performer runs: the pack's own copy, or the
/// shared one.
pub fn graph(romfs: &Romfs, pack: &ActorPack) -> Vec<u8> {
    let param = pack.actor_param().unwrap().unwrap();
    let performer = actors::component(&param, PERFORMER)
        .unwrap_or_else(|| panic!("{} has no {PERFORMER}", pack.name));
    let performer = pack.resolve(&performer).unwrap().unwrap();
    let ain = performer[GRAPH].as_string().unwrap();
    let file = format!("AI/{}b", ounce_formats::paths::file_name(ain));
    if let Some(own) = pack.raw(&file) {
        return own.to_vec();
    }
    let shared = romfs.read(crate::known::GLOBAL_AI).unwrap();
    Sarc::new(&shared)
        .unwrap()
        .get_data(&file)
        .unwrap()
        .to_vec()
}

/// A mod folder `write` wrote into, named for its test, and the tables.
pub fn written(romfs: &Romfs, test: &str) -> (scratch::Scratch, Tables) {
    let dir = scratch::dir(&format!("zootr-held-{test}"));
    let mut builder = ModBuilder::new(romfs, &dir).unwrap();
    let mut tables = Tables::load(romfs).unwrap();
    write(romfs, &mut builder, &mut tables).unwrap();
    builder.finish().unwrap();
    (dir, tables)
}

/// `item`'s pack as the mod in `dir` has it, or the game's.
pub fn pack_in(romfs: &Romfs, dir: &std::path::Path, item: &str) -> ActorPack {
    match std::fs::read(dir.join("romfs").join(pack_file(item))) {
        Ok(raw) => {
            let data = romfs.dicts().decompress(&pack_file(item), &raw).unwrap();
            ActorPack::from_bytes(item, data).unwrap()
        }
        Err(_) => ActorPack::load(romfs, item).unwrap(),
    }
}

fn binds(graph: &[u8]) -> bool {
    graph.windows(BIND.len()).any(|w| w == BIND.as_bytes())
}

/// Whether `pack`'s system setting calculates it after the rest.
fn after(pack: &ActorPack) -> bool {
    let param = pack.actor_param().unwrap().unwrap();
    actors::component(&param, SETTING).is_some_and(|s| s.contains(AFTER))
}

/// Whether `pack`'s animation sequence holds the turn a get plays.
pub fn turns(romfs: &Romfs, pack: &ActorPack) -> bool {
    let param = pack.actor_param().unwrap().unwrap();
    let Some(sequence) = actors::component(&param, field::AS_REF) else {
        return false;
    };
    // A Dummy sequence names a file the game doesn't have.
    let file = format!("{}.zs", sequence.trim_start_matches('?'));
    let Ok(data) = romfs.read(&file) else {
        return false;
    };
    let turn = field::ROTATE_GET_DEMO.get().as_bytes();
    data.windows(turn.len()).any(|w| w == turn)
}

/// Those of `items` a get wouldn't bind to Link's hand.
pub fn empty_handed<'a>(romfs: &Romfs, items: &'a [String]) -> Vec<&'a str> {
    let (dir, tables) = written(romfs, "every");
    let unbound = |item: &&String| {
        let pack = pack_in(romfs, &dir, item);
        let late = row(&tables.actor, item).is_ok_and(|r| r.contains_key(PRIORITY));
        !binds(&graph(romfs, &pack)) || after(&pack) || late
    };
    items.iter().filter(unbound).map(String::as_str).collect()
}

/// Those of `items` whose chest drop doesn't turn in its get. Every other
/// song's own pack takes a turning sequence when a seed places it
/// ([`crate::notes::write`]), which this mod doesn't, so songs are left out.
pub fn still<'a>(romfs: &Romfs, items: &'a [String]) -> Vec<&'a str> {
    let (dir, _) = written(romfs, "turns");
    (items.iter().map(String::as_str))
        .filter(|i| crate::notes::note(i).is_none())
        .filter(|i| !turns(romfs, &pack_in(romfs, &dir, &chest_drop(i))))
        .collect()
}
