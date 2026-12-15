//! Ways out of places that strand Link. Each is a warp pad showing the boss
//! rooms' blue warp, and under it a copy of one of the place's exits (its
//! trigger, its exit actor and anchors, and the logic group firing the
//! actor as Link steps in), so it leaves for wherever that exit leads, the
//! door shuffle's rewrite included. Each piece stands only until the
//! place's own way out opens. Every randomizer carries both, whatever it
//! moved (the maintainer, 2026-12-15). A Vanilla+ game has neither.
//!
//! - The well's basement. Link drops in, and its only way on is the
//!   basement puzzle's shutter: with the rupees moved, short of five he's
//!   stuck, since a save or a game over keeps him there. The pad stands on
//!   the landing before the shutter while it's shut, and leaves by the
//!   well's front exit.
//! - Dampe's grave. Link drops in, and its way out climbs the broken stairs
//!   by the Hookshot: with the race's Hookshot moved, he's stuck the same
//!   way. The pad stands past the goal chest until he owns a Hookshot or a
//!   Longshot, and leaves by the windmill exit.

use anyhow::{Context, Result, ensure};
use ounce_formats::{ActorPack, Byml, BymlDoc, ModBuilder, Romfs};

use crate::checks::{self, GYAML, TRANSLATE, actors, hash_of};
use crate::gamedata::{GameData, Op};
use crate::known::{self, Name, actor, field, flag, item, map};
use crate::shows::rehash;
use crate::silver::static_banc;
use crate::standins::{self, Tables, actor_path};

/// A way out.
pub(crate) struct Escape {
    /// What its copies' hashes are made from.
    key: &'static str,
    /// The Banc file holding the exit it copies.
    file: fn() -> String,
    /// The pad's actor: the blue warp under a name of its own.
    pad: &'static str,
    /// The BoolExp its pieces stand by: true once the place's own way out
    /// opens.
    open: &'static str,
    /// What [`Escape::open`] reads.
    reads: fn(&GameData) -> Result<Vec<Op>>,
    /// The exit's trigger, its exit actor and the actor's two anchors: the
    /// one Link walks to as he leaves, and the horse's.
    pieces: [u64; 4],
    /// Where Link stands on the pad.
    spot: [f32; 3],
    /// How far, and which way, Link walks off the pad as he leaves.
    on: [f32; 3],
}

const AREA: usize = 0;
const EXIT: usize = 1;
const GO: usize = 2;
const HORSE: usize = 3;

/// The trigger's width and depth: the middle of the light alone, so Link can
/// walk up beside the pad without leaving (the maintainer, 2026-12-15).
const WIDE: f32 = 0.5;
/// How far under the floor the trigger's centre sits, as the well's front
/// exit's sits a metre under its anchors.
const UNDER: f32 = 1.0;

/// The well's shutter flag, a Bool known only by its hash.
const SHUTTER: u32 = 0x05fc_1b60;

pub(crate) static ESCAPES: [Escape; 2] = [
    Escape {
        key: "silver/escape",
        file: well,
        pad: "RandoWellWarpPad",
        open: "Rando_WellBasementOpen",
        reads: shutter,
        pieces: [
            10131373846715432272,
            5879842905123968374,
            6639237235184058453,
            15229401860747797743,
        ],
        // On the landing before the shutter, facing it (-X), and on toward
        // it as far as the front exit's anchor lies on from its trigger.
        spot: [-14.2, 88.2, -7.2],
        on: [-2.0, 0.0, 0.0],
    },
    Escape {
        key: "escape/dampe",
        file: grave,
        pad: "RandoDampeWarpPad",
        open: "Rando_DampeGraveHooked",
        reads: hooked,
        pieces: [
            11931291146947324242,
            1143018541481239924,
            394881249205044649,
            10955580009329207023,
        ],
        // On the flat floor past the goal chest (x -6.0), short of the
        // broken stairs (from x -12.0), facing them (-X).
        spot: [-10.5, 82.5, 77.6],
        on: [-1.0, 0.0, 0.0],
    },
];

fn well() -> String {
    static_banc(map::BOTTOM_OF_THE_WELL.get())
}

fn grave() -> String {
    format!(
        "Banc/{}/{}_Static.bcett.byml.zs",
        flag::GRAVEYARD,
        map::GRAVEYARD_ADULT
    )
}

/// The well's shutter, open.
fn shutter(gd: &GameData) -> Result<Vec<Op>> {
    ensure!(
        gd.kind(SHUTTER) == Some("Bool"),
        "the well basement's shutter flag isn't a Bool"
    );
    Ok(vec![Op::Bool(SHUTTER)])
}

