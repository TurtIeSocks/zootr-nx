//! Chest Looks Match Contents: a chest's look says what it holds. A look
//! is a copy of the chest actor, its class part `A` made the look's letter
//! ([`crate::copies::lettered`]), showing a copy of the chest's model whose
//! albedo is painted from the dump each seed: the metal (where the model's
//! metal map says) gold or a key's dungeon color, or the wood stained.
//! Every seed writes the same copies, and only chests whose contents have
//! a look name one.

mod cache;
mod reward;

use std::collections::BTreeSet;
use std::ops::Range;

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc, Texture};
use ounce_formats::{materials, redraw, rename, textures_named, top_level};
use ounce_romfs::{ActorPack, ModBuilder, Romfs};

use crate::actors::{Added, Tables};
use crate::checks::{self, DROP_ACTOR, DYNAMIC, GYAML};
use crate::checks::{LOOKED, LOOKS};
use crate::chest_size::{Standing, standing};
use crate::copies::lettered;
use crate::copies::pointed_at;
use crate::foreign::Foreign;
use crate::gifts::is_dungeon_reward;
use crate::key_tints;
use crate::keys::{self, DUNGEONS, KeyPlace};
use crate::known::{ActorName, ItemName, Name, actor, field, item, texture};
use crate::paint::{Canvas, Color, GOLD, sample};
use crate::paths::model_file;
use crate::rsdb::Tags;
use crate::settings::{NewGame, Setting};
use zootr_game::textures;

/// A chest's look, by what it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// An item the seed needs: the metal gold.
    Gold,
    /// A key of this place: the metal its color.
    Key(KeyPlace),
    /// A Gold Skulltula token: the wood stained near black, the token on
    /// the lid.
    Skull,
    /// A Piece of Heart or Heart Container: the wood tinted rose, a heart
    /// on the lid.
    Heart,
    /// A Spiritual Stone or a medallion: the boss key chest in pearl and
    /// gold ([`reward`]), or where a chest has no other size, its own with
    /// the wood pearl and the metal gold.
    Reward,
}

// Three, each dungeon's with keys, the Fortress's, and the rewards'.
const _: () = assert!(LOOKS.len() == 3 + DUNGEONS.len() + 1 + 1);

/// The skull look's stain and the heart look's tint, lifted by each
/// texel's brightness so the grain stays.
const SKULL_STAIN: Color = [48, 40, 36];
const HEART_TINT: Color = [235, 120, 150];
/// The reward look's wood.
const PEARL: Color = [255, 250, 242];

/// What the heart look holds.
const HEARTS: [&ItemName; 2] = [item::OBJ_HEART_PIECE, item::OBJ_HEART_CONTAINER];

/// The part of a chest a look paints.
#[derive(Clone, Copy)]
enum Part {
    Metal,
    Wood,
}

impl Look {
    fn letter(self) -> char {
        match self {
            Look::Gold => LOOKS[0],
            Look::Skull => LOOKS[1],
            Look::Heart => LOOKS[2],
            Look::Key(place) => LOOKS[2 + place.number()],
            Look::Reward => LOOKS[LOOKS.len() - 1],
        }
    }

    fn all() -> impl Iterator<Item = Look> {
        let keys = KeyPlace::all().map(Look::Key);
        [Look::Gold, Look::Skull, Look::Heart, Look::Reward]
            .into_iter()
            .chain(keys)
    }

    /// Each part it paints, and in what color.
    fn paint(self) -> Result<Vec<(Part, Color)>> {
        Ok(vec![match self {
            Look::Reward => return Ok(vec![(Part::Metal, GOLD), (Part::Wood, PEARL)]),
            Look::Gold => (Part::Metal, GOLD),
            Look::Key(place) => {
                let color = key_tints::key_color(place);
                (
                    Part::Metal,
                    color.with_context(|| format!("no color for {place:?}'s keys"))?,
                )
            }
            Look::Skull => (Part::Wood, SKULL_STAIN),
            Look::Heart => (Part::Wood, HEART_TINT),
        }])
    }
}

/// A chest model a look copies: its mesh, its albedo, the metal map that
/// says which of the albedo is metal, and where an emblem goes on its lid.
struct Model {
    fmdb: &'static Name,
    albedo: &'static Name,
    metal: &'static Name,
    lid: Lid,
}

