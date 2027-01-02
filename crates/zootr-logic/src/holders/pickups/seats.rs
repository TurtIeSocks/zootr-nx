//! The boulders, heavy rocks and cracked walls, whose item lies where they
//! stood: one broken, lifted or thrown is gone for good, so its item can't
//! be its drop.

use oot_api::{Ability, Check, Placement};

use super::{GYAML, Kind};
use crate::breakables;
use crate::checks::{Filler, ItemCheck};
use crate::flags::played_flag;
use crate::known::{FlagName, FlowName, MapName, actor, flag, item, map, scene};
use crate::placed;

/// The boulders bombs or the hammer break. Each drops a Green Rupee from
/// its pack's table, unless its placement names none.
pub const BOULDERS: Kind = Kind {
    actors: &[
        actor::OBJ_BROKEN_ROCK_A_01,
        actor::OBJ_GORON_BROKEN_ROCK_A_01,
    ],
    item: Some(item::OBJ_RUPEE_GREEN),
    filler: Some(Filler::Rocks),
    field: GYAML,
    needs: Some(Ability::Smash.word()),
    named: None,
};

/// The red boulders, where the original game's hammer-only rocks stood.
/// Their damage table takes bombs as well, but the maintainer puts them in
/// the hammer's tier. Same table as the other boulders.
pub const RED_BOULDERS: Kind = Kind {
    actors: &[actor::OBJ_BROKEN_ROCK_A_02],
    item: Some(item::OBJ_RUPEE_GREEN),
    filler: Some(Filler::Rocks),
    field: GYAML,
    needs: Some(Ability::Hammer.word()),
    named: None,
};

/// The silver rocks, which take the Silver Gauntlets' lift grade. None
/// drops anything, so each brings a Green Rupee to the pool, as a boulder
/// does.
pub const SILVER_ROCKS: Kind = Kind {
    actors: &[actor::OBJ_LIFT_ROCK_B_01],
    item: Some(item::OBJ_RUPEE_GREEN),
    filler: Some(Filler::Rocks),
    field: GYAML,
    needs: Some(Ability::SilverGauntlets.word()),
    named: None,
};

/// The gold rocks, which take the Golden Gauntlets. None drops anything.
/// Link lifts each in a scene of its own, and its item lies there once the
/// scene is over ([`lifted`]).
pub const GOLD_ROCKS: Kind = Kind {
    actors: &[actor::OBJ_LIFT_ROCK_C_01, actor::OBJ_LIFT_ROCK_C_05],
    item: Some(item::OBJ_RUPEE_GREEN),
    filler: Some(Filler::Rocks),
    field: GYAML,
    needs: Some(Ability::GoldGauntlets.word()),
    named: None,
};

/// The cracked walls a bomb or the Megaton Hammer breaks, in Hyrule and the
/// dungeons. Each drops debris from its pack's table, never an item, so
/// like a silver rock each brings a Green Rupee to the pool. Its key never
/// resets, so its item lies where the wall stood — and shows only once the
/// wall is broken, since a wall's model leaves a gap along its bottom
/// middle that an item there from the start could be taken through
/// (maintainer, 2027-01-01, smashable walls spec).
pub const WALLS: Kind = Kind {
    actors: breakables::WALLS,
    item: Some(item::OBJ_RUPEE_GREEN),
    filler: Some(Filler::Rocks),
    field: GYAML,
    needs: Some(Ability::Smash.word()),
    named: None,
};

/// The maps the castle's fall at the end of the game runs in: the escape
/// challenge's own rooms, and the ruins the final fight stands on. Every
/// wall there stays as the scene plays it (maintainer, 2027-01-01).
const ESCAPE: [&MapName; 2] = [map::CRUMBLING_GANON_CASTLE, map::FINAL_BATTLE_FIELD];

/// Whether the wall placed in Banc file `file` stands in the castle's fall.
pub fn in_escape(file: &str) -> bool {
    ESCAPE.iter().any(|m| *m == placed::map_of(file))
}

