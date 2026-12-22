//! An actor as the game's files hold it: its pack's params, one naming the
//! next, and its rows in the RSDB tables. Reads them, edits them and clones
//! them under another name.

use anyhow::{Context, Result, bail};
use ounce_formats::{Byml, BymlDoc, BymlMap};
use ounce_romfs::{ActorPack, Romfs, pack_path};
use roead::sarc::SarcWriter;

use crate::known::{Name, field, flag};

mod clone;
mod tables;

pub(crate) use clone::{Added, clone_pack, write_clone};
pub(crate) use tables::{PLAIN_DEAL, insert, number, row_id, runs, target};
pub use tables::{Tables, row};

pub(crate) const COMPONENTS: &str = "Components";
pub(crate) const MODEL: &Name = field::MODEL_INFO_REF;
pub(crate) const ANIMATION: &Name = field::ANIMATION_REF;
/// The animation archives an actor plays from, in its AnimationParam and
/// its `ActorInfo` row alike.
pub(crate) const ANIMATIONS: &Name = field::ANIMATION_RESOURCES;
pub(crate) const ARCHIVE: &Name = field::MODEL_PROJECT_NAME;
/// An item's own pose archive is its model's name and this.
pub(crate) const OWN_POSE: &str = "_Animation";
pub(crate) const POUCH: &Name = field::POUCH_CONTENT_REF;
pub(crate) const TABLE: &Name = field::GAME_PARAMETER_TABLE_REF;
pub(crate) const RESPAWN: &Name = field::ACTOR_GAME_DATA_SETTING;
pub(crate) const NO_RESPAWN: &str =
    "?Component/ActorGameDataSetting/NoRespawn.game__component__ActorGameDataSetting.bgyml";
pub(crate) const POUCH_ACTOR: &Name = field::POUCH_ACTOR;
pub(crate) const PRICE: &Name = field::PRICE_PARAM;
/// On in every item's pouch content and off in every field drop's
/// (`actor::OBJ_ARROW_FIRE`). A pickup stand-in with it on opened its get window
/// and gave nothing. Off, the Fire Arrow and Hookshot reached the
/// pouch (Mac, 2026-11-15). A shop grants by name, and keeps the item's.
pub(crate) const COUNT_CHECK: &Name = field::IS_COUNT_CHECK_ON_FIRST_GET;
pub(crate) const BUYING: &Name = field::BUYING_PRICE;
/// The template's own, which stays when the item's table replaces the rest.
pub(crate) const PUT_IN_POUCH: &Name = field::ITEM_PUT_IN_POUCH_PARAM;
pub const PARENT: &str = "$parent";
/// The table parts that make a pickup fall, bounce and land.
pub(crate) const FALLS: [&Name; 2] = [
    field::GAME_PHYSICS_CONTROLLER_PARAM,
    field::DROP_BOUND_PARAM,
];
pub(crate) const PHYSICS: &Name = field::PHYSICS_REF;

pub(crate) const ACTOR_INFO: &str = "RSDB/ActorInfo.Product.111.rstbl.byml.zs";
pub(crate) const GAME_ACTOR_INFO: &str = "RSDB/GameActorInfo.Product.111.rstbl.byml.zs";
pub const POUCH_ACTOR_INFO: &str = "RSDB/PouchActorInfo.Product.111.rstbl.byml.zs";
/// `ActorInfo` fields that follow the model, the actor's name first.
pub(crate) const MODEL_FIELDS: [&Name; 6] = [
    flag::ACTOR_NAME,
    ANIMATIONS,
    field::FMDB_NAME,
    field::MODEL_PROJECT_NAME,
    field::MODEL_AABB_MAX,
    field::MODEL_AABB_MIN,
];
/// `ActorInfo` heaps, sized for the bigger of the template and the item.
pub(crate) const HEAPS: [&Name; 2] = [
    field::INSTANCE_HEAP_SIZE,
    field::PRE_ACTOR_RENDER_INFO_HEAP_SIZE,
];

/// A pack file's path as a `$parent` names it: `Work/…`, text YAML.
pub(crate) fn work(path: &str) -> String {
    let stem = path.strip_suffix(".bgyml").unwrap_or(path);
    format!("Work/{stem}.gyml")
}

/// The model `item` shows, from its `ActorInfo` row.
pub(crate) fn model(actor: &BymlDoc, item: &str) -> Result<Option<String>> {
    let item_row = row(actor, item)?;
    Ok((item_row.get(ARCHIVE.get()).and_then(|m| m.as_string().ok())).map(|m| m.to_string()))
}

/// The model file an actor pack shows: its model info's project and
/// model names, as in `Model/PROJECT.MODEL.bfres.zs`.
pub fn model_file(pack: &ActorPack) -> Result<Option<(String, String)>> {
    let info = resolved(pack, &path_of(pack, MODEL)?)?;
    let name = |key: &Name| {
        info.get(key.get())
            .and_then(|v| v.as_string().ok())
            .map(|v| v.to_string())
    };
    Ok(name(field::MODEL_PROJECT_NAME).zip(name(field::FMDB_NAME)))
}

/// The pose archive of `model`'s own.
pub(crate) fn own_pose(model: &str) -> String {
    format!("{model}{OWN_POSE}")
}

/// A param file's path, made into the reference that names it.
pub(crate) fn reference(path: &str) -> Byml {
    Byml::String(format!("?{path}").into())
}

/// The string under `key` in a param's `Components`.
pub(crate) fn component(param: &BymlMap, key: &str) -> Option<String> {
    crate::items::component(param, key).map(str::to_owned)
}

pub(crate) fn components(param: &BymlMap) -> Result<BymlMap> {
    Ok(param
        .get(COMPONENTS)
        .map(|c| c.as_map().cloned())
        .transpose()?
        .unwrap_or_default())
}

