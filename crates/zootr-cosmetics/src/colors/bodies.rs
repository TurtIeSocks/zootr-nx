//! The models the game draws for Link: the one each actor's pack names,
//! which a mod can point at a model of its own, and the textures a
//! palette lands on there by material. See
//! `superpowers/specs/2026-12-01-drawn-model-colors-design.md`.

use std::collections::BTreeMap;

use anyhow::{Result, ensure};
use ounce_formats::{ModelMaterial, materials, redraw, top_level};
use ounce_romfs::{ActorPack, ModBuilder, Romfs};

use super::files::{self, Tex};
use super::{
    Colors, Job, Palette, Write, jobs, marked, name, paint_jobs, palette, unvaried, write_painted,
};
use crate::copies::Shows;
use crate::known::{self, ActorName, Name, actor};
use crate::n;
use crate::textures;

/// Link's models an actor named otherwise draws, by the model's name: the
/// opening's child and Dark Link. Every other is drawn by its namesake.
const DRAWN_BY: [(Name, &ActorName); 2] = [
    (n!(0x3db0829a13ffe779), actor::PLAYER_CHILD_OP),
    (n!(0x73c6dd251ffc0224), actor::ENEMY_MIDDLE_BOSS_DARK_LINK),
];

/// The actor that draws Link's model `model`.
fn actor_of(model: &str) -> Option<String> {
    let stem = model.strip_prefix("Model/")?.split('.').next()?;
    let by = DRAWN_BY.iter().find(|(m, _)| m.0 == known::hash(stem));
    Some(by.map_or_else(|| stem.to_owned(), |(_, a)| a.to_string()))
}

/// Reads a romfs file: through the builder in a seed, so a mod's files
/// are seen, or through the layered romfs in a preview.
pub type Read<'a> = &'a dyn Fn(&str) -> Result<Vec<u8>>;

/// The model `actor` draws: the one its pack's ModelInfo names, or
/// `vanilla` when that can't be read or there's no such model.
pub fn model(read: Read, actor: &str, vanilla: &str) -> String {
    let named = || -> Result<String> {
        let pack = ActorPack::from_bytes(actor, read(&ounce_romfs::pack_file(actor))?)?;
        let shows = Shows::actor(&pack)?;
        ensure!(
            plain(&shows.project) && plain(&shows.fmdb),
            "{actor} names a model outside Model/"
        );
        let path = format!("Model/{}.{}.bfres.zs", shows.project, shows.fmdb);
        read(&path)?;
        Ok(path)
    };
    named().unwrap_or_else(|_| vanilla.to_owned())
}

/// Each of Link's models whose actor draws another model, by its vanilla
/// path. Empty without a mod that repoints one.
#[derive(Clone, Default)]
pub struct Bodies(BTreeMap<&'static str, String>);

impl Bodies {
    pub fn read(read: Read) -> Self {
        let swapped = files::link_models().into_iter().filter_map(|vanilla| {
            let drawn = model(read, &actor_of(vanilla)?, vanilla);
            (drawn != vanilla).then_some((vanilla, drawn))
        });
        Self(swapped.collect())
    }

    /// The model the game draws where Link's `model` was.
    pub fn drawn<'a>(&'a self, model: &'a str) -> &'a str {
        self.instead_of(model).unwrap_or(model)
    }

    /// The model the game draws in place of Link's `model`, when that's
    /// another.
    pub fn instead_of(&self, model: &str) -> Option<&str> {
        self.0.get(model).map(String::as_str)
    }

    /// `model`, then the model drawn in its place when that's another.
    pub fn with_drawn<'a>(&'a self, model: &'a str) -> impl Iterator<Item = &'a str> {
        std::iter::once(model).chain(self.instead_of(model))
    }

    /// Each vanilla model and the model drawn in its place.
    fn swapped(&self) -> impl Iterator<Item = (&'static str, &str)> {
        self.0.iter().map(|(v, d)| (*v, d.as_str()))
    }
}

/// A texture a write lands on by material: in a model drawn in place of
/// Link's, the one its material samples where Link's material of that
/// name samples the write's texture.
#[derive(Clone)]
pub struct Landing<'a> {
    pub palette: &'a Palette,
    pub write: &'a Write,
    pub model: String,
    pub texture: String,
}

