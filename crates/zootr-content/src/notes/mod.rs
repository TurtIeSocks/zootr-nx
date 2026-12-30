//! Song notes: each song placed in the world shows a musical note of the
//! heart piece's clear glass in the song's color ([`ball`]), where the
//! game shows a rupee. A child song is a single note, a warp song a
//! beamed pair ([`glyph`]), its songbook icon etched on each head
//! ([`etch`]). The copies are built from the player's dump when a seed is
//! written. Nothing from the game is committed.

pub(crate) mod ball;
pub(crate) mod etch;
pub(crate) mod glyph;

use anyhow::{Context, Result};
use ounce_formats::{
    BASE_COLOR, Byml, BymlDoc, Lod, Texture, Vertex, material_param, pack, par_map, redraw, rename,
    replace_mesh, set_bone_translation, set_material_param, textures, textures_named,
};
use ounce_romfs::{ActorPack, ModBuilder, Romfs};

use crate::actors;
use crate::actors::{ANIMATION, COMPONENTS, MODEL, Tables};
use crate::copies::name_model;
use crate::known::{ActorName, ItemName, Name, actor, field, item};
use crate::paint::Color;
use crate::paint::to_linear;
use crate::paths::{UI_TEXTURES, model_path};
use crate::pictures::LAYOUT_ICONS;
use crate::textures;
use glyph::Glyph;

/// The model every song's note is copied from: the heart piece, for its
/// glass.
pub const HOST: &ItemName = item::OBJ_HEART_PIECE;
/// The medallion a song's note stands in for: its table row, and so the
/// size the game gives it. The note is drawn in its space, so the poses
/// and spins it lends fit the note as they fit it.
const LIKE: &ItemName = item::MEDAL_FOREST;
/// A copy's name before its songbook icon's number: as long as the host's
/// with it, so no offset in a copy moves, and `_Rando_` as every model a
/// seed makes is.
// Text: our own name, which no dump holds.
const COPY: &str = "Obj_Rando_Sng";
/// The host's outer glass, which draws the note, and the frame, the red
/// piece and the glass's lining, which draw nothing: the lining is drawn
/// solid, so nothing showed through a note that kept it.
const GLASS: &Name = field::HEART_PIECE_GLASS_OUTER_MT_HEART_PIECE_GLASS;
const EMPTIED: [&Name; 3] = [
    field::HEART_PIECE_FRAME_MT_HEART_PIECE_FRAME,
    field::HEART_PIECE_MT_HEART_PIECE,
    field::HEART_PIECE_GLASS_INNER_MT_HEART_PIECE_GLASS_INNER,
];
/// The bone a shape's vertices sit under. The heart piece rests it 0.21
/// up, the medallion at the origin: a copy rests it as the medallion does.
const ROOT: &Name = field::SKL_ROOT;
/// The songbook icons' names, before each song's number.
const ICON: &str = "OcarinaMelodyIcon_";
/// Where a song's spin in the get window comes from: the Agony Stone's
/// animation sequence, which turns its model's root bone there, and the
/// animations the menu's copy of the medallion plays on its bones, which
/// the heart piece's share by name.
const SPINNER: &ItemName = item::AGONY_STONE;
const SPINS: [&Name; 2] = [field::AS_REF, field::AS_INFO_REF];
const MENU_HOST: &ActorName = actor::ITEM_MEDAL_FOREST_IMPORTANT_MENU;
/// The model whose pose the menu's medallions play: it stands a medallion
/// up, face to the camera, and a note alike.
const POSER: &ItemName = item::MEDAL_LIGHT;
/// The warp songs, each a beamed pair. Every other song is a single note.
const WARPS: [&ItemName; 6] = [
    item::MELODY_FOREST_MINUET,
    item::MELODY_FIRE_BOLERO,
    item::MELODY_WATER_SERENADE,
    item::MELODY_SPIRIT_REQUIEM,
    item::MELODY_SHADOW_NOCTURNE,
    item::MELODY_LIGHT_PRELUDE,
];
/// Each song's color: a warp song its medallion's.
const COLORS: [(&ItemName, Color); 12] = [
    (item::MELODY_ZELDA_LULLABY, [170, 120, 255]),
    (item::MELODY_EPONA_SONG, [255, 150, 60]),
    (item::MELODY_SARIA_SONG, [90, 230, 90]),
    (item::MELODY_SUN_SONG, [255, 220, 60]),
    (item::MELODY_TIME_SONG, [90, 200, 255]),
    (item::MELODY_STORM_SONG, [150, 170, 210]),
    (item::MELODY_FOREST_MINUET, [60, 220, 60]),
    (item::MELODY_FIRE_BOLERO, [255, 70, 40]),
    (item::MELODY_WATER_SERENADE, [60, 120, 255]),
    (item::MELODY_SPIRIT_REQUIEM, [255, 140, 30]),
    (item::MELODY_SHADOW_NOCTURNE, [170, 60, 230]),
    (item::MELODY_LIGHT_PRELUDE, [255, 240, 120]),
];