/// What marks a gold rock lifted, by which its logic module takes it away
/// for good.
enum Lift {
    /// A saved flag of its own.
    Flag(&'static FlagName),
    /// The scene of the lift having played.
    Scene(&'static FlowName),
}

const LIFTED: [(Check, Lift); 5] = [
    (
        Check::OGCGoldRock,
        Lift::Flag(flag::GANON_CASTLE_FIELD_LIFT_ROCK),
    ),
    (
        Check::GanonsCastleLightTrialDoorGoldRock,
        Lift::Flag(flag::INSIDE_GANON_CASTLE_DUNGEON_ROOM01_LIFT_ROCK),
    ),
    (
        Check::GanonsCastleFireTrialDoorGoldRock,
        Lift::Scene(scene::INSIDE_GANON_CASTLE_0035),
    ),
    (
        Check::GanonsCastleFireTrialGoldRock,
        Lift::Flag(flag::INSIDE_GANON_CASTLE_DUNGEON_ROOM10_LIFT_ROCK),
    ),
    (
        Check::GanonsCastleShadowTrialGoldRock,
        Lift::Scene(scene::INSIDE_GANON_CASTLE_0007),
    ),
];

/// The flag set once Link lifts the gold rock placed as `hash`: its seat
/// stands from then on. The rock's model leaves its own origin bare, so an
/// item there from the start could be taken past the rock (2026-11-26).
/// `None` for any other holder, whose rock covers its seat.
pub fn lifted(hash: u64) -> Option<String> {
    let (_, lift) = LIFTED.iter().find(|(c, _)| c.hash() == hash)?;
    Some(match lift {
        Lift::Flag(flag) => flag.to_string(),
        Lift::Scene(scene) => played_flag(scene),
    })
}

/// The rocks over grotto entrances, which stay vanilla: breaking or
/// lifting one opens the hole under its seat, so Link reaching for the
/// item falls in (maintainer, 2026-11-25, rocks spec). The boulders are
/// the ones whose placement names the empty table; the silver rocks are
/// Desert Colossus's and Gerudo Valley's, in each age's map.
pub const OVER_GROTTOS: [Placement; 11] = [
    Placement::DMCUpperGrottoBoulder,
    Placement::DMCNearGCGrottoBoulder,
    Placement::DMTCowGrottoBoulder,
    Placement::HFCowGrottoBoulder,
    Placement::LWNearShortcutsGrottoBoulder,
    Placement::LWDekuScrubGrottoBoulder,
    Placement::ZRFairyGrottoBoulder,
    Placement::ColossusGrottoAdultSilverRock,
    Placement::ColossusGrottoChildSilverRock,
    Placement::GVOctorokGrottoAdultSilverRock,
    Placement::GVOctorokGrottoChildSilverRock,
];

/// The kinds whose item lies in a seat.
const SEATED: [&Kind; 5] = [&BOULDERS, &RED_BOULDERS, &SILVER_ROCKS, &GOLD_ROCKS, &WALLS];

/// The seated kinds whose pack drops something, which a dealt one stops.
const DROPPING: [&Kind; 2] = [&BOULDERS, &RED_BOULDERS];

/// Whether `holder` is a boulder whose item lies in a seat.
pub fn places(holder: &str) -> bool {
    super::any_holds(&SEATED, holder)
}

/// Whether `check` is a boulder's or a heavy rock's.
pub fn holds(check: &ItemCheck) -> bool {
    places(&check.holder)
}

/// Whether `check` is a boulder's, whose drop a dealt one stops.
pub fn drops(check: &ItemCheck) -> bool {
    super::any_holds(&DROPPING, &check.holder)
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use oot_api::Holds;
    use ounce_formats::Fields;

    use super::*;
    use crate::checks::{self, DYNAMIC, TRANSLATE, hash_of, str_field};
    use crate::game::dev_dump;
    use crate::gates::{self, Readable};
    use crate::known::field;
    use crate::settings::{NewGame, Setting, Words};

    /// The gold rocks are the ones with a flag, each the one its own logic
    /// module takes it away by.
    #[test]
    fn each_gold_rock_is_gone_by_its_own_flag() {
        let Some(romfs) = dev_dump() else { return };
        let node = field::ACTOR_LOGIC_LIFT_ROCK;
        let gone = gates::trace_inputs(&romfs, node, &[field::LOGIC_DELETE]).unwrap();
        let rocks = GOLD_ROCKS.checks(&romfs).unwrap();
        assert_eq!(rocks.len(), LIFTED.len());
        for rock in rocks {
            let by: Vec<_> = (gone.iter().filter(|g| g.hash == rock.hash))
                .filter_map(|g| g.expr.needs())
                .flatten()
                .collect();
            let flag = lifted(rock.hash).unwrap();
            assert_eq!(by, [Readable::Bool(flag)], "{}", rock.hash);
        }
    }

    /// Every cracked wall the game breaks in Hyrule and the dungeons is a
    /// check: 59 placements, 48 of them one check both ages' maps share.
    /// None the castle's fall places, and none the Dream World's. Each asks
    /// its tool word.
    #[test]
    fn every_wall_is_a_check_but_the_castles_own() {
        let Some(romfs) = dev_dump() else { return };
        let walls = WALLS.checks(&romfs).unwrap();
        let hashes: BTreeSet<u64> = walls.iter().map(|c| c.hash).collect();
        assert_eq!((walls.len(), hashes.len()), (59, 48));
        assert!(
            walls.iter().all(|c| !in_escape(&c.file)),
            "the castle's own walls"
        );
        assert_eq!(WALLS.needs, Some(Ability::Smash.word()));
    }

    /// The walls are dealt only with their setting on, and none of them is
    /// a check with it off.
    #[test]
    fn walls_are_dealt_only_with_their_setting_on() {
        let Some(romfs) = dev_dump() else { return };
        let placed = WALLS.checks(&romfs).unwrap();
        let walls: BTreeSet<u64> = placed.iter().map(|c| c.hash).collect();
        let dealt = |on: Words| {
            super::super::dealt(
                &romfs,
                &NewGame {
                    on,
                    ..Default::default()
                },
            )
            .unwrap()
            .iter()
            .filter(|c| walls.contains(&c.hash))
            .count()
        };
        // One check per placement, as every kind's: both ages' maps place
        // 11 of the 48 twice.
        assert_eq!(dealt(Words::of([Setting::SmashableWalls])), placed.len());
        assert_eq!(dealt(Words::of([Setting::Rocks])), 0);
    }

    /// The rocks over grottos are the seated ones standing on a grotto's
    /// entrance, a boulder among them exactly when it names the empty
    /// table, and none is dealt.
    #[test]
    fn the_rocks_over_grottos_stand_on_grotto_entrances() {
        let Some(romfs) = dev_dump() else { return };
        let holes = [
            actor::LOOK_ATTENTION_ACTOR_HIDING_HOLE_ENTRANCE,
            actor::FLD_OBJ_AIR_WALL_HIDING_HOLE_COVER,
        ];
        let rocks: Vec<_> = (SEATED.iter())
            .flat_map(|kind| {
                kind.checks(&romfs)
                    .unwrap()
                    .into_iter()
                    .map(move |c| (kind, c))
            })
            .collect();
        // Each file is read once, and a map's grotto holes may stand in its
        // other file.
        let files: BTreeSet<String> = (rocks.iter())
            .flat_map(|(_, c)| [c.file.clone(), crate::placed::twin(&c.file)])
            .collect();
        let docs: BTreeMap<_, _> = (files.into_iter())
            .map(|f| {
                let doc = checks::load_banc(&romfs, &f).unwrap();
                (f, doc)
            })
            .collect();
        let mut found = Vec::new();
        for (kind, check) in rocks {
            let rock = (checks::actors(&docs[&check.file].root).unwrap().iter())
                .find(|a| hash_of(a) == Some(check.hash))
                .unwrap();
            let at = checks::vec3(rock, TRANSLATE).unwrap();
            let over = [&check.file, &crate::placed::twin(&check.file)]
                .into_iter()
                .any(|f| {
                    (checks::actors(&docs[f].root).unwrap().iter())
                        .filter(|a| holes.iter().any(|h| str_field(a, GYAML) == Some(h.get())))
                        .filter_map(|a| checks::vec3(a, TRANSLATE))
                        .any(|h| ounce_formats::vec3::dist(h, at) < 1.0)
                });
            if DROPPING.contains(kind) {
                let table = rock
                    .look(DYNAMIC)
                    .and_then(|d| str_field(d, field::DROP_DROP_TABLE.get()));
                assert_eq!(over, table == Some("None"), "{}", check.hash);
            }
            if over {
                found.push(check.hash);
            }
        }
        found.sort_unstable();
        found.dedup();
        let mut want = OVER_GROTTOS.map(|p| p.hash());
        want.sort_unstable();
        assert_eq!(found, want);
        let dealt = super::super::dealt(
            &romfs,
            &NewGame {
                on: Words::of([Setting::Rocks]),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(dealt.iter().all(|c| !OVER_GROTTOS.holds(c.hash)));
    }
}
