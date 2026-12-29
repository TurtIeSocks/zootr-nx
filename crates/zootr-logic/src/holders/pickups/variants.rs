//! Physical variants of the same overworld reward and holders whose reward
//! would be permanently lost by ordinary play.

use anyhow::{Context, Result};
use oot_api::{Check, Holds, Placement};

use crate::checks::ItemCheck;

/// Alternate actor, then the actor whose check ID and vanilla item we keep.
#[rustfmt::skip]
pub const LINKED: &[(Placement, Check)] = &[
    (Placement::KFRockCircleAdultRock1, Check::KFRockCircleChildRock1),
    (Placement::KFRockCircleAdultRock3, Check::KFRockCircleChildRock3),
    (Placement::KFRockCircleAdultRock4, Check::KFRockCircleChildRock4),
    (Placement::KFRockCircleAdultRock6, Check::KFRockCircleChildRock6),
    (Placement::KFRockCircleAdultRock8, Check::KFRockCircleChildRock8),
    (Placement::KFRockCircleAdultRock10, Check::KFRockCircleChildRock10),
    (Placement::KFRockCircleAdultRock11, Check::KFRockCircleChildRock11),
    (Placement::KFRockCircleAdultRock13, Check::KFRockCircleChildRock13),
    (Placement::DMTAboveSignpostsLateRock2, Check::DMTAboveSignpostsRock2),
    (Placement::DMTAboveSignpostsLateRock3, Check::DMTAboveSignpostsRock3),
    (Placement::GCMiddleFloorAdultBoulder, Check::GCMiddleFloorChildBoulder),
    // Stands from when adult Talon goes back to his ranch, and Sign 2 till then.
    (Placement::HFNorthAdultLateSign2, Check::HFNorthAdultSign2),
    // One enemy the game places two or three times: beating any of them is its
    // check (maintainer, 2026-12-28).
    (Placement::ForestTemple1FFirstRoomWolfos1Again, Check::ForestTemple1FFirstRoomWolfos1),
    (Placement::ForestTemple1FFirstRoomWolfos2Again, Check::ForestTemple1FFirstRoomWolfos2),
    (Placement::GanonsCastleForestTrialWolfosAgain, Check::GanonsCastleForestTrialWolfos),
    (Placement::GanonsCastleSpiritTrialFalseSunFloormaster1Again, Check::GanonsCastleSpiritTrialFalseSunFloormaster1),
    (Placement::GanonsCastleSpiritTrialFalseSunFloormaster1Again2, Check::GanonsCastleSpiritTrialFalseSunFloormaster1),
    (Placement::GanonsCastleSpiritTrialFalseSunFloormaster2Again, Check::GanonsCastleSpiritTrialFalseSunFloormaster2),
    (Placement::GanonsCastleSpiritTrialFalseSunFloormaster2Again2, Check::GanonsCastleSpiritTrialFalseSunFloormaster2),
    (Placement::GanonsCastleSpiritTrialFalseSunFloormaster3Again, Check::GanonsCastleSpiritTrialFalseSunFloormaster3),
    (Placement::GanonsCastleSpiritTrialFalseSunFloormaster3Again2, Check::GanonsCastleSpiritTrialFalseSunFloormaster3),
    (Placement::GanonsCastleSpiritTrialFalseSunWallmasterAgain, Check::GanonsCastleSpiritTrialFalseSunWallmaster),
    (Placement::GanonsCastleSpiritTrialFalseSunWallmasterAgain2, Check::GanonsCastleSpiritTrialFalseSunWallmaster),
    (Placement::GerudoTrainingGroundBeforeHeavyBlockWhiteWolfos1Again, Check::GerudoTrainingGroundBeforeHeavyBlockWhiteWolfos1),
    (Placement::GerudoTrainingGroundBeforeHeavyBlockWhiteWolfos2Again, Check::GerudoTrainingGroundBeforeHeavyBlockWhiteWolfos2),
    (Placement::GerudoTrainingGroundBeforeHeavyBlockWolfos1Again, Check::GerudoTrainingGroundBeforeHeavyBlockWolfos1),
    (Placement::GerudoTrainingGroundBeforeHeavyBlockWolfos2Again, Check::GerudoTrainingGroundBeforeHeavyBlockWolfos2),
    (Placement::GerudoTrainingGroundStalfos1Again, Check::GerudoTrainingGroundStalfos1),
    (Placement::GerudoTrainingGroundStalfos2Again, Check::GerudoTrainingGroundStalfos2),
    // At one end of the hedge maze or the other, by the way Link comes in.
    (Placement::SFMAdultClubMoblinAgain, Check::SFMAdultClubMoblin),
    (Placement::SpiritTemple3FFourArmosRoomArmosAgain, Check::SpiritTemple3FFourArmosRoomArmos),
    (Placement::SpiritTemple3FFourArmosRoomArmosAgain2, Check::SpiritTemple3FFourArmosRoomArmos),
    (Placement::SFMChildMadScrub4Again, Check::SFMChildMadScrub4),
    (Placement::SFMChildMadScrub2Again, Check::SFMChildMadScrub2),
    (Placement::SFMChildMadScrub5Again, Check::SFMChildMadScrub5),
    (Placement::SFMChildMadScrub6Again, Check::SFMChildMadScrub6),
    (Placement::SFMChildMadScrub3Again, Check::SFMChildMadScrub3),
    (Placement::SFMChildMadScrub1Again, Check::SFMChildMadScrub1),
    (Placement::DMTChildRedTektite2Again, Check::DMTChildRedTektite2),
    (Placement::DMTChildRedTektite1Again, Check::DMTChildRedTektite1),
    (Placement::DMTChildRedTektite3Again, Check::DMTChildRedTektite3),
    (Placement::DMTChildRedTektite4Again, Check::DMTChildRedTektite4),
    (Placement::DMTAdultRedTektite2Again, Check::DMTAdultRedTektite2),
    (Placement::ZRChildBlueTektite1Again, Check::ZRChildBlueTektite1),
    (Placement::ZRChildBlueTektite2Again, Check::ZRChildBlueTektite2),
    (Placement::WaterTemple3FTektiteHallTektite2Again, Check::WaterTemple3FTektiteHallTektite2),
    (Placement::WaterTemple3FTektiteHallTektite3Again, Check::WaterTemple3FTektiteHallTektite3),
    (Placement::WaterTemple3FTektiteHallTektite1Again, Check::WaterTemple3FTektiteHallTektite1),
    (Placement::WaterTemple1FNearBossKeyShellBladeAgain, Check::WaterTemple1FNearBossKeyShellBlade),
    (Placement::WaterTemple1FBossKeyRoomBlueTektite1Again, Check::WaterTemple1FBossKeyRoomBlueTektite1),
    (Placement::BotWB1MainHallBigGreenBubbleAgain, Check::BotWB1MainHallBigGreenBubble),
    (Placement::WaterTemple2FFountainRoomBlueTektiteAgain, Check::WaterTemple2FFountainRoomBlueTektite),
    (Placement::WaterTemple2FFountainRoomBlueTektiteAgain2, Check::WaterTemple2FFountainRoomBlueTektite),
    (Placement::Jabu1FHoleRoomBiri2Again, Check::Jabu1FHoleRoomBiri2),
    (Placement::Jabu1FHoleRoomBiri1Again, Check::Jabu1FHoleRoomBiri1),
    // The lake's Tektites while it's dry, and those it has once it fills again.
    (Placement::LHAdultBlueTektite11Again, Check::LHAdultBlueTektite11),
    (Placement::LHAdultBlueTektite12Again, Check::LHAdultBlueTektite12),
    (Placement::LHAdultBlueTektite10Again, Check::LHAdultBlueTektite10),
    (Placement::LHAdultBlueTektite8Again, Check::LHAdultBlueTektite8),
    (Placement::LHAdultBlueTektite4Again, Check::LHAdultBlueTektite4),
    (Placement::LHAdultBlueTektite6Again, Check::LHAdultBlueTektite6),
    (Placement::LHAdultBlueTektite5Again, Check::LHAdultBlueTektite5),
    (Placement::LHAdultBlueTektite2Again, Check::LHAdultBlueTektite2),
    // Fire Keese come for the maze's two Keese once a Flare Dancer falls.
    (Placement::FireTemple3FFlameMazeKeese1Again, Check::FireTemple3FFlameMazeKeese1),
    (Placement::FireTemple3FFlameMazeKeese2Again, Check::FireTemple3FFlameMazeKeese2),
];

