//! Stand-ins: new actors built from a template's pack that show and give
//! another item. A shop slot's sells it at a price, a pickup's gives it
//! where Link finds it, and a gift's display prop shows one and gives
//! nothing.

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlDoc, BymlMap, Fields};
use ounce_romfs::{ActorPack, ModBuilder, pack_file, pack_path};

use crate::actors::{
    ANIMATION, ANIMATIONS, ARCHIVE, BUYING, COMPONENTS, COUNT_CHECK, FALLS, MODEL, NO_RESPAWN,
    PARENT, PHYSICS, POUCH, POUCH_ACTOR, PRICE, PUT_IN_POUCH, RESPAWN, TABLE, Tables, actor_path,
    bytes, component, component_path, components, doc, float, lend, param_path, path_of,
    pouch_actor, raw, reference, renamed, resolved, work,
};
use crate::heights::{self, Role, UPRIGHT};
use crate::known::{ItemName, Name, field};
use crate::notes;

pub mod chain;
pub mod fit;
pub mod touch;

pub use fit::fit;
pub use fit::{given_pose, lean_pose, pose};
pub use fit::{placed_rise, seat};

const NAME: &Name = field::ACTOR_NAME_REF;
/// A shelf stand-in's animations: the spin the goods play when selected,
/// then a pose on the root bones every item model has ([`pose`]).
/// The token's turns nothing, for an item with no pose of its own: the
/// medallions and the songs, which the bombs' shop pose lifted well above
/// their spot. A third archive crashed the game as the shop loaded.
pub(crate) const SPIN: &Name = field::ITEM_COMMON_ANIMATION;
pub const TOKEN_POSE: &Name = field::OBJ_TOKEN_GOLD_ANIMATION;
const CATEGORY: &str = "Category";
const CONTROLLER_SET: &Name = field::CONTROLLER_SET_PATH;
const SHAPES: &Name = field::SHAPE_NAME_PATH_ARY;
pub const SHAPE_NAME: &str = "Name";
pub const SHAPE_FILE: &Name = field::FILE_PATH;
/// The shapes an actor's body rests on, as against its sensors'.
const BODY: &str = "Body";
/// How the shape a hook and the Boomerang hit starts its name.
const TARGET: &str = "Tgt";
/// How far a target may sit off its model and stay as it is, in metres.
const NEAR: f32 = 0.05;
/// Shape members that aren't points, and stay when the shape is lowered.
const UNMOVED: [&str; 2] = ["Axis", "Tensor"];
/// An effect or sound link: the component naming its user, and the
/// `ActorInfo` field naming the same user.
type Link = (&'static Name, &'static Name);
/// Effects a pickup shows idle: the Fire Arrow's flames, the token's gold
/// outline.
const EFFECTS: Link = (field::E_LINK_REF, field::E_LINK_USER_NAME);
/// Sounds a pickup plays: the Fire Arrow's crackle, a drop's landing.
const SOUNDS: Link = (field::S_LINK_REF, field::S_LINK_USER_NAME);
const SPHERE: &str = "Sphere";
const CAPSULE: &str = "Capsule";
const CENTRE: &str = "Center";
const RADIUS: &str = "Radius";

/// Closer than this, in metres, a body stays where it is.
const LEVEL: f32 = 1e-4;

/// One new actor.
pub struct StandIn<'a> {
    pub name: &'a str,
    /// The pack it's built on: the shelf goods, or a pickup.
    pub template: ActorPack,
    /// The seed's item's pack.
    pub item: ActorPack,
    /// The effects it shows idle in place of the item's.
    pub glint: Option<Glint>,
    /// What a shop sells it for. Without one it keeps the item's own table.
    pub price: Option<i32>,
    /// Where it stands, which sets how high it shows.
    pub stand: Stand,
    /// Whether it only shows the item: no pouch content of its own, and no
    /// take to catch it by. A gift's display prop, which the quest hands
    /// the item over itself, is one of these (the potion shop's).
    pub display: bool,
}

