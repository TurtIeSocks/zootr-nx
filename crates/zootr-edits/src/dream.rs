//! The Dream World's checks (the Hall of Fallen Foes, [`crate::pickups::REMIX`]).
//! The Hall swaps Link's pouch for its own while he's inside, so the hook
//! writes each check's grant into his own pouch too ([`zootr_hook::dream`]).
//! Its flags reset every run, so each chest has a saved Bool of its own,
//! set as it gives its item: from then on the hook makes it hold its
//! vanilla drop.
//!
//! What breaks in the rematch rooms ([`crate::holders::dream`]) is picked
//! and stood for by its twin as any breakable is ([`crate::picked`]). Two
//! things are its own:
//!
//! - A step asks what Link owns, and in the Hall his `IsGet` Bools tell of
//!   the Hall's pouch. Its steps ask Bools the hook keeps instead ([`own`]).
//! - The Hall turns every drop off for the enemies' rematches. A seed with
//!   Dream World Breakables leaves them on in the rooms that hold a check
//!   ([`drops_on`]).

use std::collections::{BTreeMap, HashMap};

use anyhow::{Context, Result, ensure};
use oot_api::{Check, Holds};
use ounce_formats::{EventKind, Flowchart, Value, murmur3};
use zootr_hook::dream::{DreamSpec, owned, pouched as pouched_at};

use crate::checks::{self, Dropped, ItemCheck, is_chest};
use crate::flows::{self, Rewrites};
use crate::gamedata::{Op, got_flag};
use crate::holders::dream;
use crate::known::{ItemName, MapName, field, flow, map};
use crate::pickups::steps;
use crate::progressive::{self, Lines};
use crate::spots::Spot;

/// The Boss Rush rest room's ten chests, one a round, all on one spot.
pub const CHESTS: [Check; 10] = [
    Check::DreamWorldBossRushChest1,
    Check::DreamWorldBossRushChest2,
    Check::DreamWorldBossRushChest3,
    Check::DreamWorldBossRushChest4,
    Check::DreamWorldBossRushChest5,
    Check::DreamWorldBossRushChest6,
    Check::DreamWorldBossRushChest7,
    Check::DreamWorldBossRushChest8,
    Check::DreamWorldBossRushChest9,
    Check::DreamWorldBossRushChest10,
];

/// The saved Bool set once the check placed as `hash` gives its item.
pub fn flag(hash: u64) -> String {
    format!("Randomizer_Dream_{hash}")
}

/// Whether the holder placed as `hash` is a Dream World check.
pub fn is_check(hash: u64) -> bool {
    CHESTS.holds(hash)
}

/// [`flag`], when `hash` is a Dream World check.
pub fn flag_at(hash: u64) -> Option<String> {
    is_check(hash).then(|| flag(hash))
}

/// The once flags of the checks `drops` deals.
pub fn flags(drops: &HashMap<u64, Dropped>) -> Vec<String> {
    (CHESTS.iter())
        .filter(|chest| drops.contains_key(&chest.hash()))
        .map(|chest| flag(chest.hash()))
        .collect()
}

/// What the hook's table holds for the dealt chests among `spots`: each
/// one's placement, once flag and vanilla drop.
pub fn table(spots: &[Spot]) -> Vec<DreamSpec<'_>> {
    (spots.iter())
        .filter(|s| is_check(s.hash))
        .map(|s| DreamSpec {
            placement: s.hash,
            flag: murmur3(flag(s.hash)),
            vanilla: &s.vanilla,
        })
        .collect()
}

/// The Bool the hook keeps true while Link's own pouch holds `pouch`,
/// inside the Hall and out.
fn owns(pouch: &str) -> String {
    format!("Rando_Hall_{pouch}")
}