/// Where a look's emblem goes on a chest's albedo, found by rendering the
/// lid from `probe uvs`'s corners. Each emblem sits on the lid's front,
/// across `planks` (each one's rows, v from to, top down as the lid shows
/// them, each its own strip of the albedo), centred down them and at each
/// u of `across`, `height` tall (fractions of the albedo, the planks'
/// rows end to end). `stretch` is the lid's metres per v over metres per u.
struct Lid {
    planks: &'static [(f32, f32)],
    across: &'static [f32],
    height: f32,
    stretch: f32,
}

impl Lid {
    /// Each emblem's pieces: where to centre it on each plank, and that
    /// plank's rows, the only ones its piece paints.
    fn pieces(&self) -> impl Iterator<Item = ((f32, f32), Range<f32>)> + '_ {
        let tall: f32 = self.planks.iter().map(|(top, bottom)| bottom - top).sum();
        let mut above = 0.0;
        let rows = self.planks.iter().map(move |&(top, bottom)| {
            let centre = top + tall / 2.0 - above;
            above += bottom - top;
            (centre, top..bottom)
        });
        let rows: Vec<_> = rows.collect();
        (self.across.iter()).flat_map(move |&u| {
            rows.clone()
                .into_iter()
                .map(move |(v, rows)| ((u, v), rows))
        })
    }
}

/// The emblems the skull and heart looks lay on a lid: the Gold Skulltula
/// token's pouch icon, and the crystal heart the heart piece screen shows.
struct Emblems {
    token: Texture,
    heart: Texture,
}

impl Emblems {
    fn load(romfs: &Romfs) -> Result<Self> {
        let token = crate::paths::icon_path(item::TOKEN_GOLD);
        let heart = texture::COLLECT_HEART_BASE_00;
        let layout = romfs.read(crate::paths::UI_TEXTURES)?;
        Ok(Self {
            token: top_level(&romfs.read(&token)?)?,
            heart: (textures_named(&layout, |n| n == heart.get())?.pop())
                .with_context(|| format!("no {heart} in the layout"))?,
        })
    }

    fn of(&self, look: Look) -> Option<&Texture> {
        match look {
            Look::Skull => Some(&self.token),
            Look::Heart => Some(&self.heart),
            _ => None,
        }
    }
}

/// Both chest models' project.
const PROJECT: &Name = field::OBJ_T_BOX_A;

/// The small chest's model and the big chest's. The big chest's color
/// animation swaps in a second albedo (`.01`) at frame 1, which only the
/// Treasure Chest Game's chests play, so a look paints the first.
const MODELS: [Model; 2] = [
    Model {
        fmdb: actor::OBJ_T_BOX_A_01.name(),
        albedo: texture::MT_OBJ_T_BOX_A_01_ALB,
        metal: texture::MT_OBJ_T_BOX_A_01_MTL,
        // The lid's front plank, each side of the lock.
        lid: Lid {
            planks: &[(0.9425, 0.9907)],
            across: &[0.8448, 0.9354],
            height: 0.036,
            stretch: 3.401 / 3.427,
        },
    },
    Model {
        fmdb: actor::OBJ_T_BOX_A_02.name(),
        albedo: texture::MT_OBJ_T_BOX_A_02_ALB_00,
        metal: texture::MT_OBJ_T_BOX_A_02_MTL,
        // The crest fills the lid's front plank, so the three above it,
        // each side of the lock. One plank is too few texels for an emblem.
        lid: Lid {
            planks: &[(0.6328, 0.6651), (0.6832, 0.7041), (0.7213, 0.7424)],
            across: &[0.8524, 0.9389],
            height: 0.045,
            stretch: 6.389 / 6.531,
        },
    },
];

/// Each chest that takes every look, and its model in [`MODELS`]. The boss
/// key chest has a model of its own, and takes only the reward's.
const HOSTS: [(&ActorName, usize); 6] = [
    (LOOKED[0], 0),
    (LOOKED[1], 0),
    (LOOKED[2], 1),
    (LOOKED[3], 1),
    (LOOKED[4], 0),
    (LOOKED[5], 0),
];