/// Effects of a mod's own: the effect user that has them, and the pickup
/// that user was copied from.
pub struct Glint {
    pub user: &'static str,
    pub like: ActorPack,
}

/// Where a stand-in stands. Its item reaches down to where the goods the
/// game put there reached ([`heights`]).
pub enum Stand {
    /// A shop slot, its goods the template: the slot placement's turn
    /// (Euler X, Y, Z), the room up to the shelf above, if one is, and its
    /// plank ([`heights::plank`]).
    Shelf {
        turn: [f32; 3],
        gap: Option<f32>,
        plank: Option<f32>,
    },
    /// Placed where this actor stood, or on the floor at its placement
    /// without one (a boulder's seat: the rock reaches into the ground).
    Placed(Option<ActorPack>),
    /// A display prop at the shelf's scale, posed as on the ground, standing
    /// where `goods` stood, its lowest point at the goods'.
    ShelfAt(ActorPack),
    /// Falling or hovering, so its body sets its height.
    Body,
}

/// What a holder writes on a stand-in's placement: how far it rises, and
/// on a shelf the turn it leans by, its middle from its origin, where the
/// shop cursor goes (`shops::cursors`), and the even scale it
/// takes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Placed {
    pub rise: f32,
    pub rotate: Option<[f32; 3]>,
    pub middle: Option<[f32; 3]>,
    pub scale: Option<f32>,
}

impl Placed {
    /// Its placement fields, `HASH.PATH=VALUE`, on placement `hash`.
    pub fn fields(&self, hash: u64) -> Vec<String> {
        let mut out = Vec::new();
        if self.rise != 0.0 {
            out.push(format!(
                "{hash}.{}.1+={}",
                crate::checks::TRANSLATE,
                self.rise
            ));
        }
        if let Some(rotate) = self.rotate {
            out.extend(
                (0..3).map(|i| format!("{hash}.{}.{i}={}", crate::checks::ROTATE, rotate[i])),
            );
        }
        if let Some(scale) = self.scale {
            let path = crate::checks::SCALE;
            out.extend((0..3).map(|i| format!("{hash}.{path}.{i}={scale}")));
        }
        out
    }
}

/// An animation list's entry naming `name`.
fn archive(name: &str) -> Byml {
    let mut entry = BymlMap::default();
    entry.insert(ARCHIVE.get().into(), Byml::String(name.into()));
    Byml::Map(entry)
}

/// A new file, sized in the RESTBL like a file of a pack it copies.
struct NewFile<'a> {
    path: String,
    data: Vec<u8>,
    like_pack: &'a ActorPack,
    like: String,
}

