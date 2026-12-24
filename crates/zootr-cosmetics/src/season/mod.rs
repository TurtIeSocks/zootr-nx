//! Seasons: the world in winter or autumn. Looks only, by romfs files: the hook patch
//! never differs by season. See `superpowers/specs/2026-12-23-seasons-design.md`.

mod frost;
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
    /// Snow on the ground, frosted leaves, grass and pines, and light snow
    /// falling.
    Winter,
    /// Winter under the game's snowstorm: a gray sky and thick fog.
    Snowstorm,
    /// Orange and brown leaves and grass, and fallen leaves on the ground.
    Autumn,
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
    /// Winter with the switch beside it on, so nobody types it as a season.
    #[value(skip)]
    Snowstorm,
    Autumn,
    /// Drawn when the seed is built. Never the storm.
    Random,
}

impl Pick {
    pub fn is_vanilla(&self) -> bool {
        *self == Self::Vanilla
    }

    /// This season with the snowstorm's switch at `storm`.
    pub fn stormy(self, storm: bool) -> Result<Self> {
        ensure!(!storm || self == Self::Winter, "a snowstorm needs winter");
        Ok(if storm { Self::Snowstorm } else { self })
    }
}

/// `pick` as a seed keeps it, Random drawn for `seed` from a stream of its
/// own, so it never moves the shuffle.
pub fn resolve(pick: Pick, seed: u64) -> Season {
    match pick {
        Pick::Vanilla => Season::Vanilla,
        Pick::Winter => Season::Winter,
        Pick::Snowstorm => Season::Snowstorm,
        Pick::Autumn => Season::Autumn,
        Pick::Random => {
            *Rng::named(seed, "season").pick(&[Season::Vanilla, Season::Winter, Season::Autumn])
        }
    }
}

/// The pick a seed in `season` answers with.
pub fn draft(season: Season) -> Pick {
    match season {
        Season::Vanilla => Pick::Vanilla,
        Season::Winter => Pick::Winter,
        Season::Snowstorm => Pick::Snowstorm,
        Season::Autumn => Pick::Autumn,
    }
}

/// The spoiler's section. Nothing for a seed in the game's own season.
pub fn spoiler(season: Season) -> String {
    let name = match season {
        Season::Vanilla => return String::new(),
        Season::Winter => "Winter",
        Season::Snowstorm => "Winter, in a snowstorm",
        Season::Autumn => "Autumn",
    };
    format!("\nSeason\n  {name}\n")
}

/// What a season makes of the world.
struct Look {
    /// The ground texture laid over grass and soil.
    ground: u8,
    /// Writes its leaves, grass and trees.
    plants: fn(&mut ModBuilder, &mut Mods) -> Result<()>,
    /// Whether snow falls.
    snows: bool,
}

const WINTER: Look = Look {
    ground: ground::SNOW,
    plants: frost::write,
    snows: true,
};

const AUTUMN: Look = Look {
    ground: ground::LITTER,
    plants: leaves::write,
    snows: false,
};

