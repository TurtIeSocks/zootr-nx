//! `probe door-events`: every door between maps and each event its params boot
//! beyond the generic leave, with what that event does by itself. A door
//! that moves quests or plays scenes the cutscene skip doesn't cover is
//! one to make plain (#726).

use anyhow::{Context, Result};
use ounce_romfs::Romfs;

use zootr_edits::arrivals::{self, Skip};
use zootr_game::checks::{DYNAMIC, GYAML, actors, area_of, bancs, hash_of, str_field};
use zootr_game::known::{Name, actor, entry, field, scene};
use zootr_ids::steps::SAVED;
use zootr_logic::flagmap::{Effects, Graph};

/// A door's event fields, by a short word: the leave, then the two
/// first-visit events, each with the flag that guards it.
const FIELDS: [(&str, &Name, Option<&Name>); 3] = [
    ("leave", field::FIRST_EVENT_NAME, None),
    ("init", field::INIT_EVENT_NAME, Some(field::INIT_EVENT_FLAG)),
    ("add", field::ADD_EVENT_NAME, Some(field::ADD_EVENT_FLAG)),
];

struct Row<'a> {
    map: String,
    door: String,
    hash: u64,
    field: &'static str,
    event: String,
    flag: Option<String>,
    /// How the arrival skip handles a first-visit event, if it does.
    skip: Option<&'static str>,
    effects: Option<Effects<'a>>,
}

impl Row<'_> {
    /// The quest steps it moves, as `Quest>Step`.
    fn steps(&self) -> Vec<String> {
        let writes = self.effects.iter().flat_map(|e| &e.writes);
        (writes.filter_map(|w| Some((w.state.name.strip_prefix(SAVED)?, w.label))))
            .map(|(quest, label)| {
                let step = label.rsplit_once(" to ").map(|(_, s)| s);
                format!("{quest}>{}", step.unwrap_or("rollback"))
            })
            .collect()
    }

    /// The states it writes that aren't quest steps.
    fn writes(&self) -> Vec<&str> {
        let writes = self.effects.iter().flat_map(|e| &e.writes);
        let mut names: Vec<&str> = (writes.map(|w| &*w.state.name))
            .filter(|n| !n.starts_with(SAVED))
            .collect();
        names.sort_unstable();
        names.dedup();
        names
    }

    fn plays(&self) -> Vec<&str> {
        let plays = self.effects.iter().flat_map(|e| &e.plays);
        plays.map(|n| &*n.name).collect()
    }

    /// How much it does, for the order: a step or a scene outweighs a write.
    fn weight(&self) -> usize {
        3 * self.steps().len() + 2 * self.plays().len() + self.writes().len()
    }
}

impl std::fmt::Display for Row<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let list = |v: Vec<&str>| match v.is_empty() {
            true => "-".to_owned(),
            false => v.join(","),
        };
        let steps = self.steps();
        write!(
            f,
            "{} {} {} {}={} flag={} skip={} | steps {} | plays {} | writes {}",
            self.map,
            self.door,
            self.hash,
            self.field,
            self.event,
            self.flag.as_deref().unwrap_or("-"),
            self.skip.unwrap_or("-"),
            list(steps.iter().map(|s| &**s).collect()),
            list(self.plays()),
            list(self.writes()),
        )?;
        if self.effects.is_none() {
            write!(f, " (no event row)")?;
        }
        Ok(())
    }
}

/// Prints each door event whose line holds `filter` (any case), most
/// wiring first. `all` keeps the generic leaves too.
pub(super) fn doors(romfs: &Romfs, filter: Option<&str>, all: bool) -> Result<()> {
    let graph = Graph::build(romfs)?;
    let filter = filter.unwrap_or_default().to_lowercase();
    let mut lines: Vec<(usize, String)> = (rows(romfs, &graph, all)?.iter())
        .map(|r| (r.weight(), r.to_string()))
        .filter(|(_, line)| line.to_lowercase().contains(&filter))
        .collect();
    lines.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    for (_, line) in lines {
        println!("{line}");
    }
    Ok(())
}

