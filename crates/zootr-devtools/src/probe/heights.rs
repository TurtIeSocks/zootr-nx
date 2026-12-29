//! `probe heights`, which writes `heights/table.rs`, and `probe shelves`,
//! which shows what the table makes of every shop slot.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use anyhow::Result;
use ounce_formats::{Affine, Base, Skeleton};
use ounce_romfs::{ActorPack, ModBuilder, Romfs};

use zootr_content::foreign::{Foreign, Owner};
use zootr_content::heights::{self, Frame, IDENTITY, Kind, Role, Shown};
use zootr_content::made::{OURS, Wanted};
use zootr_content::notes;
use zootr_content::standins::{self};
use zootr_edits::shops::{Slot, facing};
use zootr_game::actors::Tables;
use zootr_game::known::{ItemName, field, hash, item};
use zootr_ids::progressive;
use zootr_ids::settings::{Bombchus, NewGame, Setting, SilverModes, SilverRupees, Words};
use zootr_logic::keys::KeyModes;

const MODELS: &str = "Model/";
const ARCHIVE: &str = ".anim.bfres.zs";
const MODEL: &str = ".bfres.zs";
/// The bone every pose moves, and the one under it.
const ROOT: &str = "Root";
/// Rupees aren't in the pool as their chest forms, but stand in for it.
const RUPEES: [&ItemName; 3] = [
    item::T_BOX_RUPEE_BLUE,
    item::T_BOX_RUPEE_GREEN,
    item::T_BOX_RUPEE_RED,
];
/// Frames closer than this, in every term, are one.
const SAME: f32 = 1e-4;

/// Writes an item the seed makes, and its rows.
type Writer = fn(&Romfs, &mut ModBuilder, &mut Tables) -> Result<()>;
/// Another game's item, as a pot shows it: the stand-in under the spirit
/// in its class's color.
fn another_game() -> Foreign {
    Foreign {
        actor: zootr_content::foreign::actor(1),
        shows: *zootr_content::foreign::STAND_IN,
        model: Some(zootr_content::foreign::class_model(
            zootr_content::foreign::Class::Filler,
        )),
        owner: Owner::Player {
            item: "Item".into(),
            player: "Player2".into(),
            progression: false,
        },
    }
}

/// Every writer of [`made`]'s items.
const WRITERS: [Writer; 4] = [
    |romfs, builder, tables| Wanted::every().write(romfs, builder, tables),
    |romfs, builder, tables| {
        let modes = SilverModes::unrolled(SilverRupees::Shuffled);
        zootr_content::silver_items::write(romfs, builder, tables, &modes)
    },
    |romfs, builder, tables| {
        let modes = SilverModes::unrolled(SilverRupees::Pouches);
        zootr_content::silver_items::write(romfs, builder, tables, &modes)
    },
    |romfs, builder, tables| {
        let modes = KeyModes::default();
        zootr_content::foreign::write(romfs, builder, tables, &[another_game()], &modes)
    },
];

/// The items the seed makes, which no dump holds, written into a scratch
/// mod as a seed writes them so `tables` holds their rows: our own, the
/// first silver rupee and pouch (every puzzle's show alike) and another
/// game's item.
fn made(romfs: &Romfs, tables: &mut Tables) -> Result<Vec<ItemName>> {
    // The builder writes beside the mod's folder until it finishes, which
    // this one never does: one folder holds both.
    zootr_seed::generate::throwaway(|dir| {
        let mut builder = ModBuilder::new(romfs, &dir.join("mod"))?;
        WRITERS
            .iter()
            .try_for_each(|write| write(romfs, &mut builder, tables))
    })?;
    // Dog Hunt's counter item is in no pool, so no holder shows it.
    let ours = zootr_game::known::ours().filter(|i| i != zootr_content::hunt::dog::DOG);
    Ok(ours
        .chain([zootr_edits::silver::rupee(1), zootr_edits::silver::pouch(1)])
        .chain([another_game().actor])
        .collect())
}

/// The items settings put in the pool that no check holds in the vanilla
/// game, the masks among them, with every setting on.
fn added() -> Vec<ItemName> {
    zootr_edits::pool::added(&NewGame {
        on: Words::of(Setting::all()),
        bombchus: Bombchus::Bag,
        ..Default::default()
    })
}

