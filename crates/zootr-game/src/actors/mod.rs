//! An actor as the game's files hold it: its pack's params, one naming the
//! next, and its rows in the RSDB tables. Reads them, edits them and clones
//! them under another name.

use anyhow::{Context, Result, bail};
use ounce_formats::{Byml, BymlDoc, BymlMap, Fields, paths};
use ounce_romfs::{ActorPack, ModBuilder, Romfs, actor_ref, pack_file, pack_path};
use roead::sarc::SarcWriter;
pub use zootr_raw::params::COMPONENTS;

use crate::known::{ActorName, ItemName, Name, actor, field};

mod clone;
mod tables;

pub use crate::rsdb::{insert, number, row, row_id};
pub use clone::{Added, CopyFile, clone_pack, write_clone};
pub use tables::{PLAIN_DEAL, Tables, runs, target};

/// How every enemy's name starts.
pub const ENEMY: &str = "Enemy_";
/// An ActorParam's model info component.
pub const MODEL: &Name = field::MODEL_INFO_REF;
/// An ActorParam's animation component.
pub const ANIMATION: &Name = field::ANIMATION_REF;
/// The animation archives an actor plays from, in its AnimationParam and
/// its `ActorInfo` row alike.
pub const ANIMATIONS: &Name = field::ANIMATION_RESOURCES;
/// A model info's field naming its model project.
pub const ARCHIVE: &Name = field::MODEL_PROJECT_NAME;
/// An item's own pose archive is its model's name and this.
pub const OWN_POSE: &str = "_Animation";
/// An ActorParam's pouch content component.
pub const POUCH: &Name = field::POUCH_CONTENT_REF;
/// An ActorParam's component listing its game parameter files.
pub const TABLE: &Name = field::GAME_PARAMETER_TABLE_REF;
/// An ActorParam's component saying what of it is saved.
pub const RESPAWN: &Name = field::ACTOR_GAME_DATA_SETTING;
/// The game's setting file that saves nothing of an actor.
pub const NO_RESPAWN: &str =
    "?Component/ActorGameDataSetting/NoRespawn.game__component__ActorGameDataSetting.bgyml";
/// A pouch content's field naming the actor the pouch gets.
pub const POUCH_ACTOR: &Name = field::POUCH_ACTOR;
/// A parameter table's entry for the price file.
pub const PRICE: &Name = field::PRICE_PARAM;
/// On in every item's pouch content and off in every field drop's
/// (`item::OBJ_ARROW_FIRE`). A pickup stand-in with it on opened its get window
/// and gave nothing. Off, the Fire Arrow and Hookshot reached the
/// pouch (Mac, 2026-11-15). A shop grants by name, and keeps the item's.
pub const COUNT_CHECK: &Name = field::IS_COUNT_CHECK_ON_FIRST_GET;
/// A price file's field for what a shop asks.
pub const BUYING: &Name = field::BUYING_PRICE;
/// The template's own, which stays when the item's table replaces the rest.
pub const PUT_IN_POUCH: &Name = field::ITEM_PUT_IN_POUCH_PARAM;
pub use ounce_romfs::{PARENT, actor_path, work};
/// The table parts that make a pickup fall, bounce and land.
pub const FALLS: [&Name; 2] = [
    field::GAME_PHYSICS_CONTROLLER_PARAM,
    field::DROP_BOUND_PARAM,
];
/// An ActorParam's physics component.
pub const PHYSICS: &Name = field::PHYSICS_REF;

