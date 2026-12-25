//! Physical variants of the same overworld reward and holders whose reward
//! would be permanently lost by ordinary play.

use std::collections::HashMap;

use anyhow::{Context, Result};
use oot_api::{Check, Holds, Placement};

use crate::checks::{Dropped, ItemCheck};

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
    // Link has a quiver and no arrows. It has no placement key, so the hook
    // counts it broken and ticks it on Pot 1's break (#1367).
    Placement::ForestTempleUpperStalfosRefillPot,
];

/// The check the placement `hash` counts as: its original's for a copy,
/// else its own.
pub fn canonical(hash: u64) -> u64 {
    LINKED
        .iter()
        .find_map(|&(alternate, main)| (hash == alternate).then_some(main.hash()))
        .unwrap_or(hash)
}

/// The copy that counts as the check `hash`, if it has one.
pub fn alternate_of(hash: u64) -> Option<u64> {
    LINKED
        .iter()
        .find_map(|&(alternate, main)| (hash == main).then_some(alternate.hash()))
}

/// Whether the placement `hash` is one of [`EXCLUDED`], no check of its
/// own.
pub fn excluded(hash: u64) -> bool {
    EXCLUDED.holds(hash)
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

/// Both placements give the dealt item. An unchanged original may
/// have been omitted from the seed's drop map.
pub fn drops(pieces: &[ItemCheck], drops: &HashMap<u64, Dropped>) -> HashMap<u64, Dropped> {
    let mut out = drops.clone();
    for &(alternate, main) in LINKED {
        if let Some(original) = pieces.iter().find(|c| c.hash == main) {
            let item = drops
                .get(&main.hash())
                .cloned()
                .unwrap_or_else(|| Dropped::from(original.item));
            out.insert(alternate.hash(), item);
        }
    }
    out
}