/// Every item a holder can be given, once `tables` holds the rows of those
/// the seed makes: `held`, what the checks hold in the vanilla game, among
/// them.
pub(super) fn items(
    romfs: &Romfs,
    tables: &mut Tables,
    held: impl Iterator<Item = ItemName>,
) -> Result<Vec<ItemName>> {
    let made = made(romfs, tables)?;
    let mut items: Vec<ItemName> = held.collect();
    items.extend(RUPEES);
    let levels = progressive::LINES.iter().flat_map(|l| l.iter());
    items.extend(levels.map(|(level, _)| *level));
    items.extend(made);
    items.extend(added());
    items.sort();
    items.dedup();
    Ok(items)
}

/// `item`'s pack. A copy the seed makes shows as the build binds it: its own
/// mesh or its host's ([`zootr_content::key_tints::paint::measured_as`]).
pub(super) fn pack(romfs: &Romfs, item: &ItemName) -> Result<ActorPack> {
    let modes = KeyModes::default();
    let made = match notes::note(item) {
        Some(_) => None,
        None => match zootr_content::made::made_pack(romfs, item, &modes)? {
            Some(pack) => Some(pack),
            None => zootr_content::foreign::pack(romfs, item, &[another_game()], &modes)?,
        },
    };
    made.map_or_else(|| ActorPack::load(romfs, item), Ok)
}

/// Every holder the build can show, with the actor whose `ActorInfo` box
/// stands in when its model has no readable vertices.
fn universe(romfs: &Romfs, tables: &mut Tables) -> Result<BTreeMap<Shown, String>> {
    let checks = zootr_logic::holders::roster::all(romfs)?;
    let slots = zootr_edits::shops::slots(romfs)?;
    let items = items(romfs, tables, checks.iter().map(|c| c.item))?;
    let templates: Vec<ActorPack> = zootr_edits::pickups::TEMPLATES
        .iter()
        .map(|t| ActorPack::load(romfs, t))
        .collect::<Result<_>>()?;
    let goods: Vec<ActorPack> = (slots.iter().map(|s| s.goods))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|g| ActorPack::load(romfs, &g))
        .collect::<Result<_>>()?;
    let mut out = BTreeMap::new();
    let mut add = |shown: Shown, row: &str| {
        out.entry(shown).or_insert_with(|| row.to_string());
    };
    // Each actor as it stands placed: the templates, the goods, the
    // holders a placed item anchors to and each item's own pickup.
    let mut placed: BTreeSet<String> = (checks
        .iter()
        .map(|c| zootr_edits::pickups::placed(c).to_owned()))
    .collect();
    placed.extend(
        (items.iter())
            .flat_map(|i| [false, true].map(|d| zootr_edits::pickups::pickup_for(i, d)))
            .flatten(),
    );
    for name in placed {
        let Ok(pack) = ActorPack::load(romfs, &name) else {
            continue;
        };
        if let Ok(shown) = heights::shown(&pack, &pack, Role::Rest, None) {
            add(shown, &name);
        }
    }
    for pack in templates.iter() {
        add(heights::shown(pack, pack, Role::Rest, None)?, &pack.name);
    }
    for pack in &goods {
        add(heights::shown(pack, pack, Role::Shelf, None)?, &pack.name);
    }
    // Each item as a stand-in: on each template, and on a shelf in each
    // pose the shelf may give it.
    for item in &items {
        let pack = pack(romfs, item)?;
        let row = item.get();
        // As its own archives play, on each template: the key an item
        // placed as its own actor shares.
        for template in &templates {
            add(heights::shown(template, &pack, Role::Rest, None)?, row);
        }
        // In the pose it plays on a shelf and off, and in the token's, as
        // it was modelled.
        for role in [Role::Shelf, Role::Rest] {
            let pose = standins::pose(&tables.actor, &pack, role)?;
            for pose in [pose.as_str(), standins::TOKEN_POSE.get()] {
                add(heights::shown(&goods[0], &pack, role, Some(pose))?, row);
            }
        }
    }
    Ok(out)
}