/// Each song a check can hold, by its songbook icon number, `NN` of
/// `OcarinaMelodyIcon_NN`, and its item. The Scarecrow's Song stays with
/// Bonooru, so it isn't one.
fn songs() -> impl Iterator<Item = (&'static str, &'static ItemName)> {
    (LAYOUT_ICONS.iter())
        .filter(|(_, item)| *item != item::MELODY_SCARECROW_SONG)
        .filter_map(|&(tex, item)| Some((tex.get().strip_prefix(ICON)?, item)))
}

/// The note `item` shows, if it's a song: named by its songbook icon.
pub fn note(item: &ItemName) -> Option<String> {
    songs()
        .find(|(_, song)| *song == item)
        .map(|(icon, _)| format!("{COPY}{icon}"))
}

/// The glyph `song` shows.
fn glyph(song: &ItemName) -> Glyph {
    match WARPS.contains(&song) {
        true => Glyph::Beamed,
        false => Glyph::Single,
    }
}

/// The pose that stands a song's note up, face to the camera, as the menu
/// host plays it. A song lends it from the menu host at write time; a
/// stand-in copying the song names it itself.
pub fn pose() -> String {
    actors::own_pose(POSER)
}

/// A song's model info path and contents naming its note, or `None` for
/// any other pack. Every pack holding the path must carry these bytes,
/// since whichever loads first serves it to all: the song's own and any
/// stand-in copying it.
pub(crate) fn model_info(pack: &ActorPack) -> Result<Option<(String, Vec<u8>)>> {
    let Some(name) = note(&ItemName::of(&pack.name)) else {
        return Ok(None);
    };
    let path = actors::path_of(pack, MODEL)?;
    let mut doc = BymlDoc::parse(&actors::raw(pack, &path)?)?;
    name_model(doc.root.as_mut_map()?, &name, &name);
    Ok(Some((path, doc.to_binary())))
}

/// Each song's note, by name, as its model's bytes: every glyph built
/// once, then copied for each song in its color.
pub fn models(romfs: &Romfs) -> Result<Vec<(String, Vec<u8>)>> {
    let host = romfs.read(&model_path(HOST))?;
    let maps = maps_of(&host)?;
    let shaped = glyph::GLYPHS.map(|g| shape(&host, &g.lods()).map(|m| (g, m)));
    let shaped = shaped.into_iter().collect::<Result<Vec<_>>>()?;
    songs()
        .map(|(_, song)| {
            let (_, model) = (shaped.iter())
                .find(|(g, _)| *g == glyph(song))
                .context("every glyph is shaped")?;
            dressed(model, &maps, song)
        })
        .collect()
}

