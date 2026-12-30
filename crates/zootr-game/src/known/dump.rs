//! Reading the game's names from the dump: where they are, and how a name
//! is told apart in each kind of file.

use std::collections::{HashMap, HashSet};

use anyhow::Result;
use ounce_formats::paths;
use ounce_romfs::Romfs;

use super::{
    BANKS, BOOTUP, EFFECTS, ENV_PACK, FOLIAGE_PACK, GLOBAL_AI, Name, SKY_PACK, SOUNDS, actor,
    field, hash, item,
};

/// How many tiers [`SOURCES`] has.
pub(super) const TIERS: usize = 2;

/// The folders and files that hold the names we use, in two tiers. The
/// first holds almost all of them, the save flags among them, and reads in
/// a few seconds on a debug build. The second (actor packs, layouts,
/// labels) is read only when a name isn't in the first. Each is cached once
/// read (see [`load`]).
const SOURCES: [&[&str]; TIERS] = [
    &["Event/EventFlow", "RSDB", "Banc", "Logic", "GameData"],
    &[
        "Pack/Actor",
        "Mals/USen.Product.110.sarc.zs",
        // The AI graphs no actor carries itself, like the drop graph.
        GLOBAL_AI,
        "Sequence",
        // The sound calls and banks the child's Hammer sounds name.
        SOUNDS,
        BANKS,
        // The effect calls a sword's swing makes.
        EFFECTS,
        // What Link is short of, and what makes it so.
        "GameParameter/DropGlobalParam",
        // What a person does and says by the hour, and the poses they take.
        "Component/AIScheduleParam",
        // The leaf types the foliage system draws, a marked shrub's among them.
        FOLIAGE_PACK,
        // The rooms' environments: which a dungeon's data heats.
        ENV_PACK,
        // The fields of the sky's color.
        SKY_PACK,
        // The unseen lights actors carry, and their settings.
        // What each way of dying does, a drop among it.
        "System/CombinationDataTableData",
        "System/GameGraphics/LocationalLightRigGroupSetting",
        "System/GameGraphics/LocationalLightRigSpotSetting",
        "System/GameGraphics/LocationalLightRigPointSetting",
        // The collision filter's layers, masks and material presets.
        BOOTUP,
        // The panes and pictures of the menus and the HUD, and their list.
        "UI/Layout2Archive/Common.Product.100.",
        "UI/LayoutArchiveCategory.Product.100.byml.zs",
        "UI/Pouch/PouchTable",
    ],
];

/// The folders whose files' own names the second tier takes, with none of
/// them read: a map, a model or a layout is named by its file.
const NAMED: [&str; 3] = ["Model", "Tex", "UI"];
/// The models the second tier reads as well, for their materials, their
/// bones and their clips.
const MODELS: [&Name; 38] = [
    actor::PLAYER_CHILD.name(),
    field::PLAYER_ADULT_02_ANIMATION,
    item::HOOKSHOT.name(),
    // The Hookshot's clips.
    field::HOOKSHOT_ANIMATION,
    item::BOTTLE_FAIRY.name(),
    item::MEDAL_FOREST.name(),
    item::DUNGEON_BOSS_KEY.name(),
    item::OBJ_DUNGEON_SMALL_KEY.name(),
    item::OBJ_HEART_PIECE.name(),
    item::SCALE_GOLD.name(),
    item::SCALE_SILVER.name(),
    field::OBJ_T_BOX_A,
    actor::OBJ_T_BOX_A_03.name(),
    // What their souls' faces go without.
    field::NPC_U_GREAT_FAIRY,
    field::NPC_GERUDO_GEU_NABOORU,
    field::NPC_HYLIA_WU_SHEIK,
    field::NPC_HYLIA_WC_MALON_CHILD,
    field::NPC_ZORA_ZN_001,
    field::NPC_HYLIA_MU_DAMPE,
    field::NPC_HYLIA_MM_003,
    actor::ENEMY_SCRUB_BUSINESS.name(),
    // What a marked enemy's piece is drawn with.
    actor::ENEMY_MIDDLE_BOSS_BIG_OCTO.name(),
    field::PLAYER_ADULT_DARK,
    actor::ENEMY_MIDDLE_BOSS_FLARE_DANCER.name(),
    actor::ENEMY_AMOS.name(),
    actor::ENEMY_BEAMOS.name(),
    actor::ENEMY_DINOLFOS.name(),
    actor::ENEMY_FREEZARD.name(),
    actor::ENEMY_IRON_KNUCKLE_SILVER.name(),
    actor::ENEMY_PEAHAT.name(),
    actor::ENEMY_WOLFOS.name(),
    actor::ENEMY_DEKUBABA.name(),
    actor::ENEMY_GUAY.name(),
    actor::ENEMY_SCRUB_MAD.name(),
    actor::ENEMY_SHABOM.name(),
    actor::ENEMY_SKULLTULA.name(),
    actor::ENEMY_SPIKE.name(),
    actor::ENEMY_TENTACLE_RED.name(),
];

