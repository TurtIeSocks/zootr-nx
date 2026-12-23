//! Landing by age, through the hook (landing by age hook spec): a door in
//! a map with no era is one copy for both ages, so where it takes a target
//! whose landing differs by age, it boots a marker instead, and the hook
//! writes the landing for Link's age from rows the seed adds to GameData
//! (`zootr_hook::landing`).

use anyhow::{Context, Result};
use ounce_formats::{Byml, EntryPoint, murmur3};
use ounce_romfs::Romfs;
use zootr_hook::landing::{self, Field, MARKER};

use super::table::{field_of, map_of};
use super::{BLOCK, Block, Table};
use crate::flows::{self, Rewrites};
use crate::known::field;
use crate::rsdb::{Events, Runs};
use crate::world::Era;

/// The targets whose landing differs by age, by index in `table`, in slot
/// order: the castle's merged exits and the borrowed landings.
pub fn slots(table: &Table) -> Vec<usize> {
    (0..table.exits().len())
        .filter(|&i| table.exit(i).splits())
        .collect()
}

/// The marker event slot `slot`'s doors boot.
pub fn marker(slot: usize) -> String {
    format!("{}{slot}", String::from_utf8_lossy(MARKER))
}

/// The block a door in a map with no era takes for `target`, if its
/// landing differs by age: the child's landing, booting its marker. With
/// no first-time event, the door always boots the marker, and the hook
/// picks the first-time event or the next one.
pub fn marked(table: &Table, target: usize) -> Option<Block> {
    let slot = slots(table).iter().position(|&t| t == target)?;
    let mut block = table.exit(target).landing(Era::Child).clone();
    for (k, v) in BLOCK.iter().zip(&mut block) {
        if *k == field::NEXT_EVENT_NAME {
            *v = Some(Byml::String(marker(slot).into()));
        } else if *k == field::INIT_EVENT_NAME || *k == field::INIT_EVENT_FLAG {
            *v = None;
        }
    }
    Some(block)
}

/// The GameData rows: each slot's landing for each age, from the writer's
/// copy of `table` (its arrival events renamed by the reveal). The texts,
/// then the first-time events' flags.
#[allow(clippy::type_complexity)]
pub fn rows(table: &Table) -> Result<(Vec<(u32, String)>, Vec<(u32, u64)>)> {
    let (mut texts, mut flags) = (Vec::new(), Vec::new());
    for (slot, &t) in slots(table).iter().enumerate() {
        let exit = table.exit(t);
        for era in Era::BOTH {
            let block = exit.landing(era);
            let (slot, child) = (slot as u32, era == Era::Child);
            let key = |f| landing::key(slot, child, f).id();
            let text = |k| field_of(block, k).unwrap_or_default().to_owned();
            let map =
                map_of(block, era).with_context(|| format!("{} lands no {era:?}", exit.id))?;
            texts.extend([
                (key(Field::Map), map.to_owned()),
                (key(Field::Spot), text(field::NEXT_START_POS_NAME)),
                (key(Field::Next), text(field::NEXT_EVENT_NAME)),
                (key(Field::Init), text(field::INIT_EVENT_NAME)),
            ]);
            let flag = field_of(block, field::INIT_EVENT_FLAG);
            let flag = flag.map_or(0, |f| u64::from(murmur3(f)));
            flags.push((landing::flag(slot, child).id(), flag));
        }
    }
    Ok((texts, flags))
}

/// Each marker and the event it stands in for, should the hook not
/// redirect: the child landing's next event, from the vanilla `table`.
pub fn fallbacks(table: &Table) -> Result<Vec<(String, String)>> {
    (slots(table).iter().enumerate())
        .map(|(slot, &t)| {
            let exit = table.exit(t);
            let next = field_of(exit.landing(Era::Child), field::NEXT_EVENT_NAME);
            let next = next.with_context(|| format!("{} boots no child event", exit.id))?;
            Ok((marker(slot), next.to_owned()))
        })
        .collect()
}

/// The event table rows each marker needs, a copy of its fallback's.
pub fn events(fallbacks: &[(String, String)], events: &mut Events) -> Result<()> {
    for (marker, like) in fallbacks {
        events.copy(marker, like)?;
    }
    Ok(())
}

/// Each marker's entry point, in its fallback's flow: where the fallback
/// starts.
pub fn flows(
    romfs: &Romfs,
    rewrites: &mut Rewrites,
    runs: &std::collections::BTreeMap<String, Runs>,
    fallbacks: &[(String, String)],
) -> Result<()> {
    for (marker, like) in fallbacks {
        let (flow, entry) = runs
            .get(like)
            .with_context(|| format!("no event row for {like}"))?;
        flows::edit(romfs, rewrites, flow, |flow| {
            let at = super::reveal::entry_at(flow, entry)
                .with_context(|| format!("{} has no entry for {like}", flow.name))?;
            let old = flow.entry_points[at].clone();
            flow.entry_points.push(EntryPoint {
                name: marker.clone(),
                ..old
            });
            Ok(())
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entrances::interiors;
    use crate::entrances::table::by_age::{BORROWED, MERGED};

    #[test]
    fn a_marker_reads_back_as_its_slot() {
        for slot in [0, 8, 12] {
            let m = marker(slot);
            assert_eq!(
                zootr_hook::landing::slot_of(m.as_bytes()),
                Some(slot as u32)
            );
        }
    }

    #[test]
    fn every_merged_and_borrowed_target_has_a_slot_and_rows_for_both_ages() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let slots = slots(&table);
        let rooms = (interiors::ways())
            .filter(|&w| {
                Era::BOTH
                    .iter()
                    .any(|&e| interiors::lent_by(w, e).is_some())
            })
            .count();
        assert_eq!(slots.len(), MERGED.len() + BORROWED.len() + rooms);
        let (texts, flags) = rows(&table).unwrap();
        assert_eq!(texts.len(), slots.len() * 2 * 4);
        assert_eq!(flags.len(), slots.len() * 2);
        // Each slot's two landings differ: that's why it has one.
        for slot in 0..slots.len() as u32 {
            let of = |child, f| {
                let k = landing::key(slot, child, f).id();
                texts.iter().find(|(h, _)| *h == k).unwrap().1.clone()
            };
            let landing = |child| [Field::Map, Field::Spot].map(|f| of(child, f));
            assert_ne!(landing(true), landing(false), "slot {slot}");
            assert!(!of(true, Field::Next).is_empty() && !of(false, Field::Next).is_empty());
        }
        assert_eq!(fallbacks(&table).unwrap().len(), slots.len());
    }

    #[test]
    fn a_marked_door_boots_its_marker_and_no_first_time_event() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let t = slots(&table)[3];
        let block = marked(&table, t).unwrap();
        assert_eq!(field_of(&block, field::NEXT_EVENT_NAME), Some(&*marker(3)));
        assert_eq!(field_of(&block, field::INIT_EVENT_NAME), None);
        assert_eq!(field_of(&block, field::INIT_EVENT_FLAG), None);
        let unsplit = (0..table.exits().len()).find(|i| !slots(&table).contains(i));
        assert_eq!(marked(&table, unsplit.unwrap()), None);
    }
}
