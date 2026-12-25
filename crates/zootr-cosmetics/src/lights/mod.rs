//! Christmas lights in the towns: strings of bulbs, poles of our own and
//! the light they cast. Looks only, by romfs files: the hook patch never
//! differs by them. See
//! `superpowers/specs/2026-12-23-christmas-lights-design.md`.

mod cast;
mod layout;
mod look;
mod mesh;

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc};
use ounce_romfs::ModBuilder;

use crate::actors::{ACTOR_INFO, GAME_ACTOR_INFO, insert, row};
use crate::checks::{gate_eager, placement, triple};
use crate::known::{AreaName, MapName, actor, area, field, map};
use crate::modded::Mods;
use zootr_game::placed::static_file;
use zootr_game::saved::{self, Bool, Saved};

use layout::Layout;

/// A map that hangs lights.
struct Town {
    map: &'static MapName,
    /// The folder its files are in.
    area: &'static AreaName,
    /// Its file in `data/lights/`.
    layout: &'static str,
    /// The number its own actor and model go by.
    n: u8,
}

/// The burning Kakariko is a map of its own, and stays dark.
const TOWNS: [Town; 8] = [
    Town {
        map: map::KAKARIKO_VILLAGE_CHILD,
        area: area::KAKARIKO_VILLAGE,
        layout: "kakariko-village-child",
        n: 1,
    },
    Town {
        map: map::KAKARIKO_VILLAGE_ADULT,
        area: area::KAKARIKO_VILLAGE,
        layout: "kakariko-village-adult",
        n: 2,
    },
    Town {
        map: map::MARKET_CHILD,
        area: area::MARKET,
        layout: "market-child",
        n: 3,
    },
    Town {
        map: map::MARKET_ADULT,
        area: area::MARKET,
        layout: "market-adult",
        n: 4,
    },
    Town {
        map: map::KOKIRI_FOREST_CHILD,
        area: area::KOKIRI_FOREST,
        layout: "kokiri-forest",
        n: 5,
    },
    Town {
        map: map::KOKIRI_FOREST_ADULT,
        area: area::KOKIRI_FOREST,
        layout: "kokiri-forest",
        n: 6,
    },
    // Lon Lon Ranch is a part of the field.
    Town {
        map: map::HYRULE_FIELD_CHILD,
        area: area::HYRULE_FIELD,
        layout: "lon-lon-ranch",
        n: 7,
    },
    Town {
        map: map::HYRULE_FIELD_ADULT,
        area: area::HYRULE_FIELD,
        layout: "lon-lon-ranch",
        n: 8,
    },
];

/// While set, no town shows its lights.
pub const FLAG: Saved<Bool> = saved::LIGHTS_OFF;

impl Town {
    /// The half of its map that holds its scenery.
    fn banc(&self) -> String {
        static_file(self.area, self.map)
    }
}

/// The spoiler's section. Nothing for a seed without lights.
pub fn spoiler(on: bool) -> &'static str {
    match on {
        true => concat!(
            "\nChristmas lights\n  Kakariko Village\n  Market\n",
            "  Kokiri Forest\n  Lon Lon Ranch\n"
        ),
        false => "",
    }
}

/// Hangs the lights in every town, once a seed's own changes to its maps
/// are written. A town whose map a mod has stays dark.
pub fn write(builder: &mut ModBuilder, on: bool, modded: &[String]) -> Result<Vec<String>> {
    if !on {
        return Ok(Vec::new());
    }
    let mut mods = Mods::new("Christmas lights", modded);
    let towns = TOWNS.iter().filter(|t| !mods.have(&t.banc(), &t.banc()));
    let towns = towns.map(|t| Ok((t, Layout::read(t.layout)?)));
    let towns: Vec<_> = towns.collect::<Result<_>>()?;
    if towns.is_empty() {
        return Ok(mods.notes);
    }
    let furnace = look::Furnace::load(builder)?;
    furnace.write_shared(builder)?;
    let lit = towns.iter().filter(|(_, l)| l.casts());
    let lit: Vec<_> = lit.map(|(t, l)| (look::actor(t.n), l)).collect();
    if !lit.is_empty() && !mods.have(cast::RIGS, cast::RIGS) {
        cast::write(builder, &lit)?;
    }
    let mut rows = Vec::new();
    for (town, layout) in &towns {
        let middle = layout.middle();
        let model = furnace.model(layout, middle, town.n)?;
        furnace.write_town(builder, town.n, &model)?;
        place(builder, town, layout, middle)?;
        rows.push((look::actor(town.n), model.low, model.high));
    }
    list(builder, &rows)?;
    Ok(mods.notes)
}