impl PartialEq for Landing<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.write, other.write)
            && (&self.model, &self.texture) == (&other.model, &other.texture)
    }
}

/// Where each texture write of `palettes` lands by material in the
/// models `bodies` draws in place of Link's. Only palettes with a
/// [`files::MATERIAL_MARKS`] mark paint by material. A model that can't
/// be read lands nothing.
pub fn landings<'a>(
    read: Read,
    bodies: &Bodies,
    palettes: impl IntoIterator<Item = &'a Palette> + Clone,
) -> Vec<Landing<'a>> {
    let mut out = Vec::new();
    for (vanilla, drawn) in bodies.swapped() {
        let (Ok(link), Ok(theirs)) = (read_materials(read, vanilla), read_materials(read, drawn))
        else {
            continue;
        };
        for palette in palettes.clone().into_iter().filter(|p| mark(p).is_some()) {
            for write in palette.writes {
                for texture in lands(write, &link, &theirs) {
                    let landing = Landing {
                        palette,
                        write,
                        model: drawn.to_owned(),
                        texture,
                    };
                    if !out.contains(&landing) {
                        out.push(landing);
                    }
                }
            }
        }
    }
    out
}

fn read_materials(read: Read, model: &str) -> Result<Vec<ModelMaterial>> {
    materials(&read(model)?)
}

/// The textures `write` lands on in `theirs`: for each of Link's
/// materials that samples its texture (or a name the texture table gives
/// it), the texture of the same role their material of that name samples.
fn lands(write: &Write, link: &[ModelMaterial], theirs: &[ModelMaterial]) -> Vec<String> {
    let Some(texture) = write.texture().filter(|t| t.name.is_none()) else {
        return Vec::new();
    };
    let aliases = (texture.copy.iter()).flat_map(|c| c.aliases.iter().map(|(a, _)| *a));
    let names: Vec<&str> = std::iter::once(name(texture.path()))
        .chain(aliases)
        .collect();
    let mut out = Vec::new();
    for mine in link {
        let Some(sampled) = mine.textures.iter().find(|t| names.contains(&t.as_str())) else {
            continue;
        };
        let theirs = theirs.iter().find(|m| m.name == mine.name);
        let found = theirs.and_then(|m| m.textures.iter().find(|t| role(t) == role(sampled)));
        // A mod's name becomes a file path: only a plain file name lands.
        if let Some(found) = found.filter(|f| plain(f) && !out.contains(*f)) {
            out.push(found.clone());
        }
    }
    out
}

/// Whether a name a mod's file gives (a texture, a model) is a plain file
/// name, so the path made from it stays in its folder.
fn plain(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\\', '\0'])
}

/// A texture's role, its name's last part (`Alb`, `Gn0`, `Nrm`), with a
/// variant's number (`_Alb.01`) left off.
fn role(name: &str) -> &str {
    let (base, _) = unvaried(name);
    base.rsplit_once('_').map_or(base, |(_, role)| role)
}

/// The models a copy renames its texture in: its own, each model a mod
/// draws in place of one of them, and each a write lands on by material.
pub(super) struct Reach<'a> {
    bodies: &'a Bodies,
    landed: BTreeMap<String, Vec<String>>,
}

impl<'a> Reach<'a> {
    pub(super) fn new(bodies: &'a Bodies) -> Self {
        Self {
            bodies,
            landed: BTreeMap::new(),
        }
    }

    /// The models a copy of the texture named `alias` is renamed in, its
    /// own being `models`.
    pub(super) fn models<'b>(&'b self, alias: &str, models: &'b [&'b str]) -> Vec<&'b str> {
        let landed = self.landed.get(alias).into_iter().flatten();
        let all = (models.iter().flat_map(|m| self.bodies.with_drawn(m)))
            .chain(landed.map(String::as_str));
        let mut out: Vec<&str> = Vec::new();
        for model in all {
            if !out.contains(&model) {
                out.push(model);
            }
        }
        out
    }
}

