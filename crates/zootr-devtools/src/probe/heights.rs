//! `probe heights`, which writes `heights/table.rs`, and `probe shelves`,
//! which shows what the table makes of every shop slot.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use anyhow::Result;
use ounce_formats::Base;
use ounce_romfs::{ActorPack, ModBuilder, Romfs};

use crate::actors;
use crate::actors::Tables;
use crate::foreign::{Foreign, Owner};
use crate::heights::{self, Frame, Kind, Role, Shown};
use crate::keys::KeyModes;
use crate::known::{actor, field, hash};
use crate::notes;
use crate::progressive;
use crate::settings::SilverRupees;
use crate::standins::{self};

const MODELS: &str = "Model/";
const ARCHIVE: &str = ".anim.bfres.zs";
const MODEL: &str = ".bfres.zs";
/// The bone every pose moves, and the one under it.
const ROOT: &str = "Root";
/// Rupees aren't in the pool as their chest forms, but stand in for it.
const RUPEES: [&crate::known::Name; 3] = [
    actor::T_BOX_RUPEE_BLUE,
    actor::T_BOX_RUPEE_GREEN,
    actor::T_BOX_RUPEE_RED,
];
/// Frames closer than this, in every term, are one.
const SAME: f32 = 1e-4;

/// The copies whose mesh no dump holds, as the seed writes them: their
/// models' names and bytes. Every other copy keeps its host's mesh and
/// measures as it ([`crate::key_tints::paint::measured_as`]).
type OwnModels = fn(&Romfs) -> Result<Vec<(String, Vec<u8>)>>;
const OWN_MODELS: [OwnModels; 4] = [
    |romfs| Ok(vec![crate::hunt::piece::own_model(romfs)?]),
    |romfs| Ok(vec![crate::rocs_feather::own_model(romfs)?]),
    |romfs| Ok(vec![crate::bombchu_bags::own_model(romfs)?]),
    crate::souls::own_models,
];

/// Writes an item the seed makes, and its rows.
type Writer = fn(&Romfs, &mut ModBuilder, &mut Tables) -> Result<()>;
/// Another game's item, as a pot shows it: the stand-in under the spirit
/// in its class's color.
fn another_game() -> Foreign {
    Foreign {
        actor: crate::foreign::actor(1),
        shows: crate::foreign::STAND_IN.to_string(),
        model: Some(crate::foreign::class_model("filler")),
        owner: Owner::Player {
            item: "Item".into(),
            player: "Player2".into(),
            progression: false,
        },
    }
}

/// Every writer of [`made`]'s items.
const WRITERS: [Writer; 13] = [
    crate::starter_bags::wallet_write,
    crate::power_bracelet::write,
    crate::bronze_scale::write,
    crate::rocs_feather::write,
    |romfs, builder, tables| {
        let hunt = crate::settings::Hunt::new(1, 1)?;
        crate::hunt::piece::write(romfs, builder, tables, Some(hunt))
    },
    crate::souls::write_all,
    crate::door_keys::write_all,
    crate::bombchu_bags::write,
    crate::beans::write,
    crate::magic::meter::write,
    |romfs, builder, tables| {
        crate::silver::items::write(romfs, builder, tables, SilverRupees::Shuffled)
    },
    |romfs, builder, tables| {
        crate::silver::items::write(romfs, builder, tables, SilverRupees::Pouches)
    },
    |romfs, builder, tables| {
        let modes = KeyModes::default();
        crate::foreign::write(romfs, builder, tables, &[another_game()], &modes)
    },
];

/// The items the seed makes, which no dump holds, written into a scratch
/// mod as a seed writes them so `tables` holds their rows: our own, the
/// first silver rupee and pouch (every puzzle's show alike) and another
/// game's item.
fn made(romfs: &Romfs, tables: &mut Tables) -> Result<Vec<String>> {
    // One folder a call: tests build the universe side by side.
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let name = format!("zootr-heights-made-{}-{call}", std::process::id());
    let dir = std::env::temp_dir().join(name);
    // The builder writes beside the mod's folder until it finishes, which
    // this one never does: one folder holds both.
    let mut builder = ModBuilder::new(romfs, &dir.join("mod"))?;
    let wrote = WRITERS
        .iter()
        .try_for_each(|write| write(romfs, &mut builder, tables));
    std::fs::remove_dir_all(&dir).ok();
    wrote?;
    Ok((crate::known::ours().map(String::from))
        .chain([crate::silver::rupee(1), crate::silver::pouch(1)])
        .chain([another_game().actor])
        .collect())
}

