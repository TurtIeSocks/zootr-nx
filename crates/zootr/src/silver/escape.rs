//! The well basement's way out. Link drops into the basement, and its only
//! way on is the basement puzzle's shutter: with the rupees moved, short of
//! five he's stuck, since a save or a game over keeps him there. So a warp
//! pad stands on the landing before the shutter while it's shut. It shows
//! the boss rooms' blue warp, and under it lies a copy of the well's own
//! front exit (its trigger, its exit actor and anchors, and the logic group
//! firing the actor as Link steps in), so it leaves for wherever the front
//! exit leads, the door shuffle's rewrite included. Each piece stands only
//! while the shutter's flag is unset. Every seed carries it.

use anyhow::{Context, Result, ensure};
use ounce_formats::{ActorPack, Byml, BymlDoc, ModBuilder, Romfs};

use super::static_banc;
use crate::checks::{self, GYAML, TRANSLATE, actors, hash_of};
use crate::gamedata::{GameData, Op};
use crate::known::{self, actor, field, map};
use crate::shows::rehash;
use crate::standins::{self, Tables, actor_path};

/// The pad's actor: the blue warp under a name of its own.
pub(crate) const PAD: &str = "RandoWellWarpPad";
/// The BoolExp the pieces stand by: true once the shutter is open.
pub(crate) const OPEN: &str = "Rando_WellBasementOpen";
/// The shutter's flag, a Bool known only by its hash.
const SHUTTER: u32 = 0x05fc_1b60;

/// The front exit's trigger, its exit actor and the actor's two anchors:
/// the one Link walks to as he leaves, and the horse's.
const AREA: u64 = 10131373846715432272;
const EXIT: u64 = 5879842905123968374;
const GO: u64 = 6639237235184058453;
const HORSE: u64 = 15229401860747797743;
const PIECES: [u64; 4] = [AREA, EXIT, GO, HORSE];

/// Where Link stands on the landing before the shutter, facing it (-X).
const SPOT: [f32; 3] = [-14.2, 88.2, -7.2];
/// The trigger's width and depth, the pad's.
const WIDE: f32 = 2.0;
/// How far under the floor the trigger's centre sits, as the front exit's
/// sits a metre under its anchors.
const UNDER: f32 = 1.0;
/// How far on toward the shutter Link walks as he leaves, as far as the
/// front exit's anchor lies on from its trigger.
const ON: f32 = 2.0;

/// The placement hash of `of`'s copy, or of the pad's (`0`).
pub fn copy_hash(of: u64) -> u64 {
    known::hash(&format!("silver/escape/{of}"))
}

/// [`OPEN`], reading the shutter's flag.
pub fn exps(gd: &GameData) -> Result<Vec<(String, Vec<Op>)>> {
    ensure!(
        gd.kind(SHUTTER) == Some("Bool"),
        "the well basement's shutter flag isn't a Bool"
    );
    Ok(vec![(OPEN.into(), vec![Op::Bool(SHUTTER)])])
}