impl StandIn<'_> {
    /// Whether it's a pickup, not a shop's: it has no price.
    fn is_pickup(&self) -> bool {
        self.price.is_none()
    }

    pub fn build(&self, builder: &mut ModBuilder, tables: &mut Tables) -> Result<Placed> {
        self.build_with_drop_ai(builder, tables, None, None)
    }

    /// A hovering pickup keeps the token's body and spin, and runs the
    /// shared drop graph so a progressive reward can still expire.
    pub fn build_with_drop_ai(
        &self,
        builder: &mut ModBuilder,
        tables: &mut Tables,
        drop_ai: Option<&ActorPack>,
        then: Option<&chain::Then>,
    ) -> Result<Placed> {
        let name = self.name;
        let (template, item) = (&self.template, &self.item);
        let template_actor = actor_path(&template.name);
        let like = BymlDoc::parse(&raw(template, &template_actor)?)?;
        let given = item.param()?;
        let mut new_files = Vec::new();
        let mut writer = template.writer();

        // What it gives: the item's own pouch content, naming the item. A
        // display prop gives nothing: it keeps the template's own content,
        // which no take ever reaches, and builds none of its own.
        let item_pouch = path_of(item, POUCH)?;
        let mut pouch = resolved(item, &item_pouch)?;
        pouch
            .entry(POUCH_ACTOR.get().into())
            .or_insert_with(|| pouch_actor(&item.name));
        if self.is_pickup() {
            pouch.insert(COUNT_CHECK.get().into(), Byml::Bool(false));
            // Every take plays its get, so the pickup event graph marks it
            // ([`crate::pickups::taken`]), whatever Link already has.
            let many = field::PLAY_GET_EVENT_MANY_TIMES.get();
            pouch.insert(many.into(), Byml::Bool(true));
            touch::take(&mut pouch);
        }
        let new_pouch = component_path(field::POUCH_CONTENT_PARAM, name);

        // The actor: the template's, showing and giving the item, once.
        let mut actor = like.root.as_map()?.clone();
        let mut refs = components(&actor)?;
        for key in [MODEL, ANIMATION, NAME] {
            if let Some(r) = component(&given, key) {
                refs.insert(key.get().into(), Byml::String(r.into()));
            }
        }
        if !self.display {
            refs.insert(POUCH.get().into(), reference(&new_pouch));
        }
        refs.insert(RESPAWN.get().into(), Byml::String(NO_RESPAWN.into()));
        if self.display {
            // It offers no take: a sender of its own with no clients in it,
            // over the template's, so the prop shows the item and grants
            // nothing. The child's ref wins the merge with the parent's.
            let sender = component_path(field::ATTENTION_SENDER_PARAM, name);
            let mut param = BymlMap::default();
            param.insert(field::CLIENT_LIST.get().into(), Byml::Array(vec![]));
            refs.insert(field::ATTENTION_SENDER_REF.get().into(), reference(&sender));
            new_files.push(NewFile {
                path: sender,
                data: doc(param, &like).to_binary(),
                like_pack: template,
                like: path_of(template, field::ATTENTION_SENDER_REF)?,
            });
        } else if self.is_pickup() {
            touch::lend_to(builder.romfs(), template, &mut writer, &mut refs)?;
        }
        // Every stand-in plays the spin, then a pose: the item's own list
        // may name neither (a sword's is empty, the bow's lacks the spin).
        let mut placed = Placed::default();
        let pose = match &self.stand {
            Stand::Shelf { turn, gap, plank } => {
                let fit = fit(tables, template, item, *turn, *gap, *plank)?;
                placed = Placed {
                    rise: fit.rise,
                    rotate: None,
                    middle: Some(fit.middle),
                    scale: (fit.scale != 1.0).then_some(fit.scale),
                };
                fit.pose
            }
            Stand::Placed(goods) => {
                let pose = fit::pose(&tables.actor, item, Role::Rest)?;
                placed.rise = placed_rise(tables, goods.as_ref(), template, item, Some(&pose))?;
                pose
            }
            Stand::ShelfAt(goods) => {
                // The shelf's scale, but in its pose off it, which spins
                // about up: a long model's shelf pose tumbles into the
                // potion counter. It takes no turn from the goods either:
                // the bottle's stands it by tipping it, which would tip the
                // spin (the maintainer, 2026-12-10).
                let fit = fit(tables, goods, item, [0.0; 3], None, None)?;
                let pose = fit::pose(&tables.actor, item, Role::Rest)?;
                placed = Placed {
                    rise: placed_rise(tables, Some(goods), template, item, Some(&pose))?,
                    rotate: Some([0.0; 3]),
                    middle: Some(fit.middle),
                    scale: (fit.scale != 1.0).then_some(fit.scale),
                };
                pose
            }
            Stand::Body => fit::pose(&tables.actor, item, Role::Rest)?,
        };
        let animations = self.animate(name, &pose, &like, &mut refs, &mut new_files)?;
        let links = self.links(drop_ai.is_some())?;
        for (key, _) in links {
            match component(&given, key) {
                Some(path) => refs.insert(key.get().into(), Byml::String(path.into())),
                None => refs.remove(key.get()),
            };
        }
        if !self.is_pickup() {
            refs.remove(EFFECTS.0.get());
        }
        if let Some(glint) = &self.glint {
            let theirs = path_of(&glint.like, EFFECTS.0)?;
            let mut param = resolved(&glint.like, &theirs)?;
            param.insert(
                field::USER_NAME.get().into(),
                Byml::String(glint.user.into()),
            );
            let path = renamed(&theirs, name);
            refs.insert(EFFECTS.0.get().into(), reference(&path));
            new_files.push(NewFile {
                path,
                data: doc(param, &like).to_binary(),
                like_pack: &glint.like,
                like: theirs,
            });
        }
        if let Some(drop_ai) = drop_ai {
            lend(&mut writer, &mut refs, field::AI_INFO_REF, drop_ai)?;
            // With the token's, a taken one waits to go for a signal only
            // the token's own graph sends: a rupee's burst played for good.
            lend(&mut writer, &mut refs, field::DEATH_REF, drop_ai)?;
            // Hovering drops skip the bound action, so they can keep the
            // item's table without inheriting the template's bounce params.
            if let Some(table) = component(&given, TABLE) {
                refs.insert(TABLE.get().into(), Byml::String(table.into()));
            }
            let rests = Rests::Hovering;
            self.lift(name, tables, &pose, rests, &mut refs, &mut new_files)?;
        } else {
            if self.is_pickup() {
                let rests = match self.falls()? {
                    true => Rests::Falling,
                    false => Rests::Placed,
                };
                self.lift(name, tables, &pose, rests, &mut refs, &mut new_files)?;
            }
            let new_table = self.table(name, &like, &mut new_files)?;
            refs.insert(TABLE.get().into(), reference(&new_table));
        }
        chain::add(then, name, &mut refs, &mut writer, builder)?;
        actor.insert(COMPONENTS.into(), Byml::Map(refs));
        let actor = doc(actor, &like).to_binary();
        let template_size = bytes(template, &template_actor)?.len();
        builder.add_entry(
            &actor_path(name),
            &template_actor,
            template_size,
            actor.len(),
        )?;
        writer.add_file(actor_path(name), actor);
        if !self.display {
            new_files.push(NewFile {
                path: new_pouch,
                data: doc(pouch, &like).to_binary(),
                like_pack: item,
                like: item_pouch.clone(),
            });
        }

        // The template's files, but its actor and pouch content, then the
        // item's, but its actors and pouch content. A display prop keeps
        // the template's pouch content: it gives nothing, and its content
        // is one no take reaches.
        writer.remove_file(template_actor.as_str());
        if !self.display {
            writer.remove_file(path_of(template, POUCH)?.as_str());
        }
        let shown = notes::model_info(item)?;
        for file in item.files() {
            let skip = file.starts_with("Actor/") || file == item_pouch;
            if !skip && writer.get_file(file.as_str()).is_none() {
                let data = match &shown {
                    Some((path, info)) if *path == file => info.clone(),
                    _ => raw(item, &file)?,
                };
                writer.add_file(file.clone(), data);
            }
        }
        for f in new_files {
            let like_size = bytes(f.like_pack, &f.like)?.len();
            builder.add_entry(&f.path, &f.like, like_size, f.data.len())?;
            writer.add_file(f.path, f.data);
        }
        let pack = pack_file(name);
        builder.add(&pack, &writer.to_binary(), &pack_file(&template.name))?;

        tables.add(name, &template.name, &ItemName::of(&item.name), self.price)?;
        let users: Vec<_> = links.iter().map(|&(_, user)| user).collect();
        tables.take(name, &item.name, &users)?;
        if !self.is_pickup() {
            tables.edit(name, |actor, _| {
                actor.remove(EFFECTS.1.get());
            })?;
        }
        if let Some(glint) = &self.glint {
            tables.take(name, &glint.like.name, &[EFFECTS.1])?;
            tables.edit(name, |actor, _| {
                actor.insert(EFFECTS.1.get().into(), Byml::String(glint.user.into()));
            })?;
        }
        if drop_ai.is_some() {
            // The hovering body and the reward's own parameters are both
            // loaded while the drop spawns.
            tables.add_heaps(name, &template.name)?;
        }
        tables.animate(name, animations)?;
        Ok(placed)
    }

    /// Its animations: the spin, then `pose`. Returns them for
    /// its row.
    fn animate<'a>(
        &'a self,
        name: &str,
        pose: &str,
        like: &BymlDoc,
        refs: &mut BymlMap,
        new_files: &mut Vec<NewFile<'a>>,
    ) -> Result<Byml> {
        let template = &self.template;
        let animations = Byml::Array(vec![archive(SPIN), archive(pose)]);
        let template_param = path_of(template, ANIMATION)?;
        let mut param = resolved(template, &template_param)?;
        param.insert(ANIMATIONS.get().into(), animations.clone());
        let kind = field::ANIMATION_PARAM;
        let path = param_path("Component", kind, "engine__component", name);
        refs.insert(ANIMATION.get().into(), reference(&path));
        new_files.push(NewFile {
            path,
            data: doc(param, like).to_binary(),
            like_pack: template,
            like: template_param,
        });
        Ok(animations)
    }

    /// The links it takes from the item over the template's, whose own
    /// play around every item built on it: the Fire Arrow's flames and
    /// crackle, the token's gold outline. A pickup shows the item's
    /// effects. A placed one plays the item's sounds too, while one that
    /// falls keeps the template's landing and one that `hovers` the
    /// token's. A shop's keeps the shelf goods' sounds, and no effects: the
    /// goods' own burned under whatever stood in for them, as Blue Fire's
    /// flame and the Poe's smoke did.
    fn links(&self, hovers: bool) -> Result<&'static [Link]> {
        Ok(match self.is_pickup() {
            false => &[],
            true if hovers || self.falls()? => &[EFFECTS],
            true => &[EFFECTS, SOUNDS],
        })
    }

    /// Whether the template falls and lands, as drops do.
    fn falls(&self) -> Result<bool> {
        let own = resolved(&self.template, &path_of(&self.template, TABLE)?)?;
        Ok(FALLS.iter().all(|&key| component(&own, key).is_some()))
    }

    /// Its shapes, moved to its model. A placed one's body stays.
    ///
    /// What a hook hits starts at the model's lowest point: a silver rupee
    /// floats over its origin, and a hook aimed at its middle went over the
    /// template's target (played 2026-12-29).
    ///
    /// Its body goes under its model so the model's lowest point, in the
    /// clip it plays at rest, rests on the floor, or hovering where the
    /// template's (the token's) hovered. One that falls keeps its top
    /// ([`stretch`]). The template's body sits
    /// under its own model, and a token's, medallion's or Hookshot's model
    /// is centred on its origin, so on the template's body they lay half in
    /// the floor (maintainer, 2026-11-14). It moves both ways: a pose that
    /// lifts a model above its raw bottom, as the Deku Shield's lifts the
    /// Ice Arrow, otherwise floats it.
    fn lift<'a>(
        &'a self,
        name: &str,
        tables: &Tables,
        pose: &str,
        rests: Rests,
        refs: &mut BymlMap,
        new_files: &mut Vec<NewFile<'a>>,
    ) -> Result<()> {
        let template = &self.template;
        let at_rest = |item: &ActorPack, pose| -> Result<f32> {
            let shown = heights::shown(template, item, Role::Rest, pose)?;
            Ok(shown.hull(&tables.actor, &item.name)?.lo(&UPRIGHT))
        };
        let base = at_rest(&self.item, Some(pose))?;
        let physics = path_of(template, PHYSICS)?;
        let set = resolved(template, &physics)?;
        let set = pack_path(
            set.get(CONTROLLER_SET.get())
                .context("no controller set")?
                .as_string()?,
        );
        let all = shapes(&BymlDoc::parse(&raw(template, &set)?)?.root)?;
        let read = |path: &str| resolved(template, path);
        // A hovering body holds the token's height, whatever its shape: only
        // a resting body's own bottom matters.
        let by = match rests {
            Rests::Placed => 0.0,
            Rests::Hovering => at_rest(template, None)? - base,
            Rests::Falling => {
                let mut bottom = f32::INFINITY;
                for (.., path) in all.iter().filter(|(_, shape, _)| shape.starts_with(BODY)) {
                    bottom = bottom.min(shape_bottom(&read(path)?).context("no sphere")?);
                }
                ensure!(bottom.is_finite(), "no body shape");
                bottom - base
            }
        };
        let mut moved = Vec::new();
        for (at, shape, path) in &all {
            let (by, least) = if shape.starts_with(BODY) {
                (by, LEVEL)
            } else if shape.starts_with(TARGET) {
                (bounds_bottom(&read(path)?)? - base, NEAR)
            } else {
                continue;
            };
            if by.abs() >= least {
                let file = edited(template, path, &format!("{name}_{shape}"), |s| {
                    if by > 0.0 && matches!(rests, Rests::Falling) && shape.starts_with(BODY) {
                        return stretch(s, by);
                    }
                    lower(s, by);
                    Ok(())
                })?;
                moved.push((*at, file));
            }
        }
        if moved.is_empty() {
            return Ok(());
        }
        let set = edited(template, &set, name, |set| {
            let entries = set
                .get_mut(SHAPES.get())
                .context("no shapes")?
                .as_mut_array()?;
            for (at, lowered) in &moved {
                let entry = entries[*at].as_mut_map()?;
                entry.insert(
                    SHAPE_FILE.get().into(),
                    Byml::String(work(&lowered.path).into()),
                );
            }
            Ok(())
        })?;
        let physics = edited(template, &physics, name, |p| {
            p.insert(
                CONTROLLER_SET.get().into(),
                Byml::String(work(&set.path).into()),
            );
            Ok(())
        })?;
        refs.insert(PHYSICS.get().into(), reference(&physics.path));
        new_files.extend(moved.into_iter().map(|(_, file)| file));
        new_files.extend([set, physics]);
        Ok(())
    }

    /// Its table, over the item's table, its parent, as the game's own
    /// shelves inherit theirs. A shop's keeps the shelf's pouching and a
    /// price of its own. A pickup's keeps how the template falls: songs and
    /// tokens have no table, and a stand-in that kept only the item's fell
    /// through the floor. A shop's that kept the shelf's falling crashed the
    /// game as the shop loaded, and so does a table written flat, its
    /// parents' parts copied in (Mac, 2026-11-14). Returns its path.
    fn table<'a>(
        &'a self,
        name: &str,
        like: &BymlDoc,
        new_files: &mut Vec<NewFile<'a>>,
    ) -> Result<String> {
        let (template, item) = (&self.template, &self.item);
        let template_table = path_of(template, TABLE)?;
        let own = resolved(template, &template_table)?;
        let mut parts = BymlMap::default();
        let kept: &[&Name] = if self.is_pickup() {
            &FALLS
        } else {
            &[PUT_IN_POUCH]
        };
        for &key in kept {
            if let Some(part) = component(&own, key) {
                parts.insert(key.get().into(), Byml::String(part.into()));
            }
        }
        if let Some(price) = self.price {
            let template_price =
                pack_path(&component(&own, PRICE).context("the template's table has no price")?);
            let mut price_param = resolved(template, &template_price)?;
            price_param.insert(BUYING.get().into(), Byml::I32(price));
            let new_price = format!(
                "{}/{}/{name}.game__pouchcontent__PriceParam.bgyml",
                field::GAME_PARAMETER,
                field::PRICE_PARAM
            );
            parts.insert(PRICE.get().into(), reference(&new_price));
            new_files.push(NewFile {
                path: new_price,
                data: doc(price_param, like).to_binary(),
                like_pack: template,
                like: template_price,
            });
        }
        let mut table = BymlMap::default();
        match component(&item.param()?, TABLE) {
            Some(theirs) => {
                let parent = work(&pack_path(&theirs));
                table.insert(PARENT.into(), Byml::String(parent.into()));
            }
            // Rupees, bundles and songs have none: the template's category
            // stands alone.
            None => {
                let category = own
                    .get(CATEGORY)
                    .context("the template's table has no category")?;
                table.insert(CATEGORY.into(), category.clone());
            }
        }
        table.insert(COMPONENTS.into(), Byml::Map(parts));
        let new_table = format!(
            "{}/{}/{name}.engine__actor__GameParameterTable.bgyml",
            field::GAME_PARAMETER,
            field::GAME_PARAMETER_TABLE
        );
        new_files.push(NewFile {
            path: new_table.clone(),
            data: doc(table, like).to_binary(),
            like_pack: template,
            like: template_table,
        });
        Ok(new_table)
    }
}