pub const EXCLUDED: &[Placement] = &[
    // These four child rocks never spawn. Their adult counterparts
    // disappear after Phantom Ganon and have no late replacement.
    Placement::KFRockCircleChildRock2,
    Placement::KFRockCircleChildRock5,
    Placement::KFRockCircleChildRock9,
    Placement::KFRockCircleChildRock12,
    Placement::KFRockCircleAdultRock2,
    Placement::KFRockCircleAdultRock5,
    Placement::KFRockCircleAdultRock9,
    Placement::KFRockCircleAdultRock12,
    // Killing the child Skullwalltula replaces the adult regular crate.
    Placement::HFMarshGrottoAdultCrate,
    // Escape pots are only reachable during the final sequence.
    Placement::GanonsCastleEscapePot1,
    Placement::GanonsCastleEscapePot2,
    Placement::GanonsCastleEscapePot3,
    Placement::GanonsCastleEscapePot4,
    Placement::GanonsCastleEscapePot5,
    Placement::GanonsCastleEscapePot6,
    Placement::GanonsCastleEscapePot7,
    Placement::GanonsCastleEscapePot8,
    Placement::GanonsCastleEscapePot9,
    // The arrow refill pot that takes Pot 1's spot once Pot 1 breaks while
    // Link has a quiver and no arrows. It's the game's own refill for a Link
    // who ran out, so it stays one (maintainer, 2026-12-26).
    Placement::ForestTempleUpperStalfosRefillPot,
    // The plain crate that stands where a Gold Skulltula's crate did, once
    // the spider is dead. Breaking the first crate and killing the spider
    // is one check, the Skulltula's (maintainer, 2026-12-27).
    Placement::DMCGSLateCrate,
    Placement::GCGSBoulderMazeLateCrate,
    Placement::LHGSLabLateCrate,
    Placement::MarketGSGuardHouseLateCrate,
];

/// Whether the placement `hash` is one of [`EXCLUDED`], no check of its
/// own.
pub fn excluded(hash: u64) -> bool {
    EXCLUDED.holds(hash)
}

/// Whether the placement `hash` counts as another's check.
pub fn alternate(hash: u64) -> bool {
    LINKED.iter().any(|(copy, _)| copy.hash() == hash)
}

/// Keep each copy for logic, at its own placement, with the same ID and
/// vanilla item. The original goes first so its name and file identify the check.
pub fn checks(mut pieces: Vec<ItemCheck>) -> Result<Vec<ItemCheck>> {
    let mut alternates = Vec::new();
    for &(alternate, main) in LINKED {
        let Some(index) = pieces.iter().position(|c| c.hash == alternate) else {
            continue;
        };
        let mut check = pieces.remove(index);
        let original = pieces
            .iter()
            .find(|c| c.hash == main)
            .with_context(|| format!("variant {alternate:?} needs check {main:?}"))?;
        check.copy = Some(check.hash);
        check.hash = main.hash();
        check.item.clone_from(&original.item);
        check.filler = original.filler;
        alternates.push(check);
    }
    pieces.extend(alternates);
    Ok(pieces)
}