/// Prints `heights/table.rs`: each shown model's hull and each pose's
/// frames. What it couldn't read goes to stderr.
pub(super) fn heights(romfs: &Romfs) -> Result<()> {
    let mut tables = Tables::load(romfs)?;
    let shown = universe(romfs, &mut tables)?;
    // Each model to read, by the file it reads.
    let mut files: HashMap<String, Vec<(&str, &str)>> = HashMap::new();
    for (s, row) in &shown {
        files
            .entry(format!("{}{MODEL}", s.model))
            .or_default()
            .push((&s.model, row));
    }
    let archives: BTreeSet<&str> = shown
        .keys()
        .flat_map(|s| s.archives.iter().map(String::as_str))
        .collect();

    let dirs = heights::directions();
    let mut models: BTreeMap<u64, (Kind, Frame, Vec<[i16; 3]>)> = BTreeMap::new();
    // Each model waits for its clip, which may come later.
    let mut bound: Vec<Bound> = Vec::new();
    let mut read = |file: &str, data: &[u8]| -> Result<()> {
        let Some(users) = files.get(file) else {
            return Ok(());
        };
        let (kind, rest, points) = mesh(data)?;
        let hull = heights::extremes(&points, &dirs);
        if hull.is_empty() {
            return Ok(());
        }
        let mm = mm(&hull);
        bound.push(Bound {
            file: file.to_string(),
            data: data.to_vec(),
            kind,
            points,
        });
        for (model, _) in users {
            models.insert(hash(model), (kind, rest, mm.clone()));
        }
        Ok(())
    };
    // A song's note is a model the seed makes, each as its glyph shapes it.
    let notes = notes::models(romfs)?;
    let mut own = notes;
    for models in OURS.iter().filter_map(|m| m.models) {
        own.extend(models(romfs)?);
    }
    for (name, data) in own {
        read(&format!("{name}.{name}{MODEL}"), &data)?;
    }
    let mut clips: HashMap<String, Vec<u8>> = HashMap::new();
    romfs.each(MODELS, |path, data| {
        let Some(file) = path.strip_prefix(MODELS) else {
            return Ok(());
        };
        if let Some(stem) = file.strip_suffix(ARCHIVE) {
            if archives.contains(stem) {
                clips.insert(stem.into(), romfs.dicts().decompress(&path, &data)?);
            }
        } else if files.contains_key(file) {
            read(file, &romfs.dicts().decompress(&path, &data)?)?;
        }
        Ok(())
    })?;
    // A model as each clip that shows it poses every bone at its first
    // frame, not the root alone: a gauntlet's own clip carries Link's arm
    // from his shoulder down to the origin, and a worn mask hangs from
    // bones that don't take their root's scale. A clip that leaves its
    // shape as it binds adds no row.
    for b in &bound {
        let model = b.file.strip_suffix(MODEL);
        for s in shown.keys().filter(|s| Some(s.model.as_str()) == model) {
            let Some((anim, name)) = clip(&clips, &s.archives, s.role) else {
                continue;
            };
            let (rest, points) = posed(&b.data, anim, &name)?;
            if !same(&b.points, &points) {
                let mm = mm(&heights::extremes(&points, &dirs));
                models.insert(s.posed_key(), (b.kind, rest, mm));
            }
        }
    }
    // What no mesh answered: the box, else the origin.
    for (s, row) in &shown {
        if models.contains_key(&s.model_key()) {
            continue;
        }
        let (kind, points) = match heights::corners(&tables.actor, row) {
            Ok(points) => (Kind::Box, points),
            Err(_) => (Kind::Missing, vec![[0.0; 3]]),
        };
        eprintln!("{}: {kind:?}, from {row}", s.model);
        models.insert(s.model_key(), (kind, IDENTITY, mm(&points)));
    }
    let mut poses: BTreeMap<u64, Vec<Frame>> = BTreeMap::new();
    for s in shown.keys() {
        if poses.contains_key(&s.pose_key()) {
            continue;
        }
        poses.insert(s.pose_key(), frames(&clips, &s.archives, s.role)?);
    }

    print!("{HEADER}");
    println!("#[rustfmt::skip]");
    println!(
        "pub(super) static MODELS: [(Name, u8, Frame, &[[i16; 3]]); {}] = [",
        models.len()
    );
    for (key, (kind, rest, points)) in &models {
        let each: Vec<String> = points
            .iter()
            .map(|[x, y, z]| format!("[{x},{y},{z}]"))
            .collect();
        println!(
            "    (n!({key:#018x}), {}, {}, &[{}]),",
            *kind as u8,
            row(rest),
            each.join(",")
        );
    }
    println!("];");
    println!();
    println!("{POSES_DOC}");
    println!("#[rustfmt::skip]");
    println!(
        "pub(super) const POSES: [(Name, &[Frame]); {}] = [",
        poses.len()
    );
    for (key, frames) in &poses {
        let each: Vec<String> = frames.iter().map(row).collect();
        println!("    (n!({key:#018x}), &[{}]),", each.join(","));
    }
    println!("];");
    let planks = planks(romfs, &zootr_edits::shops::slots(romfs)?)?;
    println!();
    println!("{PLANKS_DOC}");
    println!("#[rustfmt::skip]");
    println!(
        "pub(super) const PLANKS: [(u64, f32, f32); {}] = [",
        planks.len()
    );
    for (slot, (rise, front)) in &planks {
        println!("    ({slot:#018x}, {rise:.4}, {front:.3}),");
    }
    println!("];");
    Ok(())
}

