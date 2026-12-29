//! The spots where a statue would shut the way (enemy souls spec). The list
//! goes by place, whatever enemy the seed puts there: a statue doesn't step
//! aside as an enemy does, so here Link walks through it.

use oot_api::{Check, Placement};

/// In the dungeons, as the floors measure (the suite's `narrow`): one as wide
/// as a Peahat would cut its room in two.
pub const MEASURED: [u64; 33] = [
    Placement::WellRoom0Skulltula.hash(),
    Placement::WellRoom2Skulltula.hash(),
    Placement::WellRoom1Skulltula.hash(),
    Placement::DodongosCavernRoom1KeeseFire.hash(),
    Placement::DodongosCavernRoom2BabyDodongo.hash(),
    Placement::FireTempleRoom10KeeseFire.hash(),
    Placement::ForestTempleRoom5BubbleBlue.hash(),
    Placement::ForestTempleRoom3BubbleBlue.hash(),
    Placement::ForestTempleRoom1Skulltula.hash(),
    Placement::ForestTempleRoom20BubbleGreen1.hash(),
    Placement::ForestTempleRoom20BubbleGreen2.hash(),
    Placement::JabuJabuRoom7Tailpasaran.hash(),
    Placement::JabuJabuRoom14Bari.hash(),
    Placement::JabuJabuRoom14Stinger.hash(),
    Placement::DekuTreeRoom0Skulltula1.hash(),
    Placement::DekuTreeRoom8Skulltula.hash(),
    Placement::DekuTreeRoom0Skulltula2.hash(),
    Check::DekuTreeB1GSBasementGate.hash(),
    Placement::ShadowTempleRoom8Skulltula1.hash(),
    Placement::ShadowTempleRoom8Skulltula2.hash(),
    Placement::ShadowTempleRoom8Skulltula3.hash(),
    Placement::ShadowTempleRoom8Skulltula4.hash(),
    Placement::ShadowTempleRoom14Skulltula.hash(),
    Placement::ShadowTempleRoom13KeeseFire.hash(),
    Check::SpiritTemple1FAdultClimbLikeLike.hash(),
    Check::SpiritTemple1FChildAnubis.hash(),
    Placement::WaterTempleRoom0TektiteBlue1.hash(),
    Placement::WaterTempleRoom0TektiteBlue2.hash(),
    Placement::WaterTempleRoom3TektiteBlue1.hash(),
    Placement::WaterTempleRoom3TektiteBlue2.hash(),
    Placement::WaterTempleRoom3ShellBlade.hash(),
    Placement::WaterTempleRoom24ShellBlade.hash(),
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
