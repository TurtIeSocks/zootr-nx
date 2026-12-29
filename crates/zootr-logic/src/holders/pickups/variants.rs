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
