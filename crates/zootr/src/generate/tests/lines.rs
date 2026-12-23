//! The lines a written mod says for what its checks hold.

use std::collections::HashMap;

use ounce_formats::{Msbt, frame_dict_id};
use ounce_romfs::Romfs;
use roead::sarc::Sarc;

use crate::checks::Drop;
use crate::game::dev_dump;
use crate::known::{flag, item};
use crate::scrubs::{self, SCRUBS};
use crate::settings::{NewGame, Setting, Words};
use crate::text::fixture::{fell_back, split};
use crate::text::{Lines, archives};

fn hammer_at_kokiri() -> HashMap<u64, Drop> {
    HashMap::from([(SCRUBS[0].hash(), Drop::from(item::HAMMER.to_string()))])
}

/// A mod dealing `drops` with scrubs on, in a folder of its own.
fn scrub_mod(romfs: &Romfs, drops: &HashMap<u64, Drop>, tag: &str) -> scratch::Scratch {
    let dir = scratch::dir(&format!("zootr-text-{tag}"));
    let new_game = NewGame {
        scrubs: crate::settings::Scrubs::All,
        ..Default::default()
    };
    let run = crate::progress::Run::silent();
    crate::generate::write_mod(romfs, &dir, drops, &new_game.into(), &[], &[], &[], &run).unwrap();
    dir
}

/// In every language of the mod in `dir`, `lines`' line naming the
/// hammer keeps its vanilla line's tags, or is its fallback. In English
/// it reads as the vanilla line with the Piece of Heart swapped out.
fn hammer_named(romfs: &Romfs, dir: &std::path::Path, lines: &Lines) {
    let (label, _) = lines.new.iter().find(|(_, i)| *i == item::HAMMER).unwrap();
    let rels = archives(romfs).unwrap();
    assert_eq!(rels.len(), 16);
    for rel in &rels {
        let raw = std::fs::read(dir.join("romfs").join(rel)).unwrap();
        let vanilla = std::fs::read(romfs.root().join(rel)).unwrap();
        assert_eq!(frame_dict_id(&raw), frame_dict_id(&vanilla), "{rel}");
        let data = romfs.dicts().decompress(rel, &raw).unwrap();
        let sarc = Sarc::new(&data).unwrap();
        let path = format!("{}.msbt", lines.file);
        let msbt = Msbt::parse(sarc.get_data(&path).unwrap()).unwrap();
        let line = |label: &str| msbt.get(label).unwrap().unwrap();
        let (new, like) = (line(label), line(lines.like.0));
        let ((new_text, new_tags), (old_text, old_tags)) = (split(&new), split(&like));
        assert!(new == line(lines.fallback) || new_tags == old_tags, "{rel}");
        if rel.contains("USen") {
            assert!(old_text.contains("Piece of Heart"));
            assert_eq!(
                new_text,
                old_text.replace("Piece of Heart", "Megaton Hammer")
            );
            assert!(!new_tags.is_empty());
            assert_eq!(new_tags, old_tags);
        }
    }
}

#[test]
fn a_hammer_at_kokiris_scrub_is_named_in_every_language() {
    let Some(romfs) = dev_dump() else { return };
    let drops = hammer_at_kokiri();
    let dir = scrub_mod(&romfs, &drops, "kokiri");
    let lines = scrubs::lines(&drops, crate::settings::Scrubs::All, Default::default());
    hammer_named(&romfs, &dir, &lines);
}

#[test]
fn the_riddle_scrub_says_a_fairy_bought_what_it_was_dealt() {
    let Some(romfs) = dev_dump() else { return };
    let riddle = (SCRUBS.iter()).find(|s| s.area == flag::HYRULE_FIELD && s.name == "heart piece");
    let drops = HashMap::from([(riddle.unwrap().hash(), Drop::from(item::HAMMER.to_string()))]);
    let dir = scrub_mod(&romfs, &drops, "riddle");
    let lines = scrubs::sold_out(&drops, crate::settings::Scrubs::All);
    assert_eq!(lines.len(), 3);
    for l in &lines {
        hammer_named(&romfs, &dir, l);
    }
}