/// The table with a row of model and memory facts for each actor.
pub const ACTOR_INFO: &str = "RSDB/ActorInfo.Product.111.rstbl.byml.zs";
/// The table the game asks about an actor's saved state.
pub const GAME_ACTOR_INFO: &str = "RSDB/GameActorInfo.Product.111.rstbl.byml.zs";
/// The table with a row for each actor the pouch can hold.
pub const POUCH_ACTOR_INFO: &str = "RSDB/PouchActorInfo.Product.111.rstbl.byml.zs";
/// `ActorInfo` fields that follow the model, the actor's name first.
pub(crate) const MODEL_FIELDS: [&Name; 6] = [
    field::ACTOR_NAME,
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

/// The path in a pack of `kind`'s file named `name`, in `folder`, `module`
/// its class's namespace.
pub fn param_path(folder: &str, kind: &Name, module: &str, name: &str) -> String {
    format!("{folder}/{kind}/{name}.{module}__{kind}.bgyml")
}

/// [`param_path`] of a component of the game's, which most are.
pub fn component_path(kind: &Name, name: &str) -> String {
    param_path("Component", kind, "game__component", name)
}

/// The model `item` shows, from its `ActorInfo` row.
pub fn model(actor: &BymlDoc, item: &ItemName) -> Result<Option<String>> {
    let item_row = row(actor, item)?;
    Ok((item_row.text(ARCHIVE)).map(|m| m.to_string()))
}

/// The model file an actor pack shows: its model info's project and
/// model names, as in `Model/PROJECT.MODEL.bfres.zs`.
pub fn shown_model(pack: &ActorPack) -> Result<Option<(String, String)>> {
    let info = resolved(pack, &path_of(pack, MODEL)?)?;
    let name = |key: &Name| info.text(key).map(|v| v.to_string());
    Ok(name(field::MODEL_PROJECT_NAME).zip(name(field::FMDB_NAME)))
}

/// The pose archive of `model`'s own.
pub fn own_pose(model: &str) -> String {
    format!("{model}{OWN_POSE}")
}

/// A param file's path, made into the reference that names it.
pub fn reference(path: &str) -> Byml {
    Byml::String(format!("?{path}").into())
}

/// The string under `key` in a param's `Components`.
pub fn component(param: &BymlMap, key: &str) -> Option<String> {
    crate::items::component(param, key).map(str::to_owned)
}

/// A param's `Components`, empty when it has none.
pub fn components(param: &BymlMap) -> Result<BymlMap> {
    Ok(param
        .get(COMPONENTS)
        .map(|c| c.as_map().cloned())
        .transpose()?
        .unwrap_or_default())
}

/// `map` as a document written the way `like` is.
pub fn doc(map: BymlMap, like: &BymlDoc) -> BymlDoc {
    BymlDoc {
        root: Byml::Map(map),
        endian: like.endian,
        version: like.version,
    }
}

/// What `key` names in `pack`'s own ActorParam.
fn own_ref(pack: &ActorPack, key: &str) -> Result<String> {
    component(&pack.param()?, key).with_context(|| format!("{} has no {key}", pack.name))
}

/// The pack file a component of `pack`'s resolved ActorParam names.
pub fn path_of(pack: &ActorPack, key: &str) -> Result<String> {
    Ok(pack_path(&own_ref(pack, key)?))
}

/// What `pack`'s table component `key` holds.
pub fn in_table(pack: &ActorPack, key: &str) -> Result<BymlMap> {
    let table = resolved(pack, &path_of(pack, TABLE)?)?;
    let param = component(&table, key).with_context(|| format!("{} has no {key}", pack.name))?;
    resolved(pack, &pack_path(&param))
}

/// The `EventSetting` row the `EventName` of `pack`'s table component
/// `key` names: a song's event at a cow, a sign's read.
pub fn event_in(pack: &ActorPack, key: &str) -> Result<String> {
    let param = in_table(pack, key)?;
    let name = (param.get(crate::known::field::EVENT_NAME.get()))
        .and_then(|n| n.as_string().ok())
        .with_context(|| format!("{} names no event", pack.name))?;
    Ok(paths::stem(name).to_owned())
}

/// The `EventSetting` row a song runs at `pack`'s actor.
pub fn event_of(pack: &ActorPack) -> Result<String> {
    event_in(pack, field::REPLACE_EVENT_PARAM)
}

/// What `actor` sells for on a shelf: its table's price, as bought.
pub fn buying_price(romfs: &Romfs, actor: &str) -> Result<i32> {
    let pack = ActorPack::load(romfs, actor)?;
    let table = resolved(&pack, &path_of(&pack, TABLE)?)?;
    let price =
        component(&table, PRICE).with_context(|| format!("{actor}'s table has no price"))?;
    match resolved(&pack, &pack_path(&price))?.get(BUYING.get()) {
        Some(Byml::I32(rupees)) => Ok(*rupees),
        other => bail!("{actor}'s price is {other:?}"),
    }
}

/// The param at `path` in `pack` with its parents merged in.
pub fn resolved(pack: &ActorPack, path: &str) -> Result<BymlMap> {
    pack.resolve(path)?
        .with_context(|| format!("{} has no {path}", pack.name))
}

/// The controller set file `pack`'s physics names: its bodies, sensors and
/// shapes.
pub fn controller_set(pack: &ActorPack) -> Result<String> {
    let physics = resolved(pack, &path_of(pack, field::PHYSICS_REF)?)?;
    let at = physics
        .get(field::CONTROLLER_SET_PATH.get())
        .context("no controller set")?
        .as_string()?;
    Ok(pack_path(at))
}

/// A file of `pack`, borrowed.
pub fn bytes<'a>(pack: &'a ActorPack, path: &str) -> Result<&'a [u8]> {
    (pack.raw(path)).with_context(|| format!("{} has no {path}", pack.name))
}

