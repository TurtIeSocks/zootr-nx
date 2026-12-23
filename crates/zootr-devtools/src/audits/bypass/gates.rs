//! The gates derived links cite: each placement a link's `why` names as
//! standing in its way, and what it asks (leak net spec, the bypass audit).

use std::collections::BTreeMap;

use zootr_logic::rules::Book;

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
            let (head, flag) = (part.split_once(" shut until flag "))
                .or_else(|| part.split_once(" still until flag "))?;
            (head, format!("flag:{}", flag.trim()))
        }
    };
    let head = head
        .strip_suffix(" on the way across the room")
        .unwrap_or(head);
    let (name, hash) = head.rsplit_once(' ')?;
    // A placement's hash, never a count or a distance.
    let hash = hash.parse().ok().filter(|_| hash.len() >= 6)?;
    (!name.is_empty() && !need.is_empty()).then(|| Cite {
        hash,
        name: name.to_owned(),
        need,
    })
}

/// A placement live links cite, by hash, in one scope.
#[derive(Debug)]
pub struct Gate {
    pub hash: u64,
    pub name: String,
    pub need: String,
    /// Its links, each by its room's index in the book's rooms and its own
    /// in the room's: those whose `why` cites it, and those that ask its
    /// flag.
    pub links: Vec<(usize, usize)>,
    /// Those whose `why` cites it, where it stands.
    pub cited: Vec<(usize, usize)>,
}

/// The gates of the book's rooms at `rooms`, by hash.
pub fn gates(book: &Book, rooms: &[usize]) -> BTreeMap<u64, Gate> {
    let mut out: BTreeMap<u64, Gate> = BTreeMap::new();
    for &r in rooms {
        for (l, link) in book.rooms[r].file.link.iter().enumerate() {
            for c in cites(&link.why) {
                let gate = out.entry(c.hash).or_insert_with(|| Gate {
                    hash: c.hash,
                    name: c.name,
                    need: c.need,
                    links: vec![],
                    cited: vec![],
                });
                if !gate.cited.contains(&(r, l)) {
                    gate.cited.push((r, l));
                    gate.links.push((r, l));
                }
            }
        }
    }
    // A link that asks a door's flag waits on that door, whatever its
    // `why` says: a hover over the shutters a playtest confirmed.
    for gate in out.values_mut().filter(|g| g.need.starts_with("flag:#")) {
        for &r in rooms {
            for (l, link) in book.rooms[r].file.link.iter().enumerate() {
                if link.needs.contains(&gate.need) && !gate.links.contains(&(r, l)) {
                    gate.links.push((r, l));
                }
            }
        }
    }
    out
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
}
