//! Dev mode's shortcuts: warps to a moment of the game that no map's
//! arrival reaches alone, each with the quest state that playing up to it
//! leaves. The panel lists each under its area's warps, and Apply runs it.

use crate::config::TestSetup;
use crate::known::{Name, actor, field, flag, flow, item, map};

/// A warp to a moment of the game, under an area's warps.
#[derive(Clone, Debug)]
pub struct Shortcut {
    /// What the menu calls it, and its name for the warp.
    pub label: &'static str,
    /// The map whose area lists it.
    pub map: &'static Name,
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
/// so the childhood flag makes him adult.
fn tower_escape() -> Shortcut {
    let on = |f: &Name| format!("{f}=true");
    Shortcut {
        label: "Tower escape",
        map: map::INSIDE_GANON_CASTLE,
        setup: TestSetup {
            spawn: Some(format!(
                "{}/{}",
                map::CRUMBLING_GANON_CASTLE,
                field::CRUMBLING_GANON_CASTLE_START_POS
            )),
            give: vec![
                actor::WEAPON_SWORD_MASTER.to_string(),
                item::LONGSHOT.to_string(),
            ],
            defaults: vec![
                format!("{}=false", flag::SEQUENCE_IS_CHILDHOOD),
                on(flag::INSIDE_GANON_CASTELE_DUNGEON_GANONDORF_DIE),
                on(flag::IS_APPEAR_GANONDORF_DEAD_BODY),
                on(flag::ESCAPE_FROM_CRUMBLING_GANON_CASTLE_ERASE_COLLAPSE_TOWER),
                on(flag::ESCAPE_FROM_CRUMBLING_GANON_CASTLE_SET_BACK_RUBBLE),
                format!("{}=false", flag::NPC_HYLIA_ZELDA_ADULT_CAN_TALK),
                format!("{}=false", flag::NAVI_BAN),
            ],
            progress: vec![
                format!("{}=Step06", flow::DEFEAT_GANON),
                format!("{}=Step01", flow::ESCAPE_FROM_CRUMBLING_GANON_CASTLE),
            ],
            ..TestSetup::default()
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;

    /// Each shortcut's lines name what the dump has: Apply would run every
    /// one, and its spawn is a real arrival.
    #[test]
    fn every_shortcut_applies_on_the_dump() {
        let Some(romfs) = dev_dump() else { return };
        let gd = crate::recorder::gamedata(&romfs).unwrap();
        let spawns = crate::spawn::destinations(&romfs).unwrap();
        for s in all() {
            super::super::setup::plan(
                &s.setup,
                None,
                |challenge, step| crate::steps::check(&gd, challenge, step),
                |word| super::super::setup::gift(&gd, word, 1),
            )
            .unwrap_or_else(|e| panic!("{}: {e:#}", s.label));
            let spawn = s.setup.spawn.as_deref().unwrap();
            assert!(spawns.contains(spawn), "{}: no arrival {spawn}", s.label);
        }
    }

    #[test]
    fn a_shortcut_is_found_by_its_label_alone() {
        assert_eq!(named("Tower escape").map(|s| s.label), Some("Tower escape"));
        assert!(named("Nowhere").is_none());
    }
}