/// A copy of a file of `pack`.
pub fn raw(pack: &ActorPack, path: &str) -> Result<Vec<u8>> {
    Ok(bytes(pack, path)?.to_vec())
}

/// A file of a pack: its path, its bytes, and its bytes edited.
pub type Edit = (String, Vec<u8>, Vec<u8>);

/// Link's packs. They hold many of his files in common, and the game keeps
/// the copy of whichever loads first, so an edit goes to each.
pub const LINK: [&ActorName; 3] = [actor::PLAYER_BASE, actor::PLAYER_CHILD, actor::PLAYER_ADULT];

/// The other packs with files of his: the pause menu's Link of each age, and
/// Dark Link.
const LIKE_LINK: [&ActorName; 3] = [
    actor::POUCH_PLAYER_CHILD,
    actor::POUCH_PLAYER_ADULT,
    actor::ENEMY_MIDDLE_BOSS_DARK_LINK,
];

/// Writes `pack` back to the mod with `edits` made, each file's memory
/// grown by what it gained. An edit of one of [`LINK`]'s goes to every other
/// pack holding its file.
pub fn rewrite(
    builder: &mut ModBuilder,
    pack: &ActorPack,
    edits: impl IntoIterator<Item = Edit>,
) -> Result<()> {
    let edits = edits.into_iter().map(|edit| (edit, 0));
    rewrite_with(builder, pack, edits)
}

/// [`rewrite`], each edit with how many bytes more than its own it needs.
pub fn rewrite_with(
    builder: &mut ModBuilder,
    pack: &ActorPack,
    edits: impl IntoIterator<Item = (Edit, usize)>,
) -> Result<()> {
    let mut new = Vec::new();
    for ((path, old, data), slack) in edits {
        builder.resize(&path, old.len(), data.len() + slack)?;
        new.push((path, data));
    }
    if LINK.iter().any(|who| who.get() == pack.name) {
        let others = LINK.iter().chain(&LIKE_LINK);
        for who in others.filter(|who| who.get() != pack.name) {
            let other = builder.pack(who)?;
            let held = new.iter().filter(|(path, _)| other.raw(path).is_some());
            let held: Vec<_> = held.cloned().collect();
            if !held.is_empty() {
                write_with(builder, &other, held)?;
            }
        }
    }
    write_with(builder, pack, new)
}

/// Writes `pack` back with `files` over its own.
fn write_with(
    builder: &mut ModBuilder,
    pack: &ActorPack,
    files: Vec<(String, Vec<u8>)>,
) -> Result<()> {
    let mut writer = pack.writer();
    writer.add_files(files);
    builder.write(&pack_file(&pack.name), &writer.to_binary())
}

/// The file of `pack`'s component `at`, run through `edit` with its
/// resolved values and its own.
pub fn component_edited(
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
pub fn pouch_actor(name: &str) -> Byml {
    Byml::String(actor_ref(name).into())
}

/// Point `refs`' `key` at the file `lender`'s ActorParam names there, and
/// copy that file into `writer` when `lender`'s pack holds it.
pub fn lend(
    writer: &mut SarcWriter,
    refs: &mut BymlMap,
    key: &str,
    lender: &ActorPack,
) -> Result<()> {
    let r = own_ref(lender, key)?;
    if let Some((path, data)) = lender.find(&r) {
        writer.add_file(path, data.to_vec());
    }
    refs.insert(key.into(), Byml::String(r.into()));
    Ok(())
}

/// `param` with its `Components` entry `key` pointing at `path`.
pub fn with_ref(param: &BymlMap, key: &str, path: &str) -> Result<BymlMap> {
    let mut param = param.clone();
    let mut refs = components(&param)?;
    refs.insert(key.into(), reference(path));
    param.insert(COMPONENTS.into(), Byml::Map(refs));
    Ok(param)
}

/// `path` with its file named `name`, keeping its folder and type.
pub fn renamed(path: &str, name: &str) -> String {
    let (dir, file) = path.rsplit_once('/').unwrap_or(("", path));
    let kind = file.split_once('.').map_or("", |(_, kind)| kind);
    format!("{dir}/{name}.{kind}")
}

/// Any number as an f32.
pub fn float(b: &Byml) -> Option<f32> {
    match b {
        Byml::Float(f) => Some(*f),
        Byml::Double(f) => Some(*f as f32),
        Byml::I32(_) | Byml::U32(_) | Byml::I64(_) | Byml::U64(_) => Some(number(b) as f32),
        _ => None,
    }
}