/// Places the pad and the copied exit in `root` when `rel` is the well's
/// file holding the front exit. Whether it did.
pub fn place(rel: &str, root: &mut Byml) -> Result<bool> {
    if rel != static_banc(map::BOTTOM_OF_THE_WELL.get()) {
        return Ok(false);
    }
    let groups = root.as_map()?.get(field::AI_GROUPS.get());
    let groups = groups.map(Byml::as_array).transpose()?.unwrap_or_default();
    let group = (groups.iter())
        .find(|g| references(g).contains(&AREA))
        .context("no logic group fires the well's front exit")?;
    let mut group = group.clone();
    repoint(&mut group)?;

    let exit = (actors(root)?.iter())
        .find(|a| hash_of(a) == Some(EXIT))
        .context("no front exit in the well")?;
    let mut anchors = links(exit);
    anchors.sort();
    ensure!(anchors == [GO, HORSE], "the front exit links {anchors:?}");
    let mut copies: Vec<Byml> = (actors(root)?.iter())
        .filter(|a| hash_of(a).is_some_and(|h| PIECES.contains(&h)))
        .cloned()
        .collect();
    ensure!(copies.len() == PIECES.len(), "the front exit's pieces");
    let mut pad = (copies.iter())
        .find(|a| hash_of(a) == Some(GO))
        .cloned()
        .context("no anchor")?;
    for copy in &mut copies {
        let of = hash_of(copy).context("a piece with no hash")?;
        rehash(copy, copy_hash(of))?;
        relink(copy)?;
        let map = copy.as_mut_map()?;
        let at = match of {
            AREA => {
                let scale = map.get_mut("Scale").context("a trigger with no scale")?;
                let scale = scale.as_mut_array()?;
                scale[0] = Byml::Float(WIDE);
                scale[2] = Byml::Float(WIDE);
                [SPOT[0], SPOT[1] - UNDER, SPOT[2]]
            }
            GO => [SPOT[0] - ON, SPOT[1], SPOT[2]],
            _ => SPOT,
        };
        map.insert(TRANSLATE.into(), point(at));
        checks::gate(copy, OPEN, true)?;
    }
    let map = pad.as_mut_map()?;
    map.remove("Name");
    map.insert(GYAML.into(), Byml::String(PAD.into()));
    map.insert(TRANSLATE.into(), point(SPOT));
    rehash(&mut pad, copy_hash(0))?;
    checks::gate(&mut pad, OPEN, true)?;
    copies.push(pad);

    let map = root.as_mut_map()?;
    let list = map.get_mut(field::AI_GROUPS.get()).context("no groups")?;
    list.as_mut_array()?.push(group);
    let list = map.get_mut("Actors").context("no actors")?;
    list.as_mut_array()?.extend(copies);
    Ok(true)
}

/// Writes the pad's actor: the blue warp's pack under [`PAD`], with its
/// rows, as the silver markers are written from the rupee's.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder, tables: &mut Tables) -> Result<()> {
    let warp = actor::OBJ_WARP_POINT_A_01.get();
    let pack = ActorPack::load(romfs, warp)?;
    standins::write_clone(builder, &pack, PAD, files(&pack)?)?;
    tables.copy(PAD, warp)?;
    tables.name_itself(PAD)
}

/// The pad's own files over the warp's pack: its ActorParam, named after it.
fn files(warp: &ActorPack) -> Result<[(String, BymlDoc, String); 1]> {
    let like = actor_path(&warp.name);
    let param = warp.raw(&like).context("no warp actor")?;
    Ok([(actor_path(PAD), BymlDoc::parse(param)?, like)])
}

/// The placements a logic group's references name.
fn references(group: &Byml) -> Vec<u64> {
    (group.as_map().ok().and_then(|m| m.get("References")))
        .and_then(|r| r.as_array().ok())
        .into_iter()
        .flatten()
        .filter_map(|r| r.as_map().ok()?.get("Reference")?.as_int::<u64>().ok())
        .collect()
}

/// The group copied: its own hash, and each reference naming a copy.
fn repoint(group: &mut Byml) -> Result<()> {
    let map = group.as_mut_map()?;
    let hash = map.get("Hash").context("a group with no hash")?;
    map.insert("Hash".into(), Byml::U64(copy_hash(hash.as_int::<u64>()?)));
    let refs = map
        .get_mut("References")
        .context("a group naming nothing")?;
    for r in refs.as_mut_array()? {
        let r = r.as_mut_map()?;
        let of = r.get("Reference").context("a reference to nothing")?;
        let of = of.as_int::<u64>()?;
        ensure!(PIECES.contains(&of), "the exit's group names {of}");
        r.insert("Reference".into(), Byml::U64(copy_hash(of)));
    }
    Ok(())
}

/// The placements `actor` links.
fn links(actor: &Byml) -> Vec<u64> {
    let links = actor.as_map().ok().and_then(|m| m.get("Links"));
    let links = links.and_then(|l| l.as_array().ok()).map_or(&[][..], |l| l);
    (links.iter())
        .filter_map(|l| l.as_map().ok()?.get("Dst")?.as_int::<u64>().ok())
        .collect()
}

