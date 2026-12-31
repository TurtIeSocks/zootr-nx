//! The spots the child and the adult each have a copy of, as
//! `shared-spots.tsv` lists them: the child's check, then the copy that
//! counts as it. Names and settings are read where there's no dump, so the
//! list is committed, and [`rows`] works it out again from the game's maps.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use anyhow::{Context, Result};
use oot_api::{Check, Holds};
use ounce_romfs::Romfs;

use crate::checks::{TRANSLATE, actors, area_of, each_banc, hash_of, vec3};
use crate::holders::pickups::{self, Kind, foes, seats, variants};
use crate::holders::{fairies, fish, signs};
use crate::known::{actor, area, map};
use crate::world::{Era, node_of};
use crate::{check_names, gates, placed};

/// The list, in the logic data folder.
pub const FILE: &str = "shared-spots.tsv";
const TEXT: &str = include_str!("../../../data/shared-spots.tsv");
const HEADER: &str = "check\tcopy";

/// How far apart two placements can be, in metres, and still share a spot:
/// one of burned Kakariko's beehives is 0.152 m off the child's.
const SAME_SPOT: f32 = 0.16;

/// The same for two enemies, which leave their spots anyway.
const SAME_POST: f32 = 1.0;

/// The kinds of pickup both ages have copies of.
const KINDS: [&Kind; 15] = [
    &pickups::POTS,
    &pickups::FLYING_POTS,
    &pickups::CRATES,
    &pickups::ROCKS,
    &pickups::BOULDERS,
    &pickups::RED_BOULDERS,
    &pickups::SILVER_ROCKS,
    &pickups::GRASS,
    &pickups::TALL_GRASS,
    &pickups::FIELD_GRASS,
    &pickups::BUSHES,
    &pickups::TREES,
    &pickups::HIVES,
    &pickups::BUTTERFLIES,
    &pickups::LOOSE,
];

/// Copies their own age never gets, whatever the settings: each is
/// `impossible` for good, so it keeps its own item and the other age's
/// stays a check alone. One a Both Ages setting brings back does fold.
const NEVER: [Check; 16] = [
    Check::GVNearBridgeChildRock,
    Check::GVNearTentChildRock1,
    Check::GVNearTentChildRock2,
    Check::GVNearTentChildRock3,
    Check::GVNearTentChildSign,
    Check::GVStormsGrottoChildPot1,
    Check::GVStormsGrottoChildPot2,
    Check::GVStormsGrottoChildPot3,
    Check::GVStormsGrottoChildPot4,
    Check::HFTektiteGrottoChildCrate1,
    Check::HFTektiteGrottoChildCrate2,
    Check::HFTektiteGrottoChildCrate3,
    Check::KFAdultBoulderMazeLedgeBush1,
    Check::KFAdultBoulderMazeLedgeBush2,
    Check::KFAdultBoulderMazeSign,
    Check::LHIslandChildSign,
];

/// Each copy the list has, and its main check.
pub(super) fn pairs() -> impl Iterator<Item = (u64, u64)> {
    let by_name: HashMap<&str, u64> = (check_names::all().iter())
        .map(|(hash, name)| (name.as_str(), *hash))
        .collect();
    // The tests read every row, so this never fails in a build.
    let hash = move |name: &str| by_name.get(name).copied().expect("a check the list names");
    TEXT.lines().skip(1).map(move |row| {
        let (main, copy) = row.split_once('\t').expect("two names a row");
        (hash(copy), hash(main))
    })
}

/// A check one age alone has, at its place on one map.
struct Stand {
    hash: u64,
    /// Its kind, by number: a spot is shared within one.
    kind: usize,
    /// How far off its copy can be, in metres.
    apart: f32,
    area: String,
    map: String,
    pos: [f32; 3],
}

/// Every enemy that's a check, and its kind by number.
fn foes(romfs: &Romfs) -> Result<HashMap<u64, usize>> {
    let kinds: Vec<_> = foes::all().flat_map(|group| group.actors).collect();
    let number = |foe: &str| kinds.iter().position(|k| ***k == *foe);
    let mut found = HashMap::new();
    for group in foes::all() {
        let placed = group.checks(romfs)?;
        found.extend((placed.iter()).filter_map(|c| Some((c.hash, number(&c.holder)?))));
    }
    Ok(found)
}