/// What the suite asks of a whole mod: whether each town is lit.
#[cfg(any(test, feature = "fixture"))]
pub mod fixture {
    use ounce_formats::BymlDoc;
    use ounce_romfs::Romfs;

    use super::{Layout, TOWNS, cast, look};
    use crate::known::field;

    /// The rows the game's code has room for, in all its lists of light rigs
    /// together. One past that takes the place of the first.
    pub const ROOM: usize = 384;

    /// Each town's own actor, the file that places it and whether its strings
    /// cast light.
    pub fn towns() -> impl Iterator<Item = (String, String, bool)> {
        TOWNS.iter().map(|t| {
            let casts = Layout::read(t.layout).unwrap().casts();
            (look::actor(t.n), t.banc(), casts)
        })
    }

    /// The actor each row of those lists names, or nothing for a row that
    /// names none. `read` gives a file as the mod has it.
    pub fn rigs(romfs: &Romfs, read: impl Fn(&str) -> Vec<u8>) -> Vec<String> {
        let lists = romfs.files(&format!("{}GroupSetting", cast::DIR)).unwrap();
        let rows = |list: &String| {
            let doc = BymlDoc::parse(&read(list)).unwrap();
            let rows = &doc.root.as_map().unwrap()[field::LIGHT_RIG_SETTING_LIST.get()];
            let rows = rows.as_array().unwrap().iter().map(|row| {
                let actor = row.as_map().unwrap().get(field::ACTOR.get());
                actor.map_or(String::new(), |a| a.as_string().unwrap().to_string())
            });
            rows.collect::<Vec<_>>()
        };
        lists.iter().flat_map(rows).collect()
    }
}

/// The hash of a map's lights, then its poles'', then the walls' in them.
const HASHES: [u64; 3] = [
    0x5a4e_5831_4c49_4748,
    0x5a4e_5831_4c49_4750,
    0x5a4e_5831_4c49_4760,
];
/// The game's 4 m wall for Link alone, as thin as a pole.
const THIN: [f32; 3] = [0.075, 1.0, 0.075];

/// Places `town`'s lights at `middle`, and its poles.
fn place(builder: &mut ModBuilder, town: &Town, layout: &Layout, middle: [f32; 3]) -> Result<()> {
    let new = |name: &str, hash: u64, at: [f32; 3], more| {
        let mut actor = placement(name, hash, triple(at), triple([0.0; 3]), more);
        gate_eager(&mut actor, FLAG.name(), true)?;
        anyhow::Ok(actor)
    };
    let [lights, poles, walls] = HASHES;
    let mut actors = vec![new(&look::actor(town.n), lights, middle, vec![])?];
    // 1.0.0 has no such wall: Link walks through a pole there.
    let wall = actor::FLD_OBJ_AIR_WALL_PLAYER_GENERATE_NAV_MESH_DYNAMIC.within(builder.romfs());
    for (i, at) in (0..).zip(&layout.poles) {
        actors.push(new(
            actor::LAND_KAKARIKO_BANNER_POLE_A_01,
            poles + i,
            *at,
            vec![],
        )?);
        if let Some(wall) = wall {
            let thin = vec![("Scale", triple(THIN))];
            actors.push(new(wall, walls + i, *at, thin)?);
        }
    }
    let path = town.banc();
    let mut doc = BymlDoc::parse(&builder.read(&path)?)?;
    let list = doc.root.as_mut_map()?.get_mut("Actors");
    let list = list.with_context(|| format!("{path} places nothing"))?;
    list.as_mut_array()?.extend(actors);
    builder.write(&path, &doc.to_binary())
}

/// A point as the game's files spell one. Names this short aren't in
/// [`known`](crate::known).
fn axes(at: [f32; 3]) -> Byml {
    let axes = ["X", "Y", "Z"].into_iter().zip(at);
    Byml::from_iter(axes.map(|(k, v)| (k, Byml::Float(v))))
}

