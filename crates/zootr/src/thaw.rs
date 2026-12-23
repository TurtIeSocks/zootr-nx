//! Zora's Domain thawed for adult Link from the start (the
//! `zoras-domain-thawed` preset), with its river and its fountain.
//!
//! The game asks two things there: whether the Domain has its water
//! ([`WATER`]), true for a child or once the Water sage is done, and whether
//! that quest is done ([`SAGE`]). Here the Domain always has its water, and
//! all that asked the quest in those maps asks [`WATER`] instead. The quest
//! stays where it is, so Lake Hylia, its fishing pond and Kakariko's fire
//! wait for it as they did.

use anyhow::{Context, Result, ensure};
use ounce_formats::ainb::{Graph, Patch};
use ounce_formats::{Byml, BymlDoc, EventKind, Flowchart, murmur3};
use ounce_romfs::{ModBuilder, Romfs};

use crate::carpenters::valley::schedule;
use crate::checks::swap_strings;
use crate::flows::{self, Rewrites};
use crate::gamedata::{self, Op};
use crate::graphs::logic;
use crate::known::{Name, actor, field, flag, map};
use crate::settings::{Setting, Words};

const WATER: &Name = flag::ZORA_DOMAIN_EXIST_WATER;
const SAGE: &Name = flag::SAGE_OF_WATER_IS_COMPLETED_EXP;
/// Until this Navi remarks on the cold and the frozen Zoras. Only graphs ask.
const REMARKS: &Name = flag::SAGE_OF_WATER_IS_AFTER_STEP08_EXP;

/// Until the lake's scene has played, the thawing maps' fish, birds and
/// insects stay away. Only placements ask.
const LAKE_SCENE: &Name = flag::HAVE_PLAYED_EVENT_DM_LAKE_HRL_0020;

/// The adult's maps that thaw. The Domain's is two, frozen and thawed.
const MAPS: [&Name; 3] = [
    map::ZORA_DOMAIN_ADULT,
    map::ZORA_FOUNTAIN_ADULT,
    map::ZORA_RIVER_ADULT,
];
/// Their placements that ask for [`SAGE`] or [`LAKE_SCENE`].
const BANC_READS: usize = 171;

/// The maps whose weather asks for [`SAGE`].
const WEATHER: [&Name; 2] = [map::ZORA_FOUNTAIN_ADULT, map::ZORA_RIVER_ADULT];

/// The Zoras whose day asks for [`SAGE`].
const ZORAS: [&Name; 9] = [
    actor::NPC_ZORA_001_ADULT,
    actor::NPC_ZORA_002_ADULT,
    actor::NPC_ZORA_003_ADULT,
    actor::NPC_ZORA_004_ADULT,
    actor::NPC_ZORA_005_ADULT,
    actor::NPC_ZORA_006_ADULT,
    actor::NPC_ZORA_007_ADULT,
    actor::NPC_ZORA_008_ADULT,
    actor::NPC_ZORA_010_ADULT,
];

/// The Zoras whose talk does. The King's asks it too, but only over what's
/// shown to him, where he takes it either way.
const TALKS: [&Name; 2] = [actor::NPC_ZORA_010_ADULT, actor::NPC_ZORA_011_SHOP_ADULT];

/// The graphs that ask for [`SAGE`] or [`REMARKS`].
const GRAPHS: [&Name; 7] = [
    map::ZORA_DOMAIN_ADULT_COMMON_1185,
    map::ZORA_DOMAIN_ADULT_COMMON_3B0A,
    map::ZORA_DOMAIN_ADULT_COMMON_8AC9,
    map::ZORA_DOMAIN_ADULT_COMMON_F0E4,
    map::ZORA_FOUNTAIN_ADULT_PREFAB_C60B,
    map::ZORA_RIVER_ADULT_PREFAB_0AD7,
    map::ZORA_RIVER_ADULT_PREFAB_3667,
];

/// The Domain always has its water, and any adult gets its thawed map.
pub fn game_data(root: &mut Byml) -> Result<()> {
    let child = Op::Bool(murmur3(flag::SEQUENCE_IS_CHILDHOOD.as_bytes()));
    let adult = [child, Op::Not];
    let ever = [child, child, Op::Not, Op::Or];
    let thawed = flag::SEQUENCE_IS_ALTERNATIVE_ZORA_DOMAIN_ADULT;
    for (name, program) in [(WATER, &ever[..]), (thawed, &adult)] {
        let values = gamedata::program(root, name)?;
        let template = (values.iter())
            .filter_map(|v| v.as_array().ok())
            .find(|i| i.len() == 2)
            .with_context(|| format!("{name} reads nothing"))?
            .to_vec();
        *values = gamedata::instructions(&template, program)?;
    }
    Ok(())
}

