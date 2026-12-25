//! The flag map's edges from what a placement plays: an `EventSetting`
//! row its `Dynamic` params name (a scrub's `DamageEventName`), or the one
//! its actor's pack names to play (a Triforce mark's song), from its own
//! code.

use std::collections::HashMap;

use anyhow::Result;
use ounce_formats::{BymlDoc, Fields, par_map, paths};
use ounce_romfs::{ActorPack, Romfs};
use roead::sarc::Sarc;

use super::{Graph, Kind, Link, placement_name};
use crate::checks::{GYAML, actors, banc_files, hash_of, str_field};
use crate::events::Flows;
use crate::items::follow;
use crate::known::{AreaName, field};

/// The end of every param key that names an event.
const EVENT_NAME: &str = "EventName";

/// One placement naming an event: its actor, hash, area, param and event.
type Names = (String, u64, AreaName, String, String);

/// Adds each placement that names an event row, or whose actor's pack
/// names one (`events`, by actor), as playing it.
pub(super) fn add(
    g: &mut Graph,
    romfs: &Romfs,
    flows: &Flows,
    events: &HashMap<String, String>,
) -> Result<()> {
    let files = banc_files(romfs)?;
    let found = par_map(&files, |rel| names(romfs, rel, flows, events));
    for names in found {
        for (actor, hash, area, param, event) in names? {
            let place = g.node(Kind::Placement, &placement_name(&actor, hash), || {
                Some(format!("in {area}"))
            });
            let row = g.node(Kind::Event, &event, || None);
            g.edge(place, row, Link::Plays, param, &area, None);
        }
    }
    Ok(())
}

/// The event row the pack `sarc` (actor `actor`'s, `data` its bytes)
/// names in its `ReplaceEventParam`, by the path of the row's file: what
/// playing at the actor runs. `None` for a pack with none.
pub(super) fn replaced(actor: &str, sarc: &Sarc, data: &[u8]) -> Result<Option<String>> {
    let replace = field::REPLACE_EVENT_PARAM.get();
    let has = |name: Option<&str>| name.is_some_and(|n| n.contains(replace));
    if !sarc.files().any(|f| has(f.name)) {
        return Ok(None);
    }
    let pack = ActorPack::from_bytes(actor, data.to_vec())?;
    let Some(param) = pack.actor_param()? else {
        return Ok(None);
    };
    let Some(table) = follow(&pack, &param, field::GAME_PARAMETER_TABLE_REF)? else {
        return Ok(None);
    };
    let Some(row) = follow(&pack, &table, replace)? else {
        return Ok(None);
    };
    let path = row.text(field::EVENT_NAME);
    Ok(path.map(|p| paths::stem(p).to_owned()))
}

/// The placements in `rel` that name an event row, or whose actor's pack
/// does, skipping files that say neither unparsed.
fn names(
    romfs: &Romfs,
    rel: &str,
    flows: &Flows,
    events: &HashMap<String, String>,
) -> Result<Vec<Names>> {
    let data = romfs.read(rel)?;
    let says = |text: &str| memchr::memmem::find(&data, text.as_bytes()).is_some();
    if !says(EVENT_NAME) && !events.keys().any(|a| says(a)) {
        return Ok(Vec::new());
    }
    let doc = BymlDoc::parse(&data)?;
    let area = AreaName::of(crate::checks::area_of(rel));
    let mut out = Vec::new();
    for a in actors(&doc.root)? {
        let (Some(actor), Some(hash), Ok(map)) = (str_field(a, GYAML), hash_of(a), a.as_map())
        else {
            continue;
        };
        let mut push = |param: &str, event: &str| {
            if flows.rows().contains_key(event) {
                out.push((
                    actor.to_owned(),
                    hash,
                    area,
                    param.to_owned(),
                    event.to_owned(),
                ));
            }
        };
        if let Some(event) = events.get(actor) {
            push(field::REPLACE_EVENT_PARAM.get(), event);
        }
        let Some(Ok(dynamic)) = map.get(crate::checks::DYNAMIC).map(|d| d.as_map()) else {
            continue;
        };
        for (key, value) in dynamic.iter() {
            let Ok(event) = value.as_string() else {
                continue;
            };
            if key.ends_with(EVENT_NAME) {
                push(key, event);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::{actor, area, map};

    /// Two of the Deku Tree's scrubs name the talk being hit starts, and an
    /// actor whose pack names an event plays it wherever it stands.
    #[test]
    fn a_placement_plays_the_event_its_params_or_its_pack_name() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rows = Flows::of(&romfs, Vec::new()).unwrap();
        let rel = crate::placed::static_file(area::INSIDE_THE_DEKU_TREE, map::INSIDE_THE_DEKU_TREE);
        let scrub = actor::ENEMY_SCRUB_DEKU.get();
        let row = rows.rows().keys().next().unwrap();
        let packs = HashMap::from([(scrub.to_owned(), row.clone())]);
        let names = names(&romfs, &rel, &rows, &packs).unwrap();
        let by = |param: &str| -> Vec<&str> {
            let own = names.iter().filter(|n| n.0 == scrub && n.3 == param);
            own.map(|n| n.4.as_str()).collect()
        };
        let hit = by(field::DAMAGE_EVENT_NAME.get());
        assert_eq!(hit.len(), 2, "{hit:?}");
        assert_ne!(hit[0], hit[1]);
        let pack = by(field::REPLACE_EVENT_PARAM.get());
        assert!(pack.len() >= 2 && pack.iter().all(|e| e == row), "{pack:?}");
    }
}