/// Each item a step can ask whether Link owns, by its `IsGet` Bool's hash.
fn asked(lines: Lines) -> BTreeMap<u32, &'static ItemName> {
    let leveled = (progressive::LINES.iter()).flat_map(|l| l.iter().map(|&(_, pouch)| pouch));
    let fires = (crate::ammo::NEEDS.iter()).flat_map(|&(_, f)| crate::ammo::pouches(f, lines));
    (leveled.chain(fires))
        .map(|pouch| (murmur3(got_flag(pouch.get())), pouch))
        .collect()
}

/// `program`, a step's, asking the hook's Bools for what Link owns.
pub(crate) fn own(program: Vec<Op>, lines: Lines) -> Vec<Op> {
    let asked = asked(lines);
    let hall = |op| match op {
        Op::Bool(hash) => Op::Bool(asked.get(&hash).map_or(hash, |p| murmur3(owns(p.get())))),
        op => op,
    };
    program.into_iter().map(hall).collect()
}

/// What breaks in the rematch rooms, as the hook reads it from GameData.
#[derive(Default)]
pub struct Breakables {
    /// Each placement of one, each step's past the first included, and what
    /// its item is in Link's pouch.
    pickups: Vec<(u64, ItemName)>,
    /// Each item a step asks for.
    asked: Vec<&'static ItemName>,
}

impl Breakables {
    /// Those among `pieces` that `drops` deals.
    pub fn new(pieces: &[ItemCheck], drops: &HashMap<u64, Dropped>, lines: Lines) -> Self {
        let mut out = Self::default();
        let mut reads = Vec::new();
        let dealt = |c: &&ItemCheck| {
            dream::is_check(c) && !is_chest(&c.holder) && drops.contains_key(&c.hash)
        };
        for check in pieces.iter().filter(dealt) {
            let item = checks::item_at(drops, check.hash, &check.item);
            let Some(steps) = steps::of(check.hash, item, lines, true) else {
                out.pickups.push((check.hash, pouched(item)));
                continue;
            };
            for (placement, shows, step) in steps {
                out.pickups.push((placement, pouched(shows)));
                reads.extend(step.asks());
            }
        }
        out.asked = (asked(lines).into_values())
            .filter(|p| reads.contains(&murmur3(owns(p.get()))))
            .collect();
        out
    }

    /// The Bools the hook keeps for their steps.
    pub fn flags(&self) -> impl Iterator<Item = String> {
        self.asked.iter().map(|p| owns(p.get()))
    }

