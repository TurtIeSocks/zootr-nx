//! The boulders and heavy rocks, whose item lies where they stood: one
//! broken or thrown is gone for good, so its item can't be its drop.

use oot_api::{Ability, Placement};

use super::{GYAML, Kind};
use crate::checks::{Filler, ItemCheck};
use crate::known::{actor, item};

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
const SEATED: [&Kind; 3] = [&BOULDERS, &RED_BOULDERS, &SILVER_ROCKS];

/// The seated kinds whose pack drops something, which a dealt one stops.
const DROPPING: [&Kind; 2] = [&BOULDERS, &RED_BOULDERS];

/// Whether `holder` is a boulder whose item lies in a seat.
pub fn places(holder: &str) -> bool {
    SEATED.iter().any(|k| k.places(holder))
}

/// Whether `check` is a boulder's or a heavy rock's.
pub fn holds(check: &ItemCheck) -> bool {
    places(&check.holder)
}

/// Whether `check` is a boulder's, whose drop a dealt one stops.
pub fn drops(check: &ItemCheck) -> bool {
    DROPPING.iter().any(|k| k.holds(check))
}

#[cfg(test)]
mod tests {
    use oot_api::Holds;
    use ounce_formats::Fields;

    use super::*;
    use crate::checks::{self, DYNAMIC, TRANSLATE, hash_of, str_field};
    use crate::game::dev_dump;
    use crate::known::field;
    use crate::settings::{NewGame, Setting, Words};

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
        let mut found = Vec::new();
        for kind in SEATED {
            for check in kind.checks(&romfs).unwrap() {
                let doc = checks::load_banc(&romfs, &check.file).unwrap();
                let rock = (checks::actors(&doc.root).unwrap().iter())
                    .find(|a| hash_of(a) == Some(check.hash))
                    .unwrap();
                let at = checks::vec3(rock, TRANSLATE).unwrap();
                // A map's grotto holes may stand in its other file.
                let files = [
                    check.file.replace("_Dynamic", "_Static"),
                    check.file.replace("_Static", "_Dynamic"),
                ];
                let over = (files.iter())
                    .map(|f| checks::load_banc(&romfs, f).unwrap())
                    .any(|other| {
                        (checks::actors(&other.root).unwrap().iter())
                            .filter(|a| holes.iter().any(|h| str_field(a, GYAML) == Some(h.get())))
                            .filter_map(|a| checks::vec3(a, TRANSLATE))
                            .any(|h| (0..3).map(|i| (h[i] - at[i]).powi(2)).sum::<f32>() < 1.0)
                    });
                if DROPPING.contains(&kind) {
                    let table = rock
                        .look(DYNAMIC)
                        .and_then(|d| str_field(d, field::DROP_DROP_TABLE.get()));
                    assert_eq!(over, table == Some("None"), "{}", check.hash);
                }
                if over {
                    found.push(check.hash);
                }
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
