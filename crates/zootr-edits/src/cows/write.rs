//! What a seed with cows writes outside the flows: a clone pack and its
//! rows per plain cow, a gold copy's per cow, their events' rows, the
//! placements swapped to them, and the cows' Bools.

use anyhow::Result;
use ounce_romfs::{ActorPack, ModBuilder, Romfs};

use super::{Cow, PLAIN, look};
use crate::actors::Tables;
use crate::checks::GYAML;
use crate::rsdb::Events;
use crate::song_events::{clone, event_of};

/// Placement fields, as `HASH.PATH=VALUE`: every placement of a cow swapped
/// to its gold copy, and its twin to its clone when it's a plain cow.
pub fn fields(cows: &[Cow]) -> Result<Vec<String>> {
    let mut fields = Vec::new();
    for c in cows {
        let gold = look::gold_look(c)?;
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
        .map_or(PLAIN.get(), |c| c.actor());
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
        let name = look::gold_look(cow)?;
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