/// `place`, a map or a `MAP/SPOT` a seed names itself (a new game's start, the
/// way back to it), in the thawed copy with the setting `on`. Only the game's
/// own exits swap the maps.
pub fn lands(on: &Words, place: String) -> String {
    let map = map::ZORA_DOMAIN_ADULT;
    let (at, spot) = place.split_at(place.find('/').unwrap_or(place.len()));
    match on.has(Setting::ZorasDomainThawed) && at == map.get() {
        true => format!("{}{spot}", map::ZORA_DOMAIN_ADULT_ALTERNATIVE),
        false => place,
    }
}

/// Points the placements of Banc file `rel` at [`WATER`] if it's one of
/// [`MAPS`]'. Returns how many.
pub fn banc(rel: &str, root: &mut Byml) -> Result<usize> {
    let file = rel.rsplit('/').next().unwrap_or(rel);
    if !MAPS.iter().any(|m| file.starts_with(&format!("{m}_"))) {
        return Ok(0);
    }
    let root = root.as_mut_map()?;
    Ok(swap_strings(root, SAGE, WATER) + swap_strings(root, LAKE_SCENE, WATER))
}

/// Fails unless [`banc`] swapped every read.
pub fn check_banc(n: usize) -> Result<()> {
    ensure!(n == BANC_READS, "{n} thawed Banc reads, not {BANC_READS}");
    Ok(())
}

/// Each of [`TALKS`] asks for [`WATER`].
pub fn flows(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    (TALKS.iter()).try_for_each(|name| flows::edit(romfs, rewrites, name, asks_for_water))
}

fn asks_for_water(flow: &mut Flowchart) -> Result<()> {
    let mut n = 0;
    for event in &mut flow.events {
        let EventKind::Switch { params, .. } = &mut event.kind else {
            continue;
        };
        if flows::param(params, field::GAME_DATA_NAME) == Some(SAGE.get()) {
            flows::set(params, field::GAME_DATA_NAME, flows::string(WATER.get()))?;
            n += 1;
        }
    }
    ensure!(n > 0, "nothing asks for {SAGE}");
    Ok(())
}

/// The maps' graphs, their weather and the Zoras' days ask for [`WATER`].
pub fn write(builder: &mut ModBuilder) -> Result<()> {
    for name in GRAPHS {
        let rel = logic(name);
        let new = reads_water(builder.read(&rel)?).with_context(|| rel.clone())?;
        builder.write(&rel, &new)?;
    }
    for rel in WEATHER.map(world).into_iter().chain(ZORAS.map(schedule)) {
        let mut doc = BymlDoc::parse(&builder.read(&rel)?)?;
        let n = swap_strings(doc.root.as_mut_map()?, SAGE, WATER);
        ensure!(n > 0, "{rel} doesn't ask for {SAGE}");
        builder.write(&rel, &doc.to_binary())?;
    }
    Ok(())
}

fn world(map: &Name) -> String {
    format!("WorldMgr/WorldParam/{map}.game__wm__WorldParam.bgyml")
}