/// How far below a shop slot a collision floor may sit and still be its
/// plank, not the room's floor or a lower shelf's.
const PLANK_BELOW: f32 = -0.3;
/// How far above a shop slot its plank may sit: the placements sit on
/// theirs to under a centimetre above.
const PLANK_ABOVE: f32 = 0.1;
/// How far above a shop slot `probe shelves` lists floors: a shelf's
/// reach, so the one above shows.
const SHELF_REACH: f32 = 0.6;

/// How far apart two floors may be and still be one plank.
const SAME_PLANK: f32 = 0.05;
/// How finely a plank's front is looked for.
const FRONT_STEP: f32 = 0.005;

/// What `read` makes of each shop slot, by its hash: given the slot and the
/// heights off it, low to high, of the collision floors a way in front of
/// it. A slot no map places has none.
fn at_slots<T>(
    romfs: &Romfs,
    slots: &[Slot],
    read: impl Fn(&dyn Fn(f32) -> Vec<f32>) -> T,
) -> Result<HashMap<u64, T>> {
    let maps = zootr_game::placed::placed_by_map(romfs, |_| true)?;
    let mut at = HashMap::new();
    for (map, placed) in &maps {
        let here: Vec<&Slot> = (slots.iter())
            .filter(|s| placed.iter().any(|p| p.hash == Some(s.hash())))
            .collect();
        if here.is_empty() {
            continue;
        }
        let walls = zootr_derive::nav::mesh::walls(romfs, map, placed)?;
        for slot in here {
            let [x, y, z] = slot.pos;
            let (sin, cos) = facing(slot, slots).sin_cos();
            let floors = |out: f32| {
                let mut near: Vec<f32> = (walls.solid.iter().chain(&walls.air))
                    .flat_map(|wall| wall.floors_at(x + out * sin, z + out * cos))
                    .map(|f| f - y)
                    .filter(|f| (PLANK_BELOW..SHELF_REACH).contains(f))
                    .collect();
                near.sort_by(f32::total_cmp);
                near
            };
            at.insert(slot.hash(), read(&floors));
        }
    }
    Ok(at)
}

/// The collision floors near each shop slot: its plank and whatever else
/// stands within a shelf's reach.
fn floors(romfs: &Romfs, slots: &[Slot]) -> Result<HashMap<u64, Vec<f32>>> {
    at_slots(romfs, slots, |floors| floors(0.0))
}

/// Each slot's plank, by its hash: the height of the highest floor under
/// it, and how far in front of it that floor ends.
fn planks(romfs: &Romfs, slots: &[Slot]) -> Result<BTreeMap<u64, (f32, f32)>> {
    let planks = at_slots(romfs, slots, |floors| {
        let plank = (floors(0.0).into_iter().rev()).find(|&f| f <= PLANK_ABOVE)?;
        let on = |out: &f32| floors(*out).iter().any(|f| (f - plank).abs() < SAME_PLANK);
        let steps = (1..).map(|n| n as f32 * FRONT_STEP);
        Some((plank, steps.take_while(on).last().unwrap_or_default()))
    })?;
    Ok((planks.into_iter())
        .filter_map(|(slot, plank)| Some((slot, plank?)))
        .collect())
}

const HEADER: &str = "\
//! Written by `zootr probe heights`, from the dump: rerun it when the pool,
//! the models, the poses or the shops change, never edit it by hand. See
//! [`super`].
#![allow(clippy::approx_constant)]

use super::{Frame, Name};
use crate::n;

/// Each model's hull, by its file's hash, in hash order: what its row was
/// made from ([`super::Kind`]), where its skeleton binds its root bones
/// (the pose a clip-less actor keeps), and its points in millimetres in
/// the space under them.
";

const PLANKS_DOC: &str = "\
/// Each shop slot's plank, by its placement's hash, in hash order: how far
/// the shop's collision floor under it sits from it, and how far in front
/// of it that floor ends. A slot with none isn't listed.";

const POSES_DOC: &str = "\
/// Each pose's root transform at every frame of its clip, by its key's
/// hash ([`super::pose_key`]), in hash order. None for a pose with no
/// clip: the model keeps its bind.";

