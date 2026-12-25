//! The Difficulty settings that are data: Link's damage table, and each
//! enemy's health, speed and waits between attacks. Every number is worked
//! out from the dump's, so nothing scales twice. One-Hit KO is the hook's.
//!
//! An enemy's legs play at one rate whatever its speed is, so its walk is
//! sped up beside it, or it would glide.
//!
//! A file can serve several kinds, each with a copy in its pack. Every copy
//! gets the same edit, a boss's copy of a spawn's file among them.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result};
use ounce_formats::asb;
use ounce_formats::{Byml, BymlDoc, Fields};
use ounce_romfs::{ActorPack, ModBuilder, Romfs, pack_path};
use roead::byml::Map;

use crate::actors::{COMPONENTS, ENEMY, LINK};
use crate::flags::pack_actors;
use crate::known::{ActorName, actor, field};
use crate::settings::Difficulty;

/// Link's damage table, by its path in the pack.
const LINK_HURT: &str = "Life/DamageParameters/Player.game__life__DamageParameters.bgyml";

/// What a dungeon boss's files are named by. Some keep their health in
/// several actors, so all of them stay the game's.
const BOSS: &str = "DungeonBoss";

/// The files of what isn't beaten by its health: scrubs give up, flying
/// pots and false doors break like objects, Meg's copies are illusions, and
/// Dark Link takes Link's own health as the fight starts. Phantom Ganon's
/// horse keeps its boss's pace.
const LEFT: [&ActorName; 6] = [
    actor::ENEMY_FLYING_POT,
    actor::ENEMY_MIDDLE_BOSS_DARK_LINK,
    actor::ENEMY_MIDDLE_BOSS_POE_MEG_DUMMY,
    actor::ENEMY_PHANTOM_GANON_HORSE,
    actor::ENEMY_SCRUB_DEKU,
    actor::ENEMY_TRICKY_DOOR,
];

/// The folder of an enemy's health.
const LIFE: &str = "LifeParameters";
/// The folder of an enemy's speeds.
const MOVEMENT: &str = "MovementParam";

/// The waits most enemies share, which Link, horses and bosses read too.
const SHARED: &str = "Default";

/// Writes what `difficulty` changes, nothing at 100%.
pub fn write(builder: &mut ModBuilder, difficulty: Difficulty) -> Result<()> {
    let Difficulty {
        damage,
        health,
        speed,
        ..
    } = difficulty;
    let (damage, health, speed) = (damage.factor(), health.factor(), speed.factor());
    if damage != 1.0 {
        let link = ActorPack::load(builder.romfs(), LINK[0])?;
        change(builder, &link, &LINK.map(|p| p.get()), LINK_HURT, |m| {
            hurt(m, damage)
        })?;
    }
    if health == 1.0 && speed == 1.0 {
        return Ok(());
    }
    let names = every_enemy(builder.romfs())?;
    fight(builder, &enemies(builder.romfs(), names)?, health, speed)
}

/// Scales the health and the speed of `enemies` by these factors.
fn fight(builder: &mut ModBuilder, enemies: &Enemies, health: f32, speed: f32) -> Result<()> {
    for (path, names) in &enemies.files {
        let packs: Vec<&str> = names.iter().map(String::as_str).collect();
        let factor = match path.split('/').nth(1) {
            Some(LIFE) => health,
            _ => speed,
        };
        if factor != 1.0 {
            let first = &enemies.packs[packs[0]];
            change(builder, first, &packs, path, |m| scale(m, factor))?;
        }
    }
    if speed != 1.0 {
        for (graph, bytes) in graphs(builder.romfs(), enemies)? {
            keep_pace(builder, &graph, bytes, speed)?;
        }
    }
    Ok(())
}

/// The animation graphs the `enemies` whose speed is scaled play, each with
/// the dump's bytes.
fn graphs(romfs: &Romfs, enemies: &Enemies) -> Result<BTreeMap<String, Vec<u8>>> {
    let moved: BTreeSet<_> = (enemies.files.iter())
        .filter(|(path, _)| path.contains(MOVEMENT))
        .flat_map(|(_, packs)| packs)
        .collect();
    let mut out = BTreeMap::new();
    for name in moved {
        let param = enemies.packs[name].param()?;
        let graph = (param.get(COMPONENTS))
            .and_then(|c| c.text("ASRef"))
            .with_context(|| format!("{name} has no animation graph"))?;
        let graph = format!("{}.zs", pack_path(graph));
        if let Entry::Vacant(new) = out.entry(graph) {
            let bytes = romfs.read(new.key())?;
            new.insert(bytes);
        }
    }
    Ok(out)
}

