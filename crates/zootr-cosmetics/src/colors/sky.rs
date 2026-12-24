//! The sky's color: what the clear weather's palettes tint it with.

use std::collections::{BTreeMap, HashMap};

use ounce_formats::{Byml, BymlDoc};
use ounce_romfs::{PARENT, pack_path};
use roead::sarc::{Sarc, SarcWriter};
use zootr_game::events::scene_rest;

use super::catalog::world::{DAY, NIGHT, TWILIGHT};
use super::*;
use crate::known::{Name, SKY_PACK, area, field};

/// Where the pack keeps its palettes.
const PALETTES: &str = "WorldMgr/ResEnvPalette/";

/// The tint of each part of the sky: three by how far the sun is, four by
/// height.
const FIELDS: [&Name; 7] = [
    field::SKY_ARBITRARY_COLOR_HOUR0,
    field::SKY_ARBITRARY_COLOR_HOUR6,
    field::SKY_ARBITRARY_COLOR_HOUR12,
    field::SKY_ARBITRARY_COLOR_ZENITH_A,
    field::SKY_ARBITRARY_COLOR_ZENITH_B,
    field::SKY_ARBITRARY_COLOR_ZENITH_C,
    field::SKY_ARBITRARY_COLOR_ZENITH_D,
];
const CHANNELS: [&str; 4] = ["R", "G", "B", "A"];

/// Red, green and blue the sky is multiplied by, and how much of that
/// applies.
type Tint = [f32; 4];
/// What a field no palette of a chain holds is: no tint.
const UNSET: Tint = [1.0, 1.0, 1.0, 0.0];

/// The light a tint multiplies, blue as air scatters it.
const AIR: [f32; 3] = [0.17, 0.41, 1.0];

/// The slot of the palette named `name`: the hour it's for, in the weather
/// Colors paints. None for the rest, whose sky is part of the story.
fn slot(name: &str) -> Option<usize> {
    let mut words = name.split('_');
    let place = words.next()?;
    let clear = |w: &str| w.eq_ignore_ascii_case("bluesky");
    let forest = [
        area::KOKIRI_FOREST,
        area::LOST_WOOD,
        area::SACRED_FOREST_MEADOW,
    ];
    // A scene's own palettes start with its mark.
    if place == "Dm" || !(name.split('_').any(clear) || forest.iter().any(|m| m.name() == place)) {
        return None;
    }
    Some(
        words
            .find_map(|word| match word {
                "Noon" | "Morning2" | "Evening1" => Some(DAY),
                "Sunrise" | "Morning1" | "Evening2" | "Sunset" => Some(TWILIGHT),
                "Night" | "MidNight" | "AfterSunset" | "BeforeSunrise" => Some(NIGHT),
                _ => None,
            })
            .unwrap_or(DAY),
    )
}

/// A palette of the pack.
struct Env {
    file: String,
    len: usize,
    doc: BymlDoc,
    parent: Option<String>,
}

impl Env {
    /// The tint its own field `name` holds.
    fn own(&self, name: &Name) -> Option<Tint> {
        let root = self.doc.root.as_map().ok()?;
        let field = root.get(name.get())?.as_map().ok()?;
        let mut tint = UNSET;
        for (channel, key) in tint.iter_mut().zip(CHANNELS) {
            *channel = field.get(key)?.as_float().ok()?;
        }
        Some(tint)
    }

    /// Whether it has a tint of its own.
    fn tints(&self) -> bool {
        FIELDS.iter().any(|f| self.own(f).is_some())
    }

    fn set(&mut self, name: &Name, tint: Tint) -> Result<()> {
        let channels = CHANNELS.into_iter().zip(tint);
        let field = channels.map(|(k, v)| (k.into(), Byml::Float(v))).collect();
        let root = self.doc.root.as_mut_map()?;
        root.insert(name.get().into(), Byml::Map(field));
        Ok(())
    }
}

/// A pack's palettes by name.
struct Envs(BTreeMap<String, Env>);

