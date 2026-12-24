//! The fishing pond.
//!
//! Fast fishing: a pond fish that bites holds on long enough to set the
//! hook, tires at once and never gets loose: Ship's Fish Never Escape and
//! Instant Fishing, done in the fish's own param (`FishParam`), so the
//! patch never changes.
//! The param keeps its fight settings in maps nested under each situation
//! (`SituationParams`), so [`TUNE`] applies wherever its keys appear.

use anyhow::{Result, ensure};
use ounce_formats::{Byml, BymlDoc};
use ounce_romfs::ModBuilder;

use crate::known::{ActorName, actor, field};

/// Each pond fish's param, by whose it is, and every pack holding a copy:
/// each copy gets the edit, so it holds whichever pack loads first. The
/// loach's pack carries the bass's param too.
const PARAMS: [(&ActorName, &[&ActorName]); 2] = [
    (
        actor::ANIMAL_FISH_BASS,
        &[actor::ANIMAL_FISH_BASS, actor::ANIMAL_FISH_LOACH],
    ),
    (actor::ANIMAL_FISH_LOACH, &[actor::ANIMAL_FISH_LOACH]),
];

/// Each fight value fast fishing sets, wherever it appears in a param. The
/// bass's param has them all, the loach's some. Interest (how soon a fish
/// takes the lure) stays vanilla for now.
/// Frames are at 30 a second.
const TUNE: [(&str, f32); 19] = [
    // The bite: held for 20 s, so the hook is always set in time.
    ("BiteLureFrame", 600.0),
    ("BiteLureFrameBig", 600.0),
    ("BiteLureFrameRndMargin", 0.0),
    ("BiteLureFrameRndMarginBig", 0.0),
    // The fight: no stamina, so tired from the hook on, and for good. A
    // hooked fish starts with FirstStaminaTime (no less than
    // StaminaTimeMin) and fights while it's above 0. It only drains while
    // the rod is tilted the way the fish swims, which a fish out in the
    // middle of the pond never allowed: at 1 it fought forever.
    ("FirstStaminaTimeSmall", 0.0),
    ("FirstStaminaTimeBig", 0.0),
    ("StaminaTimeMin", 0.0),
    ("FirstOutOfStaminaFrameSmall", 36000.0),
    ("FirstOutOfStaminaFrameBig", 36000.0),
    ("OutOfStaminaTimeMax", 36000.0),
    // Never lost, however the rod is held: still, reeled alone, tilted
    // the wrong way (the game's own spelling) or not matched in time.
    ("MissFinishTimeNormal", 36000.0),
    ("MissFinishTimeSuccessDirStick", 36000.0),
    ("MissFinishTimeNotMoving", 36000.0),
    ("MissFinishTimeOnlyMovingReel", 36000.0),
    ("MissFinishTimeNegativeDirSitck", 36000.0),
    ("MatchDirFailMarginTime", 36000.0),
    ("MatchDirFailMarginTimeBig", 36000.0),
    // Reeled in fast.
    ("PullingSpeedInWaterMps", 6.0),
    ("PullingSpeedInWaterBigMps", 6.0),
];

/// The fish's param, by its path in the pack.
fn param(fish: &ActorName) -> String {
    crate::actors::component_path(field::FISH_PARAM, fish)
}

/// `node` with every [`TUNE`] key, at any depth, set to its value. Returns
/// how many it set.
fn tune(node: &mut Byml) -> usize {
    match node {
        Byml::Map(map) => (map.iter_mut())
            .map(|(key, value)| match TUNE.iter().find(|(k, _)| k == key) {
                Some((_, to)) if matches!(value, Byml::Float(_)) => {
                    *value = Byml::Float(*to);
                    1
                }
                _ => tune(value),
            })
            .sum(),
        Byml::HashMap(map) => map.values_mut().map(tune).sum(),
        Byml::Array(items) => items.iter_mut().map(tune).sum(),
        _ => 0,
    }
}

/// The param, fast.
fn fast(param: &[u8]) -> Result<Vec<u8>> {
    let mut doc = BymlDoc::parse(param)?;
    ensure!(tune(&mut doc.root) > 0, "a fish's param has none of TUNE");
    Ok(doc.to_binary())
}