/// `pack`'s file at `path`, edited, as a new file named for `name`.
fn edited<'a>(
    pack: &'a ActorPack,
    path: &str,
    name: &str,
    edit: impl FnOnce(&mut BymlMap) -> Result<()>,
) -> Result<NewFile<'a>> {
    let like = BymlDoc::parse(&raw(pack, path)?)?;
    let mut map = like.root.as_map()?.clone();
    edit(&mut map)?;
    Ok(NewFile {
        path: renamed(path, name),
        data: doc(map, &like).to_binary(),
        like_pack: pack,
        like: path.to_owned(),
    })
}

/// What sets how high a pickup's model shows.
#[derive(Clone, Copy)]
enum Rests {
    /// Its placement.
    Placed,
    /// Its body, on the floor.
    Falling,
    /// Its body, in the air.
    Hovering,
}

/// A controller set's shapes: where each sits in its list, its name and its
/// file. What Link only holds up in a get has none.
fn shapes(set: &Byml) -> Result<Vec<(usize, String, String)>> {
    let Some(entries) = set.as_map()?.get(SHAPES.get()) else {
        return Ok(Vec::new());
    };
    let entries = entries.as_array()?;
    let mut out = Vec::new();
    for (at, entry) in entries.iter().enumerate() {
        let entry = entry.as_map()?;
        let shape = entry.get(SHAPE_NAME).context("a shape without a name")?;
        let shape = shape.as_string()?.to_string();
        let file = entry.get(SHAPE_FILE.get()).context("no shape file")?;
        out.push((at, shape, pack_path(file.as_string()?)));
    }
    Ok(out)
}