/// Every holder the build can show, with the actor whose `ActorInfo` box
/// stands in when its model has no readable vertices.
fn universe(romfs: &Romfs, tables: &mut Tables) -> Result<BTreeMap<Shown, String>> {
    let made = made(romfs, tables)?;
    let checks = crate::roster::all(romfs)?;
    let slots = crate::shops::slots(romfs)?;
    let mut items: Vec<String> = checks.iter().map(|c| c.item.clone()).collect();
    items.extend(RUPEES.map(|r| r.to_string()));
    let levels = progressive::LINES.iter().flat_map(|l| l.iter());
    items.extend(levels.map(|(level, _)| level.to_string()));
    items.extend(made);
    items.sort();
    items.dedup();
    let templates: Vec<ActorPack> = crate::pickups::TEMPLATES
        .iter()
        .map(|t| ActorPack::load(romfs, t))
        .collect::<Result<_>>()?;
    let goods: Vec<ActorPack> = (slots.iter().map(|s| s.goods.as_str()))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|g| ActorPack::load(romfs, g))
        .collect::<Result<_>>()?;
    let mut out = BTreeMap::new();
    let mut add = |shown: Shown, row: &str| {
        out.entry(shown).or_insert_with(|| row.to_string());
    };
    // Each actor as it stands placed: the templates, the goods, the
    // holders a placed item anchors to and each item's own pickup.
    let mut placed: BTreeSet<String> =
        (checks.iter().map(|c| crate::pickups::placed(c).to_owned())).collect();
    placed.extend(
        (items.iter())
            .flat_map(|i| [false, true].map(|d| crate::pickups::pickup_for(i, d)))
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
        // A copy the seed makes shows as the build binds it: its own mesh
        // or its host's ([`crate::key_tints::paint::measured_as`]).
        let modes = KeyModes::default();
        let made = match notes::note(item) {
            Some(_) => None,
            None => match crate::made::made_pack(romfs, item, &modes)? {
                Some(pack) => Some(pack),
                None => crate::foreign::pack(romfs, item, &[another_game()], &modes)?,
            },
        };
        let pack = made.map_or_else(|| ActorPack::load(romfs, item), Ok)?;
        let row = item.clone();
        // On each template: as its own archives play (the key an item
        // placed as its own actor shares), and as a stand-in plays the spin
        // and its pose.
        for template in &templates {
            add(heights::shown(template, &pack, Role::Rest, None)?, &row);
            let pose = standins::rest_pose(&tables.actor, template, &pack)?;
            add(
                heights::shown(template, &pack, Role::Rest, Some(&pose))?,
                &row,
            );
        }
        let vanilla = standins::vanilla_pose(&tables.actor, &row)?;
        let lean = standins::lean_pose(&tables.actor, &row, true)?;
        for pose in [
            vanilla,
            standins::stand_pose(),
            standins::TOKEN_POSE.to_string(),
        ]
        .into_iter()
        .chain(lean)
        {
            add(
                heights::shown(&goods[0], &pack, Role::Shelf, Some(&pose))?,
                &row,
            );
        }
    }
    Ok(out)
}