/// A texture only writes by material land on: painted as a copy, renamed
/// in the models that sample it.
pub(super) struct Copied {
    texture: String,
    mark: u8,
    models: Vec<String>,
    jobs: Vec<Job<'static>>,
}

impl Copied {
    pub(super) fn path(&self) -> String {
        textures::path(&self.texture)
    }

    /// Its texture's file `data` in its color. Fails for one the build
    /// can't paint or name a copy of.
    pub(super) fn drawn(&self, data: &[u8]) -> Result<Vec<u8>> {
        let mut rgba = top_level(data)?.rgba;
        paint_jobs(&mut rgba, &self.jobs, false)?;
        marked(&self.texture, self.mark)?;
        redraw(data, &rgba, |_, _| false)
    }

    /// Writes `drawn` as its copy, renamed in its models.
    pub(super) fn write(&self, builder: &mut ModBuilder, drawn: &[u8]) -> Result<()> {
        let models = self.models.iter().map(String::as_str).collect();
        write_painted(
            builder,
            &self.path(),
            drawn,
            Some((self.mark, vec![(&self.texture, models)])),
        )
    }
}

/// The textures `colors`' palettes paint by name.
type ByFile = BTreeMap<&'static str, Vec<(&'static Tex, Vec<Job<'static>>)>>;

/// Each write of `colors` that lands by material ([`landings`]), on the
/// models [`Reach`] draws in place of Link's. On a texture some palette
/// paints by name, its job joins that painting, unless its palette's is
/// there already, and that texture's copy reaches the model too. On any
/// other, it's painted on a copy of its own, returned.
pub(super) fn land(
    read: Read,
    colors: &Colors,
    by_file: &mut ByFile,
    reach: &mut Reach,
) -> Result<Vec<Copied>> {
    let picked: Vec<&'static Palette> =
        colors.keys().map(|id| palette(id)).collect::<Result<_>>()?;
    let mut own: Vec<Copied> = Vec::new();
    for landing in landings(read, reach.bodies, picked) {
        let job = jobs(landing.palette, &colors[landing.palette.id])?.into_iter();
        let job = (job.into_iter())
            .find(|j| std::ptr::eq(j.write, landing.write))
            .expect("a landing is one of its palette's writes");
        let job = Job {
            by_material: true,
            ..job
        };
        let path = textures::path(&landing.texture);
        let by_name = |t: &Tex| {
            let mut aliases = t.copy.iter().flat_map(|c| c.aliases.iter());
            t.name.is_none() && (t.path() == path || aliases.any(|(a, _)| *a == landing.texture))
        };
        let named = (by_file.values_mut().flatten()).find(|(t, _)| by_name(t));
        if let Some((texture, painted)) = named {
            if !painted.iter().any(|j| std::ptr::eq(j.palette, job.palette)) {
                painted.push(job);
            }
            if texture.copy.is_some() {
                let models = reach.landed.entry(landing.texture).or_default();
                if !models.contains(&landing.model) {
                    models.push(landing.model);
                }
            }
            continue;
        }
        let Some(copied) = own.iter_mut().find(|c| c.texture == landing.texture) else {
            own.push(Copied {
                texture: landing.texture,
                mark: mark(landing.palette).expect("only a marked palette lands"),
                models: vec![landing.model],
                jobs: vec![job],
            });
            continue;
        };
        if !copied.models.contains(&landing.model) {
            copied.models.push(landing.model);
        }
        if !copied.jobs.iter().any(|j| std::ptr::eq(j.write, job.write)) {
            copied.jobs.push(job);
        }
    }
    Ok(own)
}

/// The textures `palette` lands on by material in the models the layered
/// `romfs` draws in place of Link's, each with its write and whether a
/// seed can redraw it: what the Model tab paints beside the palette's own.
pub fn landed(romfs: &Romfs, palette: &'static Palette) -> Vec<(String, &'static Write, bool)> {
    let read = |p: &str| romfs.read(p);
    let bodies = Bodies::read(&read);
    let landings = landings(&read, &bodies, [palette]).into_iter();
    let redraws = |texture: &str| {
        let rel = textures::path(texture);
        romfs.layer_of(&rel).is_none()
            || read(&rel).is_ok_and(|d| ounce_formats::format(&d).is_ok_and(ounce_formats::redraws))
    };
    landings
        .map(|l| (l.texture.clone(), l.write, redraws(&l.texture)))
        .collect()
}