/// A copy's links, each end its copy.
fn relink(copy: &mut Byml) -> Result<()> {
    let Some(links) = copy.as_mut_map()?.get_mut("Links") else {
        return Ok(());
    };
    for link in links.as_mut_array()? {
        let link = link.as_mut_map()?;
        for end in ["Src", "Dst"] {
            let of = link.get(end).context("a link with an end missing")?;
            let of = of.as_int::<u64>()?;
            ensure!(PIECES.contains(&of), "the exit links {of}");
            link.insert(end.into(), Byml::U64(copy_hash(of)));
        }
    }
    Ok(())
}

fn point(at: [f32; 3]) -> Byml {
    Byml::Array(at.map(Byml::Float).to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::{load_banc, str_field, vec3};
    use crate::copies::Shows;
    use crate::entrances::{Entrances, Table, rewrite};
    use crate::game::dev_dump;
    use crate::world::presence_of;

    fn well() -> String {
        static_banc(map::BOTTOM_OF_THE_WELL.get())
    }

    fn find(root: &Byml, hash: u64) -> Option<Byml> {
        actors(root)
            .unwrap()
            .iter()
            .find(|a| hash_of(a) == Some(hash))
            .cloned()
    }

    fn groups(root: &Byml) -> &[Byml] {
        root.as_map().unwrap()[field::AI_GROUPS.get()]
            .as_array()
            .unwrap()
    }

    /// Each reference of `group`, as `(Path, Reference)`.
    fn named(group: &Byml) -> Vec<(String, u64)> {
        let refs = group.as_map().unwrap()["References"].as_array().unwrap();
        (refs.iter())
            .map(|r| {
                let path = str_field(r, "Path").unwrap().to_owned();
                (
                    path,
                    r.as_map().unwrap()["Reference"].as_int::<u64>().unwrap(),
                )
            })
            .collect()
    }

    #[test]
    fn the_basement_carries_a_way_out_while_its_shutter_is_shut() {
        let Some(romfs) = dev_dump() else { return };
        let rel = well();
        let vanilla = load_banc(&romfs, &rel).unwrap().root;
        let mut root = vanilla.clone();
        assert!(place(&rel, &mut root).unwrap());

        let mine: Vec<u64> = PIECES.iter().map(|&h| copy_hash(h)).collect();
        for (&of, &copy) in PIECES.iter().zip(&mine) {
            assert_eq!(find(&root, of), find(&vanilla, of), "{of} moved");
            assert!(find(&vanilla, copy).is_none(), "{copy} taken");
            let copy = find(&root, copy).unwrap_or_else(|| panic!("no copy of {of}"));
            let of = find(&vanilla, of).unwrap();
            assert_eq!(str_field(&copy, GYAML), str_field(&of, GYAML));
            let gate = presence_of(&copy).unwrap();
            assert!(gate.flag == OPEN && gate.negated, "{gate}");
            let at = vec3(&copy, TRANSLATE).unwrap();
            assert!(checks::flat(at, SPOT) < ON + 0.01, "{at:?}");
        }
        let exit = find(&root, mine[1]).unwrap();
        let vanilla_exit = find(&vanilla, EXIT).unwrap();
        assert_eq!(
            str_field(&exit, GYAML),
            Some(field::FIELD_AND_DUNGEON_ENTRANCE_EVENT_REQUEST_ACTOR.get())
        );
        assert_eq!(
            exit.as_map().unwrap()["Dynamic"],
            vanilla_exit.as_map().unwrap()["Dynamic"]
        );
        let mut linked = links(&exit);
        linked.sort();
        let mut anchors = vec![mine[2], mine[3]];
        anchors.sort();
        assert_eq!(linked, anchors);
        for anchor in anchors {
            let anchor = find(&root, anchor).unwrap();
            assert_eq!(
                str_field(&anchor, GYAML),
                Some(field::DESTINATION_ANCHOR.get())
            );
        }
        let area = find(&root, mine[0]).unwrap();
        assert_eq!(str_field(&area, GYAML), Some(actor::AREA.get()));
        let scale = vec3(&area, "Scale").unwrap();
        assert_eq!((scale[0], scale[2]), (WIDE, WIDE));

        let pad = find(&root, copy_hash(0)).unwrap();
        assert_eq!(str_field(&pad, GYAML), Some(PAD));
        assert_eq!(vec3(&pad, TRANSLATE), Some(SPOT));
        let gate = presence_of(&pad).unwrap();
        assert!(gate.flag == OPEN && gate.negated, "{gate}");

        let (before, after) = (groups(&vanilla), groups(&root));
        assert_eq!(after.len(), before.len() + 1);
        assert_eq!(after[..before.len()], before[..]);
        let copy = after.last().unwrap();
        let logic = str_field(copy, "Logic").unwrap();
        let module = field::COMMON_FIELD_DUNGEON_ENTRANCE_SET_BAD1_LOGIC_MODULE.get();
        assert!(logic.ends_with(&format!("/{module}.ain")), "{logic}");
        let of = (before.iter())
            .find(|g| str_field(g, "Logic") == Some(logic))
            .unwrap();
        assert_ne!(copy.as_map().unwrap()["Hash"], of.as_map().unwrap()["Hash"]);
        let want: Vec<(String, u64)> = (named(of).into_iter())
            .map(|(path, h)| (path, copy_hash(h)))
            .collect();
        assert_eq!(named(copy), want);
        let refs: Vec<u64> = named(copy).into_iter().map(|(_, h)| h).collect();
        assert_eq!(refs, [mine[0], mine[1]]);
    }

    #[test]
    fn only_the_wells_file_carries_the_way_out() {
        let mut root = Byml::Map(Default::default());
        let fake = static_banc("FakeWell");
        assert!(!place(&fake, &mut root).unwrap());
    }

    #[test]
    fn the_pieces_stand_by_the_shutters_flag() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        assert_eq!(exps(&gd).unwrap(), [(OPEN.into(), vec![Op::Bool(SHUTTER)])]);
    }

    #[test]
    fn the_pad_shows_the_blue_warp() {
        let Some(romfs) = dev_dump() else { return };
        let warp = ActorPack::load(&romfs, actor::OBJ_WARP_POINT_A_01.get()).unwrap();
        let pad = standins::clone_pack(&warp, PAD, files(&warp).unwrap()).unwrap();
        let (shows, theirs) = (Shows::actor(&pad).unwrap(), Shows::actor(&warp).unwrap());
        assert_eq!((shows.project, shows.fmdb), (theirs.project, theirs.fmdb));
    }

    #[test]
    fn with_doors_shuffled_the_way_out_leads_where_the_front_exit_does() {
        let Some(romfs) = dev_dump() else { return };
        let rel = well();
        let mut root = load_banc(&romfs, &rel).unwrap().root;
        let vanilla = find(&root, EXIT).unwrap().as_map().unwrap()["Dynamic"].clone();
        assert!(place(&rel, &mut root).unwrap());
        let table = Table::read(&romfs).unwrap();
        let doors = Entrances::swapped(&table, "bottom-of-the-well", "deku-tree");
        assert_eq!(rewrite(&rel, &mut root, &doors, &table).unwrap(), 2);
        let dynamic = |h| find(&root, h).unwrap().as_map().unwrap()["Dynamic"].clone();
        assert_ne!(dynamic(EXIT), vanilla);
        assert_eq!(dynamic(copy_hash(EXIT)), dynamic(EXIT));
        let start = field::NEXT_START_POS_NAME.get();
        let lands = |h| str_field(&dynamic(h), start).map(str::to_owned);
        assert_eq!(
            lands(copy_hash(EXIT)).as_deref(),
            Some(field::FRONT_DEKU_TREE.get())
        );
    }
}
