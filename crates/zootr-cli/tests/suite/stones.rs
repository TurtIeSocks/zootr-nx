//! The gossip stones. How a hint reads is tested beside it.

use ounce_formats::Msbt;
use roead::sarc::Sarc;
use zootr_content::text::{self, fixture::split};
use zootr_game::known::flow;
use zootr_seed::hints;

use crate::written::{self, Mod};

#[test]
fn every_stone_hints_only_with_the_option() {
    let (Some(every), Some(off)) = (written::every(), written::off()) else {
        return;
    };
    let names = hints::names(&every.romfs).unwrap();
    assert_eq!(names.len(), hints::STONES);
    let told = every.report.stones.iter().map(|s| &s.name);
    assert!(told.eq(&names), "each stone once, in the game's order");
    assert!(off.report.stones.is_empty());
    let stones = flow::GOSSIP_STONE;
    assert!(every.wrote_flow(stones) && !off.wrote_flow(stones));
    // A stone's flag marks it read.
    let marked = |seed: &Mod| {
        let gd = seed.game_data();
        let flags = names.iter().map(|n| hints::read_flag(n));
        flags.filter(|f| gd.kind_of(f) == Some("Bool")).count()
    };
    assert_eq!((marked(every), marked(off)), (hints::STONES, 0));
}

#[test]
fn a_stone_says_the_item_its_hint_is_of() {
    let Some(every) = written::every() else {
        return;
    };
    let archives = text::archives(&every.romfs).unwrap();
    let english = archives.iter().find(|r| r.contains("USen")).unwrap();
    let english = every.read(english);
    let english = Sarc::new(&english[..]).unwrap();
    let lines = english.get_data(&format!("{}.msbt", hints::FILE));
    let lines = Msbt::parse(lines.unwrap()).unwrap();
    let of_items = every.report.stones.iter().filter(|s| s.kind.is_item());
    let mut asked = 0;
    for stone in of_items {
        let (said, _) = split(&lines.get(&stone.name).unwrap().unwrap());
        // The space a line breaks at is gone.
        let said: String = said.split_whitespace().collect();
        let item: String = stone.item_name.split_whitespace().collect();
        // The game's text calls the token by its last word.
        let item = item.trim_start_matches("GoldSkulltula");
        assert!(said.contains(item), "{}: {said}", stone.item_name);
        asked += 1;
    }
    assert!(asked > 10, "{asked}");
}