/// Each copy there is: its host, its host's model as its project and its
/// name, and its look.
fn copies() -> impl Iterator<Item = (&'static ActorName, [&'static Name; 2], Look)> {
    let own = (HOSTS.iter()).flat_map(|&(host, model)| {
        Look::all().map(move |look| (host, [PROJECT, MODELS[model].fmdb], look))
    });
    let ornate = reward::HOSTS.map(|host| (host, [reward::MODEL; 2], Look::Reward));
    own.chain(ornate)
}

/// `name`'s copy for `look`.
fn copy(name: &str, look: Look) -> Result<String> {
    lettered(name, look.letter()).with_context(|| format!("{name} has no class part"))
}

/// The look of a chest holding `item` in `new_game`'s seed, in map `rel`,
/// with looks on. A trap takes the look of what it passes for, and another
/// player's item is gold when Archipelago classes it progression.
pub fn of(new_game: &NewGame, foreign: &[Foreign], item: &ItemName, rel: &str) -> Option<Look> {
    let item = match standing(foreign, item) {
        Standing::Own(item) => item,
        Standing::Theirs { progression } => return progression.then_some(Look::Gold),
    };
    if let Some(place) = key_tints::key_place(item) {
        return Some(Look::Key(place));
    }
    if keys::is_boss(item) || keys::is_small(item) {
        return keys::dungeon_of(rel).map(|d| Look::Key(d.into()));
    }
    // A silver rupee takes its own dungeon's key look, wherever it lies.
    // The Ice Cavern has no keys, so its rupees take the gold look.
    if let Some((nn, _)) = crate::silver::copy_of(item) {
        let map = crate::silver::PUZZLES[nn - 1].map;
        return Some(keys::dungeon_in(map).map_or(Look::Gold, |d| Look::Key(d.into())));
    }
    if is_dungeon_reward(item) {
        Some(Look::Reward)
    } else if item == item::TOKEN_GOLD {
        Some(Look::Skull)
    } else if HEARTS.contains(&item) {
        Some(Look::Heart)
    } else {
        new_game.major.contains(item).then_some(Look::Gold)
    }
}

/// Points each chest in map `rel` that takes a look at its look's copy, by
/// what it drops in `new_game`'s seed. Returns how many changed.
pub fn swap(rel: &str, root: &mut Byml, new_game: &NewGame, foreign: &[Foreign]) -> Result<usize> {
    if !new_game.on.has(Setting::ChestLooks) {
        return Ok(0);
    }
    let mut swapped = 0;
    for actor in checks::actors_mut(root)? {
        let Some(gyaml) = checks::str_field(actor, GYAML).map(str::to_owned) else {
            continue;
        };
        if !LOOKED.iter().any(|h| gyaml == *h) {
            continue;
        }
        let dynamic = actor.as_map()?.get(DYNAMIC);
        let drop = dynamic.and_then(|d| checks::str_field(d, DROP_ACTOR));
        let Some(look) = drop.and_then(|d| of(new_game, foreign, &ItemName::of(d), rel)) else {
            continue;
        };
        if !copies().any(|(host, _, l)| gyaml == host && l == look) {
            continue;
        }
        let copy = copy(&gyaml, look)?;
        actor.as_mut_map()?.insert(GYAML.into(), copy.into());
        swapped += 1;
    }
    Ok(swapped)
}

/// Writes every look's model, its painted albedo, and each host's copy for
/// it with the host's rows and tags. The files are painted once per dump
/// and build ([`cache`]).
pub fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    tags: &mut Tags,
) -> Result<()> {
    for added in cache::painted(romfs)?.iter() {
        added.write(builder)?;
    }
    for (host, model, look) in copies() {
        let [name, project, fmdb] = host_copy(host, model, look)?;
        tables.copy(&name, host)?;
        tables.point_at(&name, &project, &fmdb)?;
        tags.copy(&name, host)?;
    }
    Ok(())
}