/// A model read for the table: the file it's in, its bytes and its
/// vertices as it binds.
struct Bound {
    file: String,
    data: Vec<u8>,
    kind: Kind,
    points: Vec<[f32; 3]>,
}

/// Whether two poses of one model's vertices are the same to the
/// millimetre the table holds.
fn same(a: &[[f32; 3]], b: &[[f32; 3]]) -> bool {
    let near = |(p, q): (&[f32; 3], &[f32; 3])| p.iter().zip(q).all(|(x, y)| (x - y).abs() < 5e-4);
    a.len() == b.len() && a.iter().zip(b).all(near)
}

/// `points` in whole millimetres, as the table holds them.
fn mm(points: &[[f32; 3]]) -> Vec<[i16; 3]> {
    (points.iter())
        .map(|p| p.map(|c| (c * 1000.0).round() as i16))
        .collect()
}

/// Where `bones`, in `skeleton`'s order, puts its root bones: no move
/// where it has none.
fn root_rest(skeleton: &Skeleton, bones: &[Affine]) -> Frame {
    (skeleton.names.iter())
        .position(|n| hash(n) == field::SKL_ROOT.0)
        .and_then(|i| bones.get(i))
        .map_or(IDENTITY, |b| std::array::from_fn(|i| b[i / 4][i % 4]))
}

/// A frame as the table writes it.
fn row(f: &Frame) -> String {
    format!("[{}]", f.map(|v| format!("{v:.4}")).join(","))
}

/// A model as it stands with no clip: whether a shape is skinned to more
/// than one bone (posed then by the root alone), where its root bones rest,
/// and what it draws, as [`stood`] gives it.
fn mesh(data: &[u8]) -> Result<(Kind, Frame, Vec<[f32; 3]>)> {
    let skinned = (ounce_formats::shapes_of(data)?.iter()).any(|s| s.skin > 1);
    let kind = if skinned { Kind::Skinned } else { Kind::Mesh };
    let (rest, points) = stood(data, &HashMap::new())?;
    Ok((kind, rest, points))
}

/// A model as clip `anim` in `clip` poses its skeleton at its first frame,
/// as [`stood`] gives it, so the clip's root frames place its vertices.
fn posed(data: &[u8], clip: &[u8], anim: &str) -> Result<(Frame, Vec<[f32; 3]>)> {
    let moved = ounce_formats::bases(clip, anim)?.unwrap_or_default();
    stood(data, &moved.into_iter().collect())
}

/// Where a model's root bones rest with `moved` bones moved, and its
/// vertices then. A shape that draws nothing adds none: a part a soul's face
/// is cut from keeps one, where the body was.
///
/// A clip sets the root bones outright, so the vertices go into the space
/// under them: the rest takes them out of the model's space. Left in it,
/// a model resting its skeleton's root 0.18 m up (the Recovery Heart) took
/// that lift twice once its clip set the same 0.18 m.
fn stood(data: &[u8], moved: &HashMap<String, Base>) -> Result<(Frame, Vec<[f32; 3]>)> {
    let skeleton = ounce_formats::skeleton(data)?;
    let pose = skeleton.posed(|bone| moved.get(bone).copied());
    let rest = root_rest(&skeleton, &pose);
    let under = heights::invert(&rest);
    let mut points = Vec::new();
    for shape in ounce_formats::shapes_of(data)? {
        if ounce_formats::triangles(data, &shape.name).is_ok_and(|t| t.is_empty()) {
            continue;
        }
        match ounce_formats::posed_vertices(data, &skeleton, &shape.name, &pose) {
            Ok(placed) => points.extend(placed.into_iter().map(|p| heights::apply(&under, p))),
            Err(e) => eprintln!("  {}: {e}", shape.name),
        }
    }
    Ok((rest, points))
}

/// The root's transform at every frame of the clip `archives` play in
/// `role`: the first of its clips any archive has, the root's frames each
/// carrying the bone under it. No clip, no frames: the model keeps its bind.
fn frames(clips: &HashMap<String, Vec<u8>>, archives: &[String], role: Role) -> Result<Vec<Frame>> {
    let Some((data, clip)) = clip(clips, archives, role) else {
        return Ok(vec![]);
    };
    let bone = |name: &str| -> Result<Vec<Frame>> {
        let each = ounce_formats::fska::frames(data, &clip, name)?
            .unwrap_or_else(|| vec![Base::default()]);
        Ok(dedup(each.iter().map(to_frame).collect()))
    };
    let below = ounce_formats::bases(data, &clip)?
        .unwrap_or_default()
        .into_iter()
        .find(|(n, _)| hash(n) == field::SKL_ROOT.0)
        .map(|(n, _)| n);
    let (roots, under) = (
        bone(ROOT)?,
        match below {
            Some(n) => bone(&n)?,
            None => vec![to_frame(&Base::default())],
        },
    );
    Ok(dedup(
        (roots.iter())
            .flat_map(|r| under.iter().map(move |u| heights::chain(r, u)))
            .collect(),
    ))
}