/// Plays the walks of `graph`, whose dump bytes are `bytes`, `n` times as
/// fast.
fn keep_pace(builder: &mut ModBuilder, graph: &str, mut bytes: Vec<u8>, n: f32) -> Result<()> {
    let size = bytes.len();
    let added = asb::retime(&mut bytes, n, walks)?;
    if added == 0 {
        return Ok(());
    }
    // Its own entry sizes it.
    builder.write_unread_sized(graph, &bytes, graph, size)?;
    let room = (builder.entry(graph)).context("the graph has no size entry")?;
    builder.raise(graph, room + added * asb::NODE_COST)
}

/// Whether the clip named moves an enemy along the ground or through the
/// air at the speed the setting scales: not an attack, a jump or a turn on
/// the spot, which have their own timing.
fn walks(clip: &str) -> bool {
    let way = ["At", "Side", "Back", "Battle_", "Partial_Body_"]
        .iter()
        .find_map(|p| clip.strip_prefix(p))
        .unwrap_or(clip);
    let gait = way.split('_').next().unwrap_or_default();
    ["Walk", "Run", "Move", "Fly", "Swim", "Escape"].contains(&gait)
        && !clip.contains("Attack")
        && !clip.contains("Burned")
}

/// The enemy files a setting scales, and the dump's packs holding them.
struct Enemies {
    /// Each file, by its path, and the packs holding a copy.
    files: BTreeMap<String, Vec<String>>,
    packs: BTreeMap<String, ActorPack>,
}

/// Every actor that is an enemy.
fn every_enemy(romfs: &Romfs) -> Result<Vec<String>> {
    let names = pack_actors(romfs)?.into_iter();
    Ok(names.filter(|name| name.starts_with(ENEMY)).collect())
}

/// Every file a setting scales of the enemies in `names`, each pack read
/// once.
fn enemies(romfs: &Romfs, names: Vec<String>) -> Result<Enemies> {
    let mut out = Enemies {
        files: BTreeMap::new(),
        packs: BTreeMap::new(),
    };
    for name in names {
        let pack = ActorPack::load(romfs, &name)?;
        let held: Vec<String> = pack.files().into_iter().filter(|f| scaled(f)).collect();
        if held.is_empty() {
            continue;
        }
        for file in held {
            out.files.entry(file).or_default().push(name.clone());
        }
        out.packs.insert(name, pack);
    }
    Ok(out)
}

/// Whether a setting scales the pack file at `path`.
fn scaled(path: &str) -> bool {
    let mut parts = path.split('/').skip(1);
    let (Some(folder), Some(file)) = (parts.next(), parts.next()) else {
        return false;
    };
    let stem = file.split('.').next().unwrap_or_default();
    [LIFE, MOVEMENT, "AttackInterval"].contains(&folder)
        && !stem.contains(BOSS)
        && stem != SHARED
        && !LEFT.iter().any(|l| ***l == *stem)
}

/// Rewrites what `edit` changes of the dump's `param`, as `first` of `packs`
/// holds it, in each of them. Whatever else the seed wrote there stays.
fn change(
    builder: &mut ModBuilder,
    first: &ActorPack,
    packs: &[&str],
    param: &str,
    edit: impl Fn(&mut Map) -> Result<()>,
) -> Result<()> {
    let vanilla = Byml::from_binary(first.raw(param).context("no such param")?)?.into_map()?;
    let mut wanted = vanilla.clone();
    edit(&mut wanted)?;
    wanted.retain(|k, v| vanilla.get(k) != Some(v));
    if wanted.is_empty() {
        return Ok(());
    }
    builder.edit_param(packs, param, |now| {
        let mut doc = BymlDoc::parse(now)?;
        doc.root.as_mut_map()?.extend(wanted.clone());
        Ok(doc.to_binary())
    })
}

/// Link's damage table with every rate `n` times the game's.
fn hurt(table: &mut Map, n: f32) -> Result<()> {
    let outside = table
        .get_mut(&**field::EXTERNAL_DAMAGE_PARAMETERS)
        .context("no outside damage")?;
    let rates = outside
        .as_mut_map()?
        .get_mut(&**field::DAMAGE_RATES)
        .context("no damage rates")?;
    for rate in rates.as_mut_hash_map()?.values_mut() {
        *rate = Byml::Float(rate.as_float()? * n);
    }
    Ok(())
}

