//! What logic's whole world says, whatever a seed deals into it. What one
//! rule asks and what one search does are tested beside them.

use zootr_ids::settings::{DungeonKeys, Setting, Settings, SilverRupees, favorites};
use zootr_logic::holders::{roster, silver};
use zootr_logic::logic::{World, held};
use zootr_logic::rules::{Book, Ctx};
use zootr_seed::fill::provable;
use zootr_seed::shuffle::{self, Fixed};

/// So no fill can lock a puzzle's rupee behind the door that asks for it.
#[test]
fn a_silver_door_short_one_rupee_keeps_everything_behind_it() {
    let Some(romfs) = zootr_game::game::dev_dump() else {
        return;
    };
    let on = [
        Setting::NpcGifts,
        Setting::Songs,
        Setting::Pots,
        Setting::Crates,
        Setting::Freestanding,
        Setting::Rocks,
        Setting::GoldSkulltulas,
    ];
    let (book, fixed) = (Book::load().unwrap(), Fixed::new());
    for mode in [SilverRupees::Shuffled, SilverRupees::Pouches] {
        let settings = Settings::from(on.map(|s| (s, true.into())))
            .with(Setting::SilverRupees, mode)
            .with(Setting::Keys, DungeonKeys::Singles);
        let settings = favorites::randomizer_and(settings);
        let new_game = zootr_edits::start_edits::new_game(&settings).unwrap();
        let checks = roster::dealt(&romfs, &new_game).unwrap();
        let world = World::build(&romfs, &book, &Ctx::unrolled(&new_game), &checks).unwrap();
        let start = held::start(&new_game);
        let mut deal = shuffle::deal(&checks, &fixed, &new_game).unwrap();
        let all = provable(&world, &checks, &deal, &start);
        let mut doors = 0;
        for (nn, puzzle) in silver::numbered() {
            let copy = match mode {
                SilverRupees::Pouches => silver::pouch(nn),
                _ => silver::rupee(nn),
            };
            let at = deal.items.iter().position(|i| *i == copy).unwrap();
            let copy = deal.items.swap_remove(at);
            let short = provable(&world, &checks, &deal, &start);
            deal.items.push(copy);
            let behind = checks.iter().filter(|c| puzzle.behind(c));
            let behind: Vec<u64> = behind.map(|c| c.hash).filter(|h| all.contains(h)).collect();
            doors += usize::from(!behind.is_empty());
            for at in behind {
                assert!(!short.contains(&at), "{mode:?} {}: {at}", puzzle.slug);
            }
        }
        // The other three have a way round.
        assert_eq!(doors, 14, "{mode:?}");
    }
}