/// The clip `role` plays from `archives`: the first of its clips any
/// archive has, with the archive's data.
fn clip<'a>(
    clips: &'a HashMap<String, Vec<u8>>,
    archives: &[String],
    role: Role,
) -> Option<(&'a [u8], String)> {
    role.clips().iter().find_map(|clip| {
        archives.iter().find_map(|a| {
            let data = clips.get(a)?;
            let name = ounce_formats::animation_names(data)
                .into_iter()
                .find(|n| hash(n) == clip.0)?;
            Some((data.as_slice(), name))
        })
    })
}

fn to_frame(b: &Base) -> Frame {
    let r = b.rotate.unwrap_or_default();
    heights::frame(
        b.scale.unwrap_or([1.0; 3]),
        [r[0], r[1], r[2]],
        b.translate.unwrap_or_default(),
    )
}

fn dedup(frames: Vec<Frame>) -> Vec<Frame> {
    let mut out: Vec<Frame> = Vec::new();
    for f in frames {
        if !out
            .iter()
            .any(|o| o.iter().zip(&f).all(|(a, b)| (a - b).abs() < SAME))
        {
            out.push(f);
        }
    }
    out
}

/// Each shop slot as a seed stocks it: its goods' bottom and the gap up
/// to the shelf above, and with `try` what an item would do there, from
/// the table.
pub(super) fn shelves(romfs: &Romfs, tries: &[String], only: Option<&str>) -> Result<()> {
    let tables = Tables::load(romfs)?;
    let slots = zootr_edits::shops::slots(romfs)?;
    let gaps = zootr_edits::shops::gaps(romfs, &tables, &slots)?;
    let floors = floors(romfs, &slots)?;
    for slot in slots
        .iter()
        .filter(|s| only.is_none_or(|name| s.shop == name))
    {
        let goods = ActorPack::load(romfs, &slot.goods)?;
        let turn = heights::euler(slot.rotate.unwrap_or_default());
        let hull =
            heights::shown(&goods, &goods, Role::Shelf, None)?.hull(&tables.actor, &slot.goods)?;
        let gap = gaps.get(&slot.hash()).copied();
        let (height, width) = hull.size();
        println!(
            "{} {} (#{}): {}  y {:.4}  rot {:.3?}  bottom {:+.4} ({:?})  gap {}  size {height:.3}x{width:.3}",
            slot.shop,
            slot.number,
            slot.hash(),
            slot.goods,
            slot.pos[1],
            slot.rotate.unwrap_or_default(),
            hull.lo(&turn),
            hull.kind,
            gap.map_or("none".into(), |g| format!("{g:.4}")),
        );
        // The plank the table seats it on, and the collision floors near
        // it in the shop's own meshes.
        println!(
            "    plank {}  floors {:+.4?}",
            heights::plank(slot.hash()).map_or("none".into(), |p| format!("{p:+.4}")),
            floors.get(&slot.hash()).cloned().unwrap_or_default(),
        );
        for item in tries {
            let pack = ActorPack::load(romfs, item)?;
            let turn = slot.rotate.unwrap_or_default();
            let fit = standins::fit(
                &tables,
                &goods,
                &pack,
                turn,
                gap,
                heights::plank(slot.hash()),
            )?;
            // Its whole box's middle, still, beside the middle the cursor
            // takes: a spin's off-axis sweep shows as their difference.
            let shown = heights::shown(&goods, &pack, Role::Shelf, Some(&fit.pose))?
                .hull(&tables.actor, &pack.name)?;
            let (height, width) = shown.size();
            let still = shown.scaled(fit.scale).middle(&heights::euler(turn), false);
            println!(
                "    {item}: pose {}  rise {:+.4}  size {height:.3}x{width:.3}  scale {:.2}  middle {:+.3?}  box {:+.3?}",
                fit.pose, fit.rise, fit.scale, fit.middle, still,
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_game::copies::chest_drop;
    use zootr_game::game::dev_dump;
    use zootr_game::known::item;
    use zootr_game::known::ours::name;

    /// The table's planks are the shop collision's: every slot but the
    /// Zora Shop's eight stands on one.
    #[test]
    fn every_shop_slot_sits_on_the_plank_its_collision_has() {
        let Some(romfs) = dev_dump() else { return };
        let slots = zootr_edits::shops::slots(&romfs).unwrap();
        let fresh = planks(&romfs, &slots).unwrap();
        assert_eq!(fresh.len(), slots.len() - 8);
        for slot in &slots {
            let want = fresh.get(&slot.hash()).copied();
            let have = heights::plank(slot.hash()).zip(heights::plank_front(slot.hash()));
            let same = match (want, have) {
                (Some(w), Some(h)) => (w.0 - h.0).abs() < 1e-4 && (w.1 - h.1).abs() < 1e-3,
                (w, h) => w.is_none() && h.is_none(),
            };
            assert!(same, "{} {}: {want:?} vs {have:?}", slot.shop, slot.number);
        }
    }

    /// The table is fresh: every holder a seed can show finds its model,
    /// from its mesh or at least its box, and its pose. Nothing falls back
    /// to the origin.
    #[test]
    fn every_holder_a_seed_can_show_finds_its_rows() {
        let Some(romfs) = dev_dump() else { return };
        let mut tables = Tables::load(&romfs).unwrap();
        let lacking: Vec<String> = (universe(&romfs, &mut tables).unwrap().into_iter())
            .filter(|(s, _)| !matches!(heights::rows(s), (Some(k), true) if k != Kind::Missing))
            .map(|(s, row)| format!("{row}: {s:?} {:?}", heights::rows(&s)))
            .collect();
        assert!(
            lacking.is_empty(),
            "rerun `zootr probe heights`: {lacking:#?}"
        );
    }

    /// Every item the seed makes measures from a mesh, its own or the
    /// host's it paints, never a box: on the Silver Scale's box the Bronze
    /// Scale lay 0.22 m into the ground, and the Power Bracelet floated.
    #[test]
    fn every_item_the_seed_makes_measures_from_a_mesh() {
        let Some(romfs) = dev_dump() else { return };
        let made = made(&romfs, &mut Tables::load(&romfs).unwrap()).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        let boxed: Vec<String> = (universe(&romfs, &mut tables).unwrap().into_iter())
            .filter(|(_, row)| made.contains(&ItemName::of(row)))
            .filter(|(s, _)| !matches!(heights::rows(s).0, Some(Kind::Mesh | Kind::Skinned)))
            .map(|(s, row)| format!("{row}: {} {:?}", s.model, heights::rows(&s)))
            .collect();
        assert!(boxed.is_empty(), "{boxed:#?}");
    }

    /// A worn model a gauntlet shows binds on Link's arm, 1.44 m up: posed
    /// by its root alone, its drop sank that far through the floor. Its
    /// clip carries the arm down to its origin.
    #[test]
    fn a_gauntlet_rests_at_its_origin_on_every_drop() {
        let Some(romfs) = dev_dump() else { return };
        let tables = Tables::load(&romfs).unwrap();
        for template in zootr_edits::pickups::TEMPLATES {
            let drop = ActorPack::load(&romfs, template).unwrap();
            for item in [item::GAUNTLET_SILVER.get(), item::GAUNTLET_GOLD.get()] {
                let pack = ActorPack::load(&romfs, item).unwrap();
                let pose = standins::pose(&tables.actor, &pack, Role::Rest).unwrap();
                let shown = heights::shown(&drop, &pack, Role::Rest, Some(&pose)).unwrap();
                let lo = shown
                    .hull(&tables.actor, item)
                    .unwrap()
                    .lo(&heights::UPRIGHT);
                assert!(lo.abs() < 0.3, "{item} on {template}: {lo}");
            }
        }
    }

    /// The items that stand wider than tall: the Lens of Truth is a pair of
    /// goggles, and four enemies are squat on their feet.
    const SQUAT: [&ItemName; 5] = [
        item::GLASS_TRUTH,
        name::SOUL_TEKTITE,
        name::SOUL_LIKE_LIKE,
        name::SOUL_FLOORMASTER,
        name::SOUL_WALLMASTER,
    ];

    /// No item lies flat, on a shelf, on the ground or in what a chest
    /// drops: the Hookshot lay on its side on the shelf and in the get after
    /// a sale (the maintainer, 2026-12-27).
    #[test]
    fn no_item_lies_flat_anywhere() {
        let Some(romfs) = dev_dump() else { return };
        let mut tables = Tables::load(&romfs).unwrap();
        let checks = zootr_logic::holders::roster::all(&romfs).unwrap();
        let goods = ActorPack::load(&romfs, item::SHOP_DEKU_STICK).unwrap();
        let items = items(&romfs, &mut tables, checks.iter().map(|c| c.item)).unwrap();
        let mut flat = Vec::new();
        for item in items.iter().filter(|i| !SQUAT.contains(i)) {
            let pack = pack(&romfs, item).unwrap();
            let pose = |role| standins::pose(&tables.actor, &pack, role).unwrap();
            // A chest drops the item's own actor, or a copy posed as on the
            // ground.
            let dropped = (chest_drop(item) != *item).then(|| pose(Role::Rest));
            let ways = [
                ("shelf", Role::Shelf, Some(pose(Role::Shelf))),
                ("ground", Role::Rest, Some(pose(Role::Rest))),
                ("chest", Role::Rest, dropped),
            ];
            for (place, role, pose) in ways {
                let shown = heights::shown(&goods, &pack, role, pose.as_deref()).unwrap();
                if shown.hull(&tables.actor, item).unwrap().flat() {
                    flat.push(format!("{item}, {place}: {:?}", shown.archives));
                }
            }
        }
        assert!(flat.is_empty(), "{flat:#?}");
    }

    /// The table has each mask as high and low as its whole skeleton puts it
    /// on a shelf. A worn mask hangs from Link's head bone, which doesn't
    /// take the 1.4 its pose scales the root by: scaled whole, four of them
    /// stood 0.1 m under the shelf's cursor.
    #[test]
    fn a_mask_stands_where_its_skeleton_puts_it() {
        let Some(romfs) = dev_dump() else { return };
        let tables = Tables::load(&romfs).unwrap();
        for item in zootr_edits::masks::ALL {
            let pack = ActorPack::load(&romfs, item).unwrap();
            let pose = standins::given_pose(&tables.actor, &pack).unwrap();
            let shown = heights::shown(&pack, &pack, Role::Shelf, Some(&pose)).unwrap();
            let read = |name: &str, end: &str| romfs.read(&format!("{MODELS}{name}{end}")).unwrap();
            let clips = HashMap::from([(pose.clone(), read(&pose, ARCHIVE))]);
            let (anim, name) = clip(&clips, &shown.archives, Role::Shelf).unwrap();
            let data = read(&shown.model, MODEL);
            let (rest, points) = posed(&data, anim, &name).unwrap();
            let up = |p: &[f32; 3]| heights::apply(&rest, *p)[1];
            let (lo, hi) = (points.iter().map(up))
                .fold((f32::MAX, f32::MIN), |(lo, hi), y| (lo.min(y), hi.max(y)));
            let hull = shown.hull(&tables.actor, item).unwrap();
            let table = hull.span(&heights::UPRIGHT);
            let off = (table.0 - lo).abs().max((table.1 - hi).abs());
            assert!(off < 3e-3, "{item}: {table:?}, not {:?}", (lo, hi));
        }
    }

    /// Posed with no clip, a skinned model is its bind: each smooth vertex
    /// follows its bones by every weight it has (a shape skinned to three
    /// bones pads a fourth, one to seven reads a second set).
    #[test]
    fn a_skinned_model_posed_by_nothing_is_its_bind() {
        let Some(romfs) = dev_dump() else { return };
        let mut tables = Tables::load(&romfs).unwrap();
        let models: BTreeSet<String> = (universe(&romfs, &mut tables).unwrap().into_keys())
            .filter(|s| heights::rows(s).0 == Some(Kind::Skinned))
            .map(|s| s.model)
            .collect();
        assert!(models.len() > 10, "{models:?}");
        for model in models {
            // A model in no file of its own name (an enemy's) the probe
            // never reads either.
            let Ok(data) = romfs.read(&format!("{MODELS}{model}{MODEL}")) else {
                continue;
            };
            let skeleton = ounce_formats::skeleton(&data).unwrap();
            let pose = skeleton.posed(|_| None);
            for shape in ounce_formats::shapes_of(&data).unwrap() {
                let Ok(bind) = ounce_formats::model_vertices(&data, &skeleton, &shape.name) else {
                    continue;
                };
                let posed =
                    ounce_formats::posed_vertices(&data, &skeleton, &shape.name, &pose).unwrap();
                let off = (bind.iter().zip(&posed))
                    .flat_map(|((a, _), b)| (0..3).map(move |i| (a[i] - b[i]).abs()))
                    .fold(0.0f32, f32::max);
                assert!(off < 1e-3, "{model} {}: {off}", shape.name);
            }
        }
    }
}
