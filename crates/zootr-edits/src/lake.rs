//! Lake Hylia full for adult Link from the start (the `lake-refilled`
//! preset). Only the lake's own placements change: the quest stays where it
//! is, so Zora's Domain stays frozen until Morpha falls.

use oot_api::Placement;

use crate::known::{field, flag};

/// What Morpha's fall brings to the lake.
const FULL: [Placement; 3] = [
    Placement::LHFullWaterPlane1,
    Placement::LHFullWaterPlane2,
    Placement::LHRunningWaterfall,
];

/// What stands there until then, but for the ice over the tunnel to Zora's
/// Domain ([`TUNNEL`]): Link could dive in there and find no way out of a
/// frozen Domain.
const DRAINED: [Placement; 7] = [
    Placement::LHDrainedWaterPlane,
    Placement::LHDriedRiverbed,
    Placement::LHIceEnemyWall,
    Placement::LHIceMist,
    Placement::LHIceCameraMist,
    Placement::LHDryWaterfall,
    Placement::LHDryWaterfallMist,
];

/// The ice over the tunnel to Zora's Domain.
const TUNNEL: [Placement; 2] = [Placement::LHIce, Placement::LHIceGround];

/// The full lake's pieces are there, and the drained one's aren't.
pub fn refilled() -> Vec<String> {
    let full = FULL.iter().flat_map(|p| shown(p, true));
    full.chain(DRAINED.iter().flat_map(|p| shown(p, false)))
        .collect()
}

/// Whether `placed` is there with [`refilled`], none for one it leaves alone.
pub fn refills(placed: u64) -> Option<bool> {
    let among = |all: &[Placement]| all.iter().any(|p| p.hash() == placed);
    match (among(&FULL), among(&DRAINED)) {
        (true, _) => Some(true),
        (_, true) => Some(false),
        _ => None,
    }
}

/// The tunnel has no ice over it: for a Domain thawed before Morpha
/// ([`crate::thaw`]).
pub fn tunnel_open() -> Vec<String> {
    TUNNEL.iter().flat_map(|p| shown(p, false)).collect()
}

/// `p` shows for anyone but a child, or only for a child. The map is the
/// adult's alone, so that's always and never.
fn shown(p: &Placement, always: bool) -> [String; 2] {
    let presence = format!("{}.Presence", p.hash());
    [
        format!(
            "{presence}.{}={}",
            field::FLAG_NAME,
            flag::SEQUENCE_IS_CHILDHOOD
        ),
        format!("{presence}.{}={always}", field::IS_NEGATION),
    ]
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Arc;

    use ounce_formats::{Byml, Fields};

    use super::*;
    use crate::checks::{actors_mut, banc_files, hash_of, load_bancs, set_fields};

    /// Each gated placement's flag and whether it's negated.
    fn presence(root: &mut Byml) -> BTreeMap<u64, (String, bool)> {
        let gate = |actor: &Byml| {
            let presence = actor.look("Presence")?.as_map().ok()?;
            let flag = presence.text(field::FLAG_NAME)?;
            let negated = presence.flag(field::IS_NEGATION)?;
            Some((flag.to_string(), negated))
        };
        let actors = actors_mut(root).unwrap().iter();
        actors
            .filter_map(|a| Some((hash_of(a)?, gate(a)?)))
            .collect()
    }

    #[test]
    fn only_the_adult_lake_s_own_pieces_change() {
        changes(&refilled(), &FULL, &DRAINED);
        changes(&tunnel_open(), &[], &TUNNEL);
    }

    /// `edits` keep just `shows` there for good and take just `goes` away, in the
    /// adult's map alone.
    fn changes(edits: &[String], shows: &[Placement], goes: &[Placement]) {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let field = banc_files(&romfs).unwrap();
        let field = field.into_iter().filter(|f| f.contains("/HyruleField_"));
        let (mut full, mut drained) = (Vec::new(), Vec::new());
        for (rel, doc) in load_bancs(&romfs, field.collect()) {
            let mut root = Arc::unwrap_or_clone(doc.unwrap()).root;
            let before = presence(&mut root);
            let changed = set_fields(&mut root, edits).unwrap();
            assert!(changed.is_empty() || rel.contains("_Adult_"), "{rel}");
            let after = presence(&mut root);
            assert_eq!(before.len(), after.len(), "{rel}");
            for (hash, (flag, negated)) in after {
                let (was, was_negated) = &before[&hash];
                if (was, was_negated) == (&flag, &negated) {
                    continue;
                }
                assert_eq!(flag, flag::SEQUENCE_IS_CHILDHOOD.get());
                assert_ne!(negated, *was_negated, "{hash} waited on {was}");
                match negated {
                    true => full.push(hash),
                    false => drained.push(hash),
                }
            }
        }
        let sorted = |ps: &[Placement]| {
            let mut hashes: Vec<u64> = ps.iter().map(|p| p.hash()).collect();
            hashes.sort();
            hashes
        };
        full.sort();
        drained.sort();
        assert_eq!(full, sorted(shows));
        assert_eq!(drained, sorted(goes));
    }
}
