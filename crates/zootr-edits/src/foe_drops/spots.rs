//! Where a missed item lies when its enemy's own spot won't do.

use oot_api::Check;

/// Where an enemy's item lies when Link can't take it where the enemy was
/// placed.
pub(super) const SPOTS: [(Check, [f32; 3]); 19] = [
    // Placed behind where the chest comes up.
    (Check::ShadowTempleB1DeadHand, [-71.0, 90.4, -7.0]),
    // Placed on the brazier, where a chest stands afterwards.
    (Check::FireTemple1FFlareDancer, [-7.0, 100.0, -28.5]),
    // Placed on the brazier, which burns.
    (Check::FireTemple3FFlareDancer, [-67.5, 148.0, 2.4]),
    // Placed over the floor.
    (Check::ForestTemple2FBluePoe, [19.8, 114.6, -61.2]),
    // Placed among the puzzle's blocks.
    (Check::ForestTemple1FGreenPoe, [55.0, 103.95, 3.5]),
    // Placed on the elevator.
    (Check::ForestTemple1FPurplePoe, [0.0, 100.0, 1.5]),
    // Three placed over the abyss their walkways cross.
    (Check::SpiritTemple3FAnubisRoomAnubis1, [36.5, 130.0, -25.3]),
    (Check::SpiritTemple3FAnubisRoomAnubis2, [36.8, 130.0, -20.5]),
    (Check::SpiritTemple3FAnubisRoomAnubis3, [40.3, 130.0, -20.5]),
    // Placed in a pot.
    (Check::SpiritTemple1FChildAnubis, [-37.2, 104.8, -77.8]),
    // Four placed on their thrones.
    (
        Check::SpiritTemple3FMirrorShieldIronKnuckle,
        [55.8, 132.1, 26.5],
    ),
    (
        Check::SpiritTemple3FSilverGauntletsIronKnuckle,
        [-55.8, 132.1, 26.9],
    ),
    (Check::GanonsCastleTowerIronKnuckle1, [-2.8, 149.6, -20.7]),
    (Check::GanonsCastleTowerIronKnuckle2, [-2.8, 149.6, -28.7]),
    // Placed where the chest comes up.
    (Check::ColossusGrottoAdultBeamos, [-127.3, 77.0, -36.9]),
    (Check::ColossusGrottoChildBeamos, [-127.3, 77.0, -36.9]),
    (Check::ForestTemple1FFloormaster, [-68.2, 107.0, -24.6]),
    (
        Check::GerudoTrainingGroundBeamosRoomBeamos,
        [46.8, 98.0, -5.4],
    ),
    // Placed just under the platform.
    (Check::DodongosCavern1FLowerLizalfos2, [102.5, 100.5, -55.4]),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::{self, GYAML, TRANSLATE, hash_of, is_chest};
    use crate::foe_drops::cleared;
    use crate::foe_drops::tests::foes_of;
    use crate::game::dev_dump;
    use crate::known::actor;
    use crate::pickups::POTS;

    /// Whether an item inside `name` can't be seen.
    fn hides(name: &str) -> bool {
        let chairs = [
            actor::OBJ_IRON_KNUCKLE_CHAIR_A_02,
            actor::OBJ_INSIDE_GANON_CASTLE_IRON_KNUCKLE_CHAIR_A_01,
        ];
        let mut solid = chairs.into_iter().chain(POTS.actors.iter().copied());
        is_chest(name) || solid.any(|a| a.get() == name)
    }

    #[test]
    fn no_missed_item_lies_in_a_chest_a_throne_or_a_pot() {
        let Some(romfs) = dev_dump() else { return };
        let mut foes = foes_of(&romfs);
        foes.retain(|c| cleared(c).is_some());
        let mut inside = Vec::new();
        for foe in &foes {
            let doc = checks::load_banc(&romfs, &foe.file).unwrap();
            let actors = checks::actors(&doc.root).unwrap();
            let own = actors.iter().find(|a| hash_of(a) == Some(foe.hash));
            let spot = SPOTS.iter().find(|(check, _)| check.hash() == foe.hash);
            let at = spot.map(|(_, at)| *at);
            let at = at.or_else(|| checks::vec3(own?, TRANSLATE)).unwrap();
            for a in actors {
                let name = checks::str_field(a, GYAML).unwrap_or_default();
                let Some(p) = checks::vec3(a, TRANSLATE) else {
                    continue;
                };
                let off: f32 = (0..3).map(|i| (p[i] - at[i]).powi(2)).sum();
                if hides(name) && off < 1.0 {
                    inside.push(format!("{} in {name}", foe.hash));
                }
            }
        }
        assert!(inside.is_empty(), "{}", inside.join("\n"));
        assert_eq!(foes.len(), 139);
    }
}
