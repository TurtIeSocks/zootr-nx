//! The Bool of a grotto Link reaches with no map change, so no arrival
//! event can set it ([`super::reveal`]). Every hole of the game shares one
//! event and every leaf two, and the game asks for them by name, so a copy
//! per grotto would lose what it does while they play. Instead an anchor
//! stands where each such grotto lands Link, named for its Bool and linked
//! from the hole or leaf leading there, and the event asks which one he's
//! at once it has warped him.

use anyhow::{Context, Result, ensure};
use ounce_formats::{Flowchart, Link};
use ounce_romfs::Romfs;

use super::{Entrances, Role, Table, grottos, reveal};
use crate::flows::{self, Model, Rewrites, string};
use crate::known::{ActorName, EntryName, Name, actor, entry, field, flow};

const WARP: (&ActorName, &EntryName) = (
    actor::PLAYER_EVENT,
    entry::EVENT_PLAYER_WARP_TO_STARTER_LINK_ANCHOR,
);

/// Asks whether Link is near an anchor.
const NEAR: (&ActorName, &EntryName) = (
    actor::GAME_SYSTEM_ACTOR,
    entry::EVENT_QUERY_IS_DISTANCE_BETWEEN_ACTORS_CLOSE,
);

/// How near a mark Link stands once warped to it, at most, in m: a hole
/// lets him go 3 m over its room's floor. Marks stand 14 m apart and more.
const REACH: f32 = 6.0;

/// Those of `flags`, a seed's Bools, the holes set, then the leaves'. A leaf
/// has one only decoupled: coupled, its hole's tells of both.
fn seen(table: &Table, entrances: &Entrances, flags: &[String]) -> Result<[Vec<String>; 2]> {
    let (mut holes, mut leaves) = (Vec::new(), Vec::new());
    for way in grottos::ways() {
        if let Some((target, to)) = grottos::within(table, entrances, way)? {
            let list = match to {
                Role::Into(_) => &mut holes,
                Role::OutOf(_) => &mut leaves,
            };
            list.extend(Some(reveal::flag_of(table, target)).filter(|f| flags.contains(f)));
        }
    }
    Ok([holes, leaves])
}

/// Has the grotto events set the Bool, one of `flags`, of each grotto
/// `entrances` keeps in its map.
pub fn flows(
    romfs: &Romfs,
    rewrites: &mut Rewrites,
    table: &Table,
    entrances: &Entrances,
    flags: &[String],
) -> Result<()> {
    let [holes, leaves] = seen(table, entrances, flags)?;
    if holes.is_empty() && leaves.is_empty() {
        return Ok(());
    }
    flows::edit(romfs, rewrites, flow::GIMMICK_FLOW_COMMON.get(), |flow| {
        after_warps(flow, field::HIDING_HOLE_HOLE_ENTRANCE, &holes)?;
        after_warps(flow, field::HIDING_HOLE_HOLE_EXIT, &leaves)
    })
}