impl Envs {
    fn read(pack: &Sarc) -> Result<Self> {
        let stem = |file: &str| Some(file.strip_prefix(PALETTES)?.split('.').next()?.to_owned());
        let mut out = BTreeMap::new();
        for file in pack.files() {
            let name = file.name().context("a palette with no name")?;
            let Some(key) = stem(name) else { continue };
            let doc = BymlDoc::parse(file.data())?;
            let parent = doc.root.as_map()?.get(PARENT);
            let parent = parent.and_then(|p| p.as_string().ok());
            let env = Env {
                file: name.to_owned(),
                len: file.data().len(),
                parent: parent.and_then(|p| stem(&pack_path(p))),
                doc,
            };
            out.insert(key, env);
        }
        ensure!(!out.is_empty(), "no sky palettes in {SKY_PACK}");
        let envs = Self(out);
        let count = envs.0.len();
        for name in envs.0.keys() {
            let ends = envs.chain(name).nth(count).is_none();
            ensure!(ends, "the sky palette {name} takes from itself");
        }
        Ok(envs)
    }

    /// The palette `name`, then each one it takes from.
    fn chain<'a>(&'a self, name: &str) -> impl Iterator<Item = &'a str> {
        let first = self.0.get_key_value(name);
        std::iter::successors(first, |(_, env)| self.0.get_key_value(env.parent.as_ref()?))
            .map(|(name, _)| name.as_str())
    }

    /// The tint palette `name` shows for `field`: its own, or the nearest
    /// one it takes from has.
    fn tint(&self, name: &str, field: &Name) -> Tint {
        let mut own = self.chain(name).filter_map(|n| self.0[n].own(field));
        own.next().unwrap_or(UNSET)
    }
}

/// `pack`, the game's palettes, with the sky of each hour `jobs` pick in
/// its color, and the size each palette it changed had and has.
pub(super) fn paint(pack: &[u8], jobs: &[Job]) -> Result<(Vec<u8>, Vec<Resized>)> {
    let sarc = Sarc::new(pack)?;
    let mut envs = Envs::read(&sarc)?;
    let picked: HashMap<usize, Color> = (jobs.iter())
        .filter(|job| job.to != job.palette.vanilla[job.write.slot])
        .map(|job| (job.write.slot, job.to))
        .collect();
    let goal = |name: &str| picked.get(&slot(name)?).copied();
    // What each palette will show. One that takes from a painted one but
    // isn't, like a storm's night, holds what it showed before. A scene
    // with no tint of its own shows the map's sky, and follows it.
    let mut held = Vec::new();
    let follows = |name: &str, env: &Env| scene_rest(name).is_some() && !env.tints();
    for (name, _) in envs.0.iter().filter(|(n, env)| !follows(n, env)) {
        if envs.chain(name).any(|n| goal(n).is_some()) {
            let tint = |f| {
                let old = envs.tint(name, f);
                goal(name).map_or(old, |goal| tinted(goal, old))
            };
            held.push((name.clone(), FIELDS.map(tint)));
        }
    }
    let mut out = SarcWriter::from_sarc(&sarc);
    let mut sizes = Vec::new();
    for (name, tints) in held {
        let env = envs.0.get_mut(&name).expect("read above");
        for (field, tint) in FIELDS.into_iter().zip(tints) {
            env.set(field, tint)?;
        }
        let new = env.doc.to_binary();
        sizes.push((env.file.clone(), env.len, new.len()));
        out = out.with_file(env.file.as_str(), new);
    }
    Ok((out.to_binary(), sizes))
}

/// A file in the pack, its old size and its new one.
type Resized = (String, usize, usize);

/// The tint that shows `goal` through the air as brightly as `old` shows.
fn tinted(goal: Color, old: Tint) -> Tint {
    let goal = paint::to_linear(goal);
    let sum = goal.iter().sum::<f32>();
    let scale = match sum > 0.0 {
        true => shown(old).iter().sum::<f32>() / sum,
        false => 0.0,
    };
    let [r, g, b] = [0, 1, 2].map(|i| goal[i] / AIR[i] * scale);
    [r, g, b, 1.0]
}

/// The light `tint` leaves of the air's.
fn shown([r, g, b, a]: Tint) -> [f32; 3] {
    let [r, g, b] = [r, g, b].map(|c| 1.0 + (c - 1.0) * a);
    [r * AIR[0], g * AIR[1], b * AIR[2]]
}