/// How far over its origin a shape's lowest sphere reaches down to.
fn shape_bottom(shape: &BymlMap) -> Option<f32> {
    let spheres = shape.get(SPHERE)?.as_array().ok()?;
    spheres
        .iter()
        .filter_map(|s| {
            let s = s.as_map().ok()?;
            let y = float(s.get(CENTRE)?.look("Y")?)?;
            Some(y - float(s.get(RADIUS)?)?)
        })
        .reduce(f32::min)
}

/// How far over its origin a shape's own bounds reach down to.
fn bounds_bottom(shape: &BymlMap) -> Result<f32> {
    let bounds = shape.get(field::AUTO_CALC.get()).context("no bounds")?;
    let least = bounds.as_map()?.get("Min").context("no least point")?;
    float(least.look("Y").context("no height")?).context("no height")
}

/// A falling body's ball, drawn out into a capsule that reaches `by` lower
/// and as high as before, as the game's rupees fall in one. A drop starts
/// at its holder's origin, which can sit in a slope, and a ball lowered
/// whole starts in the ground there and falls through it: a boss key's
/// came to rest 2 m under its grass (played 2026-12-29).
fn stretch(shape: &mut BymlMap, by: f32) -> Result<()> {
    let ball = shape.remove(SPHERE).context("no sphere")?;
    let [ball] = ball.as_array()? else {
        anyhow::bail!("a body of more than one sphere");
    };
    let mut bar = ball.as_map()?.clone();
    let top = bar.remove(CENTRE).context("no centre")?;
    let drawn = |point: &Byml, by| -> Result<Byml> {
        let mut point = point.as_map()?.clone();
        lower(&mut point, by);
        Ok(Byml::Map(point))
    };
    bar.insert("CenterB".into(), drawn(&top, by)?);
    bar.insert("CenterA".into(), top);
    shape.insert(CAPSULE.into(), Byml::Array(vec![Byml::Map(bar)]));
    let bounds = shape.get_mut(field::AUTO_CALC.get()).context("no bounds")?;
    let bounds = bounds.as_mut_map()?;
    for (key, by) in [(CENTRE, by / 2.0), ("Min", by)] {
        let point = drawn(bounds.get(key).context("no bound")?, by)?;
        bounds.insert(key.into(), point);
    }
    Ok(())
}

