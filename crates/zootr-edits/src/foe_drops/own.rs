//! The enemies with a death graph of their own, in their own packs, where a
//! marked one's item lands on the floor as [`landing`] has it.
//!
//! A Poe beaten on foot turns its own drop off, since its lantern has one,
//! and so does a Deku Baba cut while it stands, which leaves a stick. A
//! marked one keeps its drop, and leaves no stick.
//!
//! The game loads one file for every actor that carries it, so the edit goes
//! in each one's pack and asks the enemy's name.

use anyhow::{Context, Result};
use ounce_formats::ainb::File;
use ounce_romfs::{ModBuilder, Romfs};
use roead::sarc::Sarc;

use crate::known::{ActorName, GLOBAL_AI, Name, actor, field};
use crate::marks::foes::PREFIX;
use crate::pickups::landing::{self, Donors, path};
use crate::pickups::shared;

/// Each death graph, and every actor whose pack carries it.
const GRAPHS: [(&Name, &[&ActorName]); 16] = [
    (
        field::BABY_DODONGO_ACTION_INTERRUPTDIE_MODULE,
        &[
            actor::ENEMY_BABY_DODONGO,
            actor::ENEMY_DUNGEON_BOSS_DODONGO_SPAWN_BABY_DODONGO,
        ],
    ),
    (
        field::DEKUBABA_ACTION_INTERRUPTDIE_MODULE,
        &[actor::ENEMY_DEKUBABA, actor::ENEMY_DEKUBABA_WITHERED],
    ),
    (
        field::DODONGO_ACTION_INTERRUPTDIE_MODULE,
        &[actor::ENEMY_DODONGO],
    ),
    (field::ENEMY_ANUBIS_ROOT, &[actor::ENEMY_ANUBIS]),
    (
        field::ENEMY_BUBBLE_BLUE_EVENT_ROOT,
        &[
            actor::ENEMY_BUBBLE_BLUE,
            actor::ENEMY_BUBBLE_GREEN_BIG,
            actor::ENEMY_BUBBLE_WHITE,
        ],
    ),
    (
        field::ENEMY_LEEVER_ACTION_ROOT,
        &[
            actor::ENEMY_LEEVER,
            actor::ENEMY_LEEVER_BIG,
            actor::ENEMY_LEEVER_FIXED,
        ],
    ),
    (
        field::ENEMY_LEEVER_FIXED_ACTION_ROOT,
        &[actor::ENEMY_LEEVER_FIXED],
    ),
    (
        field::ENEMY_MIDDLE_BOSS_BIG_OCTO_EVENT_ROOT,
        &[actor::ENEMY_MIDDLE_BOSS_BIG_OCTO],
    ),
    (
        field::ENEMY_MIDDLE_BOSS_DARK_LINK_EVENT_ROOT,
        &[actor::ENEMY_MIDDLE_BOSS_DARK_LINK],
    ),
    (
        field::ENEMY_MIDDLE_BOSS_POE_MEG_EVENT_ROOT,
        &[
            actor::DEMO_POE_MEG,
            actor::ENEMY_MIDDLE_BOSS_POE_MEG,
            actor::ENEMY_MIDDLE_BOSS_POE_MEG_DUMMY,
        ],
    ),
    (
        field::ENEMY_PEAHAT_LARVA_DIE_MODULE,
        &[
            actor::ENEMY_PEAHAT_LARVA,
            actor::ENEMY_PEAHAT_LARVA_INDEPENDENT,
        ],
    ),
    (field::ENEMY_SPIKE_ROOT, &[actor::ENEMY_SPIKE]),
    (
        field::ENEMY_STINGER_ACTION_INTERRUPTDIE_MODULE,
        &[actor::ENEMY_STINGER, actor::ENEMY_STINGER_UNDER_WATER],
    ),
    (
        field::ENEMY_TEKTITE_RED_EVENT_ROOT,
        &[actor::ENEMY_TEKTITE_BLUE, actor::ENEMY_TEKTITE_RED],
    ),
    (
        field::FREEZARD_ACTION_INTERRUPT_DIE_MODULE,
        &[actor::ENEMY_FREEZARD, actor::ENEMY_FREEZARD_FIXED],
    ),
    (
        field::POE_ACTION_INTERRUPTDIE_MODULE,
        &[
            actor::ENEMY_POE,
            actor::ENEMY_POE_BASE,
            actor::ENEMY_POE_FLAT,
            actor::ENEMY_POE_HYRULE,
            actor::ENEMY_POE_SHARP,
        ],
    ),
];