/// The letter `palette`'s copies by material are marked with, if it
/// paints by material.
pub fn mark(palette: &Palette) -> Option<u8> {
    let mut marks = files::MATERIAL_MARKS.iter();
    marks.find(|(id, _)| *id == palette.id).map(|(_, m)| *m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::colors::{Picked, palette};
    use files::{CHILD, CHILD_HAIR, CLOTH_TILE, HAIR};

    fn material(name: &str, textures: &[&str]) -> ModelMaterial {
        ModelMaterial {
            name: name.into(),
            textures: textures.iter().map(|t| t.to_string()).collect(),
            params: vec![],
            see_through: false,
        }
    }

    /// The name child Link's models sample Link's hair by.
    fn child_hair() -> &'static str {
        HAIR.copy.as_ref().unwrap().aliases[0].0
    }

    #[test]
    fn only_a_plain_name_makes_a_path() {
        assert!(plain("FakeCloth_Alb.01"));
        for name in [
            "",
            "../FakeCloth_Alb",
            "Fake/FakeCloth_Alb",
            "Fake\\FakeCloth_Alb",
            ".FakeCloth_Alb",
        ] {
            assert!(!plain(name), "{name}");
        }
        let link = [material("Mt_FakeCloth", &[name(CLOTH_TILE.path())])];
        let theirs = [material("Mt_FakeCloth", &["../../FakeCloth_Alb"])];
        let writes = palette("kokiri-tunic").unwrap().writes.iter();
        assert!(
            writes
                .flat_map(|w| lands(w, &link, &theirs))
                .next()
                .is_none()
        );
    }

    #[test]
    fn a_role_is_a_names_last_part() {
        assert_eq!(role("FakeHair_Alb"), "Alb");
        assert_eq!(role("FakeCloth_Fake_Alb.01"), "Alb");
        assert_eq!(role("Fake_Hair_LUT_A_Gn0"), "Gn0");
    }

    /// Link's hair and cap cloth, as child Link's model samples them,
    /// against a mod's model sampling textures of its own in materials of
    /// the same names, in another order.
    #[test]
    fn a_write_lands_on_what_the_same_material_samples() {
        let link = [
            material(
                "Mt_FakeHairs",
                &[child_hair(), "FakeHairs_Nrm", name(CHILD_HAIR.path())],
            ),
            material("Mt_FakeCloth", &[name(CLOTH_TILE.path()), "FakeTile_Nrm"]),
            material("Mt_FakeSkin", &["FakeSkin_Alb"]),
        ];
        let theirs = [
            material("Mt_FakeCloth", &["FakeCloth_Nrm", "FakeCloth_Fake_Alb.01"]),
            material(
                "Mt_FakeHairs",
                &["FakeHair_Alb", "FakeHair_LUT_A_Gn0", "FakeHair_Nrm"],
            ),
            material("Mt_FakeSkirt", &["FakeSkirt_Alb"]),
        ];
        let lands_of = |id: &str| -> Vec<String> {
            let writes = palette(id).unwrap().writes.iter();
            writes.flat_map(|w| lands(w, &link, &theirs)).collect()
        };
        assert_eq!(lands_of("hair"), ["FakeHair_Alb", "FakeHair_LUT_A_Gn0"]);
        assert_eq!(lands_of("kokiri-tunic"), ["FakeCloth_Fake_Alb.01"]);
        // A material Link has none of is left alone, and so is a write
        // none of Link's materials samples.
        assert!(lands_of("goron-tunic").is_empty());
    }

    /// `actor`'s pack, its ModelInfo naming `model` (as both its project
    /// and its file), as a mod points an actor at a model of its own.
    fn pointed(romfs: &Romfs, actor: &str, model: &str) -> Vec<u8> {
        let pack = ActorPack::load(romfs, actor).unwrap();
        let info = crate::actors::path_of(&pack, crate::actors::MODEL).unwrap();
        let raw = crate::actors::raw(&pack, &info).unwrap();
        let mut doc = ounce_formats::BymlDoc::parse(&raw).unwrap();
        let ounce_formats::Byml::Map(map) = &mut doc.root else {
            panic!("a ModelInfo is a map")
        };
        for key in ["FmdbName", "ModelProjectName"] {
            map.insert(key.into(), ounce_formats::Byml::String(model.into()));
        }
        let mut writer = pack.writer();
        writer.add_file(&info, doc.to_binary());
        writer.to_binary()
    }

    const FAKE: &str = "Model/FakeHero_Child.FakeHero_Child.bfres.zs";

    /// Writes a mod pointing the child's actor at a model of its own,
    /// `data`, at [`FAKE`]: answers the pack's path.
    fn pointing(builder: &mut ModBuilder, romfs: &Romfs, data: &[u8]) -> String {
        let pack = ounce_romfs::pack_file(actor::PLAYER_CHILD);
        let pointed = pointed(romfs, actor::PLAYER_CHILD, "FakeHero_Child");
        builder.write(&pack, &pointed).unwrap();
        builder.add(FAKE, data, CHILD).unwrap();
        pack
    }

    /// A seed whose mod points the child's actor at a model of its own
    /// (`data`), painting a purple Kokiri Tunic and blue hair: the built
    /// mod's folder.
    fn seed_on(romfs: &Romfs, test: &str, data: &[u8]) -> scratch::Scratch {
        let dir = scratch::dir(test);
        let mut builder = ModBuilder::new(romfs, &dir).unwrap();
        let pack = pointing(&mut builder, romfs, data);
        let colors: Colors = [("kokiri-tunic", PURPLE), ("hair", [40, 90, 230])]
            .into_iter()
            .map(|(id, rgb)| (id.to_owned(), Picked::of(rgb)))
            .collect();
        super::super::write(&mut builder, &colors, &[pack, FAKE.to_owned()]).unwrap();
        builder.finish().unwrap();
        dir
    }

    const PURPLE: [u8; 3] = [150, 60, 200];

    fn names(data: &[u8], name: &str) -> bool {
        data.windows(name.len()).any(|w| w == name.as_bytes())
    }

    /// A Kokiri boy's model and the albedo his material of the name Link's
    /// cap cloth is sampled in samples: a model with materials of its own,
    /// one sharing a name with Link's.
    fn kokiri(romfs: &Romfs) -> (Vec<u8>, String) {
        let read = |p: &str| romfs.read(p);
        let path = model(&read, actor::NPC_KOKIRI_005_CHILD, "");
        let data = read(&path).unwrap();
        let tile = name(CLOTH_TILE.path());
        let link = materials(&romfs.read(CHILD).unwrap()).unwrap();
        let cloth = link
            .iter()
            .find(|m| m.textures.iter().any(|t| t == tile))
            .unwrap();
        let his = materials(&data).unwrap();
        let his = his.iter().find(|m| m.name == cloth.name).unwrap();
        let albedo = his.textures.iter().find(|t| role(t) == "Alb").unwrap();
        (data, albedo.clone())
    }

    /// A mod's model with materials of its own gets a marked copy of the
    /// cloth its material of Link's cap cloth's name samples, painted
    /// with the Kokiri Tunic, and names it; the boy's own model and cloth
    /// are left alone. His hair's material is named unlike Link's, so blue
    /// hair leaves the gradient it shares with Link's be.
    #[test]
    fn a_mods_model_is_painted_by_material() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (data, cloth) = kokiri(&romfs);
        let dir = seed_on(&romfs, "zootr-colors-mod-model", &data);
        let built = |p: &str| crate::game::read_built(&romfs, &dir, p);
        let written = |p: &str| dir.join("romfs").join(p).exists();
        let copy = marked(&cloth, b'K').unwrap();
        let model = built(FAKE);
        assert!(
            names(&model, &copy) && !names(&model, &cloth),
            "it names {copy}"
        );
        let painted = top_level(&built(&textures::path(&copy))).unwrap().rgba;
        let vanilla = romfs.read(&textures::path(&cloth)).unwrap();
        let vanilla = top_level(&vanilla).unwrap().rgba;
        assert_ne!(painted, vanilla, "{copy} is painted");
        let hue = super::super::paint::hsv(PURPLE).0;
        let near = (hue - 0.02, hue + 0.02);
        assert!(
            super::super::paint::mean(&painted, near).is_some(),
            "and purple"
        );
        assert!(!written(&textures::path(&cloth)), "the boys keep theirs");
        let gradient = name(files::ADULT_HAIR.path());
        assert!(names(&model, gradient), "his hair is left alone");
    }

    /// A copy's texture that can't be read stops the seed: only a paint it
    /// can't take is left out with a note.
    #[test]
    fn a_copy_that_cant_be_read_is_an_error() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (data, cloth) = kokiri(&romfs);
        let rel = textures::path(&cloth);
        let dir = scratch::dir("zootr-colors-damaged-copy");
        let damaged = dir.join("damaged");
        std::fs::create_dir_all(damaged.join("Tex")).unwrap();
        std::fs::write(damaged.join(&rel), b"not a frame").unwrap();
        let damaged = romfs.layered(vec![damaged]);
        let mut builder = ModBuilder::new(&damaged, &dir.join("mod")).unwrap();
        let pack = pointing(&mut builder, &romfs, &data);
        let colors: Colors = [("kokiri-tunic".to_owned(), Picked::of(PURPLE))].into();
        let written = super::super::write(&mut builder, &colors, &[pack, FAKE.to_owned()]);
        let error = format!("{:#}", written.unwrap_err());
        assert!(error.contains(&rel), "{error}");
    }

    /// A mod's model may name a texture neither it nor the game has: that
    /// one is left out with a note, and the seed builds.
    #[test]
    fn a_copy_of_a_texture_nobody_has_is_skipped() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (mut data, cloth) = kokiri(&romfs);
        let gone = format!("Fake{}", &cloth[4..]);
        for at in 0..data.len() - cloth.len() {
            if data[at..].starts_with(cloth.as_bytes()) {
                data[at..at + cloth.len()].copy_from_slice(gone.as_bytes());
            }
        }
        let dir = scratch::dir("zootr-colors-missing-copy");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let pack = pointing(&mut builder, &romfs, &data);
        let colors: Colors = [("kokiri-tunic".to_owned(), Picked::of(PURPLE))].into();
        let written = super::super::write(&mut builder, &colors, &[pack, FAKE.to_owned()]);
        let notes = written.unwrap();
        assert!(notes.iter().any(|n| n.contains(&gone)), "{notes:?}");
    }

    /// A mod may point the child's actor at a model the game has, which no
    /// mod's file replaces: it isn't held to Link's colors, and the seed
    /// builds with a note of what it couldn't take.
    #[test]
    fn a_seed_builds_with_link_drawn_as_one_of_the_games_people() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let boy = model(&|p| romfs.read(p), actor::NPC_KOKIRI_005_CHILD, "");
        let shown = boy.strip_prefix("Model/").unwrap();
        let shown = shown.split('.').next().unwrap();
        let dir = scratch::dir("zootr-colors-game-model");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let pack = ounce_romfs::pack_file(actor::PLAYER_CHILD);
        let pointed = pointed(&romfs, actor::PLAYER_CHILD, shown);
        builder.write(&pack, &pointed).unwrap();
        assert_eq!(model(&|p| builder.read(p), actor::PLAYER_CHILD, ""), boy);
        let colors: Colors = [("hair".to_owned(), Picked::of([40, 90, 230]))].into();
        let notes = super::super::write(&mut builder, &colors, &[pack]).unwrap();
        assert!(notes.iter().any(|n| n.contains(&boy)), "{notes:?}");
    }

    /// A mod's model that is Link's under another name: every copy his own
    /// model names is named there too.
    #[test]
    fn a_mods_copy_of_link_takes_his_copies() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = seed_on(&romfs, "zootr-colors-mod-link", &romfs.read(CHILD).unwrap());
        let model = crate::game::read_built(&romfs, &dir, FAKE);
        let link = crate::game::read_built(&romfs, &dir, CHILD);
        for (alias, texture) in [(name(CLOTH_TILE.path()), CLOTH_TILE), (child_hair(), HAIR)] {
            let to = marked(alias, texture.copy.unwrap().mark).unwrap();
            assert!(names(&link, &to) && names(&model, &to), "both name {to}");
            assert!(!names(&model, alias), "{alias} is renamed");
        }
    }

    /// The Model tab over a romfs with that mod on draws its model, and
    /// paints the cloth the Kokiri Tunic lands on there as a seed does.
    #[test]
    fn the_model_tab_draws_a_mods_model() {
        let Some(game) = crate::game::dev_dump() else {
            return;
        };
        let (data, cloth) = kokiri(&game);
        let dir = scratch::dir("zootr-colors-mod-tab");
        let mut builder = ModBuilder::new(&game, &dir).unwrap();
        pointing(&mut builder, &game, &data);
        builder.finish().unwrap();
        let romfs = game.layered(vec![dir.join("romfs")]);
        let id = "kokiri-tunic";
        let views = files::views(id);
        let view = views
            .iter()
            .position(|v| v.models().iter().any(|m| m == CHILD))
            .unwrap();
        let painted = |mesh: &[u8]| -> Vec<serde_json::Value> {
            let len = u32::from_le_bytes(mesh[..4].try_into().unwrap()) as usize;
            let heads: Vec<serde_json::Value> = serde_json::from_slice(&mesh[4..4 + len]).unwrap();
            let heads = heads.into_iter().filter(|h| h["albedo"] == *cloth);
            heads.map(|h| h["painted"].clone()).collect()
        };
        let (mesh, textures) = super::super::model::mesh(&romfs, id, view).unwrap();
        assert!(textures.contains(&cloth), "his cloth is drawn");
        let shown = painted(&mesh);
        assert!(
            !shown.is_empty() && shown.iter().all(|p| p == true),
            "and painted"
        );
        let (_, vanilla) = super::super::model::mesh(&game, id, view).unwrap();
        assert!(!vanilla.contains(&cloth), "Link's isn't his");

        let previews = super::super::preview::Previews::default();
        let dump = std::path::Path::new(crate::game::DEV_DUMP);
        previews.fetch(&romfs, dump, &textures).unwrap();
        let purple = Picked::of(PURPLE);
        let as_is = previews.albedo(&romfs, id, &cloth, None).unwrap();
        let shown = previews.albedo(&romfs, id, &cloth, Some(&purple)).unwrap();
        assert_ne!(shown, as_is, "the tab paints his cloth");
    }

    /// The game's own models: every one of Link's is drawn as named.
    #[test]
    fn every_actor_draws_its_vanilla_model() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let read = |p: &str| romfs.read(p);
        for vanilla in files::link_models() {
            let actor = actor_of(vanilla).unwrap();
            assert_eq!(model(&read, &actor, vanilla), vanilla, "{actor}");
        }
        assert!(Bodies::read(&read).0.is_empty());
    }

    /// A mod's pack pointing an actor at its own model, and at one that
    /// isn't there.
    #[test]
    fn a_pack_pointing_elsewhere_draws_that_model() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let child = actor::PLAYER_CHILD.to_string();
        let pack = ounce_romfs::pack_file(&child);
        let reads = |model: &str| {
            let files = BTreeMap::from([
                (pack.clone(), pointed(&romfs, &child, model)),
                (FAKE.to_owned(), romfs.read(CHILD).unwrap()),
            ]);
            let romfs = romfs.clone();
            move |p: &str| match files.get(p) {
                Some(data) => Ok(data.clone()),
                None => romfs.read(p),
            }
        };
        let read = reads("FakeHero_Child");
        assert_eq!(model(&read, &child, CHILD), FAKE);
        let bodies = Bodies::read(&read);
        assert_eq!(bodies.drawn(CHILD), FAKE);
        assert_eq!(bodies.with_drawn(CHILD).collect::<Vec<_>>(), [CHILD, FAKE]);
        assert_eq!(bodies.drawn(files::ADULT), files::ADULT);
        let read = reads("FakeMissing");
        assert_eq!(model(&read, &child, CHILD), CHILD);
    }
}
