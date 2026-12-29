//! What a statue is: an actor of its own for each person, copied from the
//! frozen Zora, who only stands there. It has the person's model with every
//! color grayed and a stone texture over it, their usual pose held still,
//! and their own solid shape, unless they float.

use std::collections::BTreeSet;

use anyhow::{Context, Result};
use ounce_formats::asb::{self, Asb};
use ounce_formats::{Byml, BymlDoc, BymlMap, Fields, Paint, materials, paint};
use ounce_romfs::{ActorPack, ModBuilder, Romfs, actor_path, pack_file, pack_path};

use super::foes::{FLYING, HANGING};
use super::{PARTNERS, Person, schedule};
use crate::actors::{
    self, ANIMATION, ANIMATIONS, ARCHIVE, COMPONENTS, MODEL, PHYSICS, Tables, lend, reference,
    resolved, write_clone,
};
use crate::copies::pointed;
use crate::foes::soul_of;
use crate::hunt::piece;
use crate::known::ours::name;
use crate::known::{ActorName, ItemName, Name, actor, field, texture};
use crate::paths::{anim_file, model_file};
use crate::settings::Setting;

/// Poses to hold when a person's schedule names none their graph has. The
/// first is Dark Link's, whose `Wait` is Link's: it reads what Link holds and
/// does, and a statue does neither, so it stood arms out (live, 2026-12-27).
const IDLE: [&Name; 4] = [
    field::DARK_WAIT,
    field::ACT_NORMAL_WAIT,
    field::WAIT,
    field::GROUND_WAIT,
];

/// The clips that hop the Kokiri keeper up onto his counter, and a frame
/// that has him up there in each: on their first he's on the floor behind
/// it, out of sight.
const HOPS_UP: ([&Name; 2], f32) = (
    [field::ACT_SALESPERSON_KOKIRI, field::ACT_SALESPERSON_RANDOM],
    200.0,
);

/// Who floats where they'd be: adult Ruto, over a flooded shaft. Her statue
/// goes without a body, since one with a body sinks out of sight (live,
/// 2026-12-26).
const AFLOAT: &ActorName = actor::NPC_ZORA_RUTO_ADULT_001;

/// Whether `actor`'s statue has no body: one in the air, on a wall or in
/// water would fall, and a second on its holder's spot would push both apart.
fn bodiless(actor: &str) -> bool {
    let held = PARTNERS.iter().map(|(_, p)| p);
    let mut aloft = FLYING.iter().chain(&HANGING).chain(held);
    actor == AFLOAT.get() || aloft.any(|a| a.get() == actor)
}

/// The sampler of the map that says how thin a skin is.
const THICKNESS: &str = "_th0";

/// The samplers of the maps that glow by themselves: a Zora's skin or a
/// jewel, and the Flare Dancer's body.
const GLOW: [&str; 2] = ["_ec0", "_em0"];

/// The sampler of the map that says what is metal: no color shows on it, a
/// soldier's armor's or an Iron Knuckle's, and stone is none.
const METAL: &str = "_mt0";

/// The sampler of the map that gives a surface its dents and folds.
const RELIEF: &str = "_n0";

/// Whose own look is stone or metal already: under a colored light a gray
/// one looks alive (live, 2026-12-26), so theirs is flat, and as many times
/// as bright.
const PALE: [&ItemName; 4] = [
    name::SOUL_ARMOS,
    name::SOUL_ANUBIS,
    name::SOUL_BEAMOS,
    name::SOUL_IRON_KNUCKLE,
];
const BRIGHT: f32 = 1.7;

/// The model that draws black whatever its textures and colors are, and the
/// one its statue wears instead: the same body in plain light (live,
/// 2026-12-27).
const DARK: (&Name, &ActorName) = (field::PLAYER_ADULT_DARK, actor::PLAYER_ADULT);

/// Who waits on a chair. Standing, their statue is inside it, so it holds
/// the first frame of getting up.
const SEATED: &ActorName = actor::ENEMY_MIDDLE_BOSS_IRON_KNUCKLE_NABOORU;

/// The statue of `person`, `solid` or one Link walks through.
pub(super) fn statue(person: &str, solid: bool) -> String {
    let body = if solid { "" } else { "_Bodiless" };
    format!("{person}_RandoStatue{body}")
}