/// Each door's event fields, all of them or past the generic leave.
fn rows<'a>(romfs: &Romfs, graph: &'a Graph, all: bool) -> Result<Vec<Row<'a>>> {
    let flows = graph.flows().context("a graph with no flows")?;
    let arrivals = arrivals::all(romfs, flows)?;
    // A row naming no entry point runs the flow's first, as a scene does
    // (`cut::ENTRY`): the generic leave's own row names none. The flag
    // map links such a row to every entry point, so start from the entry.
    let effects = |event: &str| {
        let (flow, entry) = flows.rows().get(event)?;
        let entry = entry.as_deref().unwrap_or(entry::ENTRY_POINT0.get());
        let node = graph.find(&format!("event:{flow}/{entry}")).ok()?;
        Some(graph.effects(node))
    };
    let skip = |event: &str, flag: &str| {
        let arrival = arrivals
            .iter()
            .find(|a| a.event == event && a.flag == flag)?;
        Some(match arrival.skip {
            Skip::Flag(_) => "flag",
            Skip::Swap { .. } => "swap",
            Skip::Plays(_) => "plays",
        })
    };
    let mut rows = Vec::new();
    for (rel, doc) in bancs(romfs)? {
        let doc = doc?;
        for actor in actors(&doc.root)? {
            if str_field(actor, GYAML)
                != Some(actor::FIELD_AND_DUNGEON_ENTRANCE_EVENT_REQUEST_ACTOR.get())
            {
                continue;
            }
            let (Some(hash), Some(dynamic)) = (hash_of(actor), actor.as_map()?.get(DYNAMIC)) else {
                continue;
            };
            for (word, name, guard) in FIELDS {
                let Some(event) = str_field(dynamic, name) else {
                    continue;
                };
                if event == scene::SY_BANC_CHANGE_GO.get() && !all {
                    continue;
                }
                let flag = guard.and_then(|g| str_field(dynamic, g)).map(String::from);
                rows.push(Row {
                    map: area_of(&rel).to_owned(),
                    door: str_field(actor, "Name").unwrap_or("?").to_owned(),
                    hash,
                    field: word,
                    skip: flag.as_deref().and_then(|f| skip(event, f)),
                    flag,
                    effects: effects(event),
                    event: event.to_owned(),
                });
            }
        }
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use oot_api::{Placement, SageOfFire};
    use zootr_game::game::dev_dump;

    /// Goron City's trail door, the adult map's copy.
    const TRAIL_DOOR: u64 = Placement::DMTGoronCityAdultDoor.hash();

    #[test]
    fn the_trail_doors_events_move_both_fire_quests() {
        let (Some(romfs), Some(graph)) = (dev_dump(), Graph::dev()) else {
            return;
        };
        let rows = rows(&romfs, graph, true).unwrap();
        let of = |word| {
            (rows.iter())
                .find(|r| r.hash == TRAIL_DOOR && r.field == word)
                .unwrap()
        };
        let adult = of("add");
        assert_eq!(
            adult.steps(),
            [zootr_ids::steps::line(SageOfFire::StopDaruniaJr).replace('=', ">")]
        );
        assert_eq!(adult.skip, None, "the arrival skip covers no add event");
        let child = of("init");
        assert_eq!(child.skip, Some("swap"));
        assert_eq!(child.plays(), [scene::GORON_0000.get()]);
    }

    #[test]
    fn the_generic_leave_moves_nothing_and_plays_nothing() {
        let (Some(romfs), Some(graph)) = (dev_dump(), Graph::dev()) else {
            return;
        };
        let rows = rows(&romfs, graph, true).unwrap();
        let generic = (rows.iter())
            .filter(|r| r.event == scene::SY_BANC_CHANGE_GO.get())
            .collect::<Vec<_>>();
        assert!(!generic.is_empty());
        for row in generic {
            assert!(row.steps().is_empty() && row.plays().is_empty(), "{row}");
        }
    }
}