/// Write each pond fish's pack with its params fast, and each of
/// `copies` (a fishsanity look, by the fish it copies): a copy's pack
/// carries its fish's params at the same paths, so a fish drawn as a
/// copy reads them from there.
pub fn write_fast(builder: &mut ModBuilder, copies: &[(&ActorName, &str)]) -> Result<()> {
    PARAMS.iter().try_for_each(|(whose, packs)| {
        let copied = (copies.iter())
            .filter(|(of, _)| packs.contains(of))
            .map(|(_, copy)| *copy);
        let packs: Vec<&str> = packs.iter().map(|p| p.get()).chain(copied).collect();
        builder.edit_param(&packs, &param(whose), fast)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(pairs: &[(&str, Byml)]) -> Byml {
        Byml::Map(
            pairs
                .iter()
                .map(|(k, v)| ((*k).into(), v.clone()))
                .collect(),
        )
    }

    #[test]
    fn tune_sets_its_keys_at_any_depth_and_leaves_the_rest() {
        let stamina = map(&[
            ("FirstStaminaTimeSmall", Byml::Float(240.0)),
            ("StaminaTimeReductionSmall", Byml::Float(120.0)),
        ]);
        let situation = map(&[("ParamBattleStamina", Byml::Array(vec![stamina]))]);
        let mut root = map(&[
            ("PullingSpeedInWaterMps", Byml::Float(2.0)),
            ("StruggleTime", Byml::Float(60.0)),
            (
                "SituationParams",
                Byml::HashMap([(1u32, situation)].into_iter().collect()),
            ),
        ]);
        assert_eq!(tune(&mut root), 2);
        let root = root.as_map().unwrap();
        assert_eq!(root["PullingSpeedInWaterMps"], Byml::Float(6.0));
        assert_eq!(root["StruggleTime"], Byml::Float(60.0));
        let stamina = &root["SituationParams"].as_hash_map().unwrap()[&1]
            .as_map()
            .unwrap()["ParamBattleStamina"]
            .as_array()
            .unwrap()[0];
        let stamina = stamina.as_map().unwrap();
        assert_eq!(stamina["FirstStaminaTimeSmall"], Byml::Float(0.0));
        assert_eq!(stamina["StaminaTimeReductionSmall"], Byml::Float(120.0));
    }

    #[test]
    fn a_param_with_nothing_to_tune_is_an_error() {
        let doc = |key| {
            let root = map(&[(key, Byml::Float(1.0))]);
            root.to_binary(roead::Endian::Little)
        };
        assert!(fast(&doc("StaminaTimeMin")).is_ok());
        assert!(fast(&doc("FakeTime")).is_err());
    }

    fn tuned(param: &[u8], key: &str) -> Vec<f32> {
        fn walk(node: &Byml, key: &str, out: &mut Vec<f32>) {
            match node {
                Byml::Map(map) => map.iter().for_each(|(k, v)| match v {
                    Byml::Float(f) if k == key => out.push(*f),
                    _ => walk(v, key, out),
                }),
                Byml::HashMap(map) => map.values().for_each(|v| walk(v, key, out)),
                Byml::Array(items) => items.iter().for_each(|v| walk(v, key, out)),
                _ => {}
            }
        }
        let mut out = Vec::new();
        walk(&BymlDoc::parse(param).unwrap().root, key, &mut out);
        out
    }

    #[test]
    fn every_tune_key_is_in_the_bass_param() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let bass = actor::ANIMAL_FISH_BASS;
        let pack = ounce_romfs::ActorPack::load(&romfs, bass).unwrap();
        let param = pack.raw(&param(bass)).unwrap();
        let missing: Vec<_> = TUNE
            .iter()
            .filter(|(k, _)| tuned(param, k).is_empty())
            .collect();
        assert!(missing.is_empty(), "the bass lacks {missing:?}");
    }

    #[test]
    fn the_loach_param_has_its_tune_keys() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let loach = actor::ANIMAL_FISH_LOACH;
        let pack = ounce_romfs::ActorPack::load(&romfs, loach).unwrap();
        let param = pack.raw(&param(loach)).unwrap();
        let has: Vec<&str> = (TUNE.iter())
            .map(|(k, _)| *k)
            .filter(|k| !tuned(param, k).is_empty())
            .collect();
        let want = [
            "FirstStaminaTimeSmall",
            "FirstStaminaTimeBig",
            "StaminaTimeMin",
            "FirstOutOfStaminaFrameSmall",
            "FirstOutOfStaminaFrameBig",
            "OutOfStaminaTimeMax",
            "MissFinishTimeNormal",
            "MissFinishTimeSuccessDirStick",
            "MissFinishTimeNotMoving",
            "MissFinishTimeOnlyMovingReel",
            "MissFinishTimeNegativeDirSitck",
            "MatchDirFailMarginTime",
        ];
        assert_eq!(has, want);
    }

    #[test]
    fn params_lists_every_copy_of_each_param() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for (whose, packs) in PARAMS {
            let packs: Vec<&str> = packs.iter().map(|p| p.get()).collect();
            assert_eq!(crate::game::packs_holding(&romfs, &param(whose)), packs);
        }
    }

    #[test]
    fn every_copy_is_written_fast() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-fishing");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let bass = actor::ANIMAL_FISH_BASS;
        let copy = "Animal_Fish_Bass_FakeLook";
        let (shipped, look) = (ounce_romfs::pack_file(bass), ounce_romfs::pack_file(copy));
        let bytes = builder.read(&shipped).unwrap();
        builder.add(&look, &bytes, &shipped).unwrap();
        write_fast(&mut builder, &[(bass, copy)]).unwrap();
        builder.finish().unwrap();
        for (whose, packs) in PARAMS {
            let copied = packs.contains(&bass).then_some(copy);
            for pack in packs.iter().map(|p| p.get()).chain(copied) {
                let data = crate::game::read_built(&romfs, &dir, &ounce_romfs::pack_file(pack));
                let sarc = roead::sarc::Sarc::new(data).unwrap();
                let param = sarc.get_data(&param(whose)).unwrap();
                let set = TUNE.iter().filter(|(key, _)| !tuned(param, key).is_empty());
                for (key, to) in set {
                    let got = tuned(param, key);
                    assert!(got.iter().all(|v| v == to), "{pack} {whose} {key}: {got:?}");
                }
            }
        }
    }
}
