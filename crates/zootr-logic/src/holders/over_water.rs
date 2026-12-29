//! The enemies over water Link swims in that hold a check. Shuffle Enemies
//! leaves them their own kinds while they do: one that walks sinks to the
//! bed there, where Link can hardly fight it, and its item stays with it
//! (played 2026-12-29).

use crate::holders::pickups::variants;
use oot_api::Check;

/// Each one's check. Derive's `every_check_over_water_is_listed` measures
/// them.
pub const CHECKS: [Check; 46] = [
    Check::BotWB1FireKeese2,
    Check::GraveyardRoyalFamilysTombChildKeese3,
    Check::GraveyardRoyalFamilysTombChildKeese4,
    Check::HFAdultBlueTektite1,
    Check::HFAdultBlueTektite2,
    Check::HFAdultBlueTektite13,
    Check::HFTektiteGrottoAdultBlueTektite,
    Check::HFTektiteGrottoChildBlueTektite,
    Check::LHAdultBlueTektite1,
    Check::LHAdultBlueTektite2,
    Check::LHAdultBlueTektite3,
    Check::LHAdultBlueTektite4,
    Check::LHAdultBlueTektite5,
    Check::LHAdultBlueTektite6,
    Check::LHAdultBlueTektite7,
    Check::LHAdultBlueTektite8,
    Check::LHAdultBlueTektite10,
    Check::LHAdultBlueTektite11,
    Check::LHAdultBlueTektite14,
    Check::LHAdultBlueTektite15,
    Check::LHAdultBlueTektite16,
    Check::LHAdultBlueTektite17,
    Check::LHAdultBlueTektite19,
    Check::LHAdultBlueTektite20,
    Check::LHAdultBlueTektite21,
    Check::LHAdultGuay1,
    Check::LHAdultGuay2,
    Check::LHChildBlueTektite1,
    Check::LHChildBlueTektite2,
    Check::LHChildBlueTektite3,
    Check::LHChildBlueTektite4,
    Check::LHChildBlueTektite5,
    Check::LHChildBlueTektite6,
    Check::LHChildBlueTektite7,
    Check::LHChildBlueTektite8,
    Check::LHChildBlueTektite9,
    Check::WaterTemple1FCompassRoomBlueTektite1,
    Check::WaterTemple1FCompassRoomBlueTektite2,
    Check::WaterTemple1FRiverBlueTektite1,
    Check::WaterTemple1FRiverBlueTektite3,
    Check::WaterTemple1FRiverBlueTektite5,
    Check::WaterTemple1FRiverBlueTektite6,
    Check::WaterTemple2FFountainRoomBlueTektite,
    Check::WaterTemple3FTektiteHallTektite1,
    Check::WaterTemple3FTektiteHallTektite2,
    Check::WaterTemple3FTektiteHallTektite3,
];

/// Whether the placement `hash` is one of [`CHECKS`], or counts as one.
pub fn holds(hash: u64) -> bool {
    let check = variants::check_of(hash);
    CHECKS.iter().any(|c| c.hash() == check)
}