/// Every point in a shape, `by` lower.
fn lower(shape: &mut BymlMap, by: f32) {
    let point = shape.contains_key("X") && shape.contains_key("Z");
    for (key, value) in shape.iter_mut() {
        match value {
            _ if point && key == "Y" => {
                if let Some(y) = float(value) {
                    *value = Byml::Float(y - by);
                }
            }
            Byml::Map(m) if !UNMOVED.contains(&key.as_str()) => lower(m, by),
            Byml::Array(a) => a.iter_mut().for_each(|v| {
                if let Byml::Map(m) = v {
                    lower(m, by)
                }
            }),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shrunk_stand_in_scales_its_placement_evenly() {
        let shrunk = Placed {
            scale: Some(0.9),
            ..Placed::default()
        };
        assert_eq!(
            shrunk.fields(7),
            ["7.Scale.0=0.9", "7.Scale.1=0.9", "7.Scale.2=0.9"]
        );
        assert!(Placed::default().fields(7).is_empty());
    }

    #[test]
    fn a_stretched_ball_reaches_lower_and_as_high_as_before() {
        let point = |y: f32| {
            let of = |(axis, at): (&str, f32)| (axis.into(), Byml::Float(at));
            Byml::Map(
                [("X", 0.0), ("Y", y), ("Z", 0.0)]
                    .map(of)
                    .into_iter()
                    .collect(),
            )
        };
        let map = |of: Vec<(&str, Byml)>| -> BymlMap {
            of.into_iter().map(|(k, v)| (k.into(), v)).collect()
        };
        let ball = map(vec![(CENTRE, point(0.5)), (RADIUS, Byml::Float(0.25))]);
        let bounds = map(vec![
            (CENTRE, point(0.5)),
            ("Max", point(0.75)),
            ("Min", point(0.25)),
        ]);
        let mut shape = map(vec![
            (field::AUTO_CALC.get(), Byml::Map(bounds)),
            (SPHERE, Byml::Array(vec![Byml::Map(ball)])),
        ]);
        stretch(&mut shape, 0.5).unwrap();
        let bar = map(vec![
            ("CenterA", point(0.5)),
            ("CenterB", point(0.0)),
            (RADIUS, Byml::Float(0.25)),
        ]);
        let bounds = map(vec![
            (CENTRE, point(0.25)),
            ("Max", point(0.75)),
            ("Min", point(-0.25)),
        ]);
        let stretched = map(vec![
            (field::AUTO_CALC.get(), Byml::Map(bounds)),
            ("Capsule", Byml::Array(vec![Byml::Map(bar)])),
        ]);
        assert_eq!(shape, stretched);
    }
}
