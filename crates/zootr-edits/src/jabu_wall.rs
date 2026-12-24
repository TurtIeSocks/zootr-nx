//! The wall across the adult copy's shut mouth (Adult Jabu-Jabu, #1510).
//!
//! The game's own wall collides only out of the child map's baked tiles.
//! Most of its air walls for any map do too: Link walks through a new one.
//! [`LIVE`] is made wherever it's placed, and stops him (played,
//! 2026-12-22). It's a cube, so it stands on edge to him, a corner at his nose.

use std::f32::consts::FRAC_PI_4;

use anyhow::{Context, Result, ensure};
use ounce_formats::Byml;

use crate::checks;
use crate::gamedata::{GameData, Op};
use crate::known::{ActorName, actor, flag};
use crate::settings::AdultJabu;

/// The game's air wall for Link alone that isn't baked. 1.0.0 has none: the
/// mouth keeps the game's own there, which Link walks through.
pub const LIVE: &ActorName = actor::FLD_OBJ_AIR_WALL_PLAYER_GENERATE_NAV_MESH_DYNAMIC;

/// How wide [`LIVE`]'s cube is. It stands on its spot.
const CUBE: f32 = 4.0;

/// Ours over his mouth, from Jabu's centre: how far ahead its middle stands,
/// its foot and its top, and how wide each side is. Turned an eighth, it
/// narrows to a corner at his nose as the game's own wall does. Square to
/// him it would either leave his nose bare or stand over ice Link walks to
/// the Ice Cavern. Jabu's sides stop Link themselves
/// ([`crate::jabu_body`]).
const AHEAD: f32 = 10.0;
const HEIGHT: [f32; 2] = [-2.0, 10.2];
const SIDE: f32 = 9.3;

/// Marks a placement whose collision is in its map's baked tiles.
const BAKED: &str = "Bakeable";

/// The BoolExp the wall stands on under After Morpha: Jabu is there, and
/// his mouth is shut. A Presence names one flag, and this is two.
pub const SHUT: &str = "ZootrJabuMouthShut";

/// [`SHUT`]'s program, in the one mode that asks for it.
pub fn exps(gd: &GameData, mode: AdultJabu) -> Result<Vec<(String, Vec<Op>)>> {
    if mode != AdultJabu::AfterMorpha {
        return Ok(Vec::new());
    }
    let sage = Op::read(gd, flag::SAGE_OF_WATER_IS_COMPLETED_EXP.get())?;
    let opened = Op::read(gd, flag::JAB_JAB_OPENED_MOUTH.get())?;
    Ok(vec![(SHUT.into(), vec![sage, opened, Op::Not, Op::And])])
}

/// Makes `wall`, the copy of the game's own standing at Jabu's centre, a
/// [`LIVE`] one over his mouth.
pub fn stand_in(wall: &mut Byml) -> Result<()> {
    let at = checks::vec3(wall, checks::TRANSLATE).context("the mouth's wall has no spot")?;
    let [x, turn, z] = checks::vec3(wall, checks::ROTATE).unwrap_or_default();
    ensure!(x.abs().max(z.abs()) < 1e-3, "the mouth's wall tilts");
    let spot = [
        at[0] + AHEAD * turn.sin(),
        at[1] + HEIGHT[0],
        at[2] + AHEAD * turn.cos(),
    ];
    let size = [SIDE, HEIGHT[1] - HEIGHT[0], SIDE].map(|side| side / CUBE);
    let map = wall.as_mut_map()?;
    map.insert(checks::GYAML.into(), Byml::String(LIVE.get().into()));
    map.insert(checks::TRANSLATE.into(), checks::triple(spot));
    map.insert(
        checks::ROTATE.into(),
        checks::triple([0.0, turn + FRAC_PI_4, 0.0]),
    );
    map.insert(checks::SCALE.into(), checks::triple(size));
    map.remove(BAKED);
    Ok(())
}

#[cfg(test)]
mod tests {

    use ounce_romfs::ActorPack;

    use super::*;
    use crate::actors::resolved;
    use crate::known::Name;

    /// It reaches as far as the game's own wall, to his nose and across his
    /// jaws, and [`CUBE`] is how the game made ours.
    #[test]
    fn it_reaches_as_far_as_the_games_own_wall() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let bounds = |actor: &Name| {
            let pack = ActorPack::load(&romfs, actor).unwrap();
            let shape = (pack.files().into_iter())
                .find(|f| f.starts_with("Phive/ShapeParam/") && !f.contains("Base"))
                .unwrap();
            crate::shape::bounds(&resolved(&pack, &shape).unwrap()).unwrap()
        };
        let (low, high) = bounds(actor::LAND_ZORA_FOUNTAIN_AIRWALL_JABU_JABU_MOUTH_A_01);
        let corner = SIDE * std::f32::consts::FRAC_1_SQRT_2;
        assert!((AHEAD + corner - high[2]).abs() < 0.5, "his nose");
        assert!(corner < high[0], "past his jaws");
        assert!(low[1] < HEIGHT[0] && HEIGHT[1] < high[1], "its height");
        let half = CUBE / 2.0;
        assert_eq!(bounds(LIVE), ([-half, 0.0, -half], [half, CUBE, half]));
    }

    #[test]
    fn it_stands_ahead_of_jabu_the_way_he_faces() {
        let mut wall = Byml::Map(
            [
                (
                    checks::TRANSLATE.into(),
                    checks::triple([10.0, 100.0, 20.0]),
                ),
                (
                    checks::ROTATE.into(),
                    checks::triple([0.0, std::f32::consts::FRAC_PI_2, 0.0]),
                ),
                (BAKED.into(), Byml::Bool(true)),
            ]
            .into_iter()
            .collect(),
        );
        stand_in(&mut wall).unwrap();
        // A quarter turn faces him along +x: the wall stands 10 on.
        let at = checks::vec3(&wall, checks::TRANSLATE).unwrap();
        let off = at
            .iter()
            .zip([20.0, 98.0, 20.0])
            .map(|(a, b)| (a - b).abs());
        assert!(off.fold(0.0, f32::max) < 1e-4, "{at:?}");
        assert!(!wall.as_map().unwrap().contains_key(BAKED));
    }

    #[test]
    fn after_morpha_the_wall_waits_for_jabu() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        assert!(exps(&gd, AdultJabu::Always).unwrap().is_empty());
        let (name, program) = exps(&gd, AdultJabu::AfterMorpha).unwrap().remove(0);
        let new = GameData::edited(&romfs, |root| {
            crate::gamedata::add_exps(root, &[(name, program)])
        })
        .unwrap();
        let name = |n: &Name| new.name(ounce_formats::murmur3(n));
        assert_eq!(
            new.expr(SHUT).unwrap().unwrap(),
            format!(
                "{} && !{}",
                name(flag::SAGE_OF_WATER_IS_COMPLETED_EXP),
                name(flag::JAB_JAB_OPENED_MOUTH)
            )
        );
    }
}