/// A Hookshot of either level, owned.
fn hooked(gd: &GameData) -> Result<Vec<Op>> {
    let got = |item: &Name| Op::read(gd, &format!("IsGet.{item}"));
    Ok(vec![got(item::HOOKSHOT)?, got(item::LONGSHOT)?, Op::Or])
}

impl Escape {
    /// The placement hash of `of`'s copy, or of the pad's (`0`).
    fn copy_hash(&self, of: u64) -> u64 {
        known::hash(&format!("{}/{of}", self.key))
    }

    /// Places the pad and the copied exit in `root`.
    fn place(&self, root: &mut Byml) -> Result<()> {
        let groups = root.as_map()?.get(field::AI_GROUPS.get());
        let groups = groups.map(Byml::as_array).transpose()?.unwrap_or_default();
        let group = (groups.iter())
            .find(|g| references(g).contains(&self.pieces[AREA]))
            .with_context(|| format!("no logic group fires {}'s exit", self.pad))?;
        let mut group = group.clone();
        self.repoint(&mut group)?;

        let exit = (actors(root)?.iter())
            .find(|a| hash_of(a) == Some(self.pieces[EXIT]))
            .with_context(|| format!("no exit for {}", self.pad))?;
        let mut anchors = links(exit);
        anchors.sort();
        let mut want = [self.pieces[GO], self.pieces[HORSE]];
        want.sort();
        ensure!(anchors == want, "{}'s exit links {anchors:?}", self.pad);
        let mut copies: Vec<Byml> = (actors(root)?.iter())
            .filter(|a| hash_of(a).is_some_and(|h| self.pieces.contains(&h)))
            .cloned()
            .collect();
        ensure!(
            copies.len() == self.pieces.len(),
            "{}'s exit pieces",
            self.pad
        );
        let mut pad = (copies.iter())
            .find(|a| hash_of(a) == Some(self.pieces[GO]))
            .cloned()
            .context("no anchor")?;
        let spot = self.spot;
        for copy in &mut copies {
            let of = hash_of(copy).context("a piece with no hash")?;
            rehash(copy, self.copy_hash(of))?;
            self.relink(copy)?;
            let map = copy.as_mut_map()?;
            let at = if of == self.pieces[AREA] {
                let scale = map.get_mut("Scale").context("a trigger with no scale")?;
                let scale = scale.as_mut_array()?;
                scale[0] = Byml::Float(WIDE);
                scale[2] = Byml::Float(WIDE);
                [spot[0], spot[1] - UNDER, spot[2]]
            } else if of == self.pieces[GO] {
                [0, 1, 2].map(|i| spot[i] + self.on[i])
            } else {
                spot
            };
            map.insert(TRANSLATE.into(), point(at));
            checks::gate(copy, self.open, true)?;
        }
        let map = pad.as_mut_map()?;
        map.remove("Name");
        map.insert(GYAML.into(), Byml::String(self.pad.into()));
        map.insert(TRANSLATE.into(), point(spot));
        rehash(&mut pad, self.copy_hash(0))?;
        checks::gate(&mut pad, self.open, true)?;
        copies.push(pad);

        let map = root.as_mut_map()?;
        let list = map.get_mut(field::AI_GROUPS.get()).context("no groups")?;
        list.as_mut_array()?.push(group);
        let list = map.get_mut("Actors").context("no actors")?;
        list.as_mut_array()?.extend(copies);
        Ok(())
    }

    /// The group copied: its own hash, and each reference naming a copy.
    fn repoint(&self, group: &mut Byml) -> Result<()> {
        let map = group.as_mut_map()?;
        let hash = map.get("Hash").context("a group with no hash")?;
        map.insert(
            "Hash".into(),
            Byml::U64(self.copy_hash(hash.as_int::<u64>()?)),
        );
        let refs = map
            .get_mut("References")
            .context("a group naming nothing")?;
        for r in refs.as_mut_array()? {
            let r = r.as_mut_map()?;
            let of = r.get("Reference").context("a reference to nothing")?;
            let of = of.as_int::<u64>()?;
            ensure!(self.pieces.contains(&of), "the exit's group names {of}");
            r.insert("Reference".into(), Byml::U64(self.copy_hash(of)));
        }
        Ok(())
    }

    /// A copy's links, each end its copy.
    fn relink(&self, copy: &mut Byml) -> Result<()> {
        let Some(links) = copy.as_mut_map()?.get_mut("Links") else {
            return Ok(());
        };
        for link in links.as_mut_array()? {
            let link = link.as_mut_map()?;
            for end in ["Src", "Dst"] {
                let of = link.get(end).context("a link with an end missing")?;
                let of = of.as_int::<u64>()?;
                ensure!(self.pieces.contains(&of), "the exit links {of}");
                link.insert(end.into(), Byml::U64(self.copy_hash(of)));
            }
        }
        Ok(())
    }