/// Lists each town's actor in the game's tables: the furnace's rows, with
/// its own model and the box that holds it.
fn list(builder: &mut ModBuilder, towns: &[(String, [f32; 3], [f32; 3])]) -> Result<()> {
    for table in [ACTOR_INFO, GAME_ACTOR_INFO] {
        let mut doc = BymlDoc::parse(&builder.read(table)?)?;
        let furnace = row(&doc, actor::LAND_GORON_GROUND_A_10)?;
        let rows = doc.root.as_array()?.len();
        for (name, low, high) in towns {
            let mut own = furnace.clone();
            if table == ACTOR_INFO {
                own.extend([
                    (field::FMDB_NAME.get().into(), Byml::String(name.into())),
                    (field::MODEL_PROJECT_NAME.get().into(), look::PROJECT.into()),
                    (field::MODEL_AABB_MIN.get().into(), axes(*low)),
                    (field::MODEL_AABB_MAX.get().into(), axes(*high)),
                ]);
            }
            insert(&mut doc, name, own)?;
        }
        // By rows: each costs the game more than its bytes.
        builder.scale(table, rows, rows + towns.len())?;
        builder.write(table, &doc.to_binary())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};
    use std::sync::OnceLock;

    use ounce_formats::{material_anim, materials, murmur3, positions, shapes_of, textures, vec3};
    use ounce_romfs::{Romfs, pack_path};

    use super::layout::Light;
    use super::*;
    use crate::game::Release;
    use crate::known::texture;

    type Files = BTreeMap<String, Vec<u8>>;

    /// The lights of `towns` alone, every other town's map a mod's, over what
    /// `before` wrote. And the notes.
    fn wrote(
        romfs: &Romfs,
        name: &str,
        towns: &[&Town],
        modded: &[String],
        before: impl Fn(&mut ModBuilder),
    ) -> (Files, Vec<String>) {
        let dir = scratch::dir(name);
        let mut builder = ModBuilder::new(romfs, &dir).unwrap();
        before(&mut builder);
        let others = TOWNS
            .iter()
            .filter(|t| !towns.iter().any(|own| own.n == t.n));
        let modded: Vec<_> = others.map(Town::banc).chain(modded.to_vec()).collect();
        let notes = write(&mut builder, true, &modded).unwrap();
        let paths = builder.written().iter().cloned();
        let files = paths.map(|p| (p.clone(), builder.read(&p).unwrap()));
        (files.collect(), notes)
    }

    /// Kakariko, which has all a town can: strings, poles, a topper and the
    /// light they cast.
    const KAKARIKO: &Town = &TOWNS[0];

    /// Its lights alone, hung once for all the tests.
    fn hung() -> Option<(Romfs, &'static Files)> {
        static HUNG: OnceLock<Files> = OnceLock::new();
        let romfs = crate::game::dev_dump()?;
        let files = HUNG.get_or_init(|| wrote(&romfs, "zootr-lights", &[KAKARIKO], &[], |_| ()).0);
        Some((romfs, files))
    }

    fn actors(data: &[u8]) -> Vec<Byml> {
        let doc = BymlDoc::parse(data).unwrap();
        crate::checks::actors(&doc.root).unwrap().to_vec()
    }

    fn gyaml(actor: &Byml) -> &str {
        actor.as_map().unwrap()["Gyaml"].as_string().unwrap()
    }

    /// The placements `files` add to `town`'s map.
    fn placed(romfs: &Romfs, files: &Files, town: &Town) -> Vec<Byml> {
        let path = town.banc();
        let old = actors(&romfs.read(&path).unwrap());
        let new = actors(&files[&path]);
        assert_eq!(old, new[..old.len()], "{path}: the game's own stay");
        new[old.len()..].to_vec()
    }

    #[test]
    fn off_writes_nothing() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-lights-off");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        assert!(write(&mut builder, false, &[]).unwrap().is_empty());
        assert!(builder.written().is_empty());
        assert_eq!(spoiler(false), "");
    }

    /// Goron City's furnace lends its model and textures: neither changes.
    #[test]
    fn only_the_town_the_actor_tables_and_the_rigs_change() {
        let Some((romfs, files)) = hung() else {
            return;
        };
        let shipped: BTreeSet<&str> = (files.keys().map(String::as_str))
            .filter(|p| romfs.read(p).is_ok())
            .collect();
        let town = KAKARIKO.banc();
        let listed = [&town, ACTOR_INFO, GAME_ACTOR_INFO, cast::RIGS];
        assert_eq!(shipped, BTreeSet::from(listed));
        assert!(files.len() > shipped.len());
    }

    #[test]
    fn a_town_hangs_its_strings_and_stands_its_poles() {
        let Some((romfs, files)) = hung() else {
            return;
        };
        let new = placed(&romfs, files, KAKARIKO);
        let names: Vec<_> = new.iter().map(gyaml).collect();
        let pole = actor::LAND_KAKARIKO_BANNER_POLE_A_01.get();
        // A wall inside each, or Link walks through it.
        let wall = actor::FLD_OBJ_AIR_WALL_PLAYER_GENERATE_NAV_MESH_DYNAMIC.get();
        assert_eq!(names, [&look::actor(KAKARIKO.n), pole, wall, pole, wall]);
        let hash = |a: &Byml| crate::checks::hash_of(a);
        let all = actors(&files[&KAKARIKO.banc()]);
        let hashes: BTreeSet<_> = all.iter().map(hash).collect();
        assert_eq!(hashes.len(), all.len(), "a hash twice");
    }

    /// 1.0.0 has no wall that stops Link in any map: its poles stand alone.
    #[test]
    fn the_first_build_hangs_them_with_no_wall_in_a_pole() {
        let Some(romfs) = crate::game::dev_dump_of(Release::V100) else {
            return;
        };
        let (files, _) = wrote(&romfs, "zootr-lights-first", &[KAKARIKO], &[], |_| ());
        let new = placed(&romfs, &files, KAKARIKO);
        let poles = actor::LAND_KAKARIKO_BANNER_POLE_A_01.get();
        let names: Vec<_> = new.iter().map(gyaml).collect();
        assert_eq!(names, [&look::actor(KAKARIKO.n), poles, poles]);
    }

    /// One flag shows and hides it all, and named for off: a save from
    /// before the lights holds it unset, which shows them.
    #[test]
    fn all_of_it_stands_until_the_off_flag_is_set() {
        let Some((romfs, files)) = hung() else {
            return;
        };
        for new in placed(&romfs, files, KAKARIKO) {
            let presence = new.as_map().unwrap()["Presence"].as_map().unwrap();
            let flag = presence[field::FLAG_NAME.get()].as_string().unwrap();
            assert_eq!(flag, FLAG.name());
            assert_eq!(presence[field::IS_NEGATION.get()], Byml::Bool(true));
        }
    }

    /// A town's own actor: its table rows, its pack and its model agree, and
    /// the box the game culls it by holds all of it.
    #[test]
    fn a_towns_actor_shows_a_model_of_our_own() {
        let Some((_, files)) = hung() else {
            return;
        };
        let table = |rel: &str| BymlDoc::parse(&files[rel]).unwrap();
        let name = look::actor(KAKARIKO.n);
        let pack = &files[&ounce_romfs::pack_file(&name)];
        let pack = ounce_romfs::ActorPack::from_bytes(&name, pack.clone()).unwrap();
        let (project, fmdb) = crate::actors::shown_model(&pack).unwrap().unwrap();
        let physics = crate::actors::path_of(&pack, crate::actors::PHYSICS);
        assert!(physics.is_err(), "no floor of the furnace's in the air");
        let info = row(&table(ACTOR_INFO), &name).unwrap();
        assert_eq!(info[field::FMDB_NAME.get()].as_string().unwrap(), &fmdb);
        row(&table(GAME_ACTOR_INFO), &name).unwrap();
        let model = &files[&crate::paths::model_file(&project, &fmdb)];
        let corner = |key: &crate::known::Name| {
            let corner = info[key.get()].as_map().unwrap();
            ["X", "Y", "Z"].map(|k| corner[k].as_float().unwrap())
        };
        let (lo, hi) = (corner(field::MODEL_AABB_MIN), corner(field::MODEL_AABB_MAX));
        let shown = look::lit(model).unwrap();
        assert_eq!(shown.len(), 5);
        let drawn = shapes_of(model).unwrap().into_iter().filter(|s| {
            !ounce_formats::lods(model, &s.name).unwrap()[0]
                .indices
                .is_empty()
        });
        let drawn: Vec<String> = drawn.map(|s| s.name).collect();
        let layout = Layout::read(KAKARIKO.layout).unwrap();
        // Two pairs of colors, the wire, and what tops the tree.
        assert!(layout.topper.is_some());
        assert_eq!(drawn.len(), 4, "{drawn:?}");
        // A model rounds a point this far from its middle by as much.
        const NEAR: f32 = 0.04;
        for p in drawn.iter().flat_map(|s| positions(model, s).unwrap()) {
            assert!(
                (0..3).all(|i| lo[i] - NEAR <= p[i] && p[i] <= hi[i] + NEAR),
                "{p:?}"
            );
        }
        let strings = layout.strings.iter().flat_map(|s| s.points.iter().copied());
        let (low, high) = vec3::bounds(strings);
        let off = vec3::dist(lo, hi) - vec3::dist(low, high);
        assert!((0.0..2.0).contains(&off), "{lo:?} {hi:?}");
        let sampled = materials(model).unwrap();
        let sampled = sampled.iter().flat_map(|m| m.textures.iter());
        for own in look::TEXTURES.map(|(_, own)| own) {
            assert!(sampled.clone().any(|t| t == own), "{own}");
        }
        for game in [
            texture::ROCK_GORON_COAL_A_ALB,
            texture::ROCK_GORON_COAL_D_EMC,
        ] {
            assert!(sampled.clone().all(|t| t != game.get()), "{game}");
        }
    }

    /// Red and blue, then green and gold: one pair bright, the other nearly
    /// out, and the Triforce as it is throughout.
    #[test]
    fn the_colors_take_turns_and_the_topper_stays_lit() {
        let Some((_, files)) = hung() else {
            return;
        };
        let anim = &files[&look::anim_file()];
        let model = &files[&crate::paths::model_file(look::PROJECT, &look::actor(1))];
        let lit = look::lit(model).unwrap();
        let glow = |group: usize, frame: f32| {
            let set = material_anim(anim, field::FLD_OBJ_AUTO_ANIM.get(), frame).unwrap();
            let set = set.into_iter().find(|p| p.material == lit[group].1);
            set.unwrap().values.into_iter().flatten().next().unwrap()
        };
        for frame in [0.0, 60.0, 119.0] {
            let (a, b) = (glow(0, frame), glow(1, frame));
            assert!(a.max(b) > 11.0 && a.min(b) < 1.0, "{frame}: {a} {b}");
            assert!((glow(2, frame) - look::GLOW).abs() < 0.01, "{frame}");
        }
        assert!(glow(0, 0.0) > 11.0 && glow(0, 60.0) < 1.0);
        // The loop has no jump in it.
        assert!((glow(0, 0.0) - glow(0, 120.0)).abs() < 0.01);
    }

    #[test]
    fn a_bulbs_color_glows_and_its_wire_is_dark() {
        let Some((_, files)) = hung() else {
            return;
        };
        let own = look::TEXTURES.map(|(_, own)| own);
        let glow = own.iter().find(|t| t.ends_with("Emc")).unwrap();
        let glow = textures(&files[&crate::textures::path(glow)]).unwrap();
        let glow = &glow[0];
        let at = |x: usize, y: usize| {
            let i = 4 * (y * glow.height / 4 * glow.width + (2 * x + 1) * glow.width / 8);
            [glow.rgba[i], glow.rgba[i + 1], glow.rgba[i + 2]].map(u32::from)
        };
        let [red, green, blue, gold] = [0, 1, 2, 3].map(|x| at(x, 1));
        assert!(red[0] > 200 && red[1] < 60 && red[2] < 60, "{red:?}");
        assert!(green[1] > 180 && green[0] < 60, "{green:?}");
        assert!(blue[2] > 200 && blue[0] < 80, "{blue:?}");
        assert!(gold[0] > 200 && gold[1] > 100 && gold[2] < 60, "{gold:?}");
        assert!(at(0, 3).iter().sum::<u32>() < 40, "{:?}", at(0, 3));
    }

    /// The rigs `data` lists.
    fn rigs(data: &[u8]) -> Vec<Byml> {
        let doc = BymlDoc::parse(data).unwrap();
        let list = &doc.root.as_map().unwrap()[field::LIGHT_RIG_SETTING_LIST.get()];
        list.as_array().unwrap().to_vec()
    }

    /// A light rig follows its actor, so the walls go dark with the bulbs.
    /// A row lights each bone whose name starts as it says, and every light
    /// is a bone of the town's own model: where the layout has it, turned
    /// the way it shines, and in one row.
    #[test]
    fn a_towns_light_is_its_own_actors() {
        let Some((romfs, files)) = hung() else {
            return;
        };
        let (old, new) = (
            rigs(&romfs.read(cast::RIGS).unwrap()),
            rigs(&files[cast::RIGS]),
        );
        assert_eq!(old, new[..old.len()], "the game's own stay");
        let name = look::actor(KAKARIKO.n);
        let actor = format!("/{name}.engine__actor__ActorParam.gyml");
        let text = |rig: &Byml, key: &crate::known::Name| {
            let field = rig.as_map().unwrap().get(key.get());
            field.map_or(String::new(), |t| t.as_string().unwrap().to_string())
        };
        let ours = new[old.len()..].iter();
        let ours: Vec<_> = (ours.filter(|r| text(r, field::ACTOR).ends_with(&actor))).collect();
        let model = &files[&crate::paths::model_file(look::PROJECT, &name)];
        let bones = ounce_formats::skeleton(model).unwrap();
        let layout = Layout::read(KAKARIKO.layout).unwrap();
        let middle = layout.middle();
        let lights: Vec<_> = layout.strings.iter().flat_map(|s| &s.lights).collect();
        assert_eq!(bones.names.len(), 1 + lights.len());
        for (light, (bone, at)) in (lights.iter()).zip(bones.names.iter().zip(&bones.bones).skip(1))
        {
            let on = ours
                .iter()
                .filter(|r| bone.starts_with(&text(r, field::BONE_PREFIX)));
            let on: Vec<_> = on.collect();
            assert_eq!(on.len(), 1, "{name}: {bone}");
            let rig = on[0].as_map().unwrap();
            assert_eq!(
                rig[field::IS_EXACT_MATCH_BONE_NAME.get()],
                Byml::Bool(false)
            );
            let (setting, hash, place, way) = match **light {
                Light::Spot([x, y, z, longitude, latitude]) => (
                    field::SPOT_LIGHT_RIG_SETTING,
                    field::SPOT_LIGHT_RIG_HASH,
                    [x, y, z],
                    Some([longitude, latitude].map(f32::to_radians)),
                ),
                Light::Point(at) => (
                    field::POINT_LIGHT_RIG_SETTING,
                    field::POINT_LIGHT_RIG_HASH,
                    at,
                    None,
                ),
            };
            let path = text(on[0], setting);
            assert_eq!(rig[hash.get()], Byml::U32(murmur3(&path)));
            assert!(files.contains_key(&pack_path(&path)), "{path}");
            let stands = vec3::add(at.map(|row| row[3]), middle);
            assert!(vec3::dist(stands, place) < 0.001, "{bone}");
            if let Some(way) = way {
                let setting = BymlDoc::parse(&files[&pack_path(&path)]).unwrap().root;
                let own = [field::LONGITUDE, field::LATITUDE].map(|key| {
                    let turned = setting.as_map().unwrap()[key.get()].as_float();
                    turned.unwrap().to_radians()
                });
                let own = aim(own);
                let shines = at.map(|row| vec3::dot([row[0], row[1], row[2]], own));
                let want = aim(way);
                assert!(vec3::dist(shines, want) < 0.001, "{bone}");
            }
        }
        assert_eq!(ours.len(), new.len() - old.len());
    }

    /// Which way a light shines, a map's or a rig's: its latitude tilts it
    /// from straight down, then its longitude turns it about the vertical.
    fn aim([longitude, latitude]: [f32; 2]) -> [f32; 3] {
        let ((sin, cos), (out, down)) = (longitude.sin_cos(), latitude.sin_cos());
        [sin * out, -down, cos * out]
    }

    /// A field the game never reads there is one spelled wrong.
    #[test]
    fn a_light_is_spelled_as_the_games_are() {
        let Some((romfs, files)) = hung() else {
            return;
        };
        let keys = |rows: &[Byml]| -> BTreeSet<String> {
            let rows = rows.iter().flat_map(|r| r.as_map().unwrap().keys());
            rows.map(|k| k.to_string()).collect()
        };
        for word in ["Spot", "Point"] {
            let dir = format!("{}{word}Setting", cast::DIR);
            let read = |data: Vec<u8>| BymlDoc::parse(&data).unwrap().root;
            let game = romfs.files(&dir).unwrap();
            let game: Vec<_> = game.iter().map(|f| read(romfs.read(f).unwrap())).collect();
            let ours = files.iter().filter(|(p, _)| p.starts_with(&dir));
            let ours: Vec<_> = ours.map(|(_, data)| read(data.clone())).collect();
            assert!(!ours.is_empty() && keys(&ours).is_subset(&keys(&game)));
        }
        let mut game = Vec::new();
        for group in romfs.files(&format!("{}GroupSetting", cast::DIR)).unwrap() {
            game.extend(rigs(&romfs.read(&group).unwrap()));
        }
        assert!(keys(&rigs(&files[cast::RIGS])).is_subset(&keys(&game)));
    }

    #[test]
    fn with_the_rigs_a_mods_the_strings_hang_and_the_walls_stay_dark() {
        let Some((romfs, all)) = hung() else {
            return;
        };
        let own = [cast::RIGS.to_string()];
        let (files, notes) = wrote(&romfs, "zootr-lights-rigs", &[KAKARIKO], &own, |_| ());
        assert!(notes.iter().any(|n| n.contains(cast::RIGS)), "{notes:?}");
        assert!(files.keys().all(|p| !p.starts_with(cast::DIR)));
        assert_eq!(files[&KAKARIKO.banc()], all[&KAKARIKO.banc()]);
    }

    /// A seed's own changes to a town's map are there before its lights.
    #[test]
    fn a_map_a_seed_changed_keeps_its_changes() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let town = KAKARIKO;
        let (files, _) = wrote(&romfs, "zootr-lights-seed", &[town], &[], |builder| {
            let mut doc = BymlDoc::parse(&builder.read(&town.banc()).unwrap()).unwrap();
            let first = &mut crate::checks::actors_mut(&mut doc.root).unwrap()[0];
            let first = first.as_mut_map().unwrap();
            first.insert("Gyaml".into(), Byml::String("FakeSeed_Chest".into()));
            builder.write(&town.banc(), &doc.to_binary()).unwrap();
        });
        let all = actors(&files[&town.banc()]);
        assert_eq!(gyaml(&all[0]), "FakeSeed_Chest");
        assert!(all.iter().any(|a| gyaml(a) == look::actor(town.n)));
    }

    #[test]
    fn a_town_a_mod_has_stays_dark_and_the_seed_says_so() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        // Every town dark: nothing at all is written.
        let (files, notes) = wrote(&romfs, "zootr-lights-modded", &[], &[], |_| ());
        assert!(notes[0].contains(&KAKARIKO.banc()), "{notes:?}");
        assert!(files.is_empty() && notes.len() == TOWNS.len());
    }

    #[test]
    fn a_town_that_casts_no_light_hangs_alone() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let casts = |t: &&Town| Layout::read(t.layout).unwrap().casts();
        let dark: Vec<_> = TOWNS.iter().filter(|t| !casts(t)).collect();
        let [last] = dark[..] else {
            panic!("{} towns cast no light", dark.len());
        };
        let (files, _) = wrote(&romfs, "zootr-lights-lone", &[last], &[], |_| ());
        assert!(files.contains_key(&last.banc()));
        assert!(files.keys().all(|p| !p.starts_with(cast::DIR)), "no rigs");
    }

    #[test]
    fn the_spoiler_names_each_town() {
        for town in [
            "Kakariko Village",
            "Market",
            "Kokiri Forest",
            "Lon Lon Ranch",
        ] {
            assert!(spoiler(true).contains(&format!("\n  {town}\n")), "{town}");
        }
    }
}