/// `shaped`, its glyph's model, as `song`'s note: its name, its color and
/// its own copies of the glass's `maps`.
fn dressed(shaped: &[u8], maps: &[String], song: &ItemName) -> Result<(String, Vec<u8>)> {
    let name = note(song).with_context(|| format!("{song} has no note"))?;
    let color = color(song).with_context(|| format!("no color for {song}"))?;
    let mut model = tint(&rename(shaped, HOST, &name)?, color)?;
    for map in maps {
        model = rename(&model, map, &own(map, &name))?;
    }
    Ok((name, model))
}

/// Each song's normal map, by path: the glass's, softened, its songbook
/// icon etched on its glyph's heads.
pub fn normal_maps(romfs: &Romfs) -> Result<Vec<(String, Vec<u8>)>> {
    let etcher = Etcher::read(romfs)?;
    each_song(|number, song, name| etcher.etched(number, song, name))
}

/// What the songs' normal maps are etched from.
struct Etcher {
    /// The glass's normal map: its name, its file and its texels, softened.
    normals: String,
    data: Vec<u8>,
    map: Texture,
    icons: Vec<Texture>,
    /// Where each glyph is etched. Finding it builds its finest mesh.
    placed: [Vec<glyph::Etch>; 2],
}

impl Etcher {
    fn read(romfs: &Romfs) -> Result<Self> {
        let [normals, _] = maps_of(&romfs.read(&model_path(HOST))?)?;
        let (data, mut map) = host_map(romfs, &normals)?;
        etch::soften(&mut map);
        Ok(Self {
            normals,
            data: redraw(&data, &map.rgba, |_, _| false)?,
            map,
            icons: textures_named(&romfs.read(UI_TEXTURES)?, |n| n.starts_with(ICON))?,
            placed: glyph::GLYPHS.map(Glyph::etches),
        })
    }

    /// `song`'s normal map, by path: its icon is `number`'s, its note `name`.
    fn etched(&self, number: &str, song: &ItemName, name: &str) -> Result<(String, Vec<u8>)> {
        let icon_name = format!("{ICON}{number}");
        let icon = (self.icons.iter().find(|t| t.name == icon_name))
            .with_context(|| format!("no icon {icon_name}"))?;
        let etches = &self.placed[glyph(song) as usize];
        let mut etched = self.map.clone();
        etch::etch(&mut etched, icon, etches);
        let (w, h) = (etched.width, etched.height);
        let own = own(&self.normals, name);
        let copy = rename(&self.data, &self.normals, &own)?;
        let drawn = redraw(&copy, &etched.rgba, |x, y| !etch::under(w, h, x, y, etches))?;
        Ok((textures::path(&own), drawn))
    }
}

/// `song`'s note alone, of the files [`write()`] adds for every song: its
/// model by path, its glass still in the heart piece's own maps.
#[cfg(any(test, feature = "fixture"))]
pub fn file(romfs: &Romfs, song: &ItemName) -> Result<(String, Vec<u8>)> {
    let shaped = shape(&romfs.read(&model_path(HOST))?, &glyph(song).lods())?;
    let (name, model) = dressed(&shaped, &[], song)?;
    Ok((model_path(&name), model))
}

/// Each song's reflection ball, by path: the glass's, painted in its
/// color.
pub fn balls(romfs: &Romfs) -> Result<Vec<(String, Vec<u8>)>> {
    let [_, ball] = maps_of(&romfs.read(&model_path(HOST))?)?;
    let (data, map) = host_map(romfs, &ball)?;
    each_song(|_, song, name| {
        let color = color(song).with_context(|| format!("no color for {song}"))?;
        let own = own(&ball, name);
        let copy = rename(&data, &ball, &own)?;
        let drawn = redraw(&copy, &ball::paint(&map, color), |_, _| false)?;
        Ok((textures::path(&own), drawn))
    })
}