/// Write the statue of each of `people` who has one.
pub fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    people: &[Person],
) -> Result<()> {
    let stones = people.iter().filter(|p| !p.spots.is_empty());
    let names: BTreeSet<(&str, bool)> = stones
        .flat_map(|p| {
            let partner = p.partner().map(|a| (a.get(), true));
            [Some((p.actor.as_str(), p.solid)), partner]
        })
        .flatten()
        .collect();
    if names.is_empty() {
        return Ok(());
    }
    let frozen = ActorPack::load(romfs, actor::NPC_ZORA_004_FROZEN.get())?;
    if people.iter().any(|p| p.mark.is_some()) {
        piece(romfs, builder, tables, &frozen)?;
    }
    for (name, solid) in names {
        let person = ActorPack::load(romfs, name)?;
        (Statue::new(romfs, &frozen, &person, name, solid))
            .and_then(|s| s.write(builder, tables))
            .with_context(|| format!("{name}'s statue"))?;
    }
    Ok(())
}

/// The Triforce piece over a statue: the frozen Zora with the hunt's piece
/// for a model, no body and nothing to play.
pub(super) const PIECE: &str = "Obj_RandoMark";

/// Write [`PIECE`].
fn piece(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    frozen: &ActorPack,
) -> Result<()> {
    let model = piece::write_model(romfs, builder)?;
    let [mut actor, info] = pointed(frozen, PIECE, &model)?;
    let mut param = frozen.param()?;
    let mut parts = param[COMPONENTS].as_map()?.clone();
    for part in [PHYSICS, field::AS_REF, field::AS_INFO_REF, ANIMATION] {
        parts.remove(part.get());
    }
    parts.insert(MODEL.get().into(), reference(&info.path));
    param.insert(COMPONENTS.into(), Byml::Map(parts));
    actor.doc = actors::doc(param, &actor.doc);
    actor.like = fullest(frozen)?;
    write_clone(builder, frozen, PIECE, [actor, info])?;
    let zora = actor::NPC_ZORA_004_FROZEN.get();
    tables.copy(PIECE, zora)?;
    tables.point_at(PIECE, &model, &model)
}

/// The biggest of `pack`'s actor params: the one with most of its parts.
pub(super) fn fullest(pack: &ActorPack) -> Result<String> {
    let size = |f: &String| pack.raw(f).map_or(0, <[u8]>::len);
    let files = pack.files().into_iter();
    let full = files.filter(|f| f.starts_with("Actor/")).max_by_key(size);
    full.context("no actor param")
}

/// What a statue holds: a state of its graph, and a frame of it if not the
/// first.
struct Pose {
    state: String,
    frame: Option<f32>,
}

struct Statue<'a> {
    romfs: &'a Romfs,
    frozen: &'a ActorPack,
    person: &'a ActorPack,
    of: &'a str,
    solid: bool,
    name: String,
    /// The person's components.
    refs: BymlMap,
}

impl<'a> Statue<'a> {
    fn new(
        romfs: &'a Romfs,
        frozen: &'a ActorPack,
        person: &'a ActorPack,
        of: &'a str,
        solid: bool,
    ) -> Result<Self> {
        Ok(Self {
            romfs,
            frozen,
            person,
            of,
            solid: solid && !bodiless(of),
            name: statue(of, solid),
            refs: person.param()?[COMPONENTS].as_map()?.clone(),
        })
    }

    /// The path of the person's component `key`.
    fn at(&self, key: &Name) -> Result<String> {
        let path = self.refs.text(key).with_context(|| format!("no {key}"))?;
        Ok(pack_path(path))
    }

