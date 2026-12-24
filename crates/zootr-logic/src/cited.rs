//! The parts of a derived link's `why` that cite a placement in its way:
//! derive writes them here and the bypass audit reads them here.

use std::fmt::Write as _;

use crate::lang::FLAG;

/// After a placement that stands inside the room crossed from.
pub const ACROSS: &str = " on the way across the room";
/// Between a [`shut`] or [`still`] thing and the flag it waits on.
const UNTIL: &str = " until flag ";

/// Adds to `why` that the placement asks `need`, a rule.
pub fn asks(why: &mut String, name: &str, hash: u64, across: &str, need: &str) {
    let _ = write!(why, "; {name} {hash}{across}: {need}");
}

/// A shutter standing shut, as [`waits`] takes it.
pub fn shut(name: &str, hash: u64, across: &str) -> String {
    format!("{name} {hash}{across} shut")
}

/// A moving floor standing still, as [`waits`] takes it.
pub fn still(hash: u64) -> String {
    format!("moving floor {hash} still")
}

/// Adds to `why` that `what` waits on `flag`.
pub fn waits(why: &mut String, what: &str, flag: u32) {
    let _ = write!(why, "; {what}{UNTIL}#{flag:08x}");
}

/// A placement a `why` cites, and what it asks beyond movement.
#[derive(Debug, PartialEq)]
pub struct Cite {
    pub hash: u64,
    pub name: String,
    /// A rule: `smash`, `flag:#67b834a5`.
    pub need: String,
}

/// What a `why` cites, part by part: `Wall Crack 4510904998256755578:
/// smash`, `Switch Shutter A 06 18414161731649864422 shut until flag
/// #67b834a5`. A door, a swim, a hookshot target and a bean plant ask
/// nothing of their own, so cite nothing.
pub fn cites(why: &str) -> Vec<Cite> {
    why.split("; ").filter_map(cite).collect()
}

fn cite(part: &str) -> Option<Cite> {
    let (head, need) = match part.split_once(": ") {
        // `blue-fire, or gone once beat:morpha`: the rule is the first clause.
        Some((head, need)) => (head, need.split(", ").next()?.trim().to_owned()),
        None => {
            let (head, flag) = part.split_once(UNTIL)?;
            let head = (head.strip_suffix(" shut")).or_else(|| head.strip_suffix(" still"))?;
            (head, format!("{FLAG}{}", flag.trim()))
        }
    };
    let head = head.strip_suffix(ACROSS).unwrap_or(head);
    let (name, hash) = head.rsplit_once(' ')?;
    // A placement's hash, never a count or a distance.
    let hash = hash.parse().ok().filter(|_| hash.len() >= 6)?;
    (!name.is_empty() && !need.is_empty()).then(|| Cite {
        hash,
        name: name.to_owned(),
        need,
    })
}

#[cfg(test)]
mod tests {
    use oot_api::{Check, Placement};

    use super::*;

    fn hashes(why: &str) -> Vec<(u64, String)> {
        cites(why).into_iter().map(|c| (c.hash, c.need)).collect()
    }

    fn want(cites: &[(u64, &str)]) -> Vec<(u64, String)> {
        cites.iter().map(|&(h, n)| (h, n.to_owned())).collect()
    }

    #[test]
    fn a_why_cites_each_placement_that_asks_something() {
        let why = "walk, 12 edges; Fake Shutter A 01 15713307316211495812 shut until \
                   flag #67b834a5; Fake Rock A 01 5968807343188866308 on the way across \
                   the room: break-rock; Fake Ice 123456789: blue-fire, or gone once \
                   beat:morpha";
        assert_eq!(
            hashes(why),
            want(&[
                (
                    Placement::DodongosCavernTorchRoomShutter1.hash(),
                    "flag:#67b834a5"
                ),
                (Check::GVNearTentChildRock2.hash(), "break-rock"),
                (123456789, "blue-fire"),
            ])
        );
        assert_eq!(cites(why)[0].name, "Fake Shutter A 01");
    }

    #[test]
    fn doors_swims_targets_and_gaps_cite_nothing() {
        for why in [
            "door 2293725469462648563, 15288679770191528000",
            "swim 4365440801167259198",
            "hookshot to target 3088901414765214823 from 6.4 to 9.3 m, within its reach (10 m)",
            "level gap 0.8 to 2.5 m: within a running jump (2.7 m)",
            "bean plant 4300442340330768010 grows from soil 10857724324414230743",
        ] {
            assert_eq!(hashes(why), want(&[]), "{why}");
        }
    }

    #[test]
    fn an_or_with_a_reason_keeps_its_rule() {
        let why = "walk, 3 edges; Fake Wall 4510904998256755578: smash or goron-bracelet, \
                   a bomb flower in reach";
        assert_eq!(
            hashes(why),
            want(&[(
                Placement::DodongosCavernBladeRoomWallCrack.hash(),
                "smash or goron-bracelet"
            )])
        );
    }

    #[test]
    fn what_is_written_is_read_back() {
        let mut why = "walk".to_owned();
        asks(&mut why, "Fake Rock", 123456, ACROSS, "break-rock");
        waits(&mut why, &shut("Fake Shutter", 234567, ""), 0x67b8);
        waits(&mut why, &shut("Fake Gate", 345678, ACROSS), 1);
        waits(&mut why, &still(456789), 2);
        assert_eq!(
            why,
            "walk; Fake Rock 123456 on the way across the room: break-rock; \
             Fake Shutter 234567 shut until flag #000067b8; \
             Fake Gate 345678 on the way across the room shut until flag #00000001; \
             moving floor 456789 still until flag #00000002"
        );
        let read: Vec<(String, u64, String)> = (cites(&why).into_iter())
            .map(|c| (c.name, c.hash, c.need))
            .collect();
        let want = [
            ("Fake Rock", 123456, "break-rock"),
            ("Fake Shutter", 234567, "flag:#000067b8"),
            ("Fake Gate", 345678, "flag:#00000001"),
            ("moving floor", 456789, "flag:#00000002"),
        ];
        assert_eq!(
            read,
            want.map(|(n, h, need)| (n.to_owned(), h, need.to_owned()))
        );
    }
}