/// Asks for each mark of `marks` after every warp to an anchor named `to`.
fn after_warps(flow: &mut Flowchart, to: &Name, marks: &[String]) -> Result<()> {
    let warps: Vec<u16> = (flows::events(flow, WARP).into_iter())
        .filter(|(_, p)| flows::param(p, field::INSTANCE_NAME.get()) == Some(to.get()))
        .map(|(e, _)| e)
        .collect();
    ensure!(!warps.is_empty(), "{} never warps to {to}", flow.name);
    let near = Model::first(flow, NEAR)?;
    for warp in warps {
        let next = flow.next(warp).context("a grotto's warp ends its event")?;
        let first = marks.iter().rev().try_fold(next, |no, mark| {
            let set = flows::set_true(flow, mark, Some(next))?;
            let sets = [
                (field::INSTANCE_NAME_B, string(mark)),
                (
                    field::CHECK_DISTANCE,
                    ounce_formats::Value::Float(vec![REACH]),
                ),
            ];
            near.ask(flow, sets, set, no)
        })?;
        flow.link(Link::Next(warp), Some(first))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::{
        GYAML, TRANSLATE, actors, banc_files, hash_of, load_banc, str_field, vec3,
    };
    use crate::entrances::Shuffle;
    use crate::flows::SET_BOOL;
    use crate::rng::Rng;
    use ounce_formats::Byml;
    use ounce_formats::vec3::dist;
    use std::collections::{BTreeMap, HashMap};

    /// A roll of the grottos, and the Bools its seed has.
    fn rolled(
        table: &Table,
        decoupled: bool,
        pins: &[&str],
        seed: u64,
    ) -> (Entrances, Vec<String>) {
        let shuffle = Shuffle {
            grottos: true,
            decoupled,
            ..Default::default()
        };
        let pins: Vec<String> = pins.iter().map(|p| p.to_string()).collect();
        let entrances = Entrances::roll(table, shuffle, &pins, &mut Rng::new(seed)).unwrap();
        (
            entrances,
            reveal::flags(table, &shuffle.listed(table).unwrap()),
        )
    }

    /// Kakariko's two grottos swapped, their leaves too, and the other maps'
    /// as they roll.
    fn swapped(table: &Table) -> (Entrances, Vec<String>) {
        let [open, house] = ["open-grotto", "skulltula-house-grotto"];
        let pins: Vec<String> = grottos::ways()
            .map(|way| table.exit(table.grotto(way).unwrap()))
            .filter_map(|e| {
                let other = match e.id.contains(open) {
                    true => e.id.replace(open, house),
                    false => e.id.replace(house, open),
                };
                (e.id.contains("kakariko-village") && other != e.id)
                    .then(|| format!("{}={other}", e.id))
            })
            .collect();
        assert_eq!(pins.len(), 4, "{pins:?}");
        let pins: Vec<&str> = pins.iter().map(String::as_str).collect();
        rolled(table, true, &pins, 0)
    }

    #[test]
    fn each_warp_asks_for_every_mark_then_goes_on_as_before() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let (entrances, flags) = swapped(&table);
        let name = flow::GIMMICK_FLOW_COMMON.get();
        let before = flows::timeline(&romfs, name).unwrap();
        let mut rewrites = Rewrites::new();
        flows(&romfs, &mut rewrites, &table, &entrances, &flags).unwrap();
        let after = flows::current(&romfs, &rewrites, name).unwrap();
        let [holes, leaves] = seen(&table, &entrances, &flags).unwrap();
        assert!(holes.contains(&"Rando_Grotto_16_In_Seen".to_owned()));
        assert!(leaves.contains(&"Rando_Grotto_17_Out_Seen".to_owned()));
        let mut warps = 0;
        for (e, params) in flows::events(&before, WARP) {
            let to = flows::param(params, field::INSTANCE_NAME.get());
            let marks = match to {
                Some(n) if n == field::HIDING_HOLE_HOLE_ENTRANCE.get() => &holes,
                Some(n) if n == field::HIDING_HOLE_HOLE_EXIT.get() => &leaves,
                _ => {
                    assert_eq!(before.next(e), after.next(e), "{to:?} goes nowhere new");
                    continue;
                }
            };
            warps += 1;
            let (vanilla, mut at) = (before.next(e).unwrap(), after.next(e).unwrap());
            for mark in marks {
                let params = flows::params_of(&after.events[at as usize].kind).unwrap();
                let asked = flows::param(params, field::INSTANCE_NAME_B.get());
                assert_eq!(asked, Some(mark.as_str()));
                let set = after.case(at, 0).unwrap();
                assert!(flows::running(&after, SET_BOOL).contains(&set));
                let params = flows::params_of(&after.events[set as usize].kind).unwrap();
                let sets = flows::param(params, flows::GAME_DATA.get());
                assert_eq!(sets, Some(mark.as_str()));
                assert_eq!(after.next(set), Some(vanilla));
                at = after.case(at, 1).unwrap();
            }
            assert_eq!(at, vanilla);
        }
        // The hole's one event, and the leaf's two.
        assert_eq!(warps, 3);
    }

    #[test]
    fn every_mark_stands_where_its_grotto_lands_link_in_each_of_its_maps() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let (entrances, flags) = swapped(&table);
        let marks: Vec<String> = seen(&table, &entrances, &flags).unwrap().concat();
        let mut stood: BTreeMap<String, usize> = BTreeMap::new();
        for file in banc_files(&romfs).unwrap() {
            let mut doc = load_banc(&romfs, &file).unwrap();
            if !grottos::place(&file, &mut doc.root, &table, &entrances, &flags).unwrap() {
                continue;
            }
            // The map's anchors by name: where each stands, and its hash.
            let mut anchors: HashMap<&str, Vec<([f32; 3], u64)>> = HashMap::new();
            // What links to each hash.
            let mut from: HashMap<u64, Vec<&Byml>> = HashMap::new();
            for a in actors(&doc.root).unwrap() {
                if str_field(a, GYAML) == Some(actor::DESTINATION_ANCHOR.get())
                    && let (Some(name), Some(at)) = (str_field(a, "Name"), vec3(a, TRANSLATE))
                {
                    let hash = hash_of(a).unwrap();
                    anchors.entry(name).or_default().push((at, hash));
                }
                for to in crate::checks::linked(a) {
                    from.entry(to).or_default().push(a);
                }
            }
            let mine: Vec<_> = (marks.iter())
                .flat_map(|m| {
                    anchors
                        .get(m.as_str())
                        .into_iter()
                        .flatten()
                        .map(move |a| (m, a))
                })
                .collect();
            for (n, (mark, (at, hash))) in mine.iter().enumerate() {
                // Where Link lands, in the same spot, linked from the one
                // event actor that lands him there.
                let lands = match mark.contains("_In_") {
                    true => field::HIDING_HOLE_HOLE_ENTRANCE,
                    false => field::HIDING_HOLE_HOLE_EXIT,
                };
                let landing = (anchors[lands.get()].iter()).find(|(l, _)| dist(*l, *at) < 0.01);
                let (_, landing) = landing.unwrap_or_else(|| panic!("{mark} in {file}"));
                let [event] = from[hash][..] else {
                    panic!("{mark} in {file}: {} links", from[hash].len());
                };
                let mut links = crate::checks::linked(event);
                assert!(links.any(|to| to == *landing), "{mark} in {file}");
                // No other mark is near enough to answer for it.
                for (other, (there, _)) in &mine[n + 1..] {
                    assert!(dist(*at, *there) > 2.0 * REACH, "{mark} by {other}");
                }
                *stood.entry(mark.to_string()).or_default() += 1;
            }
        }
        // A child map and an adult one at least.
        for mark in &marks {
            assert!(stood.get(mark).is_some_and(|&n| n >= 2), "{mark}");
        }
    }

    #[test]
    fn a_shuffled_grotto_is_seen_by_its_arrival_or_by_its_mark() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let mut kept = 0;
        for seed in 0..20 {
            let decoupled = seed % 2 == 0;
            let (entrances, flags) = rolled(&table, decoupled, &[], seed);
            let marks: Vec<String> = seen(&table, &entrances, &flags).unwrap().concat();
            for way in grottos::ways() {
                let exit = table.exit(table.grotto(way).unwrap());
                let target = table.index(entrances.target(&exit.id)).unwrap();
                let flag = reveal::flag_of(&table, target);
                let stays = grottos::within(&table, &entrances, way).unwrap().is_some();
                // Coupled, a leaf is no way of the tracker's and has no Bool.
                let told = decoupled || matches!(way, Role::Into(_));
                assert_eq!(flags.contains(&flag), told, "{}", exit.id);
                assert_eq!(marks.contains(&flag), stays && told, "{}", exit.id);
                kept += usize::from(stays);
            }
        }
        assert!(kept > 0, "no grotto stayed in its map");
    }
}
