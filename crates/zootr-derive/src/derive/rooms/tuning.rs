//! The distances and names derive reads rooms by: how near a thing stands
//! to a floor, how far a fall or a carried flower reaches.

/// How far from the floor an exit's trigger box may sit and still take
/// its room, in metres.
pub(super) const NEAR: f32 = 6.0;

/// Floors that break under Link, by a name fragment: a bomb or the hammer
/// opens a cracked floor, and he falls through it to the floor below. The
/// Fire Temple's face blocks the hammer knocks through drop him the same
/// way.
pub(super) const BREAKING_FLOORS: &[&str] = &["CrackFloor", "HammerDropFloor"];
/// How far a breaking floor's fall runs from above it to below it, in m.
pub(super) const FLOOR_DEPTH: f32 = 1.0;
/// How far off a fall's line, flat, a breaking floor below it still
/// catches Link, in m.
pub(super) const CATCH: f32 = 1.0;
/// How far down a fall through a breaking floor may land, in m: King
/// Dodongo's arena lies 18.5 m under the floor that drops Link in.
pub(super) const FALL_REACH: f32 = 30.0;

/// How far from the floor a holder whose placement names no room may sit
/// and still take the nearest floor's room, in metres: the Forest Temple's
/// Boss Key chest is about 7 m from Wallmaster Hall's.
pub(super) const HOLDER_NEAR: f32 = 10.0;
/// How far past its footprint Link stands to break a rock that is itself
/// a check, in m.
pub(super) const BESIDE: f32 = 1.0;

/// The logic node that drives a shutter's lattice.
pub(super) const SHUTTER: &str = "ActorLogicShutter";

/// How near an obstacle stands to a locked one to share its locks, in m: a
/// Deku shutter's leaves stand 0.4 m out from its frame.
pub(super) const WITH: f32 = 1.0;
/// How far from a blast obstacle a bomb flower still blasts it, flat, in
/// m: Link carries one for six 1 s blinks. Dodongo's Cavern's cracks have
/// flowers 9.8 to 14.9 m off, where both references take the Goron
/// Bracelet. A guess until a live run carries one that far.
pub(super) const FLOWER_CARRY: f32 = 16.0;
/// How far above or below the obstacle the flower may stand, in m: one
/// on another floor isn't carried to it.
pub(super) const FLOWER_RISE: f32 = 2.0;

#[cfg(test)]
mod tests {
    use oot_api::Placement;
    use ounce_formats::vec3::dist;

    use super::*;
    use zootr_game::known::actor;
    use zootr_game::placed::Map;

    /// The hammer's face block in the Fire Temple's floor drops Link to the
    /// room under it, as a cracked floor does.
    #[test]
    fn a_hammer_drop_floor_breaks_as_a_cracked_floor_does() {
        needs_names!();
        let breaks = |name: &str| BREAKING_FLOORS.iter().any(|f| name.contains(f));
        assert!(breaks(actor::OBJ_DODONGO_CAVE_CRACK_FLOOR_A_01.get()));
        assert!(breaks(actor::OBJ_FIRE_TEMPLE_HAMMER_DROP_FLOOR_A_01.get()));
    }

    /// The furthest spots the maintainer's Hookshot still pulled Link from
    /// in Sacred Forest Meadow (`hook-past`'s evidence): to Pierre, whose
    /// body's nearest face is within the Hookshot's reach though his middle
    /// is past it, and to a plain target's box. Both are past the bare
    /// range.
    #[test]
    fn the_hookshot_sticks_in_pierre_s_brim_from_the_meadow_floor() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let map = zootr_game::known::map::SACRED_FOREST_MEADOW_ADULT;
        let placed = Map::open(&romfs, map).unwrap().placements();
        let marker = (placed.iter())
            .find(|p| p.hash == Some(Placement::SFMPierreMarker.hash()))
            .expect("Pierre's marker");
        let body = zootr_logic::shape::hook_faces(&romfs, actor::NPC_PIERRE.get()).unwrap();
        let hand = [-8.9, 100.0 + 1.2, 58.7];
        let face = zootr_logic::shape::distance(&body, &marker.pose, hand).expect("Pierre's body");
        let [x, y, z] = marker.pose.at;
        let middle = dist(hand, [x, y + crate::nav::hook::PIERRE_BODY, z]);
        let limits = crate::nav::limits::limits();
        assert!(face <= limits.hook(false), "{face} m to his nearest face");
        assert!(middle > limits.hook(false), "{middle} m to his middle");
        assert!(face > limits.range.hookshot.value, "{face} m");
        let plain =
            zootr_logic::shape::hook_faces(&romfs, actor::OBJ_HOOK_SHOT_TARGET_A_01.get()).unwrap();
        let target = (placed.iter())
            .find(|p| p.hash == Some(Placement::SFMHookshotTarget.hash()))
            .expect("the meadow's plain target");
        let hand = [-6.7, 115.9 + 1.2, -105.4];
        let face = zootr_logic::shape::distance(&plain, &target.pose, hand).expect("its box");
        assert!(face <= limits.hook(false), "{face} m to the target's box");
        assert!(face > limits.range.hookshot.value, "{face} m");
    }
}
