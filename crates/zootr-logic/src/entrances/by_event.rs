//! Where an event takes Link in a door's place. A few of the game's events
//! change the map themselves and name where the door beside them leads: a
//! guard throws Link out of her fortress, Jabu-Jabu swallows him. With that
//! door shuffled he'd land where it led in vanilla, maybe somewhere he has
//! no way on from. Instead he lands where the door leads now, as if he'd
//! walked through it.

use anyhow::{Context, Result, ensure};
use ounce_formats::Flowchart;

use super::reveal::{self, Arrival};
use super::table::{field_of, map_of};
use super::{Entrances, Kind, Table};
use crate::flows::{
    self, BANC_CHANGE, GAME_DATA, IS_BOOL, IS_EXP, Model, Rewrites, params_mut, string,
};
use crate::gamedata::GameData;
use crate::known::{FlowName, Name, field};
use crate::world::Era;

/// An event's map change made in a door's place.
pub(super) struct Stand {
    /// The flows that change the map.
    pub flows: &'static [&'static FlowName],
    /// Whose Link they take.
    pub era: Era,
    /// Where they take him, which only the door they stand for leads to.
    pub to: &'static Name,
}

/// Where the door leads.
struct Landing {
    map: String,
    spot: String,
    /// The actor the arrival starts from: a boss's doorway needs its door,
    /// and anywhere else does without, as in vanilla.
    starter: String,
    event: String,
    first: Option<First>,
}

/// The event of a first arrival, and the question whether it has played.
struct First {
    event: String,
    flag: String,
    played: Model,
}

impl Stand {
    /// Has each of its map changes land where `entrances` leads its door,
    /// and says whether that's anywhere else. `arrivals` are the events the
    /// reveal renames.
    pub fn follow(
        &self,
        rewrites: &mut Rewrites,
        table: &Table,
        entrances: &Entrances,
        arrivals: &[Arrival],
    ) -> Result<bool> {
        let door = (table.exits().iter())
            .find(|e| e.start_of(self.era) == self.to.get())
            .with_context(|| format!("no door to {}", self.to))?;
        let target = entrances.target(&door.id);
        if target == door.id {
            return Ok(false);
        }
        let mut table = table.clone();
        reveal::retarget(&mut table, arrivals)?;
        let gd = GameData::load(rewrites.romfs())?;
        let to = self.landing(rewrites, &gd, &table, target)?;
        for name in self.flows {
            rewrites.edit(name, |flow| self.lead(flow, &to))?;
        }
        Ok(true)
    }

    /// Where an exit that takes `target` leads its Link.
    fn landing(
        &self,
        rewrites: &Rewrites,
        gd: &GameData,
        table: &Table,
        target: &str,
    ) -> Result<Landing> {
        let exit = table.index(target).context("a target not in the table")?;
        let exit = table.exit(exit);
        let block = exit.landing(self.era);
        let text = |key| field_of(block, key).filter(|t| !t.is_empty());
        let spot =
            text(field::NEXT_START_POS_NAME).with_context(|| format!("{target} has no spot"))?;
        let first = match (text(field::INIT_EVENT_NAME), text(field::INIT_EVENT_FLAG)) {
            (Some(event), Some(flag)) => {
                let bools = Model::first(&rewrites.flow(self.flows[0])?, IS_BOOL)?;
                Some(First {
                    event: event.into(),
                    flag: flag.into(),
                    // A few of the flags are worked out from others.
                    played: match gd.expr(flag)? {
                        Some(_) => bools.asking(IS_EXP),
                        None => bools,
                    },
                })
            }
            _ => None,
        };
        Ok(Landing {
            map: map_of(block, self.era)
                .with_context(|| format!("{target} lands no {} Link", self.era))?
                .into(),
            spot: spot.into(),
            starter: match exit.kind {
                Kind::Boss(_) => spot.into(),
                _ => String::new(),
            },
            event: text(field::NEXT_EVENT_NAME)
                .with_context(|| format!("{target} boots no event"))?
                .into(),
            first,
        })
    }

    /// Points each of `flow`'s map changes to its spot at `to`.
    fn lead(&self, flow: &mut Flowchart, to: &Landing) -> Result<()> {
        let changes = flows::running_on(flow, BANC_CHANGE, field::NEXT_START_POS, self.to.get());
        ensure!(
            !changes.is_empty(),
            "{} never takes Link to {}",
            flow.name,
            self.to
        );
        for change in changes {
            let params = params_mut(&mut flow.events[change as usize].kind);
            for (key, value) in [
                (field::NEXT_BANC, &to.map),
                (field::NEXT_START_POS, &to.spot),
                (field::EVENT_STARTER_NAME, &to.starter),
                (field::BOOT_EVENT_NAME, &to.event),
            ] {
                flows::set(params, key, string(value))?;
            }
            let Some(first) = &to.first else { continue };
            let into = flow.links_to(change);
            let new = flow.copy(change, flow.next(change));
            let params = params_mut(&mut flow.events[new as usize].kind);
            flows::set(params, field::BOOT_EVENT_NAME, string(&first.event))?;
            let sets = [(GAME_DATA, string(&first.flag))];
            let ask = first.played.ask(flow, sets, change, new)?;
            flow.link_all(into, Some(ask))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entrances::{fed, thrown_out};

    #[test]
    fn an_event_can_lead_through_any_exit_that_shuffles() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let gd = GameData::load(&romfs).unwrap();
        let rewrites = Rewrites::new(&romfs);
        for stand in [&thrown_out::THROWN, &fed::SWALLOWED] {
            let failed: Vec<String> = (table.exits().iter())
                .filter(|e| e.kind != Kind::Fixed)
                .filter_map(|e| stand.landing(&rewrites, &gd, &table, &e.id).err())
                .map(|e| format!("{e:#}"))
                .collect();
            assert!(failed.is_empty(), "{failed:#?}");
        }
    }
}