/// `make` of each song: its songbook number, itself and its note's name.
fn each_song<T: Send>(make: impl Fn(&str, &ItemName, &str) -> Result<T> + Sync) -> Result<Vec<T>> {
    let songs: Vec<_> = songs().collect();
    par_map(&songs, |(number, song)| {
        let name = note(song).with_context(|| format!("{song} has no note"))?;
        make(number, song, &name)
    })
    .into_iter()
    .collect()
}

/// The glass's maps, by name: its normal map, then its reflection ball.
fn maps_of(host: &[u8]) -> Result<[String; 2]> {
    let glass = field::MT_HEART_PIECE_GLASS.get();
    let material = (ounce_formats::materials(host)?.into_iter())
        .find(|m| m.name == glass)
        .context("the host's glass")?;
    <[String; 2]>::try_from(material.textures)
        .map_err(|t| anyhow::anyhow!("the glass has a normal map and a ball, not {t:?}"))
}

/// The host's texture named `name`: its file, and its texels.
fn host_map(romfs: &Romfs, name: &str) -> Result<(Vec<u8>, Texture)> {
    let data = romfs.read(&textures::path(name))?;
    let map = textures(&data)?.into_iter().next();
    Ok((data, map.with_context(|| format!("no texture in {name}"))?))
}

/// A note's own copy of the host's `texture`, by name: the note's name
/// where the texture's names its model, which is as long.
fn own(texture: &str, name: &str) -> String {
    const PREFIX: &str = "Mt_";
    let kind = texture.get(PREFIX.len() + name.len()..);
    format!("{PREFIX}{name}{}", kind.unwrap_or_default())
}

/// The host with its outer glass drawing `lods`, the rest of it drawing
/// nothing, and its root resting as the medallion's does.
fn shape(host: &[u8], lods: &[Lod]) -> Result<Vec<u8>> {
    let mut model = replace_mesh(host, GLASS, lods)?;
    // One degenerate triangle at the origin a level: inside the glass, so
    // the hull the heights read is the glass's alone.
    let empty = Lod {
        vertices: vec![Vertex {
            position: [0.0; 3],
            uv: [0.0; 2],
            normal: pack([0.0, 0.0, 1.0, 1.0]),
            tangent: pack([1.0, 0.0, 0.0, 1.0]),
        }],
        indices: vec![0, 0, 0],
    };
    for shape in EMPTIED {
        model = replace_mesh(&model, shape, &vec![empty.clone(); lods.len()])?;
    }
    set_bone_translation(&model, ROOT, [0.0; 3])
}

/// `model` with its glass's base color `color` at full brightness. The
/// glass draws its ball's color, not this one: a fish or a fairy dealt the
/// song draws the note solid, in it (`fish::look`).
fn tint(model: &[u8], color: Color) -> Result<Vec<u8>> {
    let linear = to_linear(color);
    let top = linear.iter().copied().fold(f32::MIN, f32::max).max(1e-3);
    let [r, g, b] = linear.map(|c| c / top);
    let glass = field::MT_HEART_PIECE_GLASS.get();
    let [.., alpha] = material_param(model, glass, BASE_COLOR)?;
    set_material_param(model, glass, BASE_COLOR, [r, g, b, alpha])
}

/// Writes each song's note and points the song at it, when `items` holds a
/// song.
pub fn write<'a>(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    mut items: impl Iterator<Item = &'a ItemName>,
) -> Result<()> {
    if !items.any(|i| note(i).is_some()) {
        return Ok(());
    }
    let host_model = model_path(HOST);
    let (spinner, menu_host) = (
        ActorPack::load(romfs, SPINNER)?,
        ActorPack::load(romfs, MENU_HOST)?,
    );
    let lenders = SPINS
        .map(|key| (key.get(), &spinner))
        .into_iter()
        .chain([(ANIMATION.get(), &menu_host)])
        .collect::<Vec<_>>();
    let maps = maps_of(&romfs.read(&host_model)?)?;
    for (host, made) in maps.iter().zip([normal_maps(romfs)?, balls(romfs)?]) {
        for (path, data) in made {
            builder.add(&path, &data, &textures::path(host))?;
        }
    }
    let notes = models(romfs)?;
    for ((name, model), (_, song)) in notes.iter().zip(songs()) {
        builder.add(&model_path(name), model, &host_model)?;
        let pack = ActorPack::load(romfs, song)?;
        rewrite_pack(builder, &pack, &lenders)?;
    }
    rows(tables)
}