    fn write(&self, builder: &mut ModBuilder, tables: &mut Tables) -> Result<()> {
        let info_at = self.at(MODEL)?;
        let mut info = resolved(self.person, &info_at)?;
        undarken(&mut info)?;
        let look = self.stone(builder, &info)?;
        look.wear(&mut info)?;
        let anim_at = self.at(ANIMATION)?;
        let mut animation = resolved(self.person, &anim_at)?;
        look.carry(&mut animation)?;
        let graph = self.at(field::AS_REF)?;
        let pose = self.pose(&graph)?;
        let held = self.hold(builder, &graph, pose.frame)?;
        let play = [(field::AUTO_PLAY_AS_NAME.get().into(), text(pose.state))];
        let play = BymlMap::from_iter(play);
        let play_at = actors::path_of(self.frozen, field::AS_INFO_REF)?;

        let mut writer = self.frozen.writer();
        let mut param = self.frozen.param()?;
        let mut own = param[COMPONENTS].as_map()?.clone();
        for (key, pack, like, doc) in [
            (MODEL, self.person, info_at, info),
            (ANIMATION, self.person, anim_at, animation),
            (field::AS_INFO_REF, self.frozen, play_at, play),
        ] {
            let path = actors::renamed(&like, &self.name);
            let raw = actors::bytes(pack, &like)?;
            let bytes = actors::doc(doc, &BymlDoc::parse(raw)?).to_binary();
            builder.add_scaled_entry(&path, &like, raw.len(), bytes.len())?;
            writer.add_file(path.clone(), bytes);
            own.insert(key.get().into(), reference(&path));
        }
        own.insert(field::AS_REF.get().into(), reference(&held));
        // Not their effects or sounds: the windmill man's notes play with his
        // pose, even held.
        if self.refs.contains_key(&**field::NPC_INFO_PARAM) {
            lend(&mut writer, &mut own, field::NPC_INFO_PARAM, self.person)?;
        }
        if !self.solid {
            own.remove(&**PHYSICS);
        } else if let Some(physics) = self.refs.get(&**PHYSICS) {
            let solid = |f: &String| f.starts_with("Phive/") || f.contains("/Physics/");
            for file in self.person.files().into_iter().filter(solid) {
                writer.add_file(file.clone(), actors::raw(self.person, &file)?);
            }
            own.insert(PHYSICS.get().into(), physics.clone());
        }

        param.insert(COMPONENTS.into(), Byml::Map(own));
        let like = actor_path(actor::NPC_ZORA_004_FROZEN.get());
        let like = BymlDoc::parse(actors::bytes(self.frozen, &like)?)?;
        let bytes = actors::doc(param, &like).to_binary();
        // It holds every part itself, where the person's own file inherits
        // most. Sized like that one the game runs out of room for the parts
        // and crashes, so it's sized like the file they come from.
        let full = fullest(self.person)?;
        builder.add_entry(&actor_path(&self.name), &full, bytes.len(), bytes.len())?;
        writer.add_file(actor_path(&self.name), bytes);
        let pack = writer.to_binary();
        builder.add(&pack_file(&self.name), &pack, &pack_file(self.of))?;

        tables.copy(&self.name, self.of)?;
        let mut rows = Ok(());
        tables.edit(&self.name, |actor, game| {
            rows = (undarken(actor))
                .and_then(|()| look.carry(actor))
                .and_then(|()| look.wear(game));
            let color = text(look.color.as_str());
            actor.insert(field::MODEL_VARIATION_FMAB_NAME.get().into(), color);
            actor.remove(&**field::MODEL_VARIATION_FMAB_FRAME);
            actor.remove(&**field::ACTOR_NAME);
        })?;
        rows
    }

    /// Their model's stone look, written once for everyone who shares it.
    fn stone(&self, builder: &mut ModBuilder, info: &BymlMap) -> Result<Look> {
        let look = Look::of(info.text(field::FMDB_NAME).context("no fmdb")?);
        look.write(builder, || {
            let pale = soul_of(self.of).is_some_and(|s| PALE.contains(&s.actor));
            let pale = pale || self.of == SEATED.get();
            stone(&model(self.romfs, info)?, pale)
        })?;
        Ok(look)
    }

    /// The state their schedule has them take where they stand, or a small
    /// enemy's from the Hall of Fallen Foes, if their graph has it. Else a
    /// plain idle.
    fn pose(&self, graph: &str) -> Result<Pose> {
        let graph = self.romfs.read(&format!("{graph}.zs"))?;
        let graph = Asb::parse(&graph)?;
        let states = graph.states()?;
        if let Some(figure) = self.figure()?.filter(|f| states.contains(&&*f.state)) {
            return Ok(figure);
        }
        let mut names = Vec::new();
        let at = schedule(self.of);
        if self.romfs.has(&at) {
            let doc = BymlDoc::parse(&self.romfs.read(&at)?)?;
            let list = (doc.root.look(field::DEFAULT_SCHEDULE))
                .and_then(|s| s.look(field::ACTION_SCHEDULE)?.as_array().ok());
            let first = list.and_then(|l| l.first()?.look(field::SETTING)?.look(field::ARRIVAL_AS));
            if let Some(name) = first {
                names.push(name.as_string()?.to_string());
            }
        }
        if self.of == SEATED.get() {
            names.push(field::STAND_UP.get().to_owned());
        }
        names.extend(IDLE.map(|n| n.get().to_owned()));
        let found = names.iter().find(|n| states.contains(&n.as_str()));
        let state = found.with_context(|| format!("none of {names:?} in the graph"))?;
        Ok(Pose {
            state: state.clone(),
            frame: None,
        })
    }

