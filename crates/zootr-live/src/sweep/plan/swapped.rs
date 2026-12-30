//! Maps the game swaps for their `_Alternative` copy: adult Kakariko burns
//! once three sages are free, and Zora's Domain thaws once Ruto is.
//! A seed puts the plain map's checks in the copy too ([`twins`]): a chest
//! takes turns with its twin, and a holder Link breaks stands in the same
//! place as its own.

use std::collections::{BTreeMap, HashMap};

use anyhow::Result;
use oot_api::SageOfWater;
use ounce_romfs::Romfs;

use super::quest::compared;
use super::{Planned, Trigger};
use crate::live;
use zootr_content::twins::{self, Share};
use zootr_game::gamedata::{GameData, chest_flags};
use zootr_game::known::MapName;
use zootr_game::world::{self, plain_map};
use zootr_ids::steps;

/// The values that turn BoolExp `exp` on when they all hold: quests saved at
/// a step, and Bools. What it wants off is left out, as Link's childhood is:
/// his age sees to it.
fn holds(gd: &GameData, exp: &str) -> Result<Vec<(String, String)>> {
    let Some(rendered) = gd.expr_of(live::hash(exp)?)? else {
        return Ok(vec![(exp.to_owned(), "true".to_owned())]);
    };
    let mut out = Vec::new();
    for part in rendered.split("&&").map(str::trim) {
        match compared(part, "==") {
            Some((name, value)) => out.push((name.to_owned(), value.to_owned())),
            None if part.starts_with('!') => {}
            None => out.extend(holds(gd, part)?),
        }
    }
    Ok(out)
}

/// The edit that keeps `name` from holding what [`holds`] asks of it.
fn off(name: &str) -> String {
    match name.starts_with(steps::SAVED) {
        true => format!("{name}={}", SageOfWater::Ready.name()),
        false => format!("{name}=false"),
    }
}

/// Whether `p` is a holder Link breaks in a copy map, in a heap with the
/// plain map's ([`Share::Beside`]): one hit breaks both, so which one Link
/// got says nothing.
pub(in crate::sweep) fn heaped(p: &Planned) -> bool {
    p.trigger.drops() && p.trigger.map().is_some_and(|map| plain_map(map) != **map)
}

/// The opened flag of the chest that stands in a copy map's until Link opens
/// it, by the hash of the one it takes turns with.
fn turns(romfs: &Romfs, gd: &GameData) -> Result<HashMap<u64, u32>> {
    let twins = twins::find(romfs, |_| true, |hash| hash, chest_flags(gd)?)?;
    Ok((twins.into_iter())
        .filter_map(|t| match t.share {
            Share::Turns { twin, opened } => Some((twin, opened)),
            Share::Beside => None,
        })
        .collect())
}

/// Make each spot of `planned` in such a map, or in its copy, hold what
/// loads the one it's in, and a chest that takes turns its turn. The plain
/// map's spots need it too: a spot of the copy leaves the quests done.
pub(super) fn hold(planned: &mut [Planned], romfs: &Romfs, gd: &GameData) -> Result<()> {
    let turns = turns(romfs, gd)?;
    let flags: BTreeMap<_, _> = (world::alternatives(romfs)?.iter())
        .map(|(map, exp)| Ok((*map, holds(gd, exp)?)))
        .collect::<Result<_>>()?;
    for p in planned {
        let Some(&map) = p.trigger.map() else {
            continue;
        };
        let plain = MapName::of(plain_map(&map));
        let Some(values) = flags.get(&plain) else {
            continue;
        };
        let own: Vec<_> = (p.trigger.steps().iter())
            .map(|(challenge, _)| steps::saved(challenge))
            .collect();
        let mut values = values.iter().filter(|(name, _)| !own.contains(name));
        let held: Vec<_> = match map == plain {
            true => values
                .next()
                .map(|(name, _)| off(name))
                .into_iter()
                .collect(),
            false => (values.map(|(name, v)| format!("{name}={v}")))
                .chain(turns.get(&p.spot.hash).map(|f| format!("{f:#010x}=true")))
                .collect(),
        };
        if let Trigger::Open { ready, .. }
        | Trigger::Talk { ready, .. }
        | Trigger::Play { ready, .. } = &mut p.trigger
        {
            ready.extend(held);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use oot_api::Check;
    use zootr_game::known::map;

    #[test]
    fn only_a_copy_maps_broken_holder_is_heaped() {
        // Without a dump a map's name says nothing of its copy.
        if zootr_game::game::dev_dump().is_none() {
            return;
        }
        let heaps = |map, breaks| {
            let mut p = Planned::open(map);
            if let Trigger::Open { broken, .. } = &mut p.trigger {
                *broken = breaks;
            }
            heaped(&p)
        };
        assert!(heaps(map::KAKARIKO_VILLAGE_ADULT_ALTERNATIVE, true));
        assert!(!heaps(map::KAKARIKO_VILLAGE_ADULT_ALTERNATIVE, false));
        assert!(!heaps(map::KOKIRI_FOREST_CHILD, true));
    }

    #[test]
    fn a_spot_holds_the_quests_that_load_its_own_map() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let mut gd = GameData::load(&romfs).unwrap();
        steps::learn(&romfs, &mut gd).unwrap();
        let copy = map::ZORA_DOMAIN_ADULT_ALTERNATIVE;
        let burnt = map::KAKARIKO_VILLAGE_ADULT_ALTERNATIVE;
        let plain = |map: &MapName| MapName::of(plain_map(map));
        let mut planned = [
            copy,
            &plain(copy),
            burnt,
            &plain(burnt),
            map::KOKIRI_FOREST_CHILD,
        ]
        .map(Planned::open);
        hold(&mut planned, &romfs, &gd).unwrap();
        let ready = planned.each_ref().map(|p| p.trigger.ready());
        assert_eq!(ready[0].len(), 1, "{ready:?}");
        assert!(ready[0][0].ends_with("=Complete"), "{ready:?}");
        assert!(ready[1].len() == 1 && ready[1][0].ends_with("=Ready"));
        assert_eq!(ready[2].len(), 3, "{ready:?}");
        assert!(ready[2].iter().all(|r| r.ends_with("=Complete")));
        assert_eq!(ready[3].len(), 1);
        assert!(ready[4].is_empty());

        let mut chest = [Planned::open(burnt)];
        chest[0].spot.hash = Check::KakWindmillBurnedChest.hash();
        hold(&mut chest, &romfs, &gd).unwrap();
        assert_eq!(chest[0].trigger.ready()[3], "0x8dbe7cf1=true");
    }
}