#[test]
fn a_scrub_and_link_the_goron_both_name_what_they_give() {
    let Some(romfs) = dev_dump() else { return };
    let dir = scratch::dir("zootr-text-two");
    let mut drops = hammer_at_kokiri();
    let goron = crate::gifts::GIFTS
        .iter()
        .find(|g| g.giver == "Link the Goron");
    drops.insert(goron.unwrap().hash(), Drop::from(item::HAMMER.to_string()));
    let new_game = NewGame {
        scrubs: crate::settings::Scrubs::All,
        ..Default::default()
    };
    crate::generate::write_mod(
        &romfs,
        &dir,
        &drops,
        &new_game.into(),
        &[],
        &[],
        &[],
        &crate::progress::Run::silent(),
    )
    .unwrap();
    let mut lines = crate::gifts::lines(&drops, Default::default());
    lines.push(scrubs::lines(
        &drops,
        crate::settings::Scrubs::All,
        Default::default(),
    ));
    assert_eq!(lines.len(), 2);
    let rel = archives(&romfs)
        .unwrap()
        .into_iter()
        .find(|r| r.contains("USen"));
    let rel = rel.unwrap();
    let data = crate::game::read_built(&romfs, &dir, &rel);
    let sarc = Sarc::new(&data).unwrap();
    for l in &lines {
        let msbt = Msbt::parse(sarc.get_data(&format!("{}.msbt", l.file)).unwrap()).unwrap();
        let line = |label: &str| split(&msbt.get(label).unwrap().unwrap()).0;
        let (new, old) = (line(&l.new[0].0), line(l.like.0));
        assert_ne!(new, old, "{}", l.file);
        assert!(new.contains("Megaton Hammer"), "{}: {new}", l.file);
    }
}

#[test]
fn a_line_naming_bombchus_in_the_plural_names_the_dealt_item() {
    let Some(romfs) = dev_dump() else { return };
    let dir = scratch::dir("zootr-text-chus");
    let carpet = crate::gifts::GIFTS
        .iter()
        .find(|g| g.giver == "Carpet merchant");
    let drops = HashMap::from([(carpet.unwrap().hash(), Drop::from(item::HAMMER.to_string()))]);
    let new_game = NewGame {
        on: Words::of([Setting::Merchants]),
        ..Default::default()
    };
    crate::generate::write_mod(
        &romfs,
        &dir,
        &drops,
        &new_game.into(),
        &[],
        &[],
        &[],
        &crate::progress::Run::silent(),
    )
    .unwrap();
    let lines = crate::gifts::lines(&drops, Default::default());
    let [l] = &lines[..] else {
        panic!("{} lines", lines.len())
    };
    let rel = archives(&romfs)
        .unwrap()
        .into_iter()
        .find(|r| r.contains("USen"));
    let rel = rel.unwrap();
    let data = crate::game::read_built(&romfs, &dir, &rel);
    let sarc = Sarc::new(&data).unwrap();
    let msbt = Msbt::parse(sarc.get_data(&format!("{}.msbt", l.file)).unwrap()).unwrap();
    let line = |label: &str| split(&msbt.get(label).unwrap().unwrap()).0;
    let (new, old) = (line(&l.new[0].0), line(l.like.0));
    assert!(old.contains("Bombchus"), "{old}");
    assert_eq!(new, old.replace("Bombchus", "Megaton Hammer"));
}

