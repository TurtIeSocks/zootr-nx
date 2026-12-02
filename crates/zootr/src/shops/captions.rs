//! The description a shelf shows under each item's name.

use anyhow::{Context, Result};
use ounce_formats::Romfs;

use super::Shelves;
use crate::foreign::{self, Foreign};
use crate::names::{ITEMS, name_label};
use crate::text::{Copies, CopyLine};

/// The shop text under an item's name, which only the game's own goods
/// have: `<stem>_ShopCaption`, beside the `<stem>_Name` naming the item.
const CAPTION: &str = "_ShopCaption";
/// Where a stand-in's caption is copied from: its get window's, which says
/// what it does as the goods' do, else its menu's (maintainer, 2026-11-15).
/// Songs have only the first.
const CAPTION_SOURCES: [&str; 2] = ["_GetCaption", "_Caption"];

/// A caption for each item the shelves show, copied from its own text, or
/// a trap's from the item it passes for (`foreign` holds the traps).
pub fn captions(romfs: &Romfs, shelves: &Shelves, foreign: &[Foreign]) -> Result<Copies<'static>> {
    let stem = |label: &str| {
        label
            .strip_suffix("_Name")
            .context("a name label")
            .map(str::to_owned)
    };
    let mut new = Vec::new();
    for item in shelves.stands.iter().map(|s| s.item) {
        let Some(label) = name_label(romfs, item)? else {
            continue;
        };
        let caption = format!("{}{CAPTION}", stem(&label)?);
        if !new.iter().any(|l: &CopyLine| l.label == caption) {
            let from = stem(foreign::disguise(foreign, item).unwrap_or(&label))?;
            let sources = CAPTION_SOURCES.map(|s| format!("{from}{s}")).to_vec();
            new.push(CopyLine::plain(caption, sources));
        }
    }
    Ok(Copies {
        file: ITEMS.strip_suffix(".msbt").context("a message file")?,
        new,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::checks::Drop;
    use crate::foreign::Owner;
    use crate::game::dev_dump;
    use crate::gamedata::GameData;
    use crate::known::{field, item};
    use crate::settings::NewGame;
    use crate::shops::slots;
    use crate::standins::Tables;

    #[test]
    fn a_slot_captions_its_item_from_the_get_window_then_the_menu() {
        let Some(romfs) = dev_dump() else { return };
        let slots = slots(&romfs).unwrap();
        let goron = slots.iter().find(|s| s.shop == "Goron Shop").unwrap();
        let drops = HashMap::from([(goron.hash(), Drop::from(item::HOOKSHOT.to_string()))]);
        let gd = GameData::load(&romfs).unwrap();
        let tables = Tables::load(&romfs).unwrap();
        let new_game = NewGame {
            shop_slots: Some(crate::settings::ShopSlots::One),
            progressive: true,
            ..NewGame::default()
        };
        let shelves = Shelves::new(&slots, &drops, &new_game, &gd, &tables).unwrap();
        let copies = captions(&romfs, &shelves, &[]).unwrap();
        // Each level it can show has its caption.
        let longshot = format!("{}_ShopCaption", item::LONGSHOT);
        assert!(copies.new.iter().any(|l| l.label == longshot));
        assert_eq!(copies.file, format!("{}/PouchContent", field::ACTOR_MSG));
        let line = (copies.new.iter())
            .find(|l| l.label == format!("{}_ShopCaption", item::HOOKSHOT))
            .unwrap();
        assert_eq!(
            line.sources,
            &[
                format!("{}_GetCaption", item::HOOKSHOT),
                format!("{}_Caption", item::HOOKSHOT)
            ]
        );
        let labels = copies.new.iter().map(|l| &l.label);
        assert!(labels.clone().all(|l| l.ends_with("_ShopCaption")));
        let unique: std::collections::HashSet<_> = labels.clone().collect();
        assert_eq!(unique.len(), labels.count());
    }

    #[test]
    fn a_trap_on_a_shelf_is_captioned_as_its_disguise() {
        let Some(romfs) = dev_dump() else { return };
        let slots = slots(&romfs).unwrap();
        let goron = slots.iter().find(|s| s.shop == "Goron Shop").unwrap();
        let trap = crate::ice_traps::DISGUISED[0].as_str();
        let drops = HashMap::from([(goron.hash(), Drop::from(trap.to_string()))]);
        let hookshot = name_label(&romfs, item::HOOKSHOT.get()).unwrap().unwrap();
        let foreign = [Foreign {
            actor: trap.to_string(),
            shows: item::HOOKSHOT.to_string(),
            model: None,
            owner: Owner::Trap {
                label: hookshot,
                trick: crate::ice_traps::Trick::PLAIN,
            },
        }];
        let gd = GameData::load(&romfs).unwrap();
        let tables = Tables::load(&romfs).unwrap();
        let new_game = NewGame {
            shop_slots: Some(crate::settings::ShopSlots::One),
            foreign: foreign.to_vec(),
            ..NewGame::default()
        };
        let shelves = Shelves::new(&slots, &drops, &new_game, &gd, &tables).unwrap();
        let copies = captions(&romfs, &shelves, &foreign).unwrap();
        let line = (copies.new.iter())
            .find(|l| l.label == format!("{trap}_ShopCaption"))
            .unwrap();
        // Hookshot's, as a Hookshot on the shelf reads: the trap's own
        // caption is a blank for its get.
        assert_eq!(
            line.sources,
            &[
                format!("{}_GetCaption", item::HOOKSHOT),
                format!("{}_Caption", item::HOOKSHOT)
            ]
        );
    }
}
