//! The most a seed can write in the hook's table, against the room each
//! build of the game has for it.

use std::collections::BTreeSet;

use ounce_romfs::Romfs;
use zootr_hook::dream::DreamSpec;
use zootr_hook::look::{self, LookSpec};
use zootr_hook::{MENU_CYCLE, Spot};

use crate::checks::{self, Dropped};
use crate::copies::as_credits;
use crate::entrances::{SpawnPool, Table};
use crate::game::dev_dump;
use crate::holders::roster;
use crate::keys::KeyModes;
use crate::known::item;
use crate::menu_slots::Cycled;
use crate::patch::{Hook, SeedTable};
use crate::settings::{DungeonKeys, Hunt, Percent, SilverModes, SilverRupees, Sizes};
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
            vanilla: item::T_BOX_RUPEE_GOLD.get(),
        })
        .collect()
}

/// The most keyed lines a seed with packs of `sizes` can write: one for
/// each ammo a chest can hold, the supplies', and the longest the spinning
/// pot can have. A chest holds what a pool deals, or its own item when it
/// stays out of the shuffle.
fn fullest_lines(romfs: &Romfs, sizes: Sizes) -> Vec<Vec<(String, String)>> {
    let lines = progressive::Lines {
        packs: sizes,
        ..progressive::Lines::widest(false)
    };
    let new_game = start_edits::new_game(&settings::every_shuffle()).unwrap();
    let own: BTreeSet<_> = (roster::dealt(romfs, &new_game).unwrap().into_iter())
        .filter(|c| checks::is_chest(&c.holder))
        .flat_map(|c| [Some(c.item), c.substitute])
        .flatten()
        .collect();
    let forms = || ammo::NEEDS.iter().map(|(a, _)| *a);
    let packed = |a| packs::given(sizes, a).map_or(a, |pack| pack);
    let dealt: BTreeSet<_> = forms().map(packed).collect();
    let held = forms().filter(|&a| own.contains(a) || dealt.contains(a));
    let ammo = held.map(|a| ammo::line(a, lines).unwrap());
    let size =
        |l: &Vec<(String, String)>| -> usize { l.iter().map(|(a, b)| a.len() + b.len()).sum() };
    // Dealt any item shown a step at a time.
    let steps = (progressive::LINES.iter()).map(|l| l[0].0);
    let pot = steps.chain(dealt.iter().copied()).filter_map(|i| {
        let dealt = Dropped::from(i);
        let drops = [(goron_pot::HASH.hash(), dealt)].into();
        goron_pot::line(&drops, lines)
    });
    let pot = pot.max_by_key(size);
    ammo.chain(low::line(lines)).chain(pot).collect()
}

#[test]
fn the_fullest_table_fits() {
    let Some(romfs) = dev_dump() else {
        return;
    };
    let sizes = <Sizes as zootr_game::worded::Worded>::ALL;
    let fullest: Vec<_> = sizes
        .iter()
        .map(|&s| (s, fullest_lines(&romfs, s)))
        .collect();
    // An Archipelago seed's ice traps: a look sized by its shells.
    let ice_trap_look = LookSpec {
        sizes: look::ShellSizes {
            masks: [0; 2],
            values: [0; 2],
            value_at: 0,
            count: ice_traps::SHELLS as u32,
        },
        records: vec![0; ice_traps::SHELLS],
    };
    // The starts with the longest names a spawn can roll.
    let table = Table::read(&romfs).unwrap();
    let book = rules::Book::built_in().unwrap();
    let pool = SpawnPool::read(&romfs, &table, book).unwrap();
    let spawns = pool.longest();
    // The table has only how many there are.
    let spot = Spot::from_words([1; Spot::WORDS as usize]);
    let starts = return_start::seed_bytes(&spawns, &[0; 8]);
    for h in Hook::all() {
        for (keys, rupees) in [
            KeyModes::fixed(DungeonKeys::Vanilla),
            KeyModes::ringed(),
            KeyModes::fixed(DungeonKeys::Anywhere),
        ]
        .into_iter()
        .flat_map(|k| [SilverRupees::Shuffled, SilverRupees::Pouches].map(|s| (k, s)))
        {
            // Every credit a seed can write: keys, maps and compasses
            // moved, and silver rupees and Triforce pieces as items.
            let mut credits = key_tints::credits(true.into(), &keys, true);
            credits.extend(as_credits(map_copies::sets()));
            credits.extend(as_credits(silver_items::sets(&SilverModes::unrolled(
                rupees,
            ))));
            let pieces = Hunt::new(1, 1).unwrap();
            credits.extend(as_credits(hunt::piece::sets(Some(pieces))));
            for (packs, keyed) in &fullest {
                let p = h.patches(&SeedTable {
                    progressive: progressive::Lines::widest(true),
                    keyed,
                    flags: MENU_CYCLE,
                    credits: &credits,
                    spots: &[spot],
                    look: Some(&ice_trap_look),
                    starts: &starts,
                    dream: &every_dream_chest(),
                    bunny_hood: Percent(150),
                    cycled: Cycled::every(),
                    no_randomizer_tab: false,
                });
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