    /// How the game's own Hall of Fallen Foes poses a small enemy: its kind's
    /// figure, or the one its soul shows. A wait of theirs is no pose: a
    /// Leever's is underground, and an Octorok's under water.
    fn figure(&self) -> Result<Option<Pose>> {
        let soul = soul_of(self.of).filter(|s| s.setting == Setting::EnemySoulsSmall);
        let Some(soul) = soul else {
            return Ok(None);
        };
        for kind in [self.of, soul.shown.get()] {
            let name = format!("{kind}_Dictionary");
            if !self.romfs.has(&pack_file(&name)) {
                continue;
            }
            let pack = ActorPack::load(self.romfs, &name)?;
            let says = actors::in_table(&pack, field::ENEMY_DICTIONARY_PARAM)?;
            let state = says.text(field::AS_NAME).unwrap_or(field::WAIT.get());
            let frame = says.get(field::FRAME_VALUE.get());
            return Ok(Some(Pose {
                state: state.to_string(),
                frame: Some(frame.map_or(Ok(0.0), Byml::as_float)?),
            }));
        }
        Ok(None)
    }

    /// Their animation `graph` with every clip held on `frame`. With none,
    /// on its first, or on the one [`HOPS_UP`] gives.
    fn hold(&self, builder: &mut ModBuilder, graph: &str, frame: Option<f32>) -> Result<String> {
        // Several kinds share a graph, each posed on a frame of its own.
        let held = match frame {
            Some(_) => format!("AS/Rando_Held_{}.asb", self.of),
            None => graph.replace("AS/", "AS/Rando_Held_"),
        };
        let [from, to] = [graph, &held].map(|g| format!("{g}.zs"));
        if builder.has(&to) {
            return Ok(held);
        }
        let mut bytes = self.romfs.read(&from)?;
        let size = bytes.len();
        let (hops, up) = HOPS_UP;
        let hop = |clip: &str| hops.iter().any(|h| clip.contains(h.get())).then_some(up);
        let on = |clip: &str| frame.or_else(|| hop(clip));
        let added = asb::hold(&mut bytes, on)?;
        builder.add_sized(&to, &bytes, &from, size)?;
        let room = builder.entry(&to).context("no size entry")?;
        builder.raise(&to, room + added * asb::NODE_COST)?;
        let events = |g: &str| {
            let stem = g.trim_start_matches("AS/").trim_end_matches(".asb");
            format!("AnimationEvent/AsNode/{stem}.baev.zs")
        };
        if self.romfs.has(&events(graph)) {
            let bytes = self.romfs.read(&events(graph))?;
            builder.add(&events(&held), &bytes, &events(graph))?;
        }
        Ok(held)
    }
}

/// The file of the model `info` names.
pub(super) fn model(romfs: &Romfs, info: &BymlMap) -> Result<Vec<u8>> {
    let project = info.text(ARCHIVE).context("no project")?;
    let fmdb = info.text(field::FMDB_NAME).context("no fmdb")?;
    romfs.read(&model_file(project, fmdb))
}

/// A color animation of ours for one model, like the one that turns it to
/// stone.
pub(super) struct Look {
    /// The archive that holds it.
    pub name: String,
    pub color: String,
}

impl Look {
    fn of(fmdb: &str) -> Self {
        let name = format!("Rando_Stone_{fmdb}");
        Self {
            color: format!("{name}_Color"),
            name,
        }
    }

    /// Write its archive, unless someone who shares it has.
    pub fn write(
        &self,
        builder: &mut ModBuilder,
        paints: impl FnOnce() -> Result<Vec<Paint>>,
    ) -> Result<()> {
        let file = anim_file(&self.name);
        if builder.has(&file) {
            return Ok(());
        }
        let bytes = paint(&format!("{}.anim", self.name), &self.color, &paints()?)?;
        let like = anim_file(field::CMN_TEX_CHARA_NPC_KOKIRI_WC_001);
        builder.add(&file, &bytes, &like)
    }

