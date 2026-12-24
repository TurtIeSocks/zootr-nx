//! Christmas lights in the towns: strings of bulbs, poles of our own and
//! the light they cast. Looks only, by romfs files: the hook patch never
//! differs by them. See
//! `superpowers/specs/2026-12-23-christmas-lights-design.md`.

mod cast;
mod layout;
mod look;
mod mesh;

use std::collections::BTreeMap;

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
    /// The map whose list of unseen lights it's lit by: its own, but where
    /// the game has one list for both ages.
    lit: &'static MapName,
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
        lit: map::KAKARIKO_VILLAGE_CHILD,
        layout: "kakariko-village-child",
        n: 1,
    },
    Town {
        map: map::KAKARIKO_VILLAGE_ADULT,
        area: area::KAKARIKO_VILLAGE,
        lit: map::KAKARIKO_VILLAGE_ADULT,
        layout: "kakariko-village-adult",
        n: 2,
    },
    Town {
        map: map::MARKET_CHILD,
        area: area::MARKET,
        lit: map::MARKET_CHILD,
        layout: "market-child",
        n: 3,
    },
    Town {
        map: map::MARKET_ADULT,
        area: area::MARKET,
        lit: map::MARKET_ADULT,
        layout: "market-adult",
        n: 4,
    },
    Town {
        map: map::KOKIRI_FOREST_CHILD,
        area: area::KOKIRI_FOREST,
        lit: map::KOKIRI_FOREST_CHILD,
        layout: "kokiri-forest",
        n: 5,
    },
    Town {
        map: map::KOKIRI_FOREST_ADULT,
        area: area::KOKIRI_FOREST,
        lit: map::KOKIRI_FOREST_CHILD,
        layout: "kokiri-forest",
        n: 6,
    },
    // Lon Lon Ranch is a part of the field.
    Town {
        map: map::HYRULE_FIELD_CHILD,
        area: area::HYRULE_FIELD,
        lit: map::HYRULE_FIELD_CHILD,
        layout: "lon-lon-ranch",
        n: 7,
    },
    Town {
        map: map::HYRULE_FIELD_ADULT,
        area: area::HYRULE_FIELD,
        lit: map::HYRULE_FIELD_CHILD,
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

    /// The list of unseen lights it's lit by.
    fn casts(&self) -> String {
        format!(
            "{}ScenePlacement/{}.game__gfx__LocationalLightScenePlacement.bgyml",
            cast::DIR,
            self.lit
        )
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
/// are written. A town whose map or list of lights a mod has stays dark.
pub fn write(builder: &mut ModBuilder, on: bool, modded: &[String]) -> Result<Vec<String>> {
    if !on {
        return Ok(Vec::new());
    }
    let mut mods = Mods::new("Christmas lights", modded);
    let mut free = |t: &&Town| ![t.banc(), t.casts()].iter().any(|p| mods.have(p, p));
    let towns = TOWNS.iter().filter(|t| free(t));
    let towns = towns.map(|t| Ok((t, Layout::read(t.layout)?)));
    let towns: Vec<_> = towns.collect::<Result<_>>()?;
    if towns.is_empty() {
        return Ok(mods.notes);
    }
    let furnace = look::Furnace::load(builder)?;
    furnace.write_shared(builder)?;
    // A list is lit only when every town it lights hangs its strings.
    let dark = |list: &String| {
        let hangs = |t: &Town| towns.iter().any(|(h, _)| h.map == t.map);
        TOWNS.iter().any(|t| t.casts() == *list && !hangs(t))
    };
    let lists = towns.iter().filter(|(_, l)| l.casts());
    let lists: BTreeMap<_, _> = lists.map(|(t, l)| (t.casts(), l)).collect();
    let lists: Vec<_> = lists.iter().filter(|(list, _)| !dark(list)).collect();
    if !lists.is_empty() {
        // Kakariko's list has a light of each kind, the forest's has none.
        cast::write_settings(builder, &TOWNS[0].casts())?;
    }
    for (list, layout) in lists {
        cast::write(builder, list, layout)?;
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

/// The hash of a map's lights, then its poles', then the walls' in them.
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
    use std::collections::BTreeSet;
    use std::sync::OnceLock;

    use ounce_formats::{material_anim, materials, positions, shapes_of, textures, vec3};
    use ounce_romfs::{Romfs, pack_path};

    use super::*;
    use crate::game::Release;
    use crate::known::texture;
    use crate::season::{self, Season};

    type Files = BTreeMap<String, Vec<u8>>;

    /// What `write` makes of a mod `before` wrote to, and its notes.
    fn wrote(
        romfs: &Romfs,
        name: &str,
        modded: &[String],
        before: impl Fn(&mut ModBuilder),
    ) -> (Files, Vec<String>) {
        let dir = scratch::dir(name);
        let mut builder = ModBuilder::new(romfs, &dir).unwrap();
        before(&mut builder);
        let notes = write(&mut builder, true, modded).unwrap();
        (held(&builder), notes)
    }

    fn held(builder: &ModBuilder) -> Files {
        let paths = builder.written().iter().cloned();
        paths
            .map(|p| {
                let data = builder.read(&p).unwrap();
                (p, data)
            })
            .collect()
    }

    /// The lights alone, hung once for all the tests.
    fn hung() -> Option<(Romfs, &'static Files)> {
        static HUNG: OnceLock<Files> = OnceLock::new();
        let romfs = crate::game::dev_dump()?;
        let files = HUNG.get_or_init(|| {
            let (files, notes) = wrote(&romfs, "zootr-lights", &[], |_| ());
            assert!(notes.is_empty(), "{notes:?}");
            files
        });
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

    /// Goron City's furnace lends its model and textures, and the burning
    /// Kakariko is a map beside these: neither changes. A game file does
    /// only where a town's lights are listed.
    #[test]
    fn only_the_towns_and_the_actor_tables_change() {
        let Some((romfs, files)) = hung() else {
            return;
        };
        let shipped: BTreeSet<&str> = (files.keys().map(String::as_str))
            .filter(|p| romfs.read(p).is_ok())
            .collect();
        let casts = |t: &&Town| Layout::read(t.layout).unwrap().casts();
        let lists = TOWNS.iter().filter(casts).map(Town::casts);
        let towns: Vec<_> = TOWNS.iter().map(Town::banc).chain(lists).collect();
        let mut listed: BTreeSet<&str> = towns.iter().map(String::as_str).collect();
        listed.extend([ACTOR_INFO, GAME_ACTOR_INFO]);
        assert_eq!(shipped, listed);
        assert!(files.len() > shipped.len());
    }

    #[test]
    fn each_town_hangs_its_strings_and_stands_its_poles() {
        let Some((romfs, files)) = hung() else {
            return;
        };
        for (town, poles) in TOWNS.iter().zip([2, 0, 0, 0, 0, 0, 0, 0]) {
            let new = placed(&romfs, files, town);
            let count = |name: &str| new.iter().filter(|a| gyaml(a) == name).count();
            assert_eq!(count(&look::actor(town.n)), 1);
            assert_eq!(count(actor::LAND_KAKARIKO_BANNER_POLE_A_01.get()), poles);
            // A wall inside each, or Link walks through it.
            let wall = actor::FLD_OBJ_AIR_WALL_PLAYER_GENERATE_NAV_MESH_DYNAMIC;
            assert_eq!(count(wall.get()), poles);
            assert_eq!(new.len(), 1 + 2 * poles);
            let hash = |a: &Byml| crate::checks::hash_of(a);
            let all = actors(&files[&town.banc()]);
            let hashes: BTreeSet<_> = all.iter().map(hash).collect();
            assert_eq!(hashes.len(), all.len(), "{}: a hash twice", town.map);
        }
    }

    /// 1.0.0 has no wall that stops Link in any map: its poles stand alone.
    #[test]
    fn the_first_build_hangs_them_with_no_wall_in_a_pole() {
        let Some(romfs) = crate::game::dev_dump_of(Release::V100) else {
            return;
        };
        let (files, _) = wrote(&romfs, "zootr-lights-first", &[], |_| ());
        let new = placed(&romfs, &files, &TOWNS[0]);
        let poles = actor::LAND_KAKARIKO_BANNER_POLE_A_01.get();
        let names: Vec<_> = new.iter().map(gyaml).collect();
        assert_eq!(names, [&look::actor(1), poles, poles]);
    }

    /// One flag shows and hides it all, and named for off: a save from
    /// before the lights holds it unset, which shows them.
    #[test]
    fn all_of_it_stands_until_the_off_flag_is_set() {
        let Some((romfs, files)) = hung() else {
            return;
        };
        for new in TOWNS.iter().flat_map(|t| placed(&romfs, files, t)) {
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
        for town in &TOWNS {
            let name = look::actor(town.n);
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
            let layout = Layout::read(town.layout).unwrap();
            // Two pairs of colors, the wire, and what tops a tree.
            let shapes = 3 + usize::from(layout.topper.is_some());
            assert_eq!(drawn.len(), shapes, "{drawn:?}");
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

    /// The unseen lights go in the map's list beside its own, each naming a
    /// setting the seed wrote.
    #[test]
    fn a_town_casts_light_beside_its_own() {
        let Some((romfs, files)) = hung() else {
            return;
        };
        let groups = |data: &[u8]| {
            let doc = BymlDoc::parse(data).unwrap();
            let groups = &doc.root.as_map().unwrap()[field::GROUP_SETTING.get()];
            groups.as_map().unwrap().clone()
        };
        // Every field the game gives a light, on one map or another.
        let mut game = BTreeSet::new();
        for list in romfs
            .files(&format!("{}ScenePlacement", cast::DIR))
            .unwrap()
        {
            let doc = BymlDoc::parse(&romfs.read(&list).unwrap()).unwrap();
            let groups = doc.root.as_map().unwrap().get(field::GROUP_SETTING.get());
            for group in groups.iter().flat_map(|g| g.as_map().unwrap().values()) {
                let lights = group.as_map().unwrap().get(field::PLACEMENT_SETTING.get());
                let lights = lights.iter().flat_map(|l| l.as_map().unwrap().values());
                game.extend(lights.flat_map(|l| l.as_map().unwrap().keys().cloned()));
            }
        }
        for town in &TOWNS {
            let layout = Layout::read(town.layout).unwrap();
            if !layout.casts() {
                continue;
            }
            let lights: usize = layout.strings.iter().map(|s| s.lights.len()).sum();
            let (old, mut new) = (
                groups(&romfs.read(&town.casts()).unwrap()),
                groups(&files[&town.casts()]),
            );
            let ours = new.remove(cast::GROUP).unwrap();
            assert_eq!(old, new, "{}: its own lights stay", town.map);
            let ours = &ours.as_map().unwrap()[field::PLACEMENT_SETTING.get()];
            let ours = ours.as_map().unwrap();
            assert_eq!(ours.len(), lights);
            for light in ours.values() {
                let light = light.as_map().unwrap();
                let at = light[field::POSITION.get()].as_map().unwrap();
                assert!(["X", "Y", "Z"].iter().all(|k| at.contains_key(*k)));
                assert!(light.keys().all(|k| game.contains(k)), "{light:?}");
                let keys = [field::SPOT_LIGHT_SETTING, field::POINT_LIGHT_SETTING];
                let mut settings = keys.iter().filter_map(|k| light.get(k.get()));
                let setting = settings.next().unwrap().as_string().unwrap();
                assert!(settings.next().is_none());
                let path = ounce_romfs::pack_path(setting);
                assert!(files.contains_key(&path), "{path} isn't written");
            }
        }
    }

    /// A seed's own changes to a town's map are there before its lights.
    #[test]
    fn a_map_a_seed_changed_keeps_its_changes() {
        let Some((romfs, _)) = hung() else {
            return;
        };
        let town = &TOWNS[0];
        let (files, _) = wrote(&romfs, "zootr-lights-seed", &[], |builder| {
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

    /// A map lights by the list its parameters name, which can be another
    /// map's.
    #[test]
    fn a_town_lights_by_the_list_its_map_names() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for town in &TOWNS {
            let mut path = format!(
                "Banc/GameBancParam/{}.game__banc__GameBancParam.bgyml",
                town.map
            );
            let list = loop {
                let doc = BymlDoc::parse(&romfs.read(&pack_path(&path)).unwrap()).unwrap();
                let root = doc.root.as_map().unwrap();
                let text = |key: &str| Some(root.get(key)?.as_string().unwrap().to_string());
                match text("LocationalLightScenePlacement") {
                    Some(list) => break list,
                    None => path = text("$parent").unwrap(),
                }
            };
            assert_eq!(pack_path(&list), town.casts(), "{}", town.map);
        }
    }

    /// Both ages of a place can share one list. With one age's map a mod's,
    /// it would light that age's walls with no bulbs beside them.
    #[test]
    fn a_list_two_towns_share_lights_both_or_neither() {
        let Some((romfs, all)) = hung() else {
            return;
        };
        let [.., child, adult] = &TOWNS;
        assert_eq!(child.casts(), adult.casts());
        let own = [child.banc()];
        let (files, notes) = wrote(&romfs, "zootr-lights-shared", &own, |_| ());
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(!files.contains_key(&adult.casts()));
        assert_eq!(files[&adult.banc()], all[&adult.banc()]);
    }

    #[test]
    fn a_town_a_mod_has_stays_dark_and_the_seed_says_so() {
        let Some((romfs, all)) = hung() else {
            return;
        };
        let [child, adult, ..] = &TOWNS;
        for modded in [child.banc(), child.casts()] {
            let own = [modded.clone()];
            let (files, notes) = wrote(&romfs, "zootr-lights-modded", &own, |_| ());
            assert_eq!(notes.len(), 1, "{notes:?}");
            assert!(notes[0].contains(&modded), "{notes:?}");
            assert!(!files.contains_key(&child.banc()) && !files.contains_key(&child.casts()));
            assert_eq!(files[&adult.banc()], all[&adult.banc()]);
        }
        // Every town dark: nothing at all is written.
        let every = TOWNS.map(|t| t.banc());
        let (files, notes) = wrote(&romfs, "zootr-lights-all-modded", &every, |_| ());
        assert!(files.is_empty() && notes.len() == TOWNS.len());
    }

    /// The forest's list has no light of the game's to size a setting by.
    #[test]
    fn the_forest_is_lit_with_every_other_town_a_mods() {
        let Some((romfs, all)) = hung() else {
            return;
        };
        let forest = |t: &&Town| t.lit.name() == map::KOKIRI_FOREST_CHILD.name();
        let (own, others): (Vec<_>, Vec<_>) = TOWNS.iter().partition(forest);
        let modded: Vec<_> = others.iter().map(|t| t.banc()).collect();
        let (files, _) = wrote(&romfs, "zootr-lights-forest", &modded, |_| ());
        assert_eq!(files[&own[0].casts()], all[&own[0].casts()]);
    }

    /// The adult's Market has no light of ours to size a setting by.
    #[test]
    fn a_town_that_casts_no_light_hangs_alone() {
        let Some((romfs, all)) = hung() else {
            return;
        };
        let casts = |t: &&Town| Layout::read(t.layout).unwrap().casts();
        let (others, dark): (Vec<_>, Vec<_>) = TOWNS.iter().partition(casts);
        let [last] = dark[..] else {
            panic!("{} towns cast no light", dark.len());
        };
        let modded: Vec<_> = others.iter().map(|t| t.banc()).collect();
        let (files, notes) = wrote(&romfs, "zootr-lights-lone", &modded, |_| ());
        assert_eq!(notes.len(), others.len(), "{notes:?}");
        assert_eq!(files[&last.banc()], all[&last.banc()]);
        assert!(files.keys().all(|p| !p.contains(cast::DIR)), "no settings");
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

    #[test]
    fn winter_writes_the_same_files_with_lights_and_without() {
        let Some((romfs, lights)) = hung() else {
            return;
        };
        let snow = |builder: &mut ModBuilder| {
            season::write(builder, Season::Winter, &[]).unwrap();
        };
        let dir = scratch::dir("zootr-lights-winter-alone");
        let mut alone = ModBuilder::new(&romfs, &dir).unwrap();
        snow(&mut alone);
        let winter = held(&alone);
        let (both, _) = wrote(&romfs, "zootr-lights-winter", &[], snow);
        assert_eq!(both.len(), winter.len() + lights.len());
        for (path, data) in winter.iter().chain(lights) {
            assert!(both[path] == *data, "{path}");
        }
    }
}