/// Each song's rows showing its note, spinning and posed as [`write()`]'s
/// packs are.
pub(crate) fn rows(tables: &mut Tables) -> Result<()> {
    for (icon, song) in songs() {
        tables.show(song, LIKE, &format!("{COPY}{icon}"))?;
        tables.take(song, MENU_HOST, &[field::ANIMATION_RESOURCES])?;
        tables.add_heaps(song, SPINNER)?;
    }
    Ok(())
}

/// A song's pack showing its note, and taking each component of `lenders`
/// from the pack lending it, the file it names too.
fn rewrite_pack(
    builder: &mut ModBuilder,
    pack: &ActorPack,
    lenders: &[(&str, &ActorPack)],
) -> Result<()> {
    let mut writer = pack.writer();
    let info = model_info(pack)?;
    let (info_path, info) = info.with_context(|| format!("{} isn't a song", pack.name))?;
    let old_info = actors::raw(pack, &info_path)?.len();
    builder.resize(&info_path, old_info, info.len())?;
    writer.add_file(info_path, info);
    let actor_path = actors::actor_path(&pack.name);
    let actor_raw = actors::raw(pack, &actor_path)?;
    let mut actor = BymlDoc::parse(&actor_raw)?;
    let mut refs = actors::components(actor.root.as_map()?)?;
    for (key, lender) in lenders {
        actors::lend(&mut writer, &mut refs, key, lender)?;
    }
    actor
        .root
        .as_mut_map()?
        .insert(COMPONENTS.into(), Byml::Map(refs));
    let new_actor = actor.to_binary();
    let old_actor = actor_raw.len();
    builder.resize(&actor_path, old_actor, new_actor.len())?;
    writer.add_file(actor_path, new_actor);
    builder.write(&ounce_romfs::pack_file(&pack.name), &writer.to_binary())
}