/// Puts the world in `season`. The mods' files (`modded`) stay as they are,
/// and each one that does comes back as a note. After the marks, whose gold
/// it leaves alone, and on either side of the colors: a sky's color and
/// falling snow are different parts of one pack.
pub fn write(builder: &mut ModBuilder, season: Season, modded: &[String]) -> Result<Vec<String>> {
    let mut mods = Mods {
        files: modded,
        notes: Vec::new(),
    };
    let look = match season {
        Season::Vanilla => return Ok(mods.notes),
        Season::Winter | Season::Snowstorm => &WINTER,
        Season::Autumn => &AUTUMN,
    };
    ground::write(builder, &mut mods, look)?;
    (look.plants)(builder, &mut mods)?;
    if look.snows {
        weather::snowfall(builder, &mut mods)?;
    }
    if season == Season::Snowstorm {
        weather::storm(builder, &mut mods)?;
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
    use crate::known::{FOLIAGE_PACK, MapName, Name, SKY_PACK, field, map, texture};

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
        for season in [Season::Vanilla, Season::Winter, Season::Autumn] {
            assert!((0..50).any(|seed| drawn(seed) == season), "{season:?}");
            assert_eq!(resolve(draft(season), 7), season);
        }
        assert!((0..50).all(|seed| drawn(seed) != Season::Snowstorm));
        assert_eq!(resolve(draft(Season::Snowstorm), 7), Season::Snowstorm);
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
            let snowed = |d: &[u8]| terrain::relayer(d, |l| ground::laid(l, ground::SNOW)).unwrap();
            assert!(snowed(data).is_none());
            let old = romfs.read(path).unwrap();
            assert_eq!(snowed(&old).unwrap(), *data);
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

    /// Each layer of the texture `name`, vanilla's and winter's.
    fn both(romfs: &Romfs, files: &Files, name: &Name) -> Vec<[ounce_formats::Texture; 2]> {
        let path = crate::textures::path(name);
        let layers = |data: &[u8]| ounce_formats::layers(data).unwrap();
        let old = layers(&romfs.read(&path).unwrap());
        (old.into_iter().zip(layers(file(files, &path))))
            .map(|(old, new)| [old, new])
            .collect()
    }

    /// The light of `picture`'s shown texels, darkest first.
    fn lights(picture: &ounce_formats::Texture) -> Vec<f32> {
        let texels = picture.rgba.as_chunks::<4>().0;
        let shown = texels.iter().filter(|t| t[3] > 128);
        let mut lights: Vec<f32> = shown.map(|t| frost::light(t)).collect();
        lights.sort_by(f32::total_cmp);
        lights
    }

    /// The game's own frosted ramie spreads from 147 to 224 around 187. White
    /// alone was 157 to 172.
    #[test]
    fn a_frosted_plant_is_layered_as_the_games_own() {
        let Some((romfs, files)) = winter() else {
            return;
        };
        let leaves = both(&romfs, files, texture::FOLIAGE_SHOOT_LEAF_ALB);
        let turned = leaves
            .iter()
            .filter(|[old, new]| green(old) > 0.9 && old.rgba != new.rgba);
        let turned: Vec<_> = turned.map(|[_, new]| lights(new)).collect();
        assert!(turned.len() > 20, "{}", turned.len());
        let mut spreads = Vec::new();
        for (i, lights) in turned.iter().enumerate() {
            let [low, middle, high] = [5, 50, 95].map(|p| lights[lights.len() * p / 100]);
            assert!(high - low > 40.0, "plant {i}: {low} {middle} {high}");
            spreads.push(high - low);
        }
        spreads.sort_by(f32::total_cmp);
        assert!(spreads[spreads.len() / 2] > 70.0, "{spreads:?}");
    }

    /// The desert's, Death Mountain's and the dungeons' plants, and those the
    /// game frosted itself.
    #[test]
    fn a_plant_frost_passes_by_stays_as_it_was() {
        let Some((romfs, files)) = winter() else {
            return;
        };
        let names = leaves::layers(&romfs.read(FOLIAGE_PACK).unwrap()).unwrap();
        let mut stay = 0;
        let leaves = both(&romfs, files, texture::FOLIAGE_SHOOT_LEAF_ALB);
        for (name, [old, new]) in names["ShootLeaf"].iter().zip(&leaves) {
            let mean = lights(old).iter().sum::<f32>() / lights(old).len() as f32;
            if leaves::stays(name) || mean > 145.0 {
                assert!(old.rgba == new.rgba, "{name}");
                stay += 1;
            }
        }
        assert!(stay > 20, "{stay}");
    }

    /// A plant far off is a picture of its own: it must not turn darker or
    /// paler as Link walks up to it.
    #[test]
    fn a_plant_is_as_light_from_afar_as_close_by() {
        let Some((romfs, files)) = winter() else {
            return;
        };
        let light = |name| {
            let layers = both(&romfs, files, name);
            let turned = layers.iter().filter(|[old, _]| green(old) > 0.9);
            let lights: Vec<f32> = turned.flat_map(|[_, new]| lights(new)).collect();
            lights.iter().sum::<f32>() / lights.len() as f32
        };
        let close = light(texture::FOLIAGE_SHOOT_LEAF_ALB);
        for far in [
            texture::FOLIAGE_SHOOT_LEAF_IMPOSTOR_ALB,
            texture::FOLIAGE_LOW_TREE_IMPOSTOR_ALB,
            texture::FOLIAGE_LOW_TREE_SHOOT_LEAF_IMPOSTOR_ALB,
        ] {
            let far = light(far);
            assert!(
                (close - far).abs() < 8.0,
                "{close} close by, {far} from afar"
            );
        }
    }

    /// Each kind of grass's rows in the foliage pack at `data`: the texture
    /// each blade takes, by its grass.
    fn grasses(data: &[u8]) -> Vec<(String, Vec<String>)> {
        let pack = Sarc::new(data).unwrap();
        let kinds = pack.files().filter_map(|f| {
            let kind = f.name()?.strip_prefix("Foliage/ResTurf/")?;
            let doc = BymlDoc::parse(f.data()).unwrap();
            let rows = doc.root.as_map().unwrap()[field::TEX_LIST.get()].as_array();
            let rows = rows.unwrap().iter().map(|row| {
                let row = row.as_map().unwrap();
                row[frost::TEX].as_string().unwrap().to_string()
            });
            Some((kind.to_owned(), rows.collect()))
        });
        kinds.collect()
    }

    /// The frosted grass is one the desert's and the burnt grass used in a
    /// row each: those take the plain one, which stays green.
    #[test]
    fn grass_is_frosted_but_for_the_deserts_and_the_burnt() {
        let Some((romfs, files)) = winter() else {
            return;
        };
        let grasses = grasses(file(files, FOLIAGE_PACK));
        assert_eq!(grasses.len(), 14);
        for (kind, rows) in &grasses {
            let own = ["Burnt", "DeathMt", "Gerudo", "Icy"];
            let own = own.iter().any(|o| kind.starts_with(o));
            let frosted = rows.iter().filter(|r| r.contains(frost::GRASS)).count();
            assert_eq!(frosted, if own { 0 } else { rows.len() }, "{kind}");
        }
        let layers = both(&romfs, files, texture::FOLIAGE_TURF_ALB);
        let changed = layers.iter().filter(|[old, new]| old.rgba != new.rgba);
        assert_eq!(changed.count(), 1);
    }

    /// How far the green of `picture`'s shown texels stands over their blue.
    fn tint(picture: &ounce_formats::Texture) -> f32 {
        let texels = picture.rgba.as_chunks::<4>().0;
        let shown: Vec<_> = texels.iter().filter(|t| t[3] > 128).collect();
        let over = shown.iter().map(|t| f32::from(t[1]) - f32::from(t[2]));
        over.sum::<f32>() / shown.len() as f32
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
                let (was, now) = (tint(old), tint(new));
                assert!(now < was / 2.0, "{name}, side {side}: {was} to {now}");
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
        // Frosted grass is that pack's rows and a texture: neither, then.
        assert_eq!(kept.len(), files.len() - 3);
        assert_eq!(notes.len(), 2, "{notes:?}");
        assert!(notes.iter().any(|n| n.contains(FOLIAGE_PACK)), "{notes:?}");
    }

    #[test]
    fn a_storm_is_winters_alone() {
        assert_eq!(Pick::Winter.stormy(true).unwrap(), Pick::Snowstorm);
        assert_eq!(Pick::Winter.stormy(false).unwrap(), Pick::Winter);
        assert_eq!(Pick::Autumn.stormy(false).unwrap(), Pick::Autumn);
        assert!(Pick::Autumn.stormy(true).is_err());
        assert!(Pick::Random.stormy(true).is_err());
    }

    /// A seed in a storm: all of winter's files, and the maps that name a
    /// usual weather under the snowy one.
    #[test]
    fn a_storm_takes_the_usual_weathers_and_leaves_the_storys() {
        let Some((romfs, winter)) = winter() else {
            return;
        };
        let (files, _) = wrote(&romfs, "zootr-season-storm", Season::Snowstorm, &[]);
        assert!(winter.iter().all(|f| files.contains(f)));
        let named = |data: &[u8]| {
            let mut names = Vec::new();
            let doc = BymlDoc::parse(data).unwrap();
            if let Some(weather) = doc.root.as_map().unwrap().get(field::WEATHER_DATA.get()) {
                weather::names(weather, &mut names);
            }
            names
        };
        let snowy = |name: &String| name == weather::STORM;
        let worlds = romfs.files(weather::WORLDS).unwrap();
        let written = |map: &MapName| files.iter().find(|(p, _)| *p == weather::world(map));
        for (path, data) in files.iter().filter(|(p, _)| worlds.contains(p)) {
            let (old, new) = (named(&romfs.read(path).unwrap()), named(data));
            assert!(new.iter().any(snowy) && old != new, "{path}: {new:?}");
            assert!(!new.iter().any(|n| weather::USUAL.contains(&n.as_str())));
        }
        for map in [map::HYRULE_FIELD_CHILD, map::LOST_WOOD_CHILD] {
            assert!(written(map).is_some(), "{map}");
        }
        for map in [
            map::FINAL_BATTLE_FIELD,
            map::GANON_CASTLE,
            map::GRUMBLING_GANON_CASTLE,
        ] {
            assert!(written(map).is_none(), "{map}");
        }
        // The storm over adult Kakariko is the story's.
        let (_, kakariko) = written(map::KAKARIKO_VILLAGE_ADULT).unwrap();
        let old = named(
            &romfs
                .read(&weather::world(map::KAKARIKO_VILLAGE_ADULT))
                .unwrap(),
        );
        let kept = old.iter().filter(|n| !weather::USUAL.contains(&n.as_str()));
        let kept: Vec<_> = kept.cloned().collect();
        let new = named(kakariko).into_iter().filter(|n| !snowy(n));
        assert_eq!(new.collect::<Vec<_>>(), kept);
        assert!(!kept.is_empty());
    }

    #[test]
    fn autumn_turns_leaves_and_ground_and_leaves_pines_and_sky() {
        let Some((romfs, winter)) = winter() else {
            return;
        };
        let (files, notes) = wrote(&romfs, "zootr-season-autumn", Season::Autumn, &[]);
        assert!(notes.is_empty(), "{notes:?}");
        let pines: Vec<_> = (leaves::PINES.iter())
            .map(|n| crate::textures::path(n))
            .collect();
        assert!(
            files
                .iter()
                .all(|(p, _)| p != SKY_PACK && !pines.contains(p))
        );
        // The same ground as winter's, under leaves, but for tiles that
        // were all leaves already.
        let tiles = |files: &Files| -> BTreeSet<String> {
            let tiles = files.iter().filter(|(p, _)| p.starts_with("TerrainArc/"));
            tiles.map(|(p, _)| p.clone()).collect()
        };
        assert!(!tiles(&files).is_empty() && tiles(&files).is_subset(&tiles(winter)));
        for (path, data) in files.iter().filter(|(p, _)| p.starts_with("TerrainArc/")) {
            let old = romfs.read(path).unwrap();
            let snow = |d: &[u8]| terrain::relayer(d, |l| ground::laid(l, ground::SNOW)).unwrap();
            assert_eq!(snow(data), snow(&old), "{path}: only soft ground went");
        }
        // Its grass is brown where winter's is white.
        let turf = crate::textures::path(texture::FOLIAGE_TURF_ALB);
        let mean = |data: &[u8]| {
            let rgba = ounce_formats::top_level(data).unwrap().rgba;
            let texels = rgba.as_chunks::<4>().0;
            [0, 1, 2]
                .map(|c| texels.iter().map(|t| u64::from(t[c])).sum::<u64>() / texels.len() as u64)
        };
        let [r, g, b] = mean(file(&files, &turf));
        assert!(r > g + 20 && g > b + 20, "{r} {g} {b}");
    }
}