    /// The GameData entries the hook reads them from: what each drop of
    /// `spots`, the seed's in order, is in Link's pouch, and each item a step
    /// asks for with its Bool's id.
    #[allow(clippy::type_complexity)]
    pub fn entries(
        &self,
        spots: &[zootr_hook::Spot],
    ) -> Result<(Vec<(u32, &'static str)>, Vec<(u32, u64)>)> {
        let mut texts = Vec::new();
        for (placement, item) in &self.pickups {
            let at = (spots.iter().position(|s| s.placed == *placement))
                .with_context(|| format!("no spot for the Dream World's {placement}"))?;
            texts.push((pouched_at(at as u32).id(), item.get()));
        }
        let mut flags = Vec::new();
        for (k, item) in (0..).zip(&self.asked) {
            let (name, flag) = owned(k);
            texts.push((name.id(), item.get()));
            flags.push((flag.id(), murmur3(owns(item.get())).into()));
        }
        Ok((texts, flags))
    }
}

/// What Link's pouch keeps `item` as: its line's own name for a level.
fn pouched(item: &ItemName) -> ItemName {
    let level = progressive::line(item).and_then(|l| l.iter().find(|(level, _)| *level == item));
    level.map_or(*item, |&(_, pouch)| *pouch)
}

/// The enemies' rematch rooms with a check in them, whose calls turn drops
/// off. Gohma's leaves them on.
const DROPLESS: [&MapName; 3] = [
    map::WOLFOS_STAGE,
    map::LIZALFOS_STAGE,
    map::GERUDO_THIEF_STAGE,
];

/// Leave drops on in the [`DROPLESS`] rooms: with them off a broken pot
/// drops nothing, its check's item included. What Link beats there drops
/// as it does outside, too.
pub fn drops_on(rewrites: &mut Rewrites) -> Result<()> {
    rewrites.edit(flow::DREAM_BOSS_STAGE, |f| {
        DROPLESS.into_iter().try_for_each(|room| leave_on(f, room))
    })
}

/// The call that takes Link to `room` for a rematch, with drops left on.
fn leave_on(f: &mut Flowchart, room: &MapName) -> Result<()> {
    let mut changed = 0;
    for event in &mut f.events {
        let EventKind::SubFlow { .. } = event.kind else {
            continue;
        };
        let params = flows::params_mut(&mut event.kind);
        if flows::param(params, field::NEXT_BANC) != Some(room.get()) {
            continue;
        }
        // The child's entry spells it with an I more than the adult's.
        for key in [field::I_ITEM_DROP, field::ITEM_DROP] {
            if let Some(drops) = flows::held_mut(params, key.get()) {
                *drops = Value::Bool(vec![true]);
                changed += 1;
            }
        }
    }
    ensure!(
        changed == 1,
        "{changed} calls enter {room} for a rematch, not 1"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::copy_hash;
    use crate::known::{AreaName, actor, item};

    #[test]
    fn the_ten_are_every_dream_world_chest_and_each_holds_gold() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut found: Vec<_> = (checks::scan(&romfs).unwrap().into_iter())
            .filter(|c| c.file.starts_with(crate::pickups::REMIX) && is_chest(&c.holder))
            .collect();
        found.sort_by_key(|c| c.hash);
        let mut hashes = CHESTS.map(|p| p.hash());
        hashes.sort();
        assert_eq!(found.iter().map(|c| c.hash).collect::<Vec<_>>(), hashes);
        // The drop each is written with, which the hook writes back.
        let gold = crate::known::item::T_BOX_RUPEE_GOLD;
        let items: Vec<&ItemName> = found.iter().map(|c| &c.item).collect();
        assert!(items.iter().all(|&i| i == gold), "{items:?}");
    }

    /// A pot in the Lizalfos' room and one outside, each dealt the Hookshot
    /// line: the room's steps ask the hook's Bools, whose names and flags the
    /// seed writes, and each step's spot names its level as the pouch does.
    #[test]
    fn a_rematch_room_s_steps_ask_what_link_s_own_pouch_holds() {
        let pot = |hash, file: &str| {
            let holder = actor::OBJ_POT_A_03_DREAM.get().to_string();
            let area = AreaName::of("FakeHall");
            checks::event_check(file.into(), &area, hash, holder, item::OBJ_HEART)
        };
        let stage = format!("{}/FakeStage.bcett.byml.zs", crate::pickups::REMIX);
        let pieces = [
            pot(7, &stage),
            pot(8, "Banc/FakeHill.bcett.byml.zs"),
            pot(9, &stage),
        ];
        let hook = Dropped::from(item::HOOKSHOT);
        let drops = HashMap::from([(7, hook.clone()), (8, hook)]);
        let lines = Lines::widest(true);
        let found = Breakables::new(&pieces, &drops, lines);

        let line = lines.climbs(item::HOOKSHOT).unwrap();
        // The seed's spots: one that isn't theirs, then each step's.
        let at = |placed| zootr_hook::Spot {
            placed,
            ..zootr_hook::Spot::from_words([0; 5])
        };
        let mut spots = vec![at(8)];
        spots.extend((0..line.len()).map(|k| at(copy_hash(7, k))));
        let (texts, ids) = found.entries(&spots).unwrap();
        let text = |id| texts.iter().find(|t| t.0 == id).map(|t| t.1);
        assert_eq!(text(pouched_at(0).id()), None);
        for (i, (_, pouch)) in (1..).zip(line) {
            assert_eq!(text(pouched_at(i).id()), Some(pouch.get()));
        }
        assert!(found.entries(&spots[..1]).is_err(), "a step with no spot");

        let mut asked: Vec<_> = (0..)
            .map_while(|k| {
                let (name, flag) = owned(k);
                let flag = ids.iter().find(|f| f.0 == flag.id());
                Some((flag?.1 as u32, text(name.id())?))
            })
            .collect();
        let mut held: Vec<_> = (line.iter())
            .map(|(_, pouch)| (murmur3(owns(pouch.get())), pouch.get()))
            .collect();
        asked.sort();
        held.sort();
        assert_eq!(asked, held);
        let flags: Vec<_> = found.flags().map(murmur3).collect();
        assert!(held.iter().all(|(flag, _)| flags.contains(flag)));

        let asks = |hall| -> Vec<u32> {
            let steps = steps::of(7, item::HOOKSHOT, lines, hall).unwrap();
            steps.iter().flat_map(|(.., s)| s.asks()).collect()
        };
        assert!(asks(true).iter().all(|a| flags.contains(a)));
        assert!(asks(false).iter().all(|a| !flags.contains(a)));
    }

    /// The Hall turns drops off for the three rooms' rematches and leaves
    /// them on for Gohma's: the seed's copy leaves all four on, and every
    /// other room as it was.
    #[test]
    fn drops_stay_on_in_each_rematch_room_with_a_check() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let drops = |f: &Flowchart| -> BTreeMap<String, bool> {
            let calls = f.events.iter().filter_map(|e| match &e.kind {
                EventKind::SubFlow { params, .. } => Some(params),
                _ => None,
            });
            let read = |p| {
                let room = flows::param(p, field::NEXT_BANC)?;
                let on = [field::I_ITEM_DROP, field::ITEM_DROP]
                    .iter()
                    .find_map(|key| flows::held(p, key.get()))?;
                Some((room.to_string(), *on == Value::Bool(vec![true])))
            };
            calls.filter_map(read).collect()
        };
        let load = || {
            flows::load(&romfs, flow::DREAM_BOSS_STAGE)
                .unwrap()
                .unwrap()
        };
        let game = drops(&load());
        assert!(game[map::GOHMA_STAGE.get()]);
        assert!(DROPLESS.iter().all(|room| !game[room.get()]));

        let mut f = load();
        (DROPLESS.into_iter()).for_each(|room| leave_on(&mut f, room).unwrap());
        let changed: Vec<_> = (drops(&f).into_iter())
            .filter(|(room, on)| game[room] != *on)
            .map(|(room, _)| room)
            .collect();
        let mut rooms = DROPLESS.map(|room| room.to_string());
        rooms.sort();
        assert_eq!(changed, rooms);
    }

    #[test]
    fn only_dealt_chests_get_a_flag_and_a_row() {
        let drop = |item: &ItemName| Dropped {
            item: *item,
            swap: None,
        };
        let drops = HashMap::from([
            (CHESTS[2].hash(), drop(&ItemName::of("FakeItem"))),
            (1, drop(&ItemName::of("FakeItem"))),
        ]);
        assert_eq!(flags(&drops), [flag(CHESTS[2].hash())]);
        let spot = |hash, vanilla: &str| Spot {
            hash,
            vanilla: vanilla.into(),
            ..Default::default()
        };
        let spots = [spot(CHESTS[2].hash(), "FakeGold"), spot(1, "FakeRupee")];
        let rows = table(&spots);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].placement, CHESTS[2]);
        assert_eq!(rows[0].flag, murmur3(flag(CHESTS[2].hash())));
        assert_eq!(rows[0].vanilla, "FakeGold");
        assert_eq!(flag_at(CHESTS[0].hash()), Some(flag(CHESTS[0].hash())));
        assert_eq!(flag_at(1), None);
    }
}
