//! A song played at an actor runs the `EventSetting` row its
//! `ReplaceEventParam` names. A clone of the actor naming a row of its own
//! runs an event of its own: each plain cow's milk, each Gossip Stone over a
//! dealt fairy.

use std::collections::BTreeMap;

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlDoc, Fields, Flowchart};
use ounce_romfs::{ActorPack, ModBuilder, pack_path};

use crate::actors::{
    CopyFile, MODEL, TABLE, actor_path, component, doc, path_of, raw, with_ref, write_clone,
};
use crate::copies::model_info;
use crate::flows;
use crate::known::{Name, field};

pub(crate) const REPLACE: &Name = field::REPLACE_EVENT_PARAM;
pub(crate) const EVENT_NAME: &Name = crate::known::field::EVENT_NAME;

pub(crate) use crate::actors::{event_of, runs, target};

/// Pack `name`: `template`'s, plus its own actor, table and song event
/// param naming `event` in place of `template_event` in each of its fields,
/// as a named cow's pack has, and its own ModelInfo naming `model`'s project and fmdb, if given.
pub(crate) fn clone(
    builder: &mut ModBuilder,
    template: &ActorPack,
    template_event: &str,
    name: &str,
    event: &str,
    model: Option<&(String, String)>,
) -> Result<()> {
    let template_actor = actor_path(&template.name);
    let template_table = path_of(template, TABLE)?;
    let table_doc = BymlDoc::parse(&raw(template, &template_table)?)?;
    let template_replace = {
        let table = table_doc.root.as_map()?;
        let r = component(table, REPLACE).context("the plain table has no song event")?;
        pack_path(&r)
    };
    let new_table = format!(
        "{}/{}/{name}.engine__actor__GameParameterTable.bgyml",
        field::GAME_PARAMETER,
        field::GAME_PARAMETER_TABLE
    );
    let new_replace = format!(
        "{}/{}/{name}.game__ocarina__ReplaceEventParam.bgyml",
        field::GAME_PARAMETER,
        field::REPLACE_EVENT_PARAM
    );

    let actor_doc = BymlDoc::parse(&raw(template, &template_actor)?)?;
    let mut actor = with_ref(actor_doc.root.as_map()?, TABLE, &new_table)?;
    let table = with_ref(table_doc.root.as_map()?, REPLACE, &new_replace)?;
    let replace_doc = BymlDoc::parse(&raw(template, &template_replace)?)?;
    let mut replace = replace_doc.root.as_map()?.clone();
    let old = replace
        .text(EVENT_NAME)
        .context("the plain song event names no event")?
        .to_string();
    let event = renamed_event(&old, template_event, event)?;
    // A song spot runs the row its second field names: both name the clone's.
    let second = &**crate::known::field::EVENT_NAME_FOR_REPLACE_EVENT;
    if replace.contains_key(second) {
        replace.insert(second.into(), Byml::String(event.clone().into()));
    }
    replace.insert((&**EVENT_NAME).into(), Byml::String(event.into()));

    let mut files = vec![
        CopyFile {
            path: new_table,
            doc: doc(table, &table_doc),
            like: template_table,
        },
        CopyFile {
            path: new_replace,
            doc: doc(replace, &replace_doc),
            like: template_replace,
        },
    ];
    if let Some((project, fmdb)) = model {
        let info = model_info(template, name, project, fmdb)?;
        actor = with_ref(&actor, MODEL, &info.path)?;
        files.push(info);
    }
    let actor = CopyFile {
        path: actor_path(name),
        doc: doc(actor, &actor_doc),
        like: template_actor,
    };
    files.insert(0, actor);
    write_clone(builder, template, name, files)
}

/// Copy `flow`'s entry `from` to `entry`, for clone `to` of `actor`: the
/// flow learns the clone's name, as it knows `actor`'s. The copied events,
/// by the events they copy.
pub(crate) fn copy_entry(
    flow: &mut Flowchart,
    from: &str,
    entry: &str,
    actor: &str,
    to: &str,
) -> Result<BTreeMap<u16, u16>> {
    let copy = flows::copy_entry(flow, from, entry)?;
    let named = (flow.actors.iter()).find(|a| a.name == *actor && a.secondary_name.is_empty());
    let mut named = named
        .with_context(|| format!("{} has no {actor}", flow.name))?
        .clone();
    (named.name, named.actions, named.queries) = (to.to_owned(), vec![], vec![]);
    flow.actors.push(named);
    Ok(copy)
}

/// The plain song event's name `old` with its event `from` swapped for `to`.
/// An error if `old` doesn't name `from`: the clone would run the plain cow's
/// event.
fn renamed_event(old: &str, from: &str, to: &str) -> Result<String> {
    let from = format!("/{from}.");
    ensure!(
        old.contains(&from),
        "the plain song event {old} has no {from}"
    );
    Ok(old.replacen(&from, &format!("/{to}."), 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clone_runs_its_own_song_event() {
        let old = "Fake/Path/FakeGiveMilk.game__FakeEvent.bgyml";
        assert_eq!(
            renamed_event(old, "FakeGiveMilk", "FakeCowSong").unwrap(),
            "Fake/Path/FakeCowSong.game__FakeEvent.bgyml"
        );
        assert!(renamed_event("FakeGiveMilk.bgyml", "FakeGiveMilk", "FakeCowSong").is_err());
    }
}
