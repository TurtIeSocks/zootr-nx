//! The spots where a statue would shut the way (enemy souls spec). The list
//! goes by place, whatever enemy the seed puts there: a statue doesn't step
//! aside as an enemy does, so here Link walks through it.

use oot_api::{Check, Placement};

/// In the dungeons, as the floors measure (the suite's `narrow`): one as wide
/// as a Peahat would cut its room in two.
pub const MEASURED: [u64; 33] = [
    Check::BotWB1NearEntranceSkulltula.hash(),
    Check::BotWB1InvisibleChestRoomSkulltula.hash(),
    Check::BotWB1MainHallSkulltula2.hash(),
    Check::DodongosCavern2FBridgeFireKeese1.hash(),
    Check::DodongosCavern1FRightSideBabyDodongo3.hash(),
    Placement::FireTemple3FFlameMazeKeese1Again.hash(),
    Check::ForestTemple1FBlockPuzzleHallBlueBubble.hash(),
    Check::ForestTemple1FBeforeLowerStalfosBlueBubble.hash(),
    Check::ForestTemple1FFirstHallSkulltula.hash(),
    Check::ForestTemple2FBeforeBethGreenBubble2.hash(),
    Check::ForestTemple2FBeforeBethGreenBubble1.hash(),
    Check::Jabu1FTentacleHubTailpasaran1.hash(),
    Check::JabuB1MapRoomBari.hash(),
    Check::JabuB1MapRoomStinger2.hash(),
    Check::DekuTree3FUpperLobbySkulltula3.hash(),
    Check::DekuTreeB1LarvaRoomSkulltula.hash(),
    Check::DekuTree3FUpperLobbySkulltula2.hash(),
    Check::DekuTreeB1GSBasementGate.hash(),
    Check::ShadowTempleB2GuillotineHallSkulltula4.hash(),
    Check::ShadowTempleB2GuillotineHallSkulltula3.hash(),
    Check::ShadowTempleB2GuillotineHallSkulltula2.hash(),
    Check::ShadowTempleB2GuillotineHallSkulltula1.hash(),
    Check::ShadowTempleB3WindTunnelSkulltula.hash(),
    Check::ShadowTempleB3FreestandingKeyRoomFireKeese2.hash(),
    Check::SpiritTemple1FAdultClimbLikeLike.hash(),
    Check::SpiritTemple1FChildAnubis.hash(),
    Check::WaterTemple3FLobbyBlueTektite2.hash(),
    Check::WaterTemple3FLobbyBlueTektite1.hash(),
    Check::WaterTemple1FCompassRoomBlueTektite1.hash(),
    Check::WaterTemple1FCompassRoomBlueTektite2.hash(),
    Check::WaterTempleB1BelowCompassRoomShellBlade.hash(),
    Placement::WaterTemple1FNearBossKeyShellBladeAgain.hash(),
    Check::WaterTemple1FGSNearBossKeyChest.hash(),
];

/// Outside, by hand: the lanes and the steps of the Sacred Forest Meadow.
const BY_HAND: [u64; 7] = [
    Check::SFMAdultMoblin1.hash(),
    Check::SFMAdultMoblin2.hash(),
    Check::SFMAdultMoblin3.hash(),
    Check::SFMAdultMoblin4.hash(),
    Check::SFMAdultMoblin5.hash(),
    Check::SFMAdultClubMoblin.hash(),
    Placement::SFMAdultClubMoblinAgain.hash(),
];

/// Whether a statue put at `hash` would shut the way.
pub(super) fn at(hash: u64) -> bool {
    (MEASURED.iter().chain(&BY_HAND)).any(|&spot| spot == hash)
}