/// Every file [`write`] adds, in its order: each look's painted albedo and
/// model, then each host's copy. It reads the dump alone, never the seed.
fn paint_all(romfs: &Romfs) -> Result<Vec<Added>> {
    let emblems = Emblems::load(romfs)?;
    let mut files = Vec::new();
    for model in &MODELS {
        let like = model_file(PROJECT, model.fmdb);
        let data = romfs.read(&like)?;
        let albedo = romfs.read(&textures::path(model.albedo))?;
        let metal = top_level(&romfs.read(&textures::path(model.metal))?)?;
        for look in Look::all() {
            files.push(painted_albedo(&albedo, model, &metal, &emblems, look)?);
            let file = model_file(&copy(PROJECT, look)?, &copy(model.fmdb, look)?);
            let copied = copy_model(&data, PROJECT, model.fmdb, &[model.albedo], look)?;
            files.push(Added::file(file, &like, copied));
        }
    }
    files.extend(reward::files(romfs)?);
    for (host, model, look) in copies() {
        let template = ActorPack::load(romfs, host)?;
        let [name, project, fmdb] = host_copy(host, model, look)?;
        let [actor, mut info] = pointed_at(&template, &name, &project, &fmdb)?;
        info.doc = still(info.doc)?;
        files.push(Added::clone_of(&template, &name, [actor, info])?);
    }
    Ok(files)
}

/// `host`'s copy for `look`: its name, its model's project and its fmdb.
fn host_copy(host: &str, [project, fmdb]: [&Name; 2], look: Look) -> Result<[String; 3]> {
    Ok([copy(host, look)?, copy(project, look)?, copy(fmdb, look)?])
}

/// ModelInfo `info` without its color animation, which would swap the
/// host's albedo back in by name.
fn still(mut info: BymlDoc) -> Result<BymlDoc> {
    let root = info.root.as_mut_map()?;
    root.remove(field::MODEL_VARIATION_ANIMS.get());
    Ok(info)
}

/// `data`, albedo `albedo`'s file, painted for `look` where `metal` says,
/// under its copy's name.
fn painted_albedo(
    data: &[u8],
    model: &Model,
    metal: &Texture,
    emblems: &Emblems,
    look: Look,
) -> Result<Added> {
    let albedo = model.albedo;
    let name = copy(albedo, look)?;
    let mut canvas = Canvas::new(top_level(data)?);
    paint(&mut canvas, model, metal, emblems, look)?;
    let painted = redraw(
        &rename(data, albedo, &name)?,
        &canvas.texture.rgba,
        |x, y| !canvas.is_painted(x, y),
    )?;
    Ok(Added::file(
        textures::path(&name),
        &textures::path(albedo),
        painted,
    ))
}

/// `canvas`, `model`'s albedo, painted for `look`: its metal or its wood,
/// as `metal`, the chest's metal map, divides them, then its emblem on the
/// lid.
fn paint(
    canvas: &mut Canvas,
    model: &Model,
    metal: &Texture,
    emblems: &Emblems,
    look: Look,
) -> Result<()> {
    let full = metal_peak(metal);
    for (part, color) in look.paint()? {
        canvas.wash(color, |u, v| {
            let share = sample(metal, u, v)[0] / full;
            match part {
                Part::Metal => share,
                Part::Wood => 1.0 - share,
            }
        });
    }
    if let Some(icon) = emblems.of(look) {
        let lid = &model.lid;
        for (at, rows) in lid.pieces() {
            canvas.decal(icon, at, lid.height, lid.stretch, rows);
        }
    }
    Ok(())
}

/// The metal map's reddest texel: what counts as all metal.
fn metal_peak(metal: &Texture) -> f32 {
    let peak = metal.rgba.chunks(4).map(|px| px[0]).max().unwrap_or(0);
    f32::from(peak.max(1))
}

/// `data`, the file of `project`'s model `of`, renamed as its copy for
/// `look`: its name (`PROJECT.FMDB`), its mesh and its `painted` textures.
/// Renaming the mesh renames every texture named after it, so each of the
/// others gets its host's name back.
fn copy_model(
    data: &[u8],
    project: &str,
    of: &str,
    painted: &[&Name],
    look: Look,
) -> Result<Vec<u8>> {
    let whole = |project: &str, fmdb: &str| format!("{project}.{fmdb}");
    let fmdb = copy(of, look)?;
    let copied = rename(
        data,
        &whole(project, of),
        &whole(&copy(project, look)?, &fmdb),
    )?;
    let copied = rename(&copied, of, &fmdb)?;
    let textures: BTreeSet<_> = (materials(data)?.into_iter())
        .flat_map(|m| m.textures)
        .filter(|t| t.contains(of) && !painted.iter().any(|p| t == p.get()))
        .collect();
    (textures.into_iter()).try_fold(copied, |copied, t| rename(&copied, &copy(&t, look)?, &t))
}