    /// Its line in the list of what a model plays from the start.
    pub fn played(&self) -> Byml {
        let Self { name, color } = self;
        let [chara, npc] = [field::CMN_TEX_CHARA, field::CMN_TEX_CHARA_NPC];
        let fmab = format!("Work/Model/CmnTex/{chara}/{npc}/{name}/output/{color}.fmab");
        let own = [
            (field::FMAB, text(fmab)),
            (field::FRAME, Byml::I32(0)),
            (field::IS_PLAY, Byml::Bool(true)),
        ];
        Byml::from_iter(own.map(|(k, v)| (k.get(), v)))
    }

    /// Play it over `model` in place of the colors it would.
    fn wear(&self, model: &mut BymlMap) -> Result<()> {
        let mut anims = vec![self.played()];
        let key = field::MODEL_VARIATION_ANIMS.get();
        if let Some(vanilla) = model.get(key) {
            let color = |a: &&Byml| {
                let file = a.look(field::FMAB).and_then(|f| f.as_string().ok());
                file.is_some_and(|f| f.ends_with(".fmab"))
            };
            anims.extend(vanilla.as_array()?.iter().filter(|a| !color(a)).cloned());
        }
        model.insert(key.into(), Byml::Array(anims));
        Ok(())
    }

    /// Add its archive to those `list` loads.
    pub fn carry(&self, list: &mut BymlMap) -> Result<()> {
        let archives = list.get_mut(&**ANIMATIONS).context("no archives")?;
        let own = [(ARCHIVE.get(), text(self.name.as_str()))];
        archives.as_mut_array()?.push(Byml::from_iter(own));
        Ok(())
    }
}

/// Have `doc`, which names its model, name the plain one if it's [`DARK`].
fn undarken(doc: &mut BymlMap) -> Result<()> {
    let (dark, plain) = DARK;
    if doc.text(field::FMDB_NAME).context("no fmdb")? == dark.get() {
        for key in [field::FMDB_NAME.get(), ARCHIVE.get()] {
            doc.insert(key.into(), text(plain.get()));
        }
    }
    Ok(())
}

/// What turns each material of `model` to stone, a [`PALE`] one's or the
/// usual. Its see-through ones keep their textures.
pub(super) fn stone(model: &[u8], pale: bool) -> Result<Vec<Paint>> {
    let mut out: Vec<Paint> = Vec::new();
    for m in materials(model)? {
        if out.iter().any(|p| p.material == m.name) {
            continue;
        }
        let over = |(sampler, texture): (&String, &String)| {
            let n = sampler.strip_prefix("_a").map(str::parse::<u8>);
            // Skin also reads the red light takes on through it.
            let skin = texture.ends_with("_Slt");
            let key = sampler.as_str();
            let stone = match key == METAL || GLOW.contains(&key) {
                true => texture::LAND_DREAM_ENEMY_BLACK_FADE_A_01_BLACK_FADE_ALB,
                false if skin || matches!(n, Some(Ok(_))) => {
                    texture::FOREST_TEMPLE_STONE_PILLAR_A_HEAD_ALB
                }
                false if pale && key == RELIEF => {
                    texture::DUMMY_FLAT_NORMAL_CMN_TEX_CHARA_DETAIL_MAP_NRM
                }
                false => return None,
            };
            (!m.see_through).then(|| (sampler.clone(), stone.get().to_owned()))
        };
        let samplers = m.samplers.iter().zip(&m.textures);
        let textures: Vec<_> = samplers.filter_map(over).collect();
        // The first four are the material's own colors. With a thickness map
        // the first is the light that shines through (red in a person, blue
        // in a Zora), and grayed it left a Zora looking like glass.
        let thin = m.samplers.iter().any(|s| s == THICKNESS);
        let params: Vec<_> = (m.params.iter().take(4).enumerate())
            .map(|(i, &(hash, old))| match thin && i == 0 {
                true => (hash, old, [0.0, 0.0, 0.0, old[3]]),
                false => (hash, old, gray(old, if pale { BRIGHT } else { 1.0 })),
            })
            .filter(|(_, old, new)| old != new)
            .map(|(hash, _, new)| (hash, new))
            .collect();
        if !(textures.is_empty() && params.is_empty()) {
            out.push(Paint {
                material: m.name,
                textures,
                params,
            });
        }
    }
    Ok(out)
}