/// `module` with every read of [`SAGE`] or [`REMARKS`] on [`WATER`].
fn reads_water(module: Vec<u8>) -> Result<Vec<u8>> {
    let key = field::GAME_DATA_NAME_BOOL_EXP.get();
    let reads: Vec<usize> = (0..)
        .zip(&Graph::parse(&module)?.nodes)
        .filter(|(_, n)| (n.str(key)).is_some_and(|s| [SAGE.get(), REMARKS.get()].contains(&s)))
        .map(|(i, _)| i)
        .collect();
    ensure!(!reads.is_empty(), "nothing reads {SAGE}");
    let mut patch = Patch::new(module)?;
    for node in reads {
        patch.set_str(node, key, WATER)?;
    }
    Ok(patch.into_bytes())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use std::sync::Arc;

    use ounce_formats::par_map;

    use oot_api::Check;

    use super::*;
    use crate::game::dev_dump;
    use crate::gamedata::GameData;
    use crate::rules::{Book, Ctx, Have};
    use crate::world::Era;

    #[test]
    fn every_adult_gets_the_thawed_domain_and_its_water() {
        let Some(romfs) = dev_dump() else { return };
        let mut gd = GameData::edited(&romfs, game_data).unwrap();
        let child = flag::SEQUENCE_IS_CHILDHOOD;
        gd.learn(child);
        let says = |name: &str| gd.expr(name).unwrap().unwrap();
        assert_eq!(says(WATER), format!("{child} || !{child}"));
        let thawed = flag::SEQUENCE_IS_ALTERNATIVE_ZORA_DOMAIN_ADULT;
        assert_eq!(says(thawed), format!("!{child}"));
        // The quest itself keeps its own answer.
        let vanilla = GameData::load(&romfs).unwrap();
        assert_eq!(gd.expr(SAGE).unwrap(), vanilla.expr(SAGE).unwrap());
    }

    #[test]
    fn a_start_in_the_domain_is_in_its_thawed_copy() {
        needs_names!();
        let on = Words::of([Setting::ZorasDomainThawed]);
        let (frozen, thawed) = (map::ZORA_DOMAIN_ADULT, map::ZORA_DOMAIN_ADULT_ALTERNATIVE);
        assert_eq!(lands(&on, frozen.to_string()), thawed.get());
        let spot = |m: &Name| format!("{m}/FakeSpot");
        assert_eq!(lands(&on, spot(frozen)), spot(thawed));
        assert_eq!(lands(&on, spot(thawed)), spot(thawed));
        let child = spot(map::ZORA_DOMAIN_CHILD);
        assert_eq!(lands(&on, child.clone()), child);
        assert_eq!(lands(&Words::default(), spot(frozen)), spot(frozen));
    }

    #[test]
    fn only_the_thawing_maps_change() {
        let Some(romfs) = dev_dump() else { return };
        let files = crate::checks::banc_files(&romfs).unwrap();
        let mut n = 0;
        for (rel, doc) in crate::checks::load_bancs(&romfs, files) {
            let mut root = Arc::unwrap_or_clone(doc.unwrap()).root;
            let swapped = banc(&rel, &mut root).unwrap();
            assert!(swapped == 0 || rel.contains("/Zora"), "{rel}");
            n += swapped;
        }
        check_banc(n).unwrap();
    }

    /// The lists hold every file of these maps and their Zoras that asks for
    /// the quest, so nothing there stays frozen.
    #[test]
    fn every_reader_there_is_listed() {
        let Some(romfs) = dev_dump() else { return };
        let asking = |dir: &str, suffix: &str| -> BTreeSet<String> {
            let mut files = romfs.files(dir).unwrap();
            files.retain(|rel| rel.ends_with(suffix));
            let found = par_map(&files, |rel| {
                let data = romfs.read(rel).unwrap();
                let asks = [SAGE, REMARKS]
                    .iter()
                    .any(|n| data.windows(n.len()).any(|w| w == n.as_bytes()));
                (rel.contains("Zora") && asks).then(|| rel.clone())
            });
            found.into_iter().flatten().collect()
        };
        assert_eq!(
            asking("Logic", ".logic.module.ainb"),
            GRAPHS.iter().map(|n| logic(n)).collect()
        );
        assert_eq!(
            asking("WorldMgr/WorldParam", ".bgyml"),
            WEATHER.map(world).into()
        );
        let days = "Component/AIScheduleParam";
        assert_eq!(asking(days, ".bgyml"), ZORAS.map(schedule).into());
    }

    #[test]
    fn the_files_and_talks_ask_for_the_water() {
        let Some(romfs) = dev_dump() else { return };
        let dir = scratch::dir("zootr-thaw");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        write(&mut builder).unwrap();
        // The graphs, the weather, the Zoras' days and the size table.
        let files = GRAPHS.len() + WEATHER.len() + ZORAS.len() + 1;
        assert_eq!(builder.finish().unwrap().len(), files);
        std::fs::remove_dir_all(dir).unwrap();
        let mut rewrites = Rewrites::new();
        flows(&romfs, &mut rewrites).unwrap();
        for name in TALKS {
            let flow = flows::current(&romfs, &rewrites, name).unwrap();
            let strings = flows::strings(&flow);
            assert!(strings.contains(&WATER.get()) && !strings.contains(&SAGE.get()));
        }
    }

    /// The setting stands in for Morpha where only the Domain's ice was in
    /// the way.
    #[test]
    fn the_thaw_melts_king_zora_and_opens_the_shop() {
        needs_names!();
        let book = Book::load().unwrap();
        let gets = |on: &[Setting], check: Check| {
            let ctx = Ctx {
                on: Words::of(on.iter().copied()),
                ..Ctx::for_checks()
            };
            let needs = &book.check(check.hash()).unwrap().needs;
            book.need(needs, &ctx)
                .unwrap()
                .met(&Have::default(), Era::Adult)
        };
        for check in [Check::ZDKingZoraThawed, Check::ZDShopItem1] {
            assert!(!gets(&[], check), "{check:?} waits for Morpha");
            assert!(gets(&[Setting::ZorasDomainThawed], check), "{check:?}");
            assert!(
                !gets(&[Setting::LakeRefilled], check),
                "{check:?}, the lake alone"
            );
        }
    }
}
