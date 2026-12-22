//! Stand-ins: new actors built from a template's pack that show and give
//! another item. A shop slot's sells it at a price, a pickup's gives it
//! where Link finds it, and a gift's display prop shows one and gives
//! nothing.

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlDoc, BymlMap};
use ounce_romfs::{ActorPack, ModBuilder, pack_path};

use crate::actors::{
    ANIMATION, ANIMATIONS, ARCHIVE, BUYING, COMPONENTS, COUNT_CHECK, FALLS, MODEL, NO_RESPAWN,
    PARENT, PHYSICS, POUCH, POUCH_ACTOR, PRICE, PUT_IN_POUCH, RESPAWN, TABLE, Tables, actor_path,
    bytes, component, components, doc, float, lend, path_of, pouch_actor, raw, reference, renamed,
    resolved, work,
};
use crate::heights::{self, Role, UPRIGHT};
use crate::known::{Name, actor, field, item};
use crate::notes;

pub mod chain;
mod fit;

pub use fit::fit;
pub use fit::lean_pose;
pub use fit::rest_pose;
pub use fit::stand_pose;
pub use fit::vanilla_pose;
pub(crate) use fit::{placed_rise, seat};

/// An ActorParam's RESTBL cost per component, beyond its bytes (shops.md).
const PART_COST: usize = 256;
const NAME: &Name = field::ACTOR_NAME_REF;
/// A shelf stand-in's animations: the spin the goods play when selected,
/// then a pose on the root bones every item model has. The medallions have
/// no animations and the songs none of their own, so on a shelf they stood
/// still, and the bombs' shop pose lifted Bolero well above its spot. The
/// maintainer picked the gold token's pose over each item's own (Mac,
/// 2026-11-15), save for an item a vanilla shop sells in a pose of its
/// own, which keeps it (2026-11-16): the token's laid the Deku Shield
/// flat. A third archive crashed the game as the shop loaded.
pub(crate) const SPIN: &Name = item::COMMON_ANIMATION;
pub const TOKEN_POSE: &Name = actor::OBJ_TOKEN_GOLD_ANIMATION;
/// Shop goods' `ActorInfo` rows start with this.
const GOODS: &str = "Shop_";
const CATEGORY: &str = "Category";
const CONTROLLER_SET: &Name = field::CONTROLLER_SET_PATH;
const SHAPES: &Name = field::SHAPE_NAME_PATH_ARY;
const SHAPE_NAME: &str = "Name";
const SHAPE_FILE: &Name = field::FILE_PATH;
/// The shapes an actor's body rests on, as against its sensors'.
const BODY: &str = "Body";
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
    /// What a shop sells it for. Without one it keeps the item's own table.
    pub price: Option<i32>,
    /// Where it stands, which sets how high it shows.
    pub stand: Stand,
    /// Whether it only shows the item: no pouch content of its own, and no
    /// take to catch it by. A gift's display prop, which the quest hands
    /// the item over itself, is one of these (the potion shop's).
    pub display: bool,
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
    /// A display prop shown like a shop shelf item, standing where
    /// `goods` stood: the shelf's scale and pose, its lowest point at the
    /// goods'.
    ShelfAt(ActorPack),
    /// Falling or hovering, so its body sets its height.
    Body,
}

/// What a holder writes on a stand-in's placement: how far it rises, and
/// on a shelf the turn it leans by, its middle from its origin, where the
/// shop cursor goes ([`crate::shops::cursors`]), and the even scale it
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
            out.extend((0..3).map(|i| format!("{hash}.{ROTATE}.{i}={}", rotate[i])));
        }
        if let Some(scale) = self.scale {
            let path = crate::checks::SCALE;
            out.extend((0..3).map(|i| format!("{hash}.{path}.{i}={scale}")));
        }
        out
    }
}