pub(crate) fn doc(map: BymlMap, like: &BymlDoc) -> BymlDoc {
    BymlDoc {
        root: Byml::Map(map),
        endian: like.endian,
        version: like.version,
    }
}

pub(crate) fn actor_path(pack: &str) -> String {
    format!("Actor/{pack}.engine__actor__ActorParam.bgyml")
}

/// The pack file a component of `pack`'s resolved ActorParam names.
pub(crate) fn path_of(pack: &ActorPack, key: &str) -> Result<String> {
    let param = pack
        .actor_param()?
        .with_context(|| format!("no {}", field::ACTOR_PARAM))?;
    let r = component(&param, key).with_context(|| format!("{} has no {key}", pack.name))?;
    Ok(pack_path(&r))
}

/// The `EventSetting` row the `EventName` of `pack`'s table component
/// `key` names: a song's event at a cow, a sign's read.
pub(crate) fn event_in(pack: &ActorPack, key: &str) -> Result<String> {
    let table = resolved(pack, &path_of(pack, TABLE)?)?;
    let param = component(&table, key).with_context(|| format!("{} has no {key}", pack.name))?;
    let param = resolved(pack, &pack_path(&param))?;
    let name = (param.get(crate::known::flow::EVENT_NAME.get()))
        .and_then(|n| n.as_string().ok())
        .with_context(|| format!("{} names no event", pack.name))?;
    let stem = name.rsplit('/').next().unwrap_or(name);
    Ok(stem.split('.').next().unwrap_or(stem).to_owned())
}

/// What `actor` sells for on a shelf: its table's price, as bought.
pub(crate) fn buying_price(romfs: &Romfs, actor: &str) -> Result<i32> {
    let pack = ActorPack::load(romfs, actor)?;
    let table = resolved(&pack, &path_of(&pack, TABLE)?)?;
    let price =
        component(&table, PRICE).with_context(|| format!("{actor}'s table has no price"))?;
    match resolved(&pack, &pack_path(&price))?.get(BUYING.get()) {
        Some(Byml::I32(rupees)) => Ok(*rupees),
        other => bail!("{actor}'s price is {other:?}"),
    }
}

pub(crate) fn resolved(pack: &ActorPack, path: &str) -> Result<BymlMap> {
    pack.resolve(path)?
        .with_context(|| format!("{} has no {path}", pack.name))
}

/// A file of `pack`, borrowed.
pub(crate) fn bytes<'a>(pack: &'a ActorPack, path: &str) -> Result<&'a [u8]> {
    (pack.raw(path)).with_context(|| format!("{} has no {path}", pack.name))
}

pub(crate) fn raw(pack: &ActorPack, path: &str) -> Result<Vec<u8>> {
    Ok(bytes(pack, path)?.to_vec())
}

/// A file of a pack: its path, its bytes, and its bytes edited.
pub(crate) type Edit = (String, Vec<u8>, Vec<u8>);

/// The file of `pack`'s component `at`, run through `edit` with its
/// resolved values and its own.
pub(crate) fn component_edited(
    pack: &ActorPack,
    param: &BymlMap,
    at: &Name,
    edit: impl FnOnce(&BymlMap, &mut BymlMap) -> Result<()>,
) -> Result<Edit> {
    let file =
        component(param, at).with_context(|| format!("{} has no {}", pack.name, at.get()))?;
    let path = pack_path(&file);
    let old = raw(pack, &path)?;
    let mut doc = BymlDoc::parse(&old)?;
    edit(&resolved(pack, &path)?, doc.root.as_mut_map()?)?;
    Ok((path, old, doc.to_binary()))
}

/// A pouch content's `PouchActor`, naming actor `name`.
pub(crate) fn pouch_actor(name: &str) -> Byml {
    Byml::String(format!("Work/Actor/{name}.engine__actor__ActorParam.gyml").into())
}

/// Point `refs`' `key` at the file `lender`'s ActorParam names there, and
/// copy that file into `writer` when `lender`'s pack holds it.
pub(crate) fn lend(
    writer: &mut SarcWriter,
    refs: &mut BymlMap,
    key: &str,
    lender: &ActorPack,
) -> Result<()> {
    let param = lender
        .actor_param()?
        .with_context(|| format!("no {}", field::ACTOR_PARAM))?;
    let r = component(&param, key).with_context(|| format!("{} has no {key}", lender.name))?;
    if let Some((path, data)) = lender.find(&r) {
        writer.add_file(path, data.to_vec());
    }
    refs.insert(key.into(), Byml::String(r.into()));
    Ok(())
}

/// `param` with its `Components` entry `key` pointing at `path`.
pub(crate) fn with_ref(param: &BymlMap, key: &str, path: &str) -> Result<BymlMap> {
    let mut param = param.clone();
    let mut refs = components(&param)?;
    refs.insert(key.into(), reference(path));
    param.insert(COMPONENTS.into(), Byml::Map(refs));
    Ok(param)
}

/// `path` with its file named `name`, keeping its folder and type.
pub(crate) fn renamed(path: &str, name: &str) -> String {
    let (dir, file) = path.rsplit_once('/').unwrap_or(("", path));
    let kind = file.split_once('.').map_or("", |(_, kind)| kind);
    format!("{dir}/{name}.{kind}")
}

pub fn float(b: &Byml) -> Option<f32> {
    match b {
        Byml::Float(f) => Some(*f),
        Byml::Double(f) => Some(*f as f32),
        Byml::I32(_) | Byml::U32(_) | Byml::I64(_) | Byml::U64(_) => Some(number(b) as f32),
        _ => None,
    }
}