/// Edit the death graph of each of `kinds` that has one.
pub(super) fn write(romfs: &Romfs, builder: &mut ModBuilder, kinds: &[&ActorName]) -> Result<()> {
    let mut run = GRAPHS
        .iter()
        .filter(|(_, by)| by.iter().any(|a| kinds.contains(a)));
    let Some(first) = run.next() else {
        return Ok(());
    };
    let data = romfs.read(GLOBAL_AI)?;
    let pack = Sarc::new(&data)?;
    let dodongo = landing::dodongo(romfs)?;
    let dodongo = Sarc::new(&dodongo)?;
    let donors = Donors::new(&pack, &dodongo)?;
    for (graph, by) in std::iter::once(first).chain(run) {
        let packs: Vec<&str> = by.iter().map(|a| a.get()).collect();
        let path = path(graph);
        let edit = |old: &[u8]| donors.landed(&path, &kept(&pack, old)?);
        builder.edit_param(&packs, &path, edit)?;
    }
    Ok(())
}

/// `graph` with a marked enemy's drop left on, and no stick of its. Most
/// never turn it off, and stay as they are.
fn kept(pack: &Sarc, graph: &[u8]) -> Result<Vec<u8>> {
    let vanilla = File::parse(graph)?;
    let mut f = vanilla.clone();
    let Some(drop) = vanilla.find(field::ONE_SHOT_DROP_SET_DROP_VALID.get()) else {
        return Ok(graph.to_vec());
    };
    let (marked, _) = shared::starts_with(pack, &mut f, PREFIX)?;
    f.link(drop, field::IS_VALID.get(), marked, "Result")?;
    let stick = field::ONE_SHOT_ACTOR_HOLDER_TRY_CANCEL_SLEEP_ACTOR.get();
    if let Some(stick) = vanilla.find(stick) {
        let select = vanilla.find_bool_selector().context("no bool selector")?;
        let unless = f.copy_node(&vanilla, select)?;
        // The stick is one step of a sequence, which stops for good at a step
        // that does nothing.
        let skip = field::EXECUTE_GENERIC_SET_RESULT_SUCCESS.get();
        let skip = shared::copy(pack, &mut f, skip)?;
        f.link(unless, "Input", marked, "Result")?;
        f.set_child(unless, "True", skip)?;
        f.set_child(unless, "False", stick)?;
        let parent = (0..vanilla.graph()?.nodes.len()).find(|n| {
            let children = vanilla.children(*n).unwrap_or_default();
            children.iter().any(|(_, c)| *c as usize == stick)
        });
        f.repoint_child(parent.context("nothing drops the stick")?, stick, unless)?;
    }
    f.to_bytes()
}

#[cfg(test)]
mod tests {
    use ounce_formats::ainb::{Graph, check};
    use ounce_romfs::{files_with_suffix, pack_file, pack_of};

    use super::*;
    use crate::game::dev_dump;

    #[test]
    fn only_a_marked_enemys_drop_stays_on() {
        let Some(romfs) = dev_dump() else { return };
        let data = romfs.read(GLOBAL_AI).unwrap();
        let global = Sarc::new(&data).unwrap();
        let dodongo = landing::dodongo(&romfs).unwrap();
        let dodongo = Sarc::new(&dodongo).unwrap();
        let donors = Donors::new(&global, &dodongo).unwrap();
        for (graph, by) in GRAPHS {
            let own = romfs.read(&pack_file(by[0])).unwrap();
            let own = Sarc::new(&own).unwrap();
            let was = own.get_data(&path(graph)).unwrap();
            let bytes = kept(&global, was).unwrap();
            let landed = donors.landed(&path(graph), &bytes).unwrap();
            landing::tests::lands(&bytes, &landed, graph.get());
            let turns_off = [
                field::DEKUBABA_ACTION_INTERRUPTDIE_MODULE,
                field::POE_ACTION_INTERRUPTDIE_MODULE,
            ];
            assert_eq!(bytes != was, turns_off.contains(&graph), "{graph}");
            if bytes == was {
                continue;
            }
            check(&bytes).unwrap();
            let (f, g) = (File::parse(&bytes).unwrap(), Graph::parse(&bytes).unwrap());
            let at = |class: &Name| g.nodes.iter().position(|n| n.name == class.get());
            let asks = |n: usize, input: &str| {
                let from = &g.nodes[n].input(input).unwrap().sources;
                assert_eq!(g.nodes[from[0].node].str("Token"), Some(PREFIX), "{graph}");
            };
            let drop = at(field::ONE_SHOT_DROP_SET_DROP_VALID).unwrap();
            asks(drop, field::IS_VALID.get());
            let stick = at(field::ONE_SHOT_ACTOR_HOLDER_TRY_CANCEL_SLEEP_ACTOR);
            assert_eq!(stick.is_some(), by[0] == actor::ENEMY_DEKUBABA);
            let Some(stick) = stick else { continue };
            let parents: Vec<_> = (0..g.nodes.len())
                .flat_map(|n| f.children(n).unwrap().into_iter().map(move |c| (n, c)))
                .filter(|(_, (_, child))| *child as usize == stick)
                .collect();
            let [(unless, (plug, _))] = &parents[..] else {
                panic!("{parents:?}");
            };
            assert_eq!(plug, "False");
            asks(*unless, "Input");
            let skip = f.children(*unless).unwrap();
            let skip = skip.iter().find(|(plug, _)| plug == "True").unwrap().1 as usize;
            let done = field::EXECUTE_GENERIC_SET_RESULT_SUCCESS;
            assert_eq!(g.nodes[skip].name, done.get());
        }
    }

