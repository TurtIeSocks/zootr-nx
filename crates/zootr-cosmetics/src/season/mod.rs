//! Seasons: the world in winter. Looks only, by romfs files: the hook patch
//! never differs by season. See `superpowers/specs/2026-12-23-seasons-design.md`.

mod ground;
mod leaves;
mod weather;

use anyhow::{Context, Result, ensure};
use ounce_formats::{BymlDoc, BymlMap};
use ounce_romfs::ModBuilder;
use roead::sarc::{Sarc, SarcWriter};
use serde::{Deserialize, Serialize};

use crate::rng::Rng;

/// The season a seed's world is in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "lowercase")]
pub enum Season {
    /// The game's own look. Nothing is written for it.
    #[default]
    Vanilla,
    /// Snow on the ground, white leaves, grass and pines, and light snow
    /// falling.
    Winter,
}

impl Season {
    pub fn is_vanilla(&self) -> bool {
        *self == Self::Vanilla
    }
}

/// The season as the player asks for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "lowercase", rename = "SeasonPick")]
pub enum Pick {
    #[default]
    Vanilla,
    Winter,
    /// Drawn when the seed is built.
    Random,
}

impl Pick {
    pub fn is_vanilla(&self) -> bool {
        *self == Self::Vanilla
    }
}

/// `pick` as a seed keeps it, Random drawn for `seed` from a stream of its
/// own, so it never moves the shuffle.
pub fn resolve(pick: Pick, seed: u64) -> Season {
    match pick {
        Pick::Vanilla => Season::Vanilla,
        Pick::Winter => Season::Winter,
        Pick::Random => *Rng::named(seed, "season").pick(&[Season::Vanilla, Season::Winter]),
    }
}

/// The pick a seed in `season` answers with.
pub fn draft(season: Season) -> Pick {
    match season {
        Season::Vanilla => Pick::Vanilla,
        Season::Winter => Pick::Winter,
    }
}

/// The spoiler's section. Nothing for a seed in the game's own season.
pub fn spoiler(season: Season) -> String {
    match season {
        Season::Vanilla => String::new(),
        Season::Winter => "\nSeason\n  Winter\n".into(),
    }
}

/// Puts the world in `season`. The mods' files (`modded`) stay as they are,
/// and each one that does comes back as a note. After the marks, whose gold
/// it leaves alone, and on either side of the colors: a sky's color and
/// falling snow are different parts of one pack.
pub fn write(builder: &mut ModBuilder, season: Season, modded: &[String]) -> Result<Vec<String>> {
    let mut mods = Mods {
        files: modded,
        notes: Vec::new(),
    };
    match season {
        Season::Vanilla => {}
        Season::Winter => {
            ground::write(builder, &mut mods)?;
            leaves::write(builder, &mut mods)?;
            weather::write(builder, &mut mods)?;
        }
    }
    Ok(mods.notes)
}

/// The files the seed's mods hold, and what a season left for them.
struct Mods<'a> {
    files: &'a [String],
    notes: Vec<String>,
}

impl Mods<'_> {
    /// Whether a mod has `path`: then it stays, and a note says so once for
    /// `what`, the file or the folder it's one of.
    fn have(&mut self, path: &str, what: &str) -> bool {
        let has = self.files.iter().any(|f| f == path);
        let note = format!("Season: {what} skipped, a mod has its own");
        if has && !self.notes.contains(&note) {
            self.notes.push(note);
        }
        has
    }
}

