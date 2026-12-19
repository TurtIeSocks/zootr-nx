//! What a seed with cows writes outside the flows: a clone pack and its
//! rows per plain cow, a gold copy's per cow, their events' rows, the
//! placements swapped to them, and the cows' Bools.

use anyhow::{Context, Result, ensure};
use ounce_formats::{ActorPack, Byml, BymlDoc, ModBuilder, Romfs, pack_path};

use super::{Cow, EVENT_NAME, PLAIN, REPLACE, event_of, look};
use crate::checks::GYAML;
use crate::copies::model_info;
use crate::known::field;
use crate::rsdb::Events;
use crate::standins::{
    MODEL, TABLE, Tables, actor_path, component, doc, path_of, raw, with_ref, write_clone,
};

/// Placement fields, as `HASH.PATH=VALUE`: every placement of a cow swapped
/// to its gold copy, and its twin to its clone when it's a plain cow.
pub fn fields(cows: &[Cow]) -> Result<Vec<String>> {
    let mut fields = Vec::new();
    for c in cows {
        let gold = c.gold_look()?;
        for p in &c.placements {
            fields.push(format!("{}.{GYAML}={gold}", p.hash));
            if c.plain() {
                let twin = look::twin(p.hash);
                fields.push(format!("{twin}.{GYAML}={}", c.clone_name()));
            }
        }
    }
    Ok(fields)
}

/// The Bools the cows' entries ask, one per cow.
pub fn flags(cows: &[Cow]) -> Vec<String> {
    cows.iter().map(Cow::flag).collect()
}

/// A clone pack and its actor rows per plain cow, a gold copy's per cow,
/// and their events' rows.
pub fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    events: &mut Events,
    cows: &[Cow],
) -> Result<()> {
    if cows.is_empty() {
        return Ok(());
    }
    let plain = ActorPack::load(romfs, PLAIN)?;
    let plain_event = event_of(&plain)?;
    // A named cow's pack carries the same extra files a clone does, so its
    // rows fit the clone.
    let like = cows
        .iter()
        .find(|c| !c.plain())
        .map_or(&**PLAIN, |c| c.actor());
    let gold = crate::marks::cow()?;
    for cow in cows {
        let (template, event, like) = match cow.plain() {
            true => {
                let name = cow.clone_name();
                clone(builder, &plain, &plain_event, &name, &cow.event, None)?;
                tables.copy(&name, like)?;
                events.copy(&cow.event, &plain_event)?;
                (&plain, &plain_event, like)
            }
            false => (
                &ActorPack::load(romfs, cow.actor())?,
                &cow.event,
                cow.actor(),
            ),
        };
        let name = cow.gold_look()?;
        clone(
            builder,
            template,
            event,
            &name,
            &cow.gold_event(),
            Some(&gold),
        )?;
        tables.copy(&name, like)?;
        tables.point_at(&name, &gold.0, &gold.1)?;
        events.copy(&cow.gold_event(), event)?;
    }
    Ok(())
}

/// Pack `name`: `template`'s, plus its own actor, table and song event
/// param naming `event` in place of `template_event`, as a named cow's pack
/// has, and its own ModelInfo naming `model`'s project and fmdb, if given.
fn clone(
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
        .get(&**EVENT_NAME)
        .and_then(|n| n.as_string().ok())
        .context("the plain song event names no event")?
        .to_string();
    let event = renamed_event(&old, template_event, event)?;
    replace.insert((&**EVENT_NAME).into(), Byml::String(event.into()));

    let mut files = vec![
        (new_table, doc(table, &table_doc), template_table),
        (new_replace, doc(replace, &replace_doc), template_replace),
    ];
    if let Some((project, fmdb)) = model {
        let info = model_info(template, name, project, fmdb)?;
        actor = with_ref(&actor, MODEL, &info.0)?;
        files.push(info);
    }
    files.insert(
        0,
        (actor_path(name), doc(actor, &actor_doc), template_actor),
    );
    write_clone(builder, template, name, files)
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