/// Every check one age alone has, the child's then the adult's.
fn stands(romfs: &Romfs) -> Result<[Vec<Stand>; 2]> {
    let mut kinds: HashMap<u64, usize> = HashMap::new();
    for (n, kind) in KINDS.iter().enumerate() {
        kinds.extend(kind.checks(romfs)?.iter().map(|c| (c.hash, n)));
    }
    let n = KINDS.len();
    kinds.extend(signs::find(romfs)?.iter().map(|s| (s.hash, n)));
    kinds.extend(fairies::find(romfs)?.iter().map(|f| (f.hash, n + 1)));
    kinds.extend(fish::find(romfs)?.iter().map(|f| (f.hash, n + 2)));
    let foes = foes(romfs)?;
    kinds.extend(foes.iter().map(|(hash, k)| (*hash, n + 3 + k)));
    let linked: HashSet<u64> = variants::LINKED.iter().map(|(c, _)| c.hash()).collect();
    kinds.retain(|&hash, _| {
        !linked.contains(&hash)
            && !variants::excluded(hash)
            && !seats::OVER_GROTTOS.holds(hash)
            && !NEVER.holds(hash)
    });

    // The Spirit Temple's lobby is one map with a pot for each age.
    let lobby = placed::static_file(area::SPIRIT_TEMPLE, map::SPIRIT_TEMPLE);
    let lobby = gates::creation_ages(romfs, &lobby, actor::OBJ_POT_A_05)?;
    let files = pickups::story_files(romfs)?;
    let found = each_banc(romfs, &files, |file, doc| {
        let (map, eras) = node_of(file);
        let mut out = Vec::new();
        for a in actors(&doc.root)? {
            let Some((hash, &kind)) = hash_of(a).and_then(|h| Some((h, kinds.get(&h)?))) else {
                continue;
            };
            let eras = lobby.get(&hash).map_or(eras.clone(), |era| vec![*era]);
            out.push((
                eras,
                Stand {
                    hash,
                    kind,
                    apart: match foes.contains_key(&hash) {
                        true => SAME_POST,
                        false => SAME_SPOT,
                    },
                    area: area_of(file).to_owned(),
                    map: map.to_string(),
                    pos: vec3(a, TRANSLATE).with_context(|| format!("{hash} stands nowhere"))?,
                },
            ));
        }
        Ok(out)
    })?;
    let found: Vec<_> = found.into_iter().flatten().collect();
    let mut eras: HashMap<u64, BTreeSet<Era>> = HashMap::new();
    for (at, stand) in &found {
        eras.entry(stand.hash).or_default().extend(at);
    }
    let mut out = [Vec::new(), Vec::new()];
    for (_, stand) in found {
        match (eras[&stand.hash].iter().collect::<Vec<_>>()).as_slice() {
            [Era::Child] => out[0].push(stand),
            [Era::Adult] => out[1].push(stand),
            _ => {}
        }
    }
    Ok(out)
}

/// Each copy and its main check: of one kind, at most [`Stand::apart`],
/// one the child's and one the adult's. On each of the adult's maps the
/// nearest go together first, one to one, so neighbours never share one.
pub fn found(romfs: &Romfs) -> Result<BTreeMap<u64, u64>> {
    let [child, adult] = stands(romfs)?;
    let mut near = Vec::new();
    for a in &adult {
        for c in child
            .iter()
            .filter(|c| (c.kind, &c.area) == (a.kind, &a.area))
        {
            let apart = (0..3).map(|i| (a.pos[i] - c.pos[i]).powi(2)).sum::<f32>();
            if apart.sqrt() <= a.apart {
                near.push((apart, c.hash, a.hash, a.map.as_str()));
            }
        }
    }
    near.sort_by(|a, b| {
        a.0.total_cmp(&b.0)
            .then((a.1, a.2, a.3).cmp(&(b.1, b.2, b.3)))
    });
    let mut taken = HashSet::new();
    let mut out: BTreeMap<u64, u64> = BTreeMap::new();
    for (_, main, copy, map) in near {
        if out.get(&copy).is_none_or(|m| *m == main) && taken.insert((main, map)) {
            out.insert(copy, main);
        }
    }
    Ok(out)
}

/// The list as [`FILE`] writes it.
pub fn text(romfs: &Romfs) -> Result<String> {
    let name = |hash: u64| check_names::of(hash).with_context(|| format!("{hash} has no name"));
    let mut rows = BTreeSet::new();
    for (copy, main) in found(romfs)? {
        rows.insert(format!("{}\t{}\n", name(main)?, name(copy)?));
    }
    Ok(format!(
        "{HEADER}\n{}",
        rows.into_iter().collect::<String>()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;

    /// How many checks of each kind count as another.
    #[test]
    fn the_spots_of_each_kind_that_fold() {
        let Some(romfs) = dev_dump() else { return };
        // Every enemy counts together.
        let mut count = [0; KINDS.len() + 4];
        let kinds: HashMap<u64, usize> = (stands(&romfs).unwrap().iter().flatten())
            .map(|s| (s.hash, s.kind))
            .collect();
        for (copy, main) in pairs() {
            assert_eq!(kinds[&copy], kinds[&main]);
            count[kinds[&copy].min(KINDS.len() + 3)] += 1;
        }
        // As `KINDS` lists them, then signs, fairies, fish and enemies.
        let fold = [
            51, 0, 1, 60, 0, 0, 21, 39, 4, 13, 71, 23, 13, 7, 7, 53, 88, 19, 43,
        ];
        assert_eq!(count, fold);
    }

    #[test]
    fn a_copy_never_got_is_impossible() {
        assert!(NEVER.iter().all(|c| crate::impossible::listed(c.hash())));
    }

    /// The lobby's eight pots, whose pairs the names don't show.
    #[test]
    fn the_spirit_lobby_s_pots_pair_by_spot() {
        let at = |n: u32| check_names::named(&format!("Spirit Temple 1F Lobby Pot {n}"));
        let list: HashMap<u64, u64> = pairs().collect();
        for (a, b) in [(1, 2), (3, 4), (5, 6), (8, 7)] {
            let (a, b) = (at(a).unwrap(), at(b).unwrap());
            assert!(list.get(&a) == Some(&b) || list.get(&b) == Some(&a));
        }
    }
}