    /// The pad's own files over the warp's pack: its ActorParam, named
    /// after it.
    fn files(&self, warp: &ActorPack) -> Result<[(String, BymlDoc, String); 1]> {
        let like = actor_path(&warp.name);
        let param = warp.raw(&like).context("no warp actor")?;
        Ok([(actor_path(self.pad), BymlDoc::parse(param)?, like)])
    }
}

/// Each escape's BoolExp.
pub fn exps(gd: &GameData) -> Result<Vec<(String, Vec<Op>)>> {
    (ESCAPES.iter())
        .map(|e| Ok((e.open.into(), (e.reads)(gd)?)))
        .collect()
}

/// Places a pad and its copied exit in `root` when `rel` is a file holding
/// an exit an escape copies. Whether it did.
pub fn place(rel: &str, root: &mut Byml) -> Result<bool> {
    let mut placed = false;
    for escape in ESCAPES.iter().filter(|e| (e.file)() == rel) {
        escape.place(root)?;
        placed = true;
    }
    Ok(placed)
}

/// Writes each pad's actor: the blue warp's pack under its own name, with
/// its rows, as the silver markers are written from the rupee's.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder, tables: &mut Tables) -> Result<()> {
    let warp = actor::OBJ_WARP_POINT_A_01.get();
    let pack = ActorPack::load(romfs, warp)?;
    for escape in &ESCAPES {
        standins::write_clone(builder, &pack, escape.pad, escape.files(&pack)?)?;
        tables.copy(escape.pad, warp)?;
        tables.name_itself(escape.pad)?;
    }
    Ok(())
}