/// A placement's turn.
const ROTATE: &str = "Rotate";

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
    pub(crate) fn build_with_drop_ai(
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
        let given = item
            .actor_param()?
            .with_context(|| format!("the item has no {}", field::ACTOR_PARAM))?;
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
        }
        let new_pouch = format!(
            "Component/{}/{name}.game__component__PouchContentParam.bgyml",
            field::POUCH_CONTENT_PARAM
        );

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
            let sender = format!(
                "Component/{}/{name}.game__component__AttentionSenderParam.bgyml",
                field::ATTENTION_SENDER_PARAM
            );
            let mut param = BymlMap::default();
            param.insert(field::CLIENT_LIST.get().into(), Byml::Array(vec![]));
            refs.insert(field::ATTENTION_SENDER_REF.get().into(), reference(&sender));
            new_files.push(NewFile {
                path: sender,
                data: doc(param, &like).to_binary(),
                like_pack: template,
                like: path_of(template, field::ATTENTION_SENDER_REF)?,
            });
        }
        // Every stand-in plays the spin, then a pose: the item's own list
        // may name neither (a sword's is empty, the bow's lacks the spin).
        let mut placed = Placed::default();
        let mut spin = true;
        let pose = match &self.stand {
            Stand::Shelf { turn, gap, plank } => {
                let fit = fit(tables, template, item, *turn, *gap, *plank)?;
                placed = Placed {
                    rise: fit.rise,
                    rotate: fit.rotate,
                    middle: Some(fit.middle),
                    scale: (fit.scale != 1.0).then_some(fit.scale),
                };
                spin = fit.spin;
                fit.pose
            }
            Stand::Placed(goods) => {
                let pose = rest_pose(&tables.actor, template, item)?;
                placed.rise = placed_rise(tables, goods.as_ref(), template, item, Some(&pose))?;
                pose
            }
            Stand::ShelfAt(goods) => {
                // The shelf's scale, but spun about up where it stands: the
                // shelf pose tips a long model, and the shop's spin then
                // tumbles into the surface under it (the potion counter,
                // maintainer 2026-12-10). rest_pose leaves it lying as the
                // pose does but spinning about up, and placed_rise sits its
                // lowest point on the goods'. The goods' own turn is no turn
                // for this: the bottle's placement tips about X to stand it,
                // and the spin turns the root about the placement's up, so
                // inheriting that turn tips the spin's axis off up and tumbles
                // it (maintainer 2026-12-10). The prop turns by nothing, so
                // its spin stays about up.
                let fit = fit(tables, goods, item, [0.0; 3], None, None)?;
                let pose = rest_pose(&tables.actor, template, item)?;
                placed = Placed {
                    rise: placed_rise(tables, Some(goods), template, item, Some(&pose))?,
                    rotate: Some([0.0; 3]),
                    middle: Some(fit.middle),
                    scale: (fit.scale != 1.0).then_some(fit.scale),
                };
                spin = true;
                pose
            }
            Stand::Body => rest_pose(&tables.actor, template, item)?,
        };
        let animations = self.animate(name, &pose, spin, &like, &mut refs, &mut new_files)?;
        let links = self.links(drop_ai.is_some())?;
        for (key, _) in links {
            match component(&given, key) {
                Some(path) => refs.insert(key.get().into(), Byml::String(path.into())),
                None => refs.remove(key.get()),
            };
        }
        if let Some(drop_ai) = drop_ai {
            lend(&mut writer, &mut refs, field::AI_INFO_REF, drop_ai)?;
            // Hovering drops skip the bound action, so they can keep the
            // item's table without inheriting the template's bounce params.
            if let Some(table) = component(&given, TABLE) {
                refs.insert(TABLE.get().into(), Byml::String(table.into()));
            }
            self.lift(name, tables, &pose, true, &mut refs, &mut new_files)?;
        } else {
            if self.is_pickup() && self.falls()? {
                self.lift(name, tables, &pose, false, &mut refs, &mut new_files)?;
            }
            let new_table = self.table(name, &like, &mut new_files)?;
            refs.insert(TABLE.get().into(), reference(&new_table));
        }
        chain::add(then, name, &mut refs, &mut writer, builder)?;
        let added = refs
            .len()
            .saturating_sub(components(like.root.as_map()?)?.len());
        actor.insert(COMPONENTS.into(), Byml::Map(refs));
        let actor = doc(actor, &like).to_binary();
        // Sized by its bytes alone, a part the template lacks (a step's
        // drop) left the Mac build's parse of the actor short.
        let charged = actor.len() + added * PART_COST;
        let template_size = bytes(template, &template_actor)?.len();
        builder.add_entry(&actor_path(name), &template_actor, template_size, charged)?;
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
        let pack = format!("Pack/Actor/{name}.pack.zs");
        builder.add(
            &pack,
            &writer.to_binary(),
            &format!("Pack/Actor/{}.pack.zs", template.name),
        )?;

        tables.add(name, &template.name, &item.name, self.price)?;
        let users: Vec<_> = links.iter().map(|&(_, user)| user).collect();
        tables.take(name, &item.name, &users)?;
        if drop_ai.is_some() {
            // The hovering body and the reward's own parameters are both
            // loaded while the drop spawns.
            tables.add_heaps(name, &template.name)?;
        }
        tables.animate(name, animations)?;
        Ok(placed)
    }

    /// Its animations: the spin when `spin`, then `pose`. Returns them for
    /// its row.
    fn animate<'a>(
        &'a self,
        name: &str,
        pose: &str,
        spin: bool,
        like: &BymlDoc,
        refs: &mut BymlMap,
        new_files: &mut Vec<NewFile<'a>>,
    ) -> Result<Byml> {
        let template = &self.template;
        let spun = spin.then(|| archive(SPIN));
        let animations = Byml::Array(spun.into_iter().chain([archive(pose)]).collect());
        let template_param = path_of(template, ANIMATION)?;
        let mut param = resolved(template, &template_param)?;
        param.insert(ANIMATIONS.get().into(), animations.clone());
        let path = format!(
            "Component/{}/{name}.engine__component__AnimationParam.bgyml",
            field::ANIMATION_PARAM
        );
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
    /// token's. A shop's keeps the shelf goods'.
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

    /// Its body, moved under its model so the model's lowest point, in the
    /// clip it plays at rest, rests on the floor, or with `hovering` where
    /// the template's (the token's) hovered. The template's body sits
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
        hovering: bool,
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
        let bodies = bodies(&BymlDoc::parse(&raw(template, &set)?)?.root)?;
        // A hovering body holds the token's height, whatever its shape: only
        // a resting body's own bottom matters.
        let by = match hovering {
            true => at_rest(template, None)?,
            false => {
                let mut bottom = f32::INFINITY;
                for (_, _, path) in &bodies {
                    let shape = BymlDoc::parse(&raw(template, path)?)?;
                    bottom = bottom.min(shape_bottom(shape.root.as_map()?).context("no sphere")?);
                }
                bottom
            }
        } - base;
        if by.abs() < LEVEL {
            return Ok(());
        }
        let mut shapes = Vec::new();
        for (_, shape, path) in &bodies {
            shapes.push(edited(template, path, &format!("{name}_{shape}"), |s| {
                lower(s, by);
                Ok(())
            })?);
        }
        let set = edited(template, &set, name, |set| {
            let entries = set
                .get_mut(SHAPES.get())
                .context("no shapes")?
                .as_mut_array()?;
            for ((at, _, _), lowered) in bodies.iter().zip(&shapes) {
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
        new_files.extend(shapes);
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
        let given = item
            .actor_param()?
            .with_context(|| format!("the item has no {}", field::ACTOR_PARAM))?;
        match component(&given, TABLE) {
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

/// A controller set's body shapes: where each sits in its list, its name
/// and its file.
fn bodies(set: &Byml) -> Result<Vec<(usize, String, String)>> {
    let entries = set
        .as_map()?
        .get(SHAPES.get())
        .context("no shapes")?
        .as_array()?;
    let mut out = Vec::new();
    for (at, entry) in entries.iter().enumerate() {
        let entry = entry.as_map()?;
        let shape = entry.get(SHAPE_NAME).context("a shape without a name")?;
        let shape = shape.as_string()?.to_string();
        if shape.starts_with(BODY) {
            let file = entry.get(SHAPE_FILE.get()).context("no shape file")?;
            out.push((at, shape, pack_path(file.as_string()?)));
        }
    }
    ensure!(!out.is_empty(), "no body shape");
    Ok(out)
}

/// How far over its origin a shape's lowest sphere reaches down to.
fn shape_bottom(shape: &BymlMap) -> Option<f32> {
    let spheres = shape.get(SPHERE)?.as_array().ok()?;
    spheres
        .iter()
        .filter_map(|s| {
            let s = s.as_map().ok()?;
            let y = float(s.get(CENTRE)?.as_map().ok()?.get("Y")?)?;
            Some(y - float(s.get(RADIUS)?)?)
        })
        .reduce(f32::min)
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
    use crate::actors::row;
    use crate::game::dev_dump;
    use crate::known::{actor, field};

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
    fn every_pool_item_can_stand_in() {
        let Some(romfs) = dev_dump() else { return };
        let tables = Tables::load(&romfs).unwrap();
        let mut items: Vec<String> = crate::roster::all(&romfs)
            .unwrap()
            .into_iter()
            .map(|c| c.item)
            .collect();
        items.extend([
            actor::T_BOX_RUPEE_BLUE.to_string(),
            actor::T_BOX_RUPEE_RED.to_string(),
        ]);
        items.sort();
        items.dedup();
        let mut unable = Vec::new();
        for item in &items {
            let ok = (|| -> Result<()> {
                let pack = ActorPack::load(&romfs, item)?;
                let param = pack
                    .actor_param()?
                    .with_context(|| format!("no {}", field::ACTOR_PARAM))?;
                component(&param, MODEL).context("no model")?;
                resolved(&pack, &path_of(&pack, POUCH)?)?;
                row(&tables.actor, item)?;
                row(&tables.pouch, item)?;
                Ok(())
            })();
            if let Err(e) = ok {
                unable.push(format!("{item}: {e:#}"));
            }
        }
        assert!(unable.is_empty(), "{unable:#?}");
    }
}