    /// The game keeps whichever of two packs' files loads first.
    #[test]
    fn every_pack_with_a_death_graph_is_edited() {
        let Some(romfs) = dev_dump() else { return };
        let folder = pack_file(actor::ENEMY_POE);
        let (folder, _) = folder.rsplit_once('/').unwrap();
        let mut found: [Vec<String>; GRAPHS.len()] = Default::default();
        for file in files_with_suffix(&romfs.root().join(folder), ".pack.zs").unwrap() {
            let name = file.file_name().unwrap().to_str().unwrap();
            if !name.starts_with("Enemy_") && !name.starts_with("Dm_") {
                continue;
            }
            let rel = format!("{folder}/{name}");
            let data = romfs.read(&rel).unwrap();
            let pack = Sarc::new(&data).unwrap();
            for ((graph, _), found) in GRAPHS.iter().zip(&mut found) {
                if pack.get_data(&path(graph)).is_some() {
                    found.push(pack_of(&rel).unwrap().to_owned());
                }
            }
        }
        for ((_, by), mut found) in GRAPHS.into_iter().zip(found) {
            found.sort();
            assert_eq!(found, by.iter().map(|a| a.get()).collect::<Vec<_>>());
        }
    }

    /// Every kind that's a check dies in an edited graph, but the two that
    /// walk the floor and drop there.
    #[test]
    fn every_kinds_item_lands_on_the_floor() {
        let Some(romfs) = dev_dump() else { return };
        let data = romfs.read(GLOBAL_AI).unwrap();
        let shared = Sarc::new(&data).unwrap();
        let mut rest: Vec<_> = shared.files().collect();
        // Every shared graph that leads to an edited one.
        let mut leads: Vec<String> = landing::graphs().into();
        for (graph, _) in GRAPHS {
            leads.push(path(graph));
        }
        let named = |data: &[u8], path: &str| {
            let name = path.trim_start_matches("AI/").trim_end_matches(".ainb");
            memchr::memmem::find(data, name.as_bytes()).is_some()
        };
        let mut next = 0;
        while let Some(lead) = leads.get(next).cloned() {
            next += 1;
            rest.retain(|file| {
                let found = named(file.data(), &lead);
                if found {
                    leads.push(file.name().unwrap().to_owned());
                }
                !found
            });
        }
        let mut stay: Vec<&ActorName> = Vec::new();
        for kind in crate::pickups::foes::all().flat_map(|k| k.actors) {
            let pack = romfs.read(&pack_file(kind.get())).unwrap();
            let pack = Sarc::new(&pack).unwrap();
            let lands = |f: roead::sarc::File| leads.iter().any(|l| named(f.data(), l));
            if !pack.files().any(lands) {
                stay.push(kind);
            }
        }
        let walks = [
            actor::ENEMY_AMOS,
            actor::ENEMY_AMOS_ALWAYS_RESPAWN,
            actor::ENEMY_FLOORMASTER,
            actor::ENEMY_FLOORMASTER_TRUTH,
        ];
        assert_eq!(stay, walks);
    }
}