/// The pack [`write`] makes for each pad.
#[cfg(test)]
pub(crate) fn pad_packs() -> [String; 2] {
    ESCAPES.each_ref().map(|e| ounce_formats::pack_file(e.pad))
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

/// The placements `actor` links.
fn links(actor: &Byml) -> Vec<u64> {
    let links = actor.as_map().ok().and_then(|m| m.get("Links"));
    let links = links.and_then(|l| l.as_array().ok()).map_or(&[][..], |l| l);
    (links.iter())
        .filter_map(|l| l.as_map().ok()?.get("Dst")?.as_int::<u64>().ok())
        .collect()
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

    fn well() -> &'static Escape {
        &ESCAPES[0]
    }

    fn grave() -> &'static Escape {
        &ESCAPES[1]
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

    /// `escape`'s file carries its pad and its exit's copies, each gated on
    /// its BoolExp and wired only to the copies, the vanilla pieces left as
    /// they were.
    fn carries_its_way_out(romfs: &Romfs, escape: &Escape) {
        let rel = (escape.file)();
        let vanilla = load_banc(romfs, &rel).unwrap().root;
        let mut root = vanilla.clone();
        assert!(place(&rel, &mut root).unwrap());

        let pieces = escape.pieces;
        let mine: Vec<u64> = pieces.iter().map(|&h| escape.copy_hash(h)).collect();
        let on = escape.on.iter().map(|v| v * v).sum::<f32>().sqrt();
        for (&of, &copy) in pieces.iter().zip(&mine) {
            assert_eq!(find(&root, of), find(&vanilla, of), "{of} moved");
            assert!(find(&vanilla, copy).is_none(), "{copy} taken");
            let copy = find(&root, copy).unwrap_or_else(|| panic!("no copy of {of}"));
            let of = find(&vanilla, of).unwrap();
            assert_eq!(str_field(&copy, GYAML), str_field(&of, GYAML));
            let gate = presence_of(&copy).unwrap();
            assert!(gate.flag == escape.open && gate.negated, "{gate}");
            let at = vec3(&copy, TRANSLATE).unwrap();
            assert!(checks::flat(at, escape.spot) < on + 0.01, "{at:?}");
        }
        let exit = find(&root, mine[EXIT]).unwrap();
        let vanilla_exit = find(&vanilla, pieces[EXIT]).unwrap();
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
        let mut anchors = vec![mine[GO], mine[HORSE]];
        anchors.sort();
        assert_eq!(linked, anchors);
        for anchor in anchors {
            let anchor = find(&root, anchor).unwrap();
            assert_eq!(
                str_field(&anchor, GYAML),
                Some(field::DESTINATION_ANCHOR.get())
            );
        }
        let area = find(&root, mine[AREA]).unwrap();
        assert_eq!(str_field(&area, GYAML), Some(actor::AREA.get()));
        let scale = vec3(&area, "Scale").unwrap();
        assert_eq!((scale[0], scale[2]), (WIDE, WIDE));
        let go = vec3(&find(&root, mine[GO]).unwrap(), TRANSLATE).unwrap();
        assert_eq!(go, [0, 1, 2].map(|i| escape.spot[i] + escape.on[i]));

        let pad = find(&root, escape.copy_hash(0)).unwrap();
        assert_eq!(str_field(&pad, GYAML), Some(escape.pad));
        assert_eq!(vec3(&pad, TRANSLATE), Some(escape.spot));
        let gate = presence_of(&pad).unwrap();
        assert!(gate.flag == escape.open && gate.negated, "{gate}");

        let (before, after) = (groups(&vanilla), groups(&root));
        assert_eq!(after.len(), before.len() + 1);
        assert_eq!(after[..before.len()], before[..]);
        let copy = after.last().unwrap();
        let logic = str_field(copy, "Logic").unwrap();
        let module = field::COMMON_FIELD_DUNGEON_ENTRANCE_SET_BAD1_LOGIC_MODULE.get();
        assert!(logic.ends_with(&format!("/{module}.ain")), "{logic}");
        let of = (before.iter())
            .find(|g| references(g).contains(&pieces[AREA]))
            .unwrap();
        assert_ne!(copy.as_map().unwrap()["Hash"], of.as_map().unwrap()["Hash"]);
        let want: Vec<(String, u64)> = (named(of).into_iter())
            .map(|(path, h)| (path, escape.copy_hash(h)))
            .collect();
        assert_eq!(named(copy), want);
        let refs: Vec<u64> = named(copy).into_iter().map(|(_, h)| h).collect();
        assert_eq!(refs, [mine[AREA], mine[EXIT]]);
    }

    #[test]
    fn the_basement_carries_a_way_out_while_its_shutter_is_shut() {
        let Some(romfs) = dev_dump() else { return };
        carries_its_way_out(&romfs, well());
    }

    #[test]
    fn dampes_grave_carries_a_way_out_until_link_owns_a_hookshot() {
        let Some(romfs) = dev_dump() else { return };
        carries_its_way_out(&romfs, grave());
    }

    #[test]
    fn the_wells_copies_keep_their_hashes() {
        // Saves and the app know the well's pad by these.
        assert_eq!(
            well().copy_hash(0),
            known::hash(&format!("silver/escape/{}", 0))
        );
        assert_eq!(well().pad, "RandoWellWarpPad");
        assert_eq!(well().open, "Rando_WellBasementOpen");
    }

    #[test]
    fn only_an_escapes_file_carries_a_way_out() {
        let mut root = Byml::Map(Default::default());
        let fake = static_banc("FakeWell");
        assert!(!place(&fake, &mut root).unwrap());
    }

    #[test]
    fn each_escape_stands_by_its_own_flags() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let got = |item: &Name| Op::read(&gd, &format!("IsGet.{item}")).unwrap();
        assert_eq!(
            exps(&gd).unwrap(),
            [
                (well().open.into(), vec![Op::Bool(SHUTTER)]),
                (
                    grave().open.into(),
                    vec![got(item::HOOKSHOT), got(item::LONGSHOT), Op::Or]
                ),
            ]
        );
    }

    #[test]
    fn each_pad_shows_the_blue_warp() {
        let Some(romfs) = dev_dump() else { return };
        let warp = ActorPack::load(&romfs, actor::OBJ_WARP_POINT_A_01.get()).unwrap();
        let theirs = Shows::actor(&warp).unwrap();
        for escape in &ESCAPES {
            let files = escape.files(&warp).unwrap();
            let pad = standins::clone_pack(&warp, escape.pad, files).unwrap();
            let shows = Shows::actor(&pad).unwrap();
            assert_eq!(
                (&shows.project, &shows.fmdb),
                (&theirs.project, &theirs.fmdb)
            );
        }
    }

    #[test]
    fn with_doors_shuffled_the_way_out_leads_where_the_front_exit_does() {
        let Some(romfs) = dev_dump() else { return };
        let rel = (well().file)();
        let exit = well().pieces[EXIT];
        let mut root = load_banc(&romfs, &rel).unwrap().root;
        let vanilla = find(&root, exit).unwrap().as_map().unwrap()["Dynamic"].clone();
        assert!(place(&rel, &mut root).unwrap());
        let table = Table::read(&romfs).unwrap();
        let doors = Entrances::swapped(&table, "bottom-of-the-well", "deku-tree");
        assert_eq!(rewrite(&rel, &mut root, &doors, &table).unwrap(), 2);
        let dynamic = |h| find(&root, h).unwrap().as_map().unwrap()["Dynamic"].clone();
        assert_ne!(dynamic(exit), vanilla);
        assert_eq!(dynamic(well().copy_hash(exit)), dynamic(exit));
        let start = field::NEXT_START_POS_NAME.get();
        let lands = |h| str_field(&dynamic(h), start).map(str::to_owned);
        assert_eq!(
            lands(well().copy_hash(exit)).as_deref(),
            Some(field::FRONT_DEKU_TREE.get())
        );
    }
}