pub(crate) fn color(song: &ItemName) -> Option<Color> {
    COLORS.iter().find(|(s, _)| *s == song).map(|(_, c)| *c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::known::{field, item};
    use ounce_formats::{lods, shapes_of, skeleton};

    #[test]
    fn the_menu_host_plays_the_pose_a_songs_stand_in_names() {
        let Some(romfs) = dev_dump() else { return };
        let menu_host = ActorPack::load(&romfs, MENU_HOST).unwrap();
        let played = crate::heights::archives(&menu_host).unwrap();
        assert!(played.contains(&pose()), "{played:?}");
    }

    /// A note's own maps are named as long as the glass's, so renaming them
    /// moves no offset.
    #[test]
    fn a_notes_maps_are_named_as_long_as_the_glass_ones() {
        let Some(romfs) = dev_dump() else { return };
        let maps = maps_of(&romfs.read(&model_path(HOST)).unwrap()).unwrap();
        for (_, song) in songs() {
            for map in &maps {
                let own = own(map, &note(song).unwrap());
                assert_eq!(own.len(), map.len());
                assert_ne!(own, *map);
            }
        }
    }

    /// Each song's ball is its own color at the middle, where the glass
    /// faces the camera.
    #[test]
    fn each_songs_ball_is_its_color() {
        let Some(romfs) = dev_dump() else { return };
        let [_, host] = maps_of(&romfs.read(&model_path(HOST)).unwrap()).unwrap();
        let made = balls(&romfs).unwrap();
        assert_eq!(made.len(), 12);
        for ((path, data), (_, song)) in made.iter().zip(songs()) {
            assert_eq!(*path, textures::path(&own(&host, &note(song).unwrap())));
            let ball = &textures(data).unwrap()[0];
            let at = 4 * (ball.height / 2 * ball.width + ball.width / 2);
            assert_eq!(
                brightest([0, 1, 2].map(|k| ball.rgba[at + k] as f32)),
                brightest(color(song).unwrap().map(f32::from)),
                "{song}"
            );
        }
    }

    fn brightest(c: [f32; 3]) -> usize {
        (0..3).max_by(|a, b| c[*a].total_cmp(&c[*b])).unwrap()
    }

    /// The glass's normal map is ASTC in 5 by 5 blocks.
    const ASTC_BLOCK: usize = 5;

    /// A song's map is the softened glass's but in the blocks its etches
    /// touch, whichever glyph it is.
    #[test]
    fn a_songs_normal_map_is_etched_on_its_heads_alone() {
        let Some(romfs) = dev_dump() else { return };
        let etcher = Etcher::read(&romfs).unwrap();
        let glass = textures(&etcher.data).unwrap();
        for (song, etches) in [item::MELODY_SARIA_SONG, item::MELODY_FOREST_MINUET]
            .into_iter()
            .zip(&etcher.placed)
        {
            let name = note(song).unwrap();
            let (number, _) = songs().find(|(_, s)| *s == song).unwrap();
            let (path, data) = etcher.etched(number, song, &name).unwrap();
            assert_eq!(path, textures::path(&own(&etcher.normals, &name)));
            let etched = &textures(&data).unwrap()[0];
            let (w, h) = (etched.width, etched.height);
            let mut changed = 0;
            for y in 0..h {
                for x in 0..w {
                    let at = 4 * (y * w + x);
                    if etched.rgba[at..at + 4] != glass[0].rgba[at..at + 4] {
                        let block = |k: usize| {
                            (k / ASTC_BLOCK * ASTC_BLOCK)..(k / ASTC_BLOCK + 1) * ASTC_BLOCK
                        };
                        let touched = (block(y).flat_map(|by| block(x).map(move |bx| (bx, by))))
                            .any(|(bx, by)| etch::under(w, h, bx, by, etches));
                        assert!(touched, "{song} at {x},{y}");
                        changed += 1;
                    }
                }
            }
            assert!(changed > 500, "{song}: {changed} texels etched");
        }
    }

    #[test]
    fn every_song_has_a_note_named_as_long_as_the_host() {
        needs_names!();
        let songs: Vec<_> = songs().collect();
        assert_eq!(songs.len(), 12);
        for (_, song) in songs {
            assert_eq!(note(song).unwrap().len(), HOST.len(), "{song}");
        }
        assert_eq!(note(&ItemName::of("Item_A")), None);
    }

    #[test]
    fn six_songs_are_single_notes_and_six_beamed_pairs() {
        needs_names!();
        let beamed = songs().filter(|(_, s)| glyph(s) == Glyph::Beamed);
        let mut beamed: Vec<&ItemName> = beamed.map(|(_, s)| s).collect();
        let mut warps = WARPS.to_vec();
        beamed.sort();
        warps.sort();
        assert_eq!(beamed, warps);
        assert_eq!(glyph(item::MELODY_SARIA_SONG), Glyph::Single);
        assert_eq!(glyph(item::MELODY_FOREST_MINUET), Glyph::Beamed);
    }

    #[test]
    fn every_song_has_a_color() {
        for (_, song) in songs() {
            assert!(color(song).is_some(), "{song}");
        }
    }

    #[test]
    fn a_tint_is_its_songs_color_at_full_brightness() {
        let Some(romfs) = dev_dump() else { return };
        let host = romfs.read(&model_path(HOST)).unwrap();
        let glass = field::MT_HEART_PIECE_GLASS.get();
        let was = material_param(&host, glass, BASE_COLOR).unwrap();
        let red = tint(&host, [128, 0, 0]).unwrap();
        assert_eq!(
            material_param(&red, glass, BASE_COLOR).unwrap(),
            [1.0, 0.0, 0.0, was[3]]
        );
    }

    /// Each song's note: its glyph in the clear glass alone, its root
    /// resting as the medallion's, its glass in its color and reading its
    /// own maps.
    #[test]
    fn each_note_draws_its_glyph_in_its_color() {
        let Some(romfs) = dev_dump() else { return };
        let medal = skeleton(&romfs.read(&model_path(LIKE)).unwrap()).unwrap();
        let notes = models(&romfs).unwrap();
        assert_eq!(notes.len(), 12);
        for ((name, model), (_, song)) in notes.iter().zip(songs()) {
            assert_eq!(Some(name.clone()), note(song));
            let drawn = glyph(song).lods();
            let got = lods(model, GLASS).unwrap();
            assert_eq!(got.len(), drawn.len(), "{song}");
            for (g, d) in got.iter().zip(&drawn) {
                assert_eq!(g.indices, d.indices, "{song}");
            }
            for map in maps_of(model).unwrap() {
                assert!(map.contains(name), "{song} reads {map}");
            }
            for shape in EMPTIED {
                for lod in lods(model, shape).unwrap() {
                    assert_eq!(lod.indices, [0, 0, 0], "{song} {shape}");
                }
            }
            let own = skeleton(model).unwrap();
            let root = |s: &ounce_formats::Skeleton| s.parts[s.bone(ROOT).unwrap()].translate;
            assert_eq!(root(&own), root(&medal), "{song}");
            let shells = shapes_of(model).unwrap().len();
            assert_eq!(shells, 4, "{song}");
            let glass = field::MT_HEART_PIECE_GLASS.get();
            let [r, g, b, _] = material_param(model, glass, BASE_COLOR).unwrap();
            let want = color(song).unwrap().map(f32::from);
            assert_eq!(brightest([r, g, b]), brightest(want), "{song}");
        }
    }

    #[test]
    fn the_lenders_have_the_spins_parts() {
        let Some(romfs) = dev_dump() else { return };
        let spinner = ActorPack::load(&romfs, SPINNER).unwrap();
        let param = spinner.param().unwrap();
        for key in SPINS.iter() {
            assert!(actors::component(&param, key).is_some(), "{key}");
        }
        let menu = ActorPack::load(&romfs, MENU_HOST).unwrap();
        let param = menu.param().unwrap();
        let animation = actors::component(&param, ANIMATION).unwrap();
        let (_, data) = menu.find(&animation).unwrap();
        let text = String::from_utf8_lossy(data);
        assert!(text.contains(&**field::ITEM_COMMON_ANIMATION));
        // The menu's copy shows the medallion's own model.
        let model = actors::component(&param, MODEL).unwrap();
        assert!(model.contains(LIKE.get()), "{model}");
    }

    /// The borrowed poses move the medallion's bones by name: the heart
    /// piece has the same two.
    #[test]
    fn the_host_has_the_medallions_bones() {
        let Some(romfs) = dev_dump() else { return };
        let names = |n: &Name| {
            skeleton(&romfs.read(&model_path(n)).unwrap())
                .unwrap()
                .names
        };
        assert_eq!(names(HOST), names(LIKE));
    }

    #[test]
    fn a_songs_model_info_names_its_note() {
        let Some(romfs) = dev_dump() else { return };
        let (_, song) = songs().next().unwrap();
        let pack = ActorPack::load(&romfs, song).unwrap();
        let (_, info) = model_info(&pack).unwrap().unwrap();
        let doc = BymlDoc::parse(&info).unwrap();
        let fmdb = doc.root.as_map().unwrap().get(&**field::FMDB_NAME).cloned();
        assert_eq!(fmdb, Some(Byml::String(note(song).unwrap().into())));
    }
}