/// An enemy file with its numbers scaled by `n`: health and speeds times
/// it, waits divided by it.
fn scale(param: &mut Map, n: f32) -> Result<()> {
    for (key, value) in param.iter_mut() {
        let (by, least) = match key.as_str() {
            "MaxLife" => (n, 1),
            k if k.ends_with("Speed") => (n, 0),
            k if k.contains("Interval") => (1.0 / n, 0),
            _ => continue,
        };
        match value {
            // `round` takes a half up, away from zero.
            Byml::I32(v) => *v = ((*v as f32 * by).round() as i32).max(least),
            Byml::Float(v) => *v *= by,
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ounce_romfs::pack_file;

    use crate::settings::Percent;

    /// What a setting scales of these enemies alone.
    fn some(romfs: &Romfs, names: &[&ActorName]) -> Enemies {
        let names = names.iter().map(|n| n.to_string()).collect();
        enemies(romfs, names).unwrap()
    }

    /// `param` of `pack` as `dir`'s mod has it, or the dump without one.
    fn built(romfs: &Romfs, dir: &std::path::Path, pack: &str, param: &str) -> Map {
        let data = crate::game::read_built(romfs, dir, &pack_file(pack));
        let pack = ActorPack::from_bytes(pack, data).unwrap();
        Byml::from_binary(pack.raw(param).unwrap())
            .unwrap()
            .into_map()
            .unwrap()
    }

    fn vanilla(romfs: &Romfs, pack: &str, param: &str) -> Map {
        let pack = ActorPack::load(romfs, pack).unwrap();
        Byml::from_binary(pack.raw(param).unwrap())
            .unwrap()
            .into_map()
            .unwrap()
    }

    #[test]
    fn vanilla_and_one_hit_ko_write_no_pack() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for one_hit_ko in [false, true] {
            let dir = scratch::dir("zootr-difficulty-off");
            let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
            let picked = Difficulty {
                one_hit_ko,
                ..Default::default()
            };
            write(&mut builder, picked).unwrap();
            assert_eq!(builder.written().len(), 0, "{one_hit_ko}");
        }
    }

    #[test]
    fn link_s_rates_scale_in_every_pack_and_nothing_else_does() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for damage in [50, 75, 150, 1600].map(Percent) {
            let dir = scratch::dir("zootr-difficulty-damage");
            let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
            let picked = Difficulty {
                damage,
                ..Default::default()
            };
            write(&mut builder, picked).unwrap();
            builder.finish().unwrap();
            for pack in LINK {
                let was = vanilla(&romfs, pack, LINK_HURT);
                let mut now = built(&romfs, &dir, pack, LINK_HURT);
                assert_ne!(now, was, "{pack} {damage:?}");
                hurt(&mut now, 1.0 / damage.factor()).unwrap();
                assert_eq!(now, was, "{pack} {damage:?}");
            }
        }
    }

    fn life(n: i32) -> Map {
        Map::from_iter([("MaxLife".into(), Byml::I32(n))])
    }

    #[test]
    fn health_rounds_to_the_nearest_and_never_to_nothing() {
        let at = |n, factor| {
            let mut param = life(n);
            scale(&mut param, factor).unwrap();
            param
        };
        assert_eq!(at(9, 0.5), life(5));
        assert_eq!(at(18, 0.5), life(9));
        assert_eq!(at(1, 0.5), life(1));
        assert_eq!(at(18, 4.0), life(72));
    }

    #[test]
    fn bosses_and_what_health_doesn_t_beat_stay_the_game_s() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = enemies(&romfs, every_enemy(&romfs).unwrap()).unwrap().files;
        let has =
            |name: &str| (all.keys()).any(|p| p.contains(LIFE) && p.contains(&format!("/{name}.")));
        for kind in [actor::ENEMY_STALFOS, actor::ENEMY_SKULLTULA_GOLD] {
            assert!(has(kind), "{kind}");
        }
        for kind in LEFT.iter().chain(&[actor::ENEMY_DUNGEON_BOSS_GOHMA]) {
            assert!(!has(kind), "{kind}");
        }
        assert!(all.keys().all(|p| !p.contains("/Default.")));
        // Every copy is the same file, so one set of numbers fits them all.
        for (path, packs) in &all {
            let first = vanilla(&romfs, &packs[0], path);
            for pack in packs {
                assert_eq!(vanilla(&romfs, pack, path), first, "{pack} {path}");
            }
        }
    }

    #[test]
    fn a_walk_is_a_gait_and_never_an_attack() {
        for clip in ["Walk_F", "Run", "SideWalk_L"] {
            assert!(walks(clip), "{clip}");
        }
        for clip in ["RunMode", "MoveAttack", "Walk_FakeAttack", "Turn_L", "Wait"] {
            assert!(!walks(clip), "{clip}");
        }
    }

    #[test]
    fn walks_keep_pace_with_speed_and_nothing_else_changes() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let some = some(
            &romfs,
            &[
                actor::ENEMY_STALFOS,
                actor::ENEMY_WOLFOS,
                actor::ENEMY_MIDDLE_BOSS_DARK_LINK,
                actor::ENEMY_DUNGEON_BOSS_GOHMA,
            ],
        );
        let graphs = graphs(&romfs, &some).unwrap();
        let has = |pack: &str| graphs.contains_key(&format!("AS/{pack}.root.asb.zs"));
        assert!(has(actor::ENEMY_STALFOS) && has(actor::ENEMY_WOLFOS));
        for kind in [
            actor::ENEMY_MIDDLE_BOSS_DARK_LINK,
            actor::ENEMY_DUNGEON_BOSS_GOHMA,
        ] {
            assert!(!has(kind), "{kind}");
        }
        let rates = |b: &[u8]| asb::Asb::parse(b).unwrap().rates().unwrap();
        for speed in [25, 300].map(Percent) {
            let dir = scratch::dir("zootr-difficulty-pace");
            let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
            let sizes = |b: &ModBuilder| -> Vec<_> {
                let entries = graphs.keys().map(|g| b.entry(g).unwrap() as usize);
                entries.collect()
            };
            let before = sizes(&builder);
            fight(&mut builder, &some, 1.0, speed.factor()).unwrap();
            let grown = sizes(&builder).into_iter().zip(before).map(|(a, b)| a - b);
            let written = builder.finish().unwrap();
            let mut edited = 0;
            for ((graph, was), grown) in graphs.iter().zip(grown) {
                if !rates(was)
                    .iter()
                    .any(|(clip, r)| walks(clip) && r.is_some())
                {
                    assert!(!written.contains(graph), "{graph}");
                    continue;
                }
                edited += 1;
                let now = crate::game::read_built(&romfs, &dir, graph);
                let want: Vec<_> = (rates(was).into_iter())
                    .map(|(clip, rate)| {
                        let n = if walks(&clip) { speed.factor() } else { 1.0 };
                        (clip, rate.map(|r| r * n))
                    })
                    .collect();
                assert_eq!(rates(&now), want, "{graph} {speed:?}");
                let nodes = |b: &[u8]| asb::Asb::parse(b).unwrap().len();
                let room = (nodes(&now) - nodes(was)) * asb::NODE_COST as usize;
                // The file part is rounded to 32 bytes.
                assert!(grown + 32 > now.len() - was.len() + room, "{graph}");
            }
            assert_eq!(edited, 2);
        }
    }

    #[test]
    fn enemies_scale_once_and_beside_the_day_skulltulas() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-difficulty-enemies");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        crate::day_skulltulas::write(&mut builder).unwrap();
        let gold = pack_file(actor::ENEMY_SKULLTULA_GOLD);
        let awake = ActorPack::from_bytes("day", builder.read(&gold).unwrap()).unwrap();
        let some = some(&romfs, &[actor::ENEMY_SKULLTULA_GOLD, actor::ENEMY_STALFOS]);
        // Twice: the second write starts from the dump's numbers too.
        fight(&mut builder, &some, 4.0, 2.0).unwrap();
        fight(&mut builder, &some, 4.0, 2.0).unwrap();
        builder.finish().unwrap();
        for (path, packs) in some.files {
            let n = match path.contains(LIFE) {
                true => 4.0,
                false => 2.0,
            };
            let mut want = vanilla(&romfs, &packs[0], &path);
            scale(&mut want, n).unwrap();
            for pack in &packs {
                assert_eq!(built(&romfs, &dir, pack, &path), want, "{pack} {path}");
            }
        }
        let data = crate::game::read_built(&romfs, &dir, &gold);
        let both = ActorPack::from_bytes("both", data).unwrap();
        for file in awake.files().iter().filter(|f| !scaled(f)) {
            assert_eq!(both.raw(file), awake.raw(file), "{file}");
        }
    }
}
