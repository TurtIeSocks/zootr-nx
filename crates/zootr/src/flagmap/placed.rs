//! The flag map's edges from what a placement plays: an `EventSetting`
//! row its `Dynamic` params name (a scrub's `DamageEventName`), or the one
//! its actor's pack names to play (a Triforce mark's song), from its own
//! code.

use std::collections::HashMap;

use anyhow::Result;
use ounce_formats::{ActorPack, BymlDoc, Romfs, par_map};
use roead::sarc::Sarc;

use super::{Graph, Kind, Link};
use crate::checks::{GYAML, actors, banc_files, hash_of, str_field};
use crate::events::Flows;
use crate::items::follow;
use crate::known::{field, flow};

/// The end of every param key that names an event.
const EVENT_NAME: &str = "EventName";

/// One placement naming an event: its actor, hash, area, param and event.
type Names = (String, u64, String, String, String);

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
            let place = g.node(Kind::Placement, &format!("{actor} {hash}"), || {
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
    let path = row
        .get(flow::EVENT_NAME.get())
        .and_then(|n| n.as_string().ok());
    let stem = |p: &str| p.rsplit('/').next()?.split('.').next().map(str::to_owned);
    Ok(path.and_then(|p| stem(p)))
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
    let area = crate::checks::area_of(rel);
    let mut out = Vec::new();
    for a in actors(&doc.root)? {
        let (Some(actor), Some(hash), Ok(map)) = (str_field(a, GYAML), hash_of(a), a.as_map())
        else {
            continue;
        };
        let mut push = |param: &str, event: &str| {
            if flows.rows().contains_key(event) {
                let (actor, area) = (actor.to_owned(), area.to_owned());
                out.push((actor, hash, area, param.to_owned(), event.to_owned()));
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
    use super::super::{Graph, Link};
    use crate::known::{actor, flag};

    /// The Spirit Temple's Triforce marks name their events in their packs
    /// alone: each plays its own, and the flag it sets waits on Zelda's
    /// Lullaby, the song its flow asks for before it sets it.
    #[test]
    fn a_mark_plays_the_event_its_pack_names_and_its_flag_waits_on_the_song() {
        let Some(g) = Graph::dev() else {
            return;
        };
        let mark = 4316994908457831678;
        let id = format!("placement:{} {mark}", &**actor::OBJ_TRI_FORCE_POINT_A_07);
        let plays = g.around(g.find(&id).unwrap(), None);
        assert!(
            plays.edges.iter().any(|l| l.link == Link::Plays),
            "the mark plays its pack's event"
        );
        let chest = g.played_with(flag::SPIRIT_TEMPLE_ROOM15_TBOX_ON);
        assert_eq!(chest.get(&mark), Some(&Some("zeldas-lullaby")));
        let door = g.played_with(flag::SPIRIT_TEMPLE_ROOM29_UNLOCKED);
        assert_eq!(
            door.get(&2527441482317379920),
            Some(&Some("zeldas-lullaby"))
        );
    }

    /// The Bottom of the Well's mark plays a song's event, which hands
    /// over to the one that drains the water: the water's flag waits on
    /// Zelda's Lullaby through both.
    #[test]
    fn a_flag_an_event_hands_over_to_set_waits_on_its_marks_song() {
        let Some(g) = Graph::dev() else {
            return;
        };
        let drained = flag::BOTTOM_OF_THE_WELL_ROOM_01_BLOW_OCARINA;
        assert!(g.played_with(drained).is_empty(), "no mark plays the event");
        assert_eq!(
            g.played_through(drained).get(&4188361037485949024),
            Some(&Some("zeldas-lullaby"))
        );
    }
}
