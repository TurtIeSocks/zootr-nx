//! Physical variants of the same overworld reward and holders whose reward
//! would be permanently lost by ordinary play.

use std::collections::HashMap;

use anyhow::{Context, Result};
use oot_api::{Holds, Placement, placement};

use crate::checks::{Drop, ItemCheck};

/// Alternate actor, then the actor whose check ID and vanilla item we keep.
#[rustfmt::skip]
pub(crate) const LINKED: &[(Placement, Placement)] = &[
    (placement!(10656348214587939196), placement!(17186151219195818834)), // KF Rock Circle Adult Rock 1
    (placement!(5853846732169153879), placement!(13002777795600434992)), // KF Rock Circle Adult Rock 3
    (placement!(8931631613049749371), placement!(6429280567576879719)), // KF Rock Circle Adult Rock 4
    (placement!(13164882936498639212), placement!(16857565298886773615)), // KF Rock Circle Adult Rock 6
    (placement!(802407974539353270), placement!(7243630621233515413)), // KF Rock Circle Adult Rock 8
    (placement!(15388836867476865988), placement!(4182932136190668163)), // KF Rock Circle Adult Rock 10
    (placement!(2657789777104100407), placement!(8795160036094865435)), // KF Rock Circle Adult Rock 11
    (placement!(5675403228854574159), placement!(13321954940214063371)), // KF Rock Circle Adult Rock 13
    (placement!(6087670250388905572), placement!(11138816988756551783)), // DMT Above Signposts Rock 1
    (placement!(11074416093858939225), placement!(3302088556978088009)), // DMT Above Signposts Rock 4
    (placement!(8668774813841012997), placement!(8438942300162055419)), // GC Middle Floor Adult Boulder
];

pub(crate) const EXCLUDED: &[Placement] = &[
    // These four child rocks never spawn. Their adult counterparts
    // disappear after Phantom Ganon and have no late replacement.
    placement!(16780156705177292663), // KF Rock Circle Child Rock 2
    placement!(4164292104786619976),  // KF Rock Circle Child Rock 5
    placement!(12045642716728132811), // KF Rock Circle Child Rock 9
    placement!(13219695470225186387), // KF Rock Circle Child Rock 12
    placement!(13817169663978116369), // KF Rock Circle Adult Rock 2
    placement!(15732862253800965646), // KF Rock Circle Adult Rock 5
    placement!(4738397009648900238),  // KF Rock Circle Adult Rock 9
    placement!(5312950394209176374),  // KF Rock Circle Adult Rock 12
    // Killing the child Skullwalltula replaces the adult regular crate.
    placement!(14654205574115276454),
    // Escape pots are only reachable during the final sequence.
    placement!(13784984248963672668),
    placement!(7806434487081634021),
    placement!(15046736084248795685),
    placement!(2995876338500118652),
    placement!(7057323129962538362),
    placement!(5547511959614762973),
    placement!(10448158396041431760),
    placement!(1337254747199514230),
    placement!(16158747032522515754),
    // The arrow refill pot that takes Pot 1's spot once Pot 1 breaks while
    // Link has a quiver and no arrows. It has no placement key, so the hook
    // counts it broken and ticks it on Pot 1's break (#1367).
    placement!(18069611988256927347),
];

pub(crate) fn canonical(hash: u64) -> u64 {
    LINKED
        .iter()
        .find_map(|&(alternate, main)| (hash == alternate).then_some(main.hash))
        .unwrap_or(hash)
}

pub(super) fn alternate_of(hash: u64) -> Option<u64> {
    LINKED
        .iter()
        .find_map(|&(alternate, main)| (hash == main).then_some(alternate.hash))
}

pub(crate) fn excluded(hash: u64) -> bool {
    EXCLUDED.holds(hash)
}

/// Keep the real files for logic, with the same ID and vanilla item in
/// each. The original goes first so its name and file identify the check.
pub(crate) fn checks(mut pieces: Vec<ItemCheck>) -> Result<Vec<ItemCheck>> {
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
        check.hash = main.hash;
        check.item.clone_from(&original.item);
        alternates.push(check);
    }
    pieces.extend(alternates);
    Ok(pieces)
}

/// Both placements give the dealt item. An unchanged original may
/// have been omitted from the seed's drop map.
pub(crate) fn drops(pieces: &[ItemCheck], drops: &HashMap<u64, Drop>) -> HashMap<u64, Drop> {
    let mut out = drops.clone();
    for &(alternate, main) in LINKED {
        if let Some(original) = pieces.iter().find(|c| c.hash == main) {
            let item = drops
                .get(&main.hash)
                .cloned()
                .unwrap_or_else(|| Drop::from(original.item.clone()));
            out.insert(alternate.hash, item);
        }
    }
    out
}