/// Edits each BYML in the pack at `path` that `picks` takes by its name, and
/// sizes it by what it gained.
fn edit_pack(
    builder: &mut ModBuilder,
    path: &str,
    picks: impl Fn(&str) -> bool,
    edit: impl Fn(&str, &mut BymlMap) -> Result<()>,
) -> Result<()> {
    let data = builder.read(path)?;
    let pack = Sarc::new(&data[..])?;
    let mut out = SarcWriter::from_sarc(&pack);
    let mut edited = false;
    for file in pack.files() {
        let Some(name) = file.name().filter(|n| picks(n)) else {
            continue;
        };
        let mut doc = BymlDoc::parse(file.data())?;
        edit(name, doc.root.as_mut_map()?).with_context(|| name.to_owned())?;
        let new = doc.to_binary();
        // The game lists no size for a few plants: one stays if it grew.
        if builder.has_entry(name) {
            builder.scale(name, file.data().len(), new.len())?;
        } else if new.len() > file.data().len() {
            continue;
        }
        out.add_file(name, new);
        edited = true;
    }
    ensure!(edited, "nothing to edit in {path}");
    builder.write(path, &out.to_binary())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::OnceLock;

    use ounce_formats::terrain;
    use ounce_romfs::Romfs;

    use super::*;
    use crate::known::{FOLIAGE_PACK, SKY_PACK, map, texture};

    /// The files a season wrote, each with its contents.
    type Files = Vec<(String, Vec<u8>)>;
    type Wrote = (Files, Vec<String>);

    fn wrote(romfs: &Romfs, name: &str, season: Season, modded: &[String]) -> Wrote {
        let dir = scratch::dir(name);
        let mut builder = ModBuilder::new(romfs, &dir).unwrap();
        let notes = write(&mut builder, season, modded).unwrap();
        let paths: BTreeSet<String> = builder.written().iter().cloned().collect();
        let files = paths.into_iter().map(|p| {
            let data = builder.read(&p).unwrap();
            (p, data)
        });
        (files.collect(), notes)
    }

    /// A seed in winter, written once for all the tests.
    fn winter() -> Option<(Romfs, &'static Files)> {
        static WINTER: OnceLock<Files> = OnceLock::new();
        let romfs = crate::game::dev_dump()?;
        let files = WINTER.get_or_init(|| {
            let (files, notes) = wrote(&romfs, "zootr-season-winter", Season::Winter, &[]);
            assert!(notes.is_empty(), "{notes:?}");
            files
        });
        Some((romfs, files))
    }

    fn file<'a>(files: &'a [(String, Vec<u8>)], path: &str) -> &'a [u8] {
        let found = files.iter().find(|(p, _)| p == path);
        &found.unwrap_or_else(|| panic!("{path} isn't written")).1
    }

    #[test]
    fn random_draws_the_same_for_a_seed_and_reaches_each_season() {
        let drawn = |seed| resolve(Pick::Random, seed);
        assert!((0..50).all(|seed| drawn(seed) == drawn(seed)));
        for season in [Season::Vanilla, Season::Winter] {
            assert!((0..50).any(|seed| drawn(seed) == season), "{season:?}");
            assert_eq!(resolve(draft(season), 7), season);
        }
    }

    #[test]
    fn vanilla_writes_nothing() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (files, notes) = wrote(&romfs, "zootr-season-vanilla", Season::Vanilla, &[]);
        assert!(files.is_empty() && notes.is_empty());
        assert_eq!(spoiler(Season::Vanilla), "");
    }

    /// Dungeons, Death Mountain, the desert and the adult's frozen fountain
    /// keep their ground: no tile of theirs is written.
    #[test]
    fn snow_lies_only_on_the_listed_ground() {
        let Some((romfs, files)) = winter() else {
            return;
        };
        let mut places = BTreeSet::new();
        for (path, data) in files.iter().filter(|(p, _)| p.starts_with("TerrainArc/")) {
            places.insert(path.split('/').nth(1).unwrap());
            // Read again, the ground has nothing left to change, and only
            // soft ground went.
            assert!(terrain::relayer(data, ground::snowed).unwrap().is_none());
            let stay = |l| {
                if ground::snowed(l) == l {
                    l
                } else {
                    ground::SNOW
                }
            };
            let old = romfs.read(path).unwrap();
            assert_eq!(terrain::relayer(&old, stay).unwrap().unwrap(), *data);
        }
        let listed = ground::places();
        assert_eq!(places, listed.iter().map(String::as_str).collect());
        assert!(!places.contains(map::ZORA_FOUNTAIN_ADULT.get()));
    }

    /// The share of `picture`'s shown texels that are green.
    fn green(picture: &ounce_formats::Texture) -> f32 {
        let texels = picture.rgba.as_chunks::<4>().0;
        let shown = texels.iter().filter(|t| t[3] > 128);
        let green = |t: &&[u8; 4]| t[1] > t[0].saturating_add(8) && t[1] > t[2].saturating_add(8);
        shown.clone().filter(green).count() as f32 / shown.count() as f32
    }

    #[test]
    fn a_pines_needles_turn_white_and_its_trunk_stays() {
        let Some((romfs, files)) = winter() else {
            return;
        };
        for name in leaves::PINES {
            let path = crate::textures::path(name);
            let (old, new) = (romfs.read(&path).unwrap(), file(files, &path));
            // A far tree is a picture from each of its sides.
            let (old, new) = [&old[..], new]
                .map(|d| ounce_formats::layers(d).unwrap())
                .into();
            for (side, (old, new)) in old.iter().zip(&new).enumerate() {
                assert!(green(old) > 0.3, "{name}, side {side}: {}", green(old));
                assert!(green(new) < 0.02, "{name}, side {side}: {}", green(new));
            }
        }
        // The far tree's trunk is brown at its foot, before and after.
        let path = crate::textures::path(texture::OBJ_TREE_A_BILLBOARD_01_ALB);
        let foot = |data: &[u8]| {
            let p = ounce_formats::top_level(data).unwrap();
            let at = (p.height * 9 / 10 * p.width + p.width / 2) * 4;
            [p.rgba[at], p.rgba[at + 1], p.rgba[at + 2]]
        };
        let (old, new) = (foot(&romfs.read(&path).unwrap()), foot(file(files, &path)));
        assert!(
            old.iter().zip(new).all(|(o, n)| o.abs_diff(n) < 24),
            "{old:?} {new:?}"
        );
    }

    /// A marked shrub's gold leaf type is a copy in the same pack: only the
    /// game's own turn white.
    #[test]
    fn a_leaf_type_a_seed_added_keeps_its_color() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-season-marked");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let pack = romfs.read(FOLIAGE_PACK).unwrap();
        let sarc = Sarc::new(&pack[..]).unwrap();
        let own = "Foliage/ResShootLeaf/";
        let host = sarc
            .files()
            .find(|f| f.name().is_some_and(|n| n.starts_with(own)));
        let host = host.unwrap().data().to_vec();
        let added = format!("{own}Land_FakePlant_Z_01.game__foliage__ResShootLeaf.bgyml");
        let with = SarcWriter::from_sarc(&sarc).with_file(added.as_str(), host.clone());
        builder.write(FOLIAGE_PACK, &{ with }.to_binary()).unwrap();
        write(&mut builder, Season::Winter, &[]).unwrap();
        let out = builder.read(FOLIAGE_PACK).unwrap();
        let out = Sarc::new(&out[..]).unwrap();
        assert_eq!(out.get_data(&added), Some(&host[..]));
        let leaves = sarc
            .files()
            .filter(|f| f.name().is_some_and(|n| n.starts_with(own)));
        let white = leaves.filter(|f| out.get_data(f.name().unwrap()) != Some(f.data()));
        assert!(white.count() > 50, "the game's own turn");
    }

    #[test]
    fn snow_falls_under_the_usual_weathers_and_no_other() {
        let Some((romfs, files)) = winter() else {
            return;
        };
        let (old, new) = (romfs.read(SKY_PACK).unwrap(), file(files, SKY_PACK));
        let (old, new) = (Sarc::new(&old[..]).unwrap(), Sarc::new(new).unwrap());
        let changed = old
            .files()
            .filter(|f| new.get_data(f.name().unwrap()) != Some(f.data()));
        let mut stems: Vec<_> = (changed)
            .map(|f| ounce_formats::paths::stem(f.name().unwrap()).to_owned())
            .collect();
        stems.sort();
        assert_eq!(stems, ["Cloudy", "Default", "Kokiri"]);
    }

    #[test]
    fn a_mods_file_stays_and_the_seed_says_so() {
        let Some((romfs, files)) = winter() else {
            return;
        };
        let tile = files.iter().find(|(p, _)| p.starts_with("TerrainArc/"));
        let tile = tile.unwrap().0.clone();
        let modded = [FOLIAGE_PACK.to_owned(), tile.clone()];
        let (kept, notes) = wrote(&romfs, "zootr-season-modded", Season::Winter, &modded);
        assert!(kept.iter().all(|(p, _)| !modded.contains(p)));
        assert_eq!(kept.len(), files.len() - 2);
        assert_eq!(notes.len(), 2, "{notes:?}");
        assert!(notes.iter().any(|n| n.contains(FOLIAGE_PACK)), "{notes:?}");
    }
}