/// A color `times` as bright, with no hue.
fn gray([r, g, b, a]: [f32; 4], times: f32) -> [f32; 4] {
    let l = (0.299 * r + 0.587 * g + 0.114 * b) * times;
    [l, l, l, a]
}

fn text(s: impl Into<String>) -> Byml {
    let s: String = s.into();
    Byml::String(s.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::statues::foes::AWAY;

    /// Neither the light through a skin, a model's own glow nor its metal is
    /// left.
    #[test]
    fn stone_has_no_light_or_metal() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let zora = field::NPC_ZORA_ZN_001.get();
        let dancer = actor::ENEMY_MIDDLE_BOSS_FLARE_DANCER.get();
        let dark_link = field::PLAYER_ADULT_DARK.get();
        let mut seen = BTreeSet::new();
        for name in [zora, dancer, dark_link] {
            let model = romfs.read(&model_file(name, name)).unwrap();
            let paints = stone(&model, false).unwrap();
            for m in materials(&model).unwrap() {
                let paint = || paints.iter().find(|p| p.material == m.name).unwrap();
                if m.see_through {
                    continue;
                }
                let dark = |s: &&String| *s == METAL || GLOW.contains(&s.as_str());
                for map in m.samplers.iter().filter(dark) {
                    let over = paint().textures.iter().find(|t| t.0 == *map);
                    assert!(over.unwrap().1.contains("BlackFade"), "{}", m.name);
                    seen.insert(map.clone());
                }
                if m.samplers.iter().any(|s| s == THICKNESS) {
                    let (hash, [.., a]) = m.params[0];
                    let dark = (hash, [0.0, 0.0, 0.0, a]);
                    assert!(paint().params.contains(&dark), "{}", m.name);
                }
            }
        }
        assert_eq!(
            seen.len(),
            GLOW.len() + 1,
            "a map no model here has: {seen:?}"
        );
    }

    /// What he has on plain Link's model stays in place: they have the same
    /// bones, and each material of his is there too.
    #[test]
    fn plain_link_can_stand_in_for_dark_link() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let [dark, plain] = [DARK.0, DARK.1].map(|n| {
            let model = romfs.read(&model_file(n, n)).unwrap();
            let named = materials(&model).unwrap().into_iter().map(|m| m.name);
            named.collect::<BTreeSet<_>>()
        });
        assert!(!dark.is_empty() && dark.is_subset(&plain));
    }

    /// Each of `kinds` has the parts and the pose a statue copies. Tests run
    /// side by side, so each writes to a folder `at` of its own.
    fn turn_to_stone(at: &str, kinds: impl Iterator<Item = &'static ActorName>) {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let frozen = ActorPack::load(&romfs, actor::NPC_ZORA_004_FROZEN.get()).unwrap();
        let dir = scratch::dir(at);
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        for kind in kinds {
            let pack = ActorPack::load(&romfs, kind.get()).unwrap();
            Statue::new(&romfs, &frozen, &pack, kind.get(), true)
                .and_then(|s| s.write(&mut builder, &mut tables))
                .unwrap_or_else(|e| panic!("{kind}: {e:#}"));
        }
    }

    /// The enemies with a statue: the small ones, or the rest.
    fn foes(small: bool) -> impl Iterator<Item = &'static ActorName> {
        let of = move |k: &&ActorName| {
            let soul = soul_of(k.get()).unwrap();
            (soul.setting == Setting::EnemySoulsSmall) == small
        };
        let kinds = crate::foes::FOES.iter().flat_map(|f| f.kinds).copied();
        kinds.filter(|k| !AWAY.contains(k)).filter(of)
    }

    #[test]
    fn every_small_enemy_turns_to_stone() {
        turn_to_stone("zootr-stone-small", foes(true));
    }

    #[test]
    fn every_bigger_enemy_and_partner_turns_to_stone() {
        let of_people = [
            actor::ENEMY_MIDDLE_BOSS_IRON_KNUCKLE_NABOORU,
            actor::ENEMY_SKULL_KID,
        ];
        let held = PARTNERS.iter().map(|(_, p)| *p);
        turn_to_stone("zootr-stone-big", foes(false).chain(of_people).chain(held));
    }
}
