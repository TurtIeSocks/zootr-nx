//! Dev mode's shortcuts: warps to a moment of the game that no map's
//! arrival reaches alone, each with the quest state that playing up to it
//! leaves. The panel lists each under its area's warps, and Apply runs it.

use oot_api::{DefeatGanon, EscapeFromCrumblingGanonCastle};

use zootr_game::known::{MapName, field, flag, item, map, scene};
use zootr_ids::steps;
use zootr_services::config::TestSetup;

/// A warp to a moment of the game, under an area's warps.
#[derive(Clone, Debug)]
pub struct Shortcut {
    /// What the menu calls it, and its name for the warp.
    pub label: &'static str,
    /// The maps whose areas list it.
    pub maps: &'static [&'static MapName],
    /// What Apply runs: its values, items and quest steps, then the
    /// teleport.
    pub setup: TestSetup,
}

/// Every shortcut.
pub fn all() -> Vec<Shortcut> {
    vec![tower_escape()]
}

/// The shortcut called `label`.
pub fn named(label: &str) -> Option<Shortcut> {
    all().into_iter().find(|s| s.label == label)
}

/// The escape from Ganon's tower, as Ganondorf's death leaves it: Link
/// adult at its start with the Master Sword and the Longshot it needs,
/// Zelda live ahead of him (#1389). The map has no `_Adult` in its name,
/// so the childhood line makes the teleport turn him adult. He lands as
/// Ganondorf's defeat sends him there, through its arrival event, which
/// moves the quest on to its first step and frees Zelda to run: through
/// the usual one, she stands frozen beside him (a playtest, 2026-12-10).
/// Listed under the castle's world map area and the inside's plan, which
/// has no place on the world map.
fn tower_escape() -> Shortcut {
    Shortcut {
        label: "Tower escape",
        maps: &[map::GANON_CASTLE, map::INSIDE_GANON_CASTLE],
        setup: TestSetup {
            spawn: Some(format!(
                "{}/{}",
                map::CRUMBLING_GANON_CASTLE,
                field::CRUMBLING_GANON_CASTLE_START_POS
            )),
            give: vec![
                item::WEAPON_SWORD_MASTER.to_string(),
                item::LONGSHOT.to_string(),
            ],
            defaults: vec![
                format!("{}=false", flag::SEQUENCE_IS_CHILDHOOD),
                format!("{}=true", flag::INSIDE_GANON_CASTELE_DUNGEON_GANONDORF_DIE),
                format!("{}=false", flag::NAVI_BAN),
            ],
            progress: vec![
                steps::line(DefeatGanon::Step06),
                steps::line(EscapeFromCrumblingGanonCastle::Ready),
            ],
            arrive: Some(scene::CRUMBLING_GANON_CASTLE_ARRIVE.to_string()),
            ..TestSetup::default()
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_game::game::dev_dump;
    use zootr_game::gamedata::GameData;

    /// Each shortcut's lines name what the dump has: Apply would run every
    /// one, its spawn is a real arrival, and an area on the world map lists
    /// it.
    #[test]
    fn every_shortcut_applies_on_the_dump() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::named(&romfs).unwrap();
        let spawns = zootr_game::world::destinations(&romfs).unwrap();
        let game = std::path::Path::new(zootr_game::game::DEV_DUMP);
        let world = zootr_seed::map::art::areas(&romfs, game).unwrap();
        for s in all() {
            super::super::setup::plan(
                &s.setup,
                None,
                |challenge, step| zootr_ids::steps::check(&gd, challenge, step),
                |word| super::super::give::gift(&gd, word, 1),
            )
            .unwrap_or_else(|e| panic!("{}: {e:#}", s.label));
            let spawn = s.setup.spawn.as_deref().unwrap();
            assert!(spawns.contains(spawn), "{}: no arrival {spawn}", s.label);
            let listed = (world.iter()).filter(|a| a.world.is_some()).any(|a| {
                a.maps
                    .iter()
                    .flatten()
                    .any(|m| s.maps.iter().any(|n| n.get() == m))
            });
            assert!(listed, "{}: no area on the world map lists it", s.label);
        }
    }

    #[test]
    fn a_shortcut_is_found_by_its_label_alone() {
        assert_eq!(named("Tower escape").map(|s| s.label), Some("Tower escape"));
        assert!(named("Nowhere").is_none());
    }
}
