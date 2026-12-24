use super::*;
use crate::generate::Rolled;
use crate::lights::FLAG;

/// The lights go into a whole seed's mod with the flag that hides them,
/// and a seed without them has neither.
#[test]
fn a_seed_with_the_lights_on_carries_them_and_their_flag() {
    let Some(romfs) = crate::game::dev_dump() else {
        return;
    };
    let mod_of = |lit: bool| {
        let dir = scratch::dir(&format!("seed-lights-{lit}"));
        let new_game = Rolled {
            christmas_lights: lit,
            ..NewGame::default().into()
        };
        let run = Run::silent();
        let drops = HashMap::new();
        write_mod(&romfs, &dir, &drops, &new_game, &[], &[], &[], &run).unwrap();
        dir
    };
    let (plain, lit) = (mod_of(false), mod_of(true));
    let data = |dir: &Path| crate::game::read_built(&romfs, dir, gamedata::PATH);
    assert_eq!(rows(&data(&lit), "Bool"), rows(&data(&plain), "Bool") + 1);
    let kind = |dir: &Path| {
        let data = gamedata::GameData::parse(&data(dir)).unwrap();
        data.kind(FLAG.id()).map(str::to_owned)
    };
    assert_eq!((kind(&plain), kind(&lit)), (None, Some("Bool".into())));
    let (plain, lit) = (tree(&plain), tree(&lit));
    let added = lit.keys().filter(|p| !plain.contains_key(*p)).count();
    assert!(added > 10, "{added} files");
    assert!(plain.keys().all(|p| lit.contains_key(p)));
}