/// Each painted texture written to `out` as PNG under its copy's name, for a
/// look before a seed: `probe chests`.
pub fn preview(romfs: &Romfs, out: &std::path::Path) -> Result<()> {
    std::fs::create_dir_all(out)?;
    let write = |name: String, texture: &Texture| -> Result<()> {
        let path = out.join(format!("{name}.png"));
        std::fs::write(&path, crate::pictures::png(texture)?)?;
        println!("{}", path.display());
        Ok(())
    };
    let emblems = Emblems::load(romfs)?;
    for model in &MODELS {
        let metal = top_level(&romfs.read(&textures::path(model.metal))?)?;
        let host = top_level(&romfs.read(&textures::path(model.albedo))?)?;
        for look in Look::all() {
            let mut canvas = Canvas::new(host.clone());
            paint(&mut canvas, model, &metal, &emblems, look)?;
            write(copy(model.albedo, look)?, &canvas.texture)?;
        }
    }
    for (name, texture) in reward::pictures(romfs)? {
        write(name, &texture)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::copies::chest_drop;
    use crate::dungeon::Dungeon;
    use crate::foreign::Owner;
    use crate::settings::Words;

    const FOREST: &str = "Banc/ForestTemple/FakeRoom.bcett.byml.zs";

    fn seed() -> (NewGame, Vec<Foreign>) {
        let trap = |shows: &ItemName| Foreign {
            actor: ItemName::of(&format!("FakeTrap_{}", shows.get())),
            shows: *shows,
            model: None,
            owner: Owner::Trap {
                label: "Fake".into(),
                trick: crate::ice_traps::Trick::PLAIN,
            },
        };
        let player = |progression| Foreign {
            actor: ItemName::of(&format!("FakeCopy_{progression}")),
            shows: *item::HOOKSHOT,
            model: None,
            owner: Owner::Player {
                item: "Fake Item".into(),
                player: "FakePlayer".into(),
                progression,
            },
        };
        let new_game = NewGame {
            major: [*item::HOOKSHOT, *item::WEAPON_SWORD_MASTER].into(),
            on: Words::of([Setting::ChestLooks]),
            ..NewGame::default()
        };
        let foreign = vec![
            trap(item::HOOKSHOT),
            trap(item::TOKEN_GOLD),
            trap(item::MEDAL_FIRE),
            player(true),
            player(false),
        ];
        (new_game, foreign)
    }

    #[test]
    fn a_copy_names_its_host_back() {
        needs_names!();
        for (h, _, look) in copies() {
            let copy = copy(h, look).unwrap();
            assert_eq!(copy.len(), h.len(), "{copy}");
            assert_eq!(checks::host(&copy), h.get(), "{copy}");
        }
        for h in LOOKED {
            assert_eq!(checks::host(h), h.get(), "a host is its own");
            let marked = crate::copies::lettered(h, 'Z').unwrap();
            assert_eq!(checks::host(&marked), marked, "no look is lettered Z");
        }
        assert_eq!(
            checks::host(actor::OBJ_T_BOX_A_03),
            actor::OBJ_T_BOX_A_03.get()
        );
    }

    #[test]
    fn a_copy_reads_its_host_s_size() {
        needs_names!();
        let big = copy(actor::OBJ_T_BOX_A_02_NO_BAKE, Look::Gold).unwrap();
        assert!(checks::is_big(&big));
        let small = copy(actor::OBJ_T_BOX_A_01, Look::Skull).unwrap();
        assert_eq!(checks::size_of(&small), Some(checks::Size::Small));
        let reward = copy(actor::OBJ_T_BOX_A_03, Look::Reward).unwrap();
        assert_eq!(checks::size_of(&reward), Some(checks::Size::Boss));
    }

    #[test]
    fn every_look_has_a_letter_of_its_own() {
        let letters: Vec<char> = Look::all().map(Look::letter).collect();
        let mut unique = letters.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), letters.len(), "{letters:?}");
        assert!(
            !letters.contains(&'A') && !letters.contains(&'Z'),
            "the host's and the marks'"
        );
    }

    #[test]
    fn each_class_of_item_takes_its_look() {
        needs_names!();
        let (seed, foreign) = seed();
        let look = |item: &ItemName| of(&seed, &foreign, item, FOREST);
        assert_eq!(look(item::HOOKSHOT), Some(Look::Gold));
        assert_eq!(look(item::TOKEN_GOLD), Some(Look::Skull));
        assert_eq!(look(item::OBJ_HEART_PIECE), Some(Look::Heart));
        assert_eq!(look(item::T_BOX_RUPEE_RED), None, "junk stays vanilla");
        let sword = chest_drop(item::WEAPON_SWORD_MASTER);
        assert_eq!(look(&sword), Some(Look::Gold), "dropped as its get copy");
        for item in [item::STONE_FIRE, item::MEDAL_SHADOW] {
            assert_eq!(look(&chest_drop(item)), Some(Look::Reward), "{item}");
        }
        let key = |d: Dungeon| Some(Look::Key(d.into()));
        assert_eq!(
            look(keys::SMALL),
            key(Dungeon::ForestTemple),
            "its map's dungeon"
        );
        assert_eq!(
            look(&keys::ring(Dungeon::ForestTemple)),
            key(Dungeon::ForestTemple),
            "its own dungeon"
        );
        let tinted = keys::chest_key(Dungeon::FireTemple);
        let fire = key(Dungeon::FireTemple);
        assert_eq!(look(&tinted), fire, "a vanilla key, tinted");
        let fortress = format!("{}01", keys::FORTRESS_KEY);
        assert_eq!(
            look(&ItemName::of(&fortress)),
            Some(Look::Key(KeyPlace::Fortress))
        );
        let rupee = crate::silver::rupee(4);
        assert_eq!(
            look(&rupee),
            key(Dungeon::ShadowTemple),
            "a silver rupee's own"
        );
        let ice = crate::silver::pouch(2);
        assert_eq!(look(&ice), Some(Look::Gold), "the keyless Ice Cavern's");
    }

    #[test]
    fn a_trap_or_another_player_s_item_looks_like_what_it_passes_for() {
        needs_names!();
        let (seed, foreign) = seed();
        let look = |item: &ItemName| of(&seed, &foreign, item, FOREST);
        let hook = format!("FakeTrap_{}", item::HOOKSHOT.get());
        assert_eq!(look(&ItemName::of(&hook)), Some(Look::Gold));
        let token = format!("FakeTrap_{}", item::TOKEN_GOLD.get());
        assert_eq!(look(&ItemName::of(&token)), Some(Look::Skull));
        let medal = format!("FakeTrap_{}", item::MEDAL_FIRE.get());
        assert_eq!(look(&ItemName::of(&medal)), Some(Look::Reward));
        assert_eq!(look(&ItemName::of("FakeCopy_true")), Some(Look::Gold));
        assert_eq!(look(&ItemName::of("FakeCopy_false")), None);
    }

    #[test]
    fn a_look_paints_its_part_and_leaves_the_other() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let emblems = Emblems::load(&romfs).unwrap();
        for (model, look) in MODELS.iter().zip([Look::Gold, Look::Heart]) {
            let metal = top_level(&romfs.read(&textures::path(model.metal)).unwrap()).unwrap();
            let host = top_level(&romfs.read(&textures::path(model.albedo)).unwrap()).unwrap();
            let (w, h) = (host.width, host.height);
            // The metal's at the top of both sheets, the wood at the bottom.
            let (top, bottom) = ((w / 2, h / 20), (w / 2, h - h / 20));
            let (painted, left) = match look {
                Look::Gold => (top, bottom),
                _ => (bottom, top),
            };
            let mut canvas = Canvas::new(host);
            paint(&mut canvas, model, &metal, &emblems, look).unwrap();
            assert!(canvas.is_painted(painted.0, painted.1), "{look:?}");
            assert!(!canvas.is_painted(left.0, left.1), "{look:?}");
        }
    }

    /// `color` in CIE Lab, where distance tracks how different two colors
    /// look (D65 white).
    fn lab(color: Color) -> [f32; 3] {
        let linear = color.map(|c| {
            let c = c as f32 / 255.0;
            if c > 0.04045 {
                ((c + 0.055) / 1.055).powf(2.4)
            } else {
                c / 12.92
            }
        });
        let [r, g, b] = linear;
        let xyz = [
            (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047,
            0.2126 * r + 0.7152 * g + 0.0722 * b,
            (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883,
        ];
        let [x, y, z] = xyz.map(|t| {
            if t > 0.008856 {
                t.cbrt()
            } else {
                7.787 * t + 16.0 / 116.0
            }
        });
        [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
    }

    #[test]
    fn every_key_color_stands_apart_from_gold_and_each_other() {
        needs_names!();
        // Prelude of Light's yellow, once the Training Ground's, was 24
        // from gold: too near to tell a key chest from a major one.
        const APART: f32 = 30.0;
        let far = |a: Color, b: Color| {
            let (a, b) = (lab(a), lab(b));
            (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
        };
        let keys: Vec<_> = KeyPlace::all()
            .map(|p| (p.number(), key_tints::key_color(p).unwrap()))
            .collect();
        for (n, color) in &keys {
            assert!(far(*color, GOLD) > APART, "keys {n} {color:?} near gold");
            for (m, other) in keys.iter().filter(|(m, _)| m > n) {
                assert!(far(*color, *other) > APART, "keys {n} and {m} too near");
            }
        }
        assert!(
            far([255, 240, 120], GOLD) < APART,
            "the old clash still fails"
        );
    }

    #[test]
    fn an_emblem_lands_inside_its_planks_and_on_each_one() {
        let texture = |side: usize, alpha: u8| Texture {
            name: "FakeIcon".into(),
            width: side,
            height: side,
            rgba: [255, 0, 0, alpha].repeat(side * side),
        };
        let icon = texture(8, 255);
        for model in &MODELS {
            let (lid, side) = (&model.lid, 768);
            let mut canvas = Canvas::new(texture(side, 255));
            for (at, rows) in lid.pieces() {
                canvas.decal(&icon, at, lid.height, lid.stretch, rows);
            }
            let row_of = |y: usize| (y as f32 + 0.5) / side as f32;
            let on_plank = |v: f32| {
                lid.planks
                    .iter()
                    .position(|(top, bottom)| (*top..*bottom).contains(&v))
            };
            let mut planks_hit = vec![0; lid.planks.len()];
            for y in 0..side {
                for x in 0..side {
                    if canvas.is_painted(x, y) {
                        let plank = on_plank(row_of(y));
                        let plank =
                            plank.unwrap_or_else(|| panic!("painted off the planks at row {y}"));
                        planks_hit[plank] += 1;
                    }
                }
            }
            assert!(planks_hit.iter().all(|&n| n > 0), "{planks_hit:?}");
        }
    }

    #[test]
    fn a_chest_takes_its_look_only_with_looks_on() {
        needs_names!();
        let chest = |(gyaml, drop): (&ActorName, &ItemName)| {
            let dynamic = Byml::from_iter([(DROP_ACTOR.get(), drop.to_string().into())]);
            Byml::from_iter([(GYAML, gyaml.to_string().into()), (DYNAMIC, dynamic)])
        };
        let placed = || {
            let actors = [
                (actor::OBJ_T_BOX_A_02_NO_BAKE, item::HOOKSHOT),
                (actor::OBJ_T_BOX_GLASS_TRUTH_A_01, item::HOOKSHOT),
                (actor::OBJ_T_BOX_A_03, item::HOOKSHOT),
                (actor::OBJ_T_BOX_A_03, item::MEDAL_LIGHT),
            ];
            let actors = actors.map(chest);
            Byml::from_iter([("Actors", Byml::Array(actors.into()))])
        };
        let gyamls = |root: &Byml| -> Vec<String> {
            let actors = root.as_map().unwrap()["Actors"].as_array().unwrap();
            actors
                .iter()
                .map(|a| checks::str_field(a, GYAML).unwrap().to_owned())
                .collect()
        };
        let mut root = placed();
        let (seed, foreign) = seed();
        let off = NewGame {
            on: Words::default(),
            ..seed.clone()
        };
        assert_eq!(swap(FOREST, &mut root, &off, &foreign).unwrap(), 0);
        assert_eq!(swap(FOREST, &mut root, &seed, &foreign).unwrap(), 3);
        let copy = |host: &ActorName, look| copy(host, look).unwrap();
        let want = [
            copy(actor::OBJ_T_BOX_A_02_NO_BAKE, Look::Gold),
            copy(actor::OBJ_T_BOX_GLASS_TRUTH_A_01, Look::Gold),
            actor::OBJ_T_BOX_A_03.to_string(),
            copy(actor::OBJ_T_BOX_A_03, Look::Reward),
        ];
        assert_eq!(gyamls(&root), want);
    }
}
