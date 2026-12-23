//! The most a seed can write in the hook's table, against the room each
//! build of the game has for it.

use std::collections::BTreeSet;

use zootr_hook::dream::DreamSpec;
use zootr_hook::look::{self, LookSpec};
use zootr_hook::{MENU_CYCLE, Spot};

use crate::checks::{self, Drop};
use crate::copies::as_credits;
use crate::entrances::{SpawnPool, Spawns, Table};
use crate::game::dev_dump;
use crate::holders::roster;
use crate::keys::KeyModes;
use crate::known::actor;
use crate::menu_slots::Cycled;
use crate::patch::Hook;
use crate::settings::{DungeonKeys, Hunt, SilverRupees, Sizes};
use crate::{
    ammo, dream, goron_pot, hunt, ice_traps, key_tints, low, map_copies, packs, progressive,
    return_start, rules, settings, silver_items, start_edits,
};

/// Every Dream World chest dealt, each with its Gold Rupee.
fn every_dream_chest() -> Vec<DreamSpec<'static>> {
    (dream::CHESTS.iter())
        .map(|chest| DreamSpec {
            placement: chest.hash(),
            flag: u32::MAX,
            vanilla: actor::T_BOX_RUPEE_GOLD.get(),
        })
        .collect()
}

/// The most keyed lines a seed with packs of `sizes` can write: one for
/// each ammo a chest can hold, the supplies', and the longest the spinning
/// pot can have. A chest holds what a pool deals, or its own item when it
/// stays out of the shuffle. Their names come from the dump: without one
/// there are none.
fn fullest_lines(sizes: Sizes) -> Vec<Vec<(String, String)>> {
    let Some(romfs) = dev_dump() else {
        return Vec::new();
    };
    let lines = progressive::Lines {
        packs: sizes,
        ..progressive::Lines::widest(false)
    };
    let new_game = start_edits::new_game(&settings::every_shuffle()).unwrap();
    let own: BTreeSet<_> = (roster::dealt(&romfs, &new_game).unwrap().into_iter())
        .filter(|c| checks::is_chest(&c.holder))
        .flat_map(|c| [Some(c.item), c.substitute])
        .flatten()
        .collect();
    let forms = || ammo::NEEDS.iter().map(|(a, _)| a.get());
    let packed = |a| packs::given(sizes, a).map_or(a, |pack| pack.get());
    let dealt: BTreeSet<_> = forms().map(packed).collect();
    let held = forms().filter(|&a| own.contains(a) || dealt.contains(a));
    let ammo = held.map(|a| ammo::line(a, lines).unwrap());
    let size =
        |l: &Vec<(String, String)>| -> usize { l.iter().map(|(a, b)| a.len() + b.len()).sum() };
    // Dealt any item shown a step at a time.
    let steps = (progressive::LINES.iter()).map(|l| l[0].0.get());
    let pot = steps.chain(dealt.iter().copied()).filter_map(|i| {
        let dealt = Drop::from(i.to_owned());
        let drops = [(goron_pot::HASH.hash(), dealt)].into();
        goron_pot::line(&drops, lines)
    });
    let pot = pot.max_by_key(size);
    ammo.chain(low::line(lines)).chain(pot).collect()
}

#[test]
fn the_fullest_table_fits() {
    let sizes = <Sizes as clap::ValueEnum>::value_variants();
    let fullest: Vec<_> = sizes.iter().map(|&s| (s, fullest_lines(s))).collect();
    // An Archipelago seed's ice traps: a look sized by its shells.
    let ice_trap_look = LookSpec {
        sizes: look::Sizes {
            masks: [0; 2],
            values: [0; 2],
            value_at: 0,
            count: ice_traps::SHELLS as u32,
        },
        records: vec![0; ice_traps::SHELLS],
    };
    // The starts with the longest names a spawn can roll.
    let spawns = match dev_dump() {
        Some(romfs) => {
            let table = Table::read(&romfs).unwrap();
            let book = rules::Book::load().unwrap();
            let pool = SpawnPool::read(&romfs, &table, &book).unwrap();
            pool.longest()
        }
        None => Spawns::default(),
    };
    // The table has only how many there are.
    let spot = Spot::from_words([1; Spot::WORDS as usize]);
    let starts = return_start::seed_bytes(&spawns, &[0; 8]);
    for h in Hook::all() {
        for (keys, rupees) in [
            DungeonKeys::Vanilla,
            DungeonKeys::Rings,
            DungeonKeys::Singles,
        ]
        .into_iter()
        .flat_map(|k| [SilverRupees::Shuffled, SilverRupees::Pouches].map(|s| (k, s)))
        {
            // Every credit a seed can write: keys, maps and compasses
            // moved, and silver rupees and Triforce pieces as items.
            let mut credits = key_tints::credits(true.into(), &KeyModes::fixed(keys), true);
            credits.extend(as_credits(map_copies::sets()));
            credits.extend(as_credits(silver_items::sets(rupees)));
            let pieces = Hunt::new(1, 1).unwrap();
            credits.extend(as_credits(hunt::piece::sets(Some(pieces))));
            let credits: Vec<_> = credits.iter().map(|(n, c)| (n.as_str(), *c)).collect();
            for (packs, keyed) in &fullest {
                let p = h.patches(
                    &progressive::LINES,
                    keyed,
                    MENU_CYCLE,
                    &credits,
                    &[spot],
                    Some(&ice_trap_look),
                    &starts,
                    &every_dream_chest(),
                    &Cycled::every(),
                    150,
                );
                assert!(
                    p.is_ok(),
                    "{} {keys:?} {rupees:?} {packs:?}: {}",
                    h.release.name(),
                    p.unwrap_err()
                );
            }
        }
    }
}