/// Tier `tier`'s names by hash. Read from the dump the first time, which
/// takes seconds for the actor packs, then from a copy in the cache. The
/// copy is named for the tier's sources, so adding one reads them again.
pub(super) fn load(romfs: &Romfs, tier: usize) -> Result<HashMap<u64, &'static str>> {
    // Bump `STEMS` when what `read` takes from a file changes.
    const STEMS: &str = "|parts|stems|heads|tails|labels";
    let named: &[&str] = if tier == 1 { &NAMED } else { &[] };
    let models = MODELS.map(|m| format!("{:x}", m.0)).join("|");
    let sources = [&SOURCES[tier].join("|"), STEMS, &named.join("|"), &models].concat();
    let sources = hash(&sources);
    let file = crate::game::cached_by_release(romfs, "names")?
        .join(format!("tier{tier}-{sources:016x}.txt"));
    let text = match std::fs::read_to_string(&file) {
        Ok(text) => text,
        Err(_) => {
            let text = read(romfs, SOURCES[tier], named)?;
            if let Err(e) = crate::durable::replace(&file, &text) {
                log::warn!("caching the game's names: {e:#}");
            }
            text
        }
    };
    Ok(text.leak().lines().map(|name| (hash(name), name)).collect())
}

/// Every name in `sources`, in the names of the files under `named`, and in
/// those of [`MODELS`] among them, one a line, each hash once.
fn read(romfs: &Romfs, sources: &[&str], named: &[&str]) -> Result<String> {
    let (mut seen, mut names) = (HashSet::new(), String::new());
    let mut add = |word: &str| {
        if seen.insert(hash(word)) {
            names += word;
            names.push('\n');
        }
    };
    let mut inside = Vec::new();
    for source in sources {
        // A stamped file under this build's stamp. One this build lacks
        // gives none.
        inside.extend(romfs.files(&romfs.resolve(source))?);
    }
    for folder in named {
        for rel in romfs.files(folder)? {
            parts(&rel).for_each(&mut add);
            if parts(&rel)
                .next()
                .is_some_and(|m| MODELS.iter().any(|n| **n == *m))
            {
                inside.push(rel);
            }
        }
    }
    for rel in inside {
        let data = romfs.read(&rel)?;
        parts(&rel).chain(words(&data)).for_each(&mut add);
        tailed(&data).for_each(&mut add);
        labels(&data).iter().for_each(|l| add(l));
    }
    Ok(names)
}

/// The names in the file name of `rel`, each part between its dots and all
/// of it up to each dot: maps, graphs and layouts are named by their files
/// more than inside them, and a model's shape by both (`X.Y`).
fn parts(rel: &str) -> impl Iterator<Item = &str> {
    let file = paths::file_name(rel);
    let stems = file.match_indices('.').map(|(dot, _)| &file[..dot]);
    file.split('.').chain(stems).filter(|s| s.len() >= 4)
}