/// Dealt the hammer, the bean seller's offer, his choice and his thanks
/// name it in place of his beans, whichever way they spell them.
#[test]
fn the_bean_sellers_lines_name_the_dealt_item_in_place() {
    let Some(romfs) = dev_dump() else { return };
    let dir = scratch::dir("zootr-text-beans");
    let seller = crate::gifts::GIFTS
        .iter()
        .find(|g| g.giver == "Bean seller");
    let drops = HashMap::from([(seller.unwrap().hash(), Drop::from(item::HAMMER.to_string()))]);
    let new_game = NewGame {
        on: Words::of([crate::settings::Beans::Shuffled]),
        ..Default::default()
    };
    crate::generate::write_mod(
        &romfs,
        &dir,
        &drops,
        &new_game.into(),
        &[],
        &[],
        &[],
        &crate::progress::Run::silent(),
    )
    .unwrap();
    let lines = crate::gifts::lines(&drops, Default::default());
    assert_eq!(lines.len(), 3);
    let rel = archives(&romfs)
        .unwrap()
        .into_iter()
        .find(|r| r.contains("USen"))
        .unwrap();
    let msbt = |data: &[u8], file: &str| {
        let sarc = Sarc::new(data).unwrap();
        Msbt::parse(sarc.get_data(&format!("{file}.msbt")).unwrap()).unwrap()
    };
    let (built, vanilla) = (
        crate::game::read_built(&romfs, &dir, &rel),
        romfs.read(&rel).unwrap(),
    );
    for l in &lines {
        assert_eq!(l.new, [(l.like.0.to_owned(), item::HAMMER.get())]);
        let line =
            |data: &[u8], label: &str| split(&msbt(data, l.file).get(label).unwrap().unwrap()).0;
        let (new, old) = (line(&built, l.like.0), line(&vanilla, l.like.0));
        assert!(old.to_lowercase().contains("magic beans"), "{old}");
        let named =
            (old.replace("magic beans", "Megaton Hammer")).replace("Magic beans", "Megaton Hammer");
        assert_eq!(new, named);
    }
}

#[test]
fn a_key_copy_at_a_scrub_is_named_by_its_dungeon() {
    let Some(romfs) = dev_dump() else { return };
    let dir = scratch::dir("zootr-text-copy");
    let copy = crate::keys::boss(crate::dungeon::Dungeon::ForestTemple);
    let drops = HashMap::from([(SCRUBS[0].hash(), Drop::from(copy.clone()))]);
    let new_game = NewGame {
        scrubs: crate::settings::Scrubs::All,
        keys: crate::settings::DungeonKeys::Singles,
        ..Default::default()
    };
    crate::generate::write_mod(
        &romfs,
        &dir,
        &drops,
        &new_game.into(),
        &[],
        &[],
        &[],
        &crate::progress::Run::silent(),
    )
    .unwrap();
    let lines = scrubs::lines(&drops, crate::settings::Scrubs::All, Default::default());
    let (label, _) = lines.new.iter().find(|(_, i)| *i == copy).unwrap();
    let rel = archives(&romfs)
        .unwrap()
        .into_iter()
        .find(|r| r.contains("USen"))
        .unwrap();
    let data = crate::game::read_built(&romfs, &dir, &rel);
    let sarc = Sarc::new(&data).unwrap();
    let path = format!("{}.msbt", lines.file);
    let msbt = Msbt::parse(sarc.get_data(&path).unwrap()).unwrap();
    let (text, _) = split(&msbt.get(label).unwrap().unwrap());
    // The copy's own name, not the line naming no item.
    assert!(text.contains("Forest Temple"), "{text}");
}

#[test]
fn only_languages_without_item_names_fall_back() {
    let Some(romfs) = dev_dump() else { return };
    let drops = hammer_at_kokiri();
    let lines = scrubs::lines(&drops, crate::settings::Scrubs::All, Default::default());
    // Polish item names are empty in this file.
    let langs = ["EUpl"];
    let want = langs.iter().flat_map(|lang| {
        let labels = lines.new.iter().map(move |(l, _)| format!("{lang} {l}"));
        labels.collect::<Vec<_>>()
    });
    assert_eq!(fell_back(&romfs, &lines), want.collect::<Vec<_>>());
}