/// Fails unless `pack` has a palette for `write`'s hour that tints the sky.
pub(super) fn check(pack: &[u8], write: &Write) -> Result<()> {
    let envs = Envs::read(&Sarc::new(pack)?)?;
    let tints = |(name, env): (&String, &Env)| slot(name) == Some(write.slot) && env.tints();
    ensure!(envs.0.iter().any(tints), "no palette tints that hour's sky");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The vanilla palettes, and those of a seed with `picked` as its sky.
    fn seed(name: &str, picked: Picked) -> Option<(Envs, Envs)> {
        let romfs = crate::game::dev_dump()?;
        let dir = scratch::dir(name);
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let colors = Colors::from([("sky".to_owned(), picked)]);
        write(&mut builder, &colors, &[]).unwrap();
        let envs = |data: Vec<u8>| Envs::read(&Sarc::new(&data[..]).unwrap()).unwrap();
        Some((
            envs(romfs.read(SKY_PACK).unwrap()),
            envs(builder.read(SKY_PACK).unwrap()),
        ))
    }

    /// A mod's pack could hold one, and following it would never end.
    #[test]
    fn a_palette_that_takes_from_itself_is_refused() {
        let mut pack = SarcWriter::new(roead::Endian::Little);
        for (name, parent) in [("FakeDay", "FakeNight"), ("FakeNight", "FakeDay")] {
            let parent = Byml::String(format!("Work/{PALETTES}{parent}.fake.gyml").into());
            let doc = BymlDoc {
                root: Byml::Map([(PARENT.into(), parent)].into_iter().collect()),
                endian: roead::Endian::Little,
                version: 7,
            };
            pack.add_file(format!("{PALETTES}{name}.fake.bgyml"), doc.to_binary());
        }
        let pack = pack.to_binary();
        let e = Envs::read(&Sarc::new(&pack[..]).unwrap()).err().unwrap();
        assert!(format!("{e:#}").contains("takes from itself"), "{e:#}");
    }

    /// What a tint shows: its light's shares of red, green and blue, and
    /// their sum.
    fn light(tint: Tint) -> ([f32; 3], f32) {
        let lit = shown(tint);
        let sum = lit.iter().sum::<f32>();
        (lit.map(|c| if sum > 0.0 { c / sum } else { 0.0 }), sum)
    }

    #[test]
    fn each_hour_takes_its_own_color_as_bright_as_it_was() {
        let picked = Picked {
            hex: "#ff0000".into(),
            split: vec!["#00ff00".into(), "#0000ff".into()],
        };
        let Some((old, new)) = seed("zootr-colors-sky", picked) else {
            return;
        };
        let mut seen = [0; 3];
        for name in old.0.keys() {
            let Some(slot) = slot(name) else { continue };
            seen[slot] += 1;
            for f in FIELDS {
                let (was, is) = (light(old.tint(name, f)), light(new.tint(name, f)));
                assert!((was.1 - is.1).abs() < 1e-3 * was.1.max(1.0), "{name} {f}");
                if is.1 > 0.0 {
                    assert!((is.0[slot] - 1.0).abs() < 1e-3, "{name} {f}: {:?}", is.0);
                }
            }
        }
        assert!(seen.iter().all(|&n| n >= 10), "{seen:?}");
    }

    /// Storms, ash, Ganon's sky, dungeons and scenes with a sky of their
    /// own, some of which take fields from a clear night.
    #[test]
    fn every_other_sky_stays_the_games() {
        let Some((old, new)) = seed("zootr-colors-sky-rest", Picked::of([255, 0, 0])) else {
            return;
        };
        let follows =
            |name: &str| slot(name).is_some() || scene_rest(name).is_some() && !old.0[name].tints();
        let mut kept = 0;
        for name in old.0.keys().filter(|n| !follows(n)) {
            kept += 1;
            for f in FIELDS {
                assert_eq!(new.tint(name, f), old.tint(name, f), "{name} {f}");
            }
        }
        assert!(kept > 100, "{kept}");
    }

    /// An hour left as it is keeps its own sky, though it takes fields
    /// from another hour's palette.
    #[test]
    fn an_hour_not_picked_stays_the_games() {
        let vanilla = &palette("sky").unwrap().vanilla;
        let picked = Picked {
            hex: hex([255, 0, 0]),
            split: vanilla[1..].iter().map(|c| hex(*c)).collect(),
        };
        let Some((old, new)) = seed("zootr-colors-sky-day", picked) else {
            return;
        };
        for name in old.0.keys().filter(|n| slot(n).is_some_and(|s| s != DAY)) {
            for f in FIELDS {
                assert_eq!(new.tint(name, f), old.tint(name, f), "{name} {f}");
            }
        }
    }
}