/// The message labels of each message file in `data`, if it's an archive.
/// A label runs on into the next bytes of its table, its line's index,
/// which [`words`] reads as part of it when the first byte is a letter or
/// a digit: a line shown in game, like Anju's `Talk_21_1`, went unnamed.
fn labels(data: &[u8]) -> Vec<String> {
    let Ok(sarc) = roead::sarc::Sarc::new(data) else {
        return Vec::new();
    };
    let msbts = (sarc.files()).filter(|f| f.name().is_some_and(|n| n.ends_with(".msbt")));
    let parsed = msbts.filter_map(|f| ounce_formats::Msbt::parse(f.data()).ok());
    let labels = parsed.filter_map(|m| {
        Some(
            m.labels()
                .ok()?
                .into_iter()
                .map(String::from)
                .collect::<Vec<_>>(),
        )
    });
    labels.flatten().collect()
}

/// The runs of name characters in `data` that could be a name, each also
/// up to its first dot: a file named in a pack (`X.engine__actor__ActorParam.gyml`)
/// names `X`.
fn words(data: &[u8]) -> impl Iterator<Item = &str> {
    data.split(|b| !(b.is_ascii_alphanumeric() || b"._:".contains(b)))
        .filter(|s| s.len() >= 4 && s[0].is_ascii_alphabetic())
        .filter_map(|s| std::str::from_utf8(s).ok())
        .flat_map(|w| [Some(w), w.split_once('.').map(|(head, _)| head)])
        .flatten()
        .filter(|w| w.len() >= 4)
}

/// The runs that start as a name and go on in other scripts, kept whole:
/// the sound calls named for items in Japanese (`Equip_` and the item).
/// Each is valid UTF-8 up to its end; [`words`] still gives its ASCII
/// head on its own.
fn tailed(data: &[u8]) -> impl Iterator<Item = &str> {
    data.split(|&b| !(b.is_ascii_alphanumeric() || b >= 0x80 || b == b'_'))
        .filter(|s| s.len() >= 4 && s[0].is_ascii_alphabetic() && !s.is_ascii())
        .filter_map(|s| match std::str::from_utf8(s) {
            Ok(w) => Some(w),
            Err(e) => std::str::from_utf8(&s[..e.valid_up_to()]).ok(),
        })
        .filter(|w| !w.is_ascii())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::scene;

    #[test]
    fn a_name_going_on_in_another_script_is_read_whole_beside_its_head() {
        let data = "\0Fake_ナイフ\0FakeA_01\0Ok\0".as_bytes();
        let mut cut = data.to_vec();
        cut.extend("FakeB_ナ".as_bytes());
        cut.extend(b"\xe5\xb7\0");
        assert_eq!(tailed(data).collect::<Vec<_>>(), ["Fake_ナイフ"]);
        assert_eq!(
            tailed(&cut).last(),
            Some("FakeB_ナ"),
            "a broken tail is cut"
        );
        assert!(words(data).any(|w| w == "Fake_"), "its head still counts");
    }

    #[test]
    fn a_file_is_named_by_its_parts_and_its_stems() {
        let named: Vec<&str> = parts("Model/FakeA.FakeB_01.zs").collect();
        assert_eq!(named, ["FakeA", "FakeB_01", "FakeA", "FakeA.FakeB_01"]);
    }

    #[test]
    fn a_name_is_read_once_from_a_files_name_or_inside_it() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let flow = scene::AWAKE_FIRE_GET;
        let inside = [&*format!("Event/EventFlow/{flow}.")];
        let named = [&*format!("Model/{}", item::HOOKSHOT)];
        let text = read(&romfs, &inside, &named).unwrap();
        let names: HashSet<&str> = text.lines().collect();
        assert_eq!(text.lines().count(), names.len(), "a name twice");
        for name in [flow.get(), field::ACTOR_NAME, item::HOOKSHOT.get()] {
            assert!(names.contains(name), "{name}");
        }
    }
}
