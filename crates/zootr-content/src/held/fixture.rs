//! What a mod's gets hold up, read back for the tests here and above.

use ounce_formats::BymlDoc;
use ounce_romfs::ActorPack;
use roead::sarc::Sarc;

use super::{PERFORMER, PRIORITY, SETTING};
use crate::actors::{component, row};
use crate::known::field;

const BIND: &str = "EventTriggerModelBindForItemGetDemo";
const GRAPH: &str = "EventUniqueAin";
/// The system setting that calculates an actor after the rest.
const AFTER: &str = "GameActorAfter";

/// A file of a mod by its path, or the game's where it has none. `None` for
/// one neither has.
pub type Read<'a> = &'a dyn Fn(&str) -> Option<Vec<u8>>;

/// The event graph `pack`'s performer runs: the pack's own copy, or the
/// shared one.
pub fn graph(read: Read, pack: &ActorPack) -> Vec<u8> {
    let param = pack.param().unwrap();
    let performer = component(&param, PERFORMER.get())
        .unwrap_or_else(|| panic!("{} has no {PERFORMER}", pack.name));
    let performer = pack.resolve(&performer).unwrap().unwrap();
    let ain = performer[GRAPH].as_string().unwrap();
    let file = format!("AI/{}b", ounce_formats::paths::file_name(ain));
    if let Some(own) = pack.raw(&file) {
        return own.to_vec();
    }
    let shared = read(crate::known::GLOBAL_AI).unwrap();
    Sarc::new(&shared)
        .unwrap()
        .get_data(&file)
        .unwrap()
        .to_vec()
}

/// Whether a get binds `pack`'s item, whose row is in `actors`, to Link's
/// hand: its graph does, and nothing calculates it after the rest.
pub fn held_up(read: Read, actors: &BymlDoc, pack: &ActorPack) -> bool {
    let setting = component(&pack.param().unwrap(), SETTING.get());
    let after = setting.is_some_and(|s| s.contains(AFTER))
        || row(actors, &pack.name).is_ok_and(|r| r.contains_key(PRIORITY.get()));
    let graph = graph(read, pack);
    !after && graph.windows(BIND.len()).any(|w| w == BIND.as_bytes())
}

/// Whether `pack`'s animation sequence holds the turn a get plays.
pub fn turns(read: Read, pack: &ActorPack) -> bool {
    let param = pack.param().unwrap();
    let Some(sequence) = component(&param, field::AS_REF) else {
        return false;
    };
    // A Dummy sequence names a file the game doesn't have.
    let file = format!("{}.zs", sequence.trim_start_matches('?'));
    let Some(data) = read(&file) else {
        return false;
    };
    let turn = field::ROTATE_GET_DEMO.get().as_bytes();
    data.windows(turn.len()).any(|w| w == turn)
}
