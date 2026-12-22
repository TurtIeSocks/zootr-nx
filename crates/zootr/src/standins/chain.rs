//! The drop a breakable's step stand-in leaves as it expires: its
//! holder's next step, where it lay. The shared drop graph turns the drop
//! on only as a stale step dies (`pickups::stale`), so a take drops
//! nothing. The drop is a pot's Red Rupee drop, its own copy named for
//! the stand-in and pointed at the next step's actor.

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc};
use ounce_romfs::{ActorPack, ModBuilder, pack_path};
use roead::sarc::SarcWriter;

use super::BymlMap;
use crate::actors::{actor_path, raw, reference, work};
use crate::known::{Name, field};

/// What a step stand-in drops as it expires.
pub struct Then<'a> {
    /// Its holder's next step's actor.
    pub next: &'a str,
    /// The pack the drop is copied from: one with the Red Rupee drop.
    pub like: &'a ActorPack,
}

/// The drop parameters every pack has, which name the drop blackboard.
const DEFAULT: &str = "Default";

/// The path of `kind`'s file named `name`, in `folder`, `module` its
/// class's namespace.
fn path(folder: &str, kind: &Name, module: &str, name: &str) -> String {
    format!("{folder}/{kind}/{name}.{module}__{kind}.bgyml")
}

pub(crate) fn param(name: &str) -> String {
    path("Component", field::DROP_PARAM, "game__component", name)
}

fn table(name: &str) -> String {
    path("Drop", field::DROP_TABLE, "game__drop", name)
}

fn sub_table(name: &str) -> String {
    path("Drop", field::DROP_SUB_TABLE, "game__drop", name)
}

/// A drop sub-table's rows: its items and its candidates, each a list of
/// rows or one.
const ROWS: [&Name; 3] = [
    field::ITEMS,
    field::ITEMS_MAX_FIRST_CANDIDATE,
    field::ITEMS_MAX_THIRD_CANDIDATE,
];

/// Runs `one` on each of drop sub-table `sub`'s [`ROWS`].
pub(crate) fn each_row(
    sub: &mut BymlMap,
    mut one: impl FnMut(&mut Byml) -> Result<()>,
) -> Result<()> {
    for key in ROWS {
        match sub.get_mut(key.get()) {
            Some(Byml::Array(a)) => a.iter_mut().try_for_each(&mut one)?,
            Some(e @ Byml::Map(_)) => one(e)?,
            _ => {}
        }
    }
    Ok(())
}

fn text(s: &str) -> Byml {
    Byml::String(s.into())
}

/// Give `name`'s pack, being written in `writer`, a drop of `then.next`,
/// and point its `refs` at it. Without `then`, nothing changes.
pub(super) fn add(
    then: Option<&Then>,
    name: &str,
    refs: &mut BymlMap,
    writer: &mut SarcWriter,
    builder: &mut ModBuilder,
) -> Result<()> {
    let Some(then) = then else {
        return Ok(());
    };
    let like = then.like;
    let red = field::DROP_RUPEE_RED2.get();
    let doc = |path: &str| BymlDoc::parse(&raw(like, path)?);

    let mut drop = doc(&param(DEFAULT))?;
    let blackboard = (drop.root.as_map()?.get(field::BLACKBOARD_TABLE_REF.get()))
        .and_then(|b| b.as_string().ok())
        .map(|b| pack_path(b))
        .with_context(|| format!("{}'s drop names no blackboard", like.name))?;
    let lists = |path: String| Byml::Array(vec![text(&work(&path))]);
    let tables = field::DROP_TABLE_RESOURCE_LIST.get();
    drop.root
        .as_mut_map()?
        .insert(tables.into(), lists(table(name)));

    let mut listed = doc(&table(red))?;
    let m = listed.root.as_mut_map()?;
    m.insert(field::DROP_TABLE_NAME.get().into(), text(name));
    m.insert(field::SUB_TABLE_LIST.get().into(), lists(sub_table(name)));

    let mut sub = doc(&sub_table(red))?;
    let next = text(&work(&actor_path(then.next)));
    let one = |e: &mut Byml| -> Result<()> {
        let e = e.as_mut_map()?;
        e.insert(field::DROP_ACTOR_NAME.get().into(), next.clone());
        e.insert(field::DROP_CREATE_COUNT.get().into(), Byml::I32(1));
        Ok(())
    };
    each_row(sub.root.as_mut_map()?, one)?;

    let files = [
        (param(name), param(DEFAULT), drop),
        (table(name), table(red), listed),
        (sub_table(name), sub_table(red), sub),
    ];
    for (path, like_path, data) in files {
        let data = data.to_binary();
        let like_size = raw(like, &like_path)?.len();
        builder.add_entry(&path, &like_path, like_size, data.len())?;
        writer.add_file(path, data);
    }
    // The vanilla blackboard, which the size table already lists.
    if writer.get_file(blackboard.as_str()).is_none() {
        writer.add_file(blackboard.clone(), raw(like, &blackboard)?);
    }
    refs.insert(field::DROP_REF.get().into(), reference(&param(name)));
    Ok(())
}