/// Prints `heights/table.rs`: each shown model's hull and each pose's
/// frames. What it couldn't read goes to stderr.
pub(super) fn heights(romfs: &Romfs, game: &Path) -> Result<()> {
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
    // A skinned model waits for its clip, which may come later.
    let mut skinned: Vec<(String, Vec<u8>)> = Vec::new();
    let mut read = |file: &str, data: &[u8]| -> Result<()> {
        let Some(users) = files.get(file) else {
            return Ok(());
        };
        let (kind, rest, points) = mesh(data)?;
        if kind == Kind::Skinned {
            skinned.push((file.to_string(), data.to_vec()));
        }
        let hull = heights::extremes(&points, &dirs);
        if hull.is_empty() {
            return Ok(());
        }
        let mm: Vec<[i16; 3]> = hull
            .iter()
            .map(|p| p.map(|c| (c * 1000.0).round() as i16))
            .collect();
        for (model, _) in users {
            models.insert(hash(model), (kind, rest, mm.clone()));
        }
        Ok(())
    };
    // A song's note is a model the seed makes, each as its glyph shapes it.
    let notes = notes::models(romfs)?;
    let mut own = notes;
    for models in OWN_MODELS {
        own.extend(models(romfs)?);
    }
    for (name, data) in own {
        read(&format!("{name}.{name}{MODEL}"), &data)?;
    }
    let mut clips: HashMap<String, Vec<u8>> = HashMap::new();
    crate::game::each(game, MODELS, |path, data| {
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
    // A skinned model as each clip that shows it poses every bone at its
    // first frame, not the root alone: a gauntlet's own clip carries
    // Link's arm from his shoulder down to the origin. A clip that leaves
    // its shape as it binds adds no row.
    for (file, data) in &skinned {
        for (model, _) in &files[file] {
            let bind = models.get(&hash(model)).map(|(.., mm)| mm.clone());
            for s in shown.keys().filter(|s| s.model == *model) {
                let Some((anim, name)) = clip(&clips, &s.archives, s.role) else {
                    continue;
                };
                let (kind, rest, points) = posed(data, anim, &name)?;
                let mm: Vec<[i16; 3]> = (heights::extremes(&points, &dirs).iter())
                    .map(|p| p.map(|c| (c * 1000.0).round() as i16))
                    .collect();
                if bind.as_ref() != Some(&mm) {
                    models.insert(s.posed_key(), (kind, rest, mm));
                }
            }
        }
    }
    // What no mesh answered: the box, else the origin.
    for (s, row) in &shown {
        if models.contains_key(&s.model_key()) {
            continue;
        }
        let (kind, points) = match corners(&tables, row) {
            Some(points) => (Kind::Box, points),
            None => (Kind::Missing, vec![[0.0; 3]]),
        };
        eprintln!("{}: {kind:?}, from {row}", s.model);
        let mm = points
            .iter()
            .map(|p| p.map(|c| (c * 1000.0).round() as i16))
            .collect();
        models.insert(s.model_key(), (kind, IDENTITY, mm));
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
        "pub(super) const MODELS: [(Name, u8, Frame, &[[i16; 3]]); {}] = [",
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
    let planks = planks(&floors(romfs, game, &crate::shops::slots(romfs)?)?);
    println!();
    println!("{PLANKS_DOC}");
    println!("#[rustfmt::skip]");
    println!(
        "pub(super) const PLANKS: [(u64, f32); {}] = [",
        planks.len()
    );
    for (slot, plank) in &planks {
        println!("    ({slot:#018x}, {plank:.4}),");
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

/// The collision floors near each shop slot, by its hash, as heights off
/// the slot, low to high: its plank and whatever else stands within a
/// shelf's reach. A slot no map places has none.
fn floors(
    romfs: &Romfs,
    game: &Path,
    slots: &[crate::shops::Slot],
) -> Result<HashMap<u64, Vec<f32>>> {
    let maps = crate::placed::placed_by_map(romfs, |_| true)?;
    let mut floors = HashMap::new();
    for (map, placed) in &maps {
        let here: Vec<&crate::shops::Slot> = (slots.iter())
            .filter(|s| placed.iter().any(|p| p.hash == Some(s.hash())))
            .collect();
        if here.is_empty() {
            continue;
        }
        let walls = crate::nav::mesh::walls(romfs, game, map, placed)?;
        for slot in here {
            let [x, y, z] = slot.pos;
            let mut near: Vec<f32> = (walls.solid.iter().chain(&walls.air))
                .flat_map(|wall| wall.floors_at(x, z))
                .map(|f| f - y)
                .filter(|f| (PLANK_BELOW..SHELF_REACH).contains(f))
                .collect();
            near.sort_by(f32::total_cmp);
            floors.insert(slot.hash(), near);
        }
    }
    Ok(floors)
}

/// Each slot's plank, by its hash: the highest floor under it.
fn planks(floors: &HashMap<u64, Vec<f32>>) -> BTreeMap<u64, f32> {
    (floors.iter())
        .filter_map(|(slot, near)| {
            let plank = near.iter().rev().find(|&&f| f <= PLANK_ABOVE)?;
            Some((*slot, *plank))
        })
        .collect()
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
/// the shop's collision floor under it sits from it. A slot with none
/// isn't listed.";

const POSES_DOC: &str = "\
/// Each pose's root transform at every frame of its clip, by its key's
/// hash ([`super::pose_key`]), in hash order. None for a pose with no
/// clip: the model keeps its bind.";

/// A frame as the table writes it.
fn row(f: &Frame) -> String {
    format!("[{}]", f.map(|v| format!("{v:.4}")).join(","))
}

const IDENTITY: Frame = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// A model's vertices, whether a shape is skinned to more than one bone
/// (posed then by the root alone), and where its root bones bind.
///
/// A clip sets the root bones outright, so the vertices go into the space
/// under them: the bind takes them out of the model's space. Left in it,
/// a model binding its skeleton's root 0.18 m up (the Recovery Heart) took that
/// lift twice once its clip set the same 0.18 m.
fn mesh(data: &[u8]) -> Result<(Kind, Frame, Vec<[f32; 3]>)> {
    let skeleton = ounce_formats::skeleton(data)?;
    let rest = (skeleton.names.iter())
        .position(|n| hash(n) == field::SKL_ROOT.0)
        .and_then(|i| skeleton.bones.get(i))
        .map_or(IDENTITY, |b| std::array::from_fn(|i| b[i / 4][i % 4]));
    let under = heights::invert(&rest);
    let mut kind = Kind::Mesh;
    let mut points = Vec::new();
    for shape in ounce_formats::shapes_of(data)? {
        match ounce_formats::model_vertices(data, &skeleton, &shape.name) {
            Ok(placed) => points.extend(placed.into_iter().map(|(p, _)| heights::apply(&under, p))),
            Err(e) => eprintln!("  {}: {e}", shape.name),
        }
        if shape.skin > 1 {
            kind = Kind::Skinned;
        }
    }
    Ok((kind, rest, points))
}

/// A skinned model's vertices as clip `anim` in `clip` poses its
/// skeleton at its first frame, and where its root binds there: under it,
/// as [`mesh`] gives a model's, so the clip's root frames place them.
fn posed(data: &[u8], clip: &[u8], anim: &str) -> Result<(Kind, Frame, Vec<[f32; 3]>)> {
    let skeleton = ounce_formats::skeleton(data)?;
    let moved: HashMap<String, Base> = ounce_formats::bases(clip, anim)?
        .unwrap_or_default()
        .into_iter()
        .collect();
    let pose = skeleton.posed(|bone| moved.get(bone).copied());
    let rest = (skeleton.names.iter())
        .position(|n| hash(n) == field::SKL_ROOT.0)
        .and_then(|i| pose.get(i))
        .map_or(IDENTITY, |b| std::array::from_fn(|i| b[i / 4][i % 4]));
    let under = heights::invert(&rest);
    let mut points = Vec::new();
    for shape in ounce_formats::shapes_of(data)? {
        match ounce_formats::posed_vertices(data, &skeleton, &shape.name, &pose) {
            Ok(placed) => points.extend(placed.into_iter().map(|p| heights::apply(&under, p))),
            Err(e) => eprintln!("  {}: {e}", shape.name),
        }
    }
    Ok((Kind::Skinned, rest, points))
}

/// An actor's `ActorInfo` model box's corners.
fn corners(tables: &Tables, actor: &str) -> Option<Vec<[f32; 3]>> {
    let row = actors::row(&tables.actor, actor).ok()?;
    let corner = |key: &crate::known::Name| -> Option<[f32; 3]> {
        let map = row.get(key.get())?.as_map().ok()?;
        Some(["X", "Y", "Z"].map(|a| map.get(a).and_then(actors::float).unwrap_or(0.0)))
    };
    let (lo, hi) = (
        corner(field::MODEL_AABB_MIN)?,
        corner(field::MODEL_AABB_MAX)?,
    );
    Some(
        (0..8)
            .map(|i| [0, 1, 2].map(|a| if i >> a & 1 == 0 { lo[a] } else { hi[a] }))
            .collect(),
    )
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
pub(super) fn shelves(
    romfs: &Romfs,
    game: &Path,
    tries: &[String],
    only: Option<&str>,
) -> Result<()> {
    let tables = Tables::load(romfs)?;
    let slots = crate::shops::slots(romfs)?;
    let gaps = crate::shops::gaps(romfs, &tables, &slots)?;
    let floors = floors(romfs, game, &slots)?;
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
                "    {item}: pose {}{}  rise {:+.4}  turn {}  size {height:.3}x{width:.3}  scale {:.2}  middle {:+.3?}  box {:+.3?}",
                fit.pose,
                if fit.spin { "" } else { " (still)" },
                fit.rise,
                fit.rotate.map_or("none".into(), |r| format!("{r:.4?}")),
                fit.scale,
                fit.middle,
                still,
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{DEV_DUMP, dev_dump};
    use crate::known::item;

    /// The table's planks are the shop collision's: every slot but the
    /// Zora Shop's eight stands on one.
    #[test]
    fn every_shop_slot_sits_on_the_plank_its_collision_has() {
        let Some(romfs) = dev_dump() else { return };
        let slots = crate::shops::slots(&romfs).unwrap();
        let fresh = planks(&floors(&romfs, Path::new(DEV_DUMP), &slots).unwrap());
        assert_eq!(fresh.len(), slots.len() - 8);
        for slot in &slots {
            let (want, have) = (fresh.get(&slot.hash()), heights::plank(slot.hash()));
            let same = match (want, have) {
                (Some(w), Some(h)) => (w - h).abs() < 1e-4,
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
            .filter(|(_, row)| made.contains(row))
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
        for template in crate::pickups::TEMPLATES {
            let drop = ActorPack::load(&romfs, template).unwrap();
            for item in [item::GAUNTLET_SILVER.get(), item::GAUNTLET_GOLD.get()] {
                let pack = ActorPack::load(&romfs, item).unwrap();
                let pose = standins::rest_pose(&tables.actor, &drop, &pack).unwrap();
                let shown = heights::shown(&drop, &pack, Role::Rest, Some(&pose)).unwrap();
                let lo = shown
                    .hull(&tables.actor, item)
                    .unwrap()
                    .lo(&heights::UPRIGHT);
                assert!(lo.abs() < 0.3, "{item} on {template}: {lo}");
            }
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
