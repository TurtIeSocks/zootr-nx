//! The pause menu's shared slots, as the hook cycles them: the trade slot,
//! the Items page's `ItemArray` entry whose `SpecialDeal` is Biggoron's
//! sword challenge, the mask slot, the Equipment page's `EquipmentArray`
//! entry whose `SpecialDeal` is `Mask`, and, with Hookshot Select, the
//! Hookshot slot, the `ItemArray` entry holding the Longshot and the
//! Hookshot (`UI/Pouch/PouchTable`). With jumping shuffled the feathers'
//! slot, a row the seed adds ([`crate::feathers`]), is one more. Each
//! slot's items are in the table's own order, each with the ages that use it. See
//! `docs/research/in-game-ui.md`.
//!
//! A split slot's row is split into one row per item, in place: the Quick
//! Swap wheel lists one entry per row whose item Link holds and his age
//! can use, so each item gets its own. The rows share the slot's pane, each
//! with its own cell, which the hook keeps on the pick.

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlDoc, BymlMap};
use ounce_romfs::ModBuilder;
use zootr_hook::SlotSpec;
use zootr_hook::ui::{Age, Page, picker};

use crate::game::POUCH_TABLE;
use crate::known::{ItemName, Name, field, item};
use crate::settings::{NewGame, Setting, Words};
use crate::starting::chest_item;
use crate::text::{Copies, CopyLine, GUIDE, HEADER_TEXT, Says, guide_pane};

mod arrows;

const CHILD: u8 = Age::Child as u8;
const ADULT: u8 = Age::Adult as u8;
const BOTH: u8 = CHILD | ADULT;

/// A shared slot: its page, its entry in the page's list, its items with
/// their ages, and what the page draws each one by.
pub struct MenuSlot {
    page: Page,
    /// The page's list in the pouch table, and the slot's `SpecialDeal`,
    /// `None` for a row that has none.
    list: &'static Name,
    deal: Option<&'static Name>,
    /// The slot's row in the game's list, before any split.
    cell: u8,
    /// The setting that turns the slot on.
    setting: Setting,
    /// Whether the seed splits the slot's row into one row per item.
    split: bool,
    items: &'static [(&'static ItemName, u8)],
    /// What the page draws the item at table position `i` by, see
    /// [`zootr_hook::Slot`].
    kind: fn(usize) -> u8,
    /// How far each arrow is from the slot's middle, in the layout's units:
    /// just outside its border, which the layout doesn't record.
    arrow: f32,
}

/// The trade slot, latest in each chain first, as the table lists them.
/// The game's item kind list runs Weird Egg to Claim Check, the table's
/// reverse, and the cell setter takes a kind less one.
const TRADE: MenuSlot = MenuSlot {
    page: Page::Items,
    list: field::ITEM_ARRAY,
    deal: Some(field::SWORD_BIG_GORON_CHALLENGE),
    cell: 22,
    setting: Setting::MenuCycling,
    split: true,
    items: &[
        (item::CLAIM_CHECK, ADULT),
        (item::EYE_DROP, ADULT),
        (item::EYEBALL_FROG, ADULT),
        (item::PRESCRIPTION, ADULT),
        (item::BROKEN_SWORD, ADULT),
        (item::POACHER_SAW, ADULT),
        (item::ODD_POWDER, ADULT),
        (item::ODD_MUSHROOM, ADULT),
        (item::COJIRO_CUCCO, ADULT),
        (item::POCKET_CUCCO, ADULT),
        (item::POCKET_EGG, ADULT),
        (item::ZELDA_LETTER, CHILD),
        (item::ALARM_CUCCO, CHILD),
        (item::WEIRD_EGG, CHILD),
    ],
    kind: |i| 44 - i as u8,
    arrow: 180.0,
};

/// The mask slot. Each mask's icon frame is its place in the Equipment
/// page's icon list, Keaton 12 to Gerudo 19.
const MASKS: MenuSlot = MenuSlot {
    page: Page::Equipment,
    list: field::EQUIPMENT_ARRAY,
    deal: Some(field::MASK),
    cell: 12,
    setting: Setting::MenuCycling,
    split: false,
    items: &[
        (item::ARMOR_CHILD_MASK_TRUTH, BOTH),
        (item::ARMOR_CHILD_MASK_GORON, BOTH),
        (item::ARMOR_CHILD_MASK_ZORA, BOTH),
        (item::ARMOR_CHILD_MASK_GERUDO, BOTH),
        (item::ARMOR_CHILD_MASK_BUNNY, BOTH),
        (item::ARMOR_CHILD_MASK_SPOOKY, BOTH),
        (item::ARMOR_CHILD_MASK_SKULL, BOTH),
        (item::ARMOR_CHILD_MASK_KEATON, BOTH),
    ],
    kind: |i| [16, 17, 18, 19, 15, 14, 13, 12][i],
    arrow: 225.0,
};

/// The Hookshot slot, with Hookshot Select: the Longshot first, as the
/// table lists them. The game's item kind list has the Hookshot 6 and the
/// Longshot 7, and the cell setter takes a kind less one. The row has no
/// `SpecialDeal`.
const HOOKSHOT: MenuSlot = MenuSlot {
    page: Page::Items,
    list: field::ITEM_ARRAY,
    deal: None,
    cell: 7,
    setting: Setting::HookshotSelect,
    split: true,
    items: &[(item::LONGSHOT, ADULT), (item::HOOKSHOT, ADULT)],
    kind: |i| 6 - i as u8,
    arrow: 250.0,
};

/// The feathers' slot, on the row the seed adds after the game's. Both
/// show the one icon frame, whose picture goes by the item's name.
const FEATHERS: MenuSlot = MenuSlot {
    page: Page::Equipment,
    list: field::EQUIPMENT_ARRAY,
    deal: None,
    cell: 15,
    setting: Setting::ShuffleJump,
    split: false,
    items: &[
        (crate::feathers::ROCS, BOTH),
        (crate::feathers::KOKIRIS, BOTH),
    ],
    kind: |_| 25,
    arrow: 205.0,
};

/// Every shared slot, in the table's order.
pub const ALL: [&MenuSlot; 4] = [&TRADE, &MASKS, &HOOKSHOT, &FEATHERS];

impl MenuSlot {
    /// The slot's name in errors: its `SpecialDeal`, else its first item.
    fn name(&self) -> &'static str {
        self.deal.unwrap_or(self.items[0].0).get()
    }

    /// Whether `row`, the slot's in the game's list, is this slot's: its
    /// `SpecialDeal`, or none for a slot without one.
    fn is_row(&self, row: &BymlMap) -> bool {
        let deal = row.get(field::SPECIAL_DEAL.get());
        deal == self.deal.map(|d| Byml::String(d.get().into())).as_ref()
    }

    /// How many rows splitting it adds.
    fn added(&self) -> u8 {
        match self.split {
            true => (self.items.len() - 1) as u8,
            false => 0,
        }
    }
}

/// The shared slots a seed cycles: those whose setting is on, and the trade
/// and mask slots wherever Link can hold several ([`several()`]), or all but
/// one would be out of reach. Each item's ages are the row's, opened to the
/// child where a Both Ages toggle on opens it.
pub struct Cycled {
    slots: Vec<&'static MenuSlot>,
    opened: Vec<&'static ItemName>,
}

/// Whether Link keeps every mask he gets, so he can hold several.
pub fn keeps_masks(new_game: &NewGame) -> bool {
    new_game.randomized || starts_with(new_game, &MASKS)
}

/// Whether Link can hold several trade items or masks: any a randomizer
/// deals, and one he starts with beside the next he gets.
fn several(new_game: &NewGame) -> bool {
    keeps_masks(new_game) || starts_with(new_game, &TRADE)
}

/// Whether Link starts with an item of `slot`, which logic counts as held
/// for good.
fn starts_with(new_game: &NewGame, slot: &MenuSlot) -> bool {
    let owned = new_game.start.owned();
    (slot.items.iter()).any(|(i, _)| owned.contains(chest_item(i)))
}

impl Default for Cycled {
    /// The trade and mask slots, with no toggle on.
    fn default() -> Self {
        Self::with(true, &Words::default())
    }
}

impl Cycled {
    /// `new_game`'s slots.
    pub fn of(new_game: &NewGame) -> Self {
        Self::with(several(new_game), &new_game.on)
    }

    /// The slots and toggles in `on`, a seed's settings on, the trade and
    /// mask slots among them where Link holds `several`.
    fn with(several: bool, on: &Words) -> Self {
        Self {
            slots: (ALL.into_iter())
                .filter(|s| on.has(s.setting) || several && s.setting == Setting::MenuCycling)
                .collect(),
            opened: crate::ageless::toggles::Enabled::of(on).rows(),
        }
    }

    /// Whether the seed cycles no slot.
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// Every slot, as the fullest table writes them.
    pub fn every() -> Self {
        Self {
            slots: ALL.to_vec(),
            opened: Vec::new(),
        }
    }

    /// Each slot's items as the table writes them: name, ages and kind.
    pub fn actors(&self) -> Vec<Vec<(&'static str, u8, u8)>> {
        (self.slots.iter())
            .map(|slot| {
                (slot.items.iter().enumerate())
                    .map(|(i, &(name, ages))| (name.get(), self.ages(name, ages), (slot.kind)(i)))
                    .collect()
            })
            .collect()
    }

    /// `ages`, with the child's where a toggle on opens `name`'s row.
    fn ages(&self, name: &ItemName, ages: u8) -> u8 {
        match self.opened.contains(&name) {
            true => ages | CHILD,
            false => ages,
        }
    }

    /// The slots for the table, each borrowing its [`Self::actors`].
    pub fn specs<'a>(&self, actors: &'a [Vec<(&'a str, u8, u8)>]) -> Vec<SlotSpec<'a>> {
        (self.slots.iter().zip(actors))
            .map(|(slot, actors)| {
                let cell = self.cell(slot);
                SlotSpec {
                    page: slot.page,
                    cell,
                    last: cell + slot.added(),
                    arrows: self.arrows(slot),
                    actors,
                }
            })
            .collect()
    }

    /// `slot`'s first cell: its row, after the rows the splits before it on
    /// its page add.
    fn cell(&self, slot: &MenuSlot) -> u8 {
        let before = (self.slots.iter())
            .filter(|s| s.list == slot.list && s.cell < slot.cell)
            .map(|s| s.added())
            .sum::<u8>();
        slot.cell + before
    }

    /// Where `slot`'s arrows start among its page's panes, counted back from
    /// the end: its own, then those of the slots after it there.
    fn arrows(&self, slot: &MenuSlot) -> u8 {
        let from = self.slots.iter().skip_while(|s| !std::ptr::eq(**s, slot));
        zootr_hook::ARROWS * from.filter(|s| s.page == slot.page).count() as u8
    }

    /// The split slots, the last row first, so a split leaves the rows
    /// before it where the game has them.
    fn splits(&self) -> Vec<&'static MenuSlot> {
        let mut split: Vec<_> = self.slots.iter().copied().filter(|s| s.split).collect();
        split.sort_by_key(|s| std::cmp::Reverse((s.list.get(), s.cell)));
        split
    }
}

/// `cycled`'s slots on the pause menu: each split slot's row, one per item,
/// and each slot's arrows. Every row is an object the game
/// allocates on the table's heap, so its RESTBL entry grows with the row
/// count: grown by bytes alone, the Mac build crashes loading it.
pub fn write(builder: &mut ModBuilder, cycled: &Cycled) -> Result<()> {
    let mut doc = BymlDoc::parse(&builder.read(POUCH_TABLE)?)?;
    let before = rows(&doc.root);
    split(&mut doc.root, cycled)?;
    let after = rows(&doc.root);
    builder.write(POUCH_TABLE, &doc.to_binary())?;
    builder.scale(POUCH_TABLE, before, after)?;
    arrows::write(builder, cycled, &doc.root)
}

/// Split each of `cycled`'s split slots' rows in the pause menu's table at
/// `root` into one row per item, in place and in the table's order, each a
/// copy of the row with one actor.
fn split(root: &mut Byml, cycled: &Cycled) -> Result<()> {
    for slot in cycled.splits() {
        let list = (root.as_mut_map()?.get_mut(slot.list.get()))
            .with_context(|| format!("the pause menu lacks {}", slot.list))?
            .as_mut_array()?;
        let at = usize::from(slot.cell);
        let row = list.get(at).context("the slot's row")?.as_map()?.clone();
        ensure!(slot.is_row(&row), "row {at} isn't the {} slot", slot.name());
        let actors = row
            .get(field::ACTOR.get())
            .context("the slot's actors")?
            .as_array()?
            .to_vec();
        let names = (actors.iter()).map(|a| a.as_map().ok().and_then(crate::copies::row_name));
        ensure!(
            names.eq(slot.items.iter().map(|(n, _)| Some(n.get()))),
            "the {} slot changed",
            slot.name()
        );
        let split = actors.into_iter().map(|actor| {
            let mut one = row.clone();
            one.insert(field::ACTOR.get().into(), Byml::Array(vec![actor]));
            Byml::Map(one)
        });
        list.splice(at..=at, split);
    }
    Ok(())
}

/// The words the hook writes over the footer's guides on a slot holding
/// several, and the path to a guide's text, in the overlay's message file.
pub fn captions() -> Copies<'static> {
    let words = [picker::CHOOSE, picker::CANCEL, picker::UNEQUIP]
        .map(|(l, says)| (l.to_owned(), says.to_owned()));
    let new = (words.into_iter().chain([guide_pane()]))
        .map(|(label, says)| CopyLine {
            label,
            sources: vec![format!("{GUIDE}Back")],
            says: Says::Text(says),
        })
        .collect();
    Copies {
        file: HEADER_TEXT,
        new,
    }
}

/// How many rows the table at `root` has, on every page.
pub fn rows(root: &Byml) -> usize {
    let pages = root.as_map().into_iter().flat_map(|m| m.values());
    pages
        .filter_map(|p| p.as_array().ok())
        .map(|a| a.len())
        .sum()
}

#[cfg(test)]
mod tests {
    use ounce_formats::{Byml, BymlDoc};

    use super::*;
    use crate::vocab::Item;

    fn get(m: &Byml, key: &Name) -> Option<Byml> {
        m.as_map().unwrap().get(&**key).cloned()
    }

    /// The rows of `slot`'s page in `doc`.
    fn list(doc: &BymlDoc, slot: &MenuSlot) -> Vec<Byml> {
        get(&doc.root, slot.list)
            .unwrap()
            .as_array()
            .unwrap()
            .to_vec()
    }

    #[test]
    fn the_items_and_ages_are_the_game_s_in_its_order() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut doc = BymlDoc::parse(&romfs.read(crate::game::POUCH_TABLE).unwrap()).unwrap();
        crate::feathers::cell::entry(&mut doc.root).unwrap();
        for slot in ALL {
            let entries = list(&doc, slot);
            let names = |row: &Byml| -> Vec<String> {
                let actors = get(row, field::ACTOR).unwrap();
                (actors.as_array().unwrap().iter())
                    .map(|a| {
                        get(a, field::ACTOR_SHORT)
                            .unwrap()
                            .as_string()
                            .unwrap()
                            .to_string()
                    })
                    .collect()
            };
            let ours = |s: &MenuSlot| -> Vec<String> {
                s.items.iter().map(|(n, _)| n.get().to_owned()).collect()
            };
            let cell = (entries.iter())
                .position(|row| slot.is_row(row.as_map().unwrap()) && names(row) == ours(slot))
                .unwrap_or_else(|| panic!("no {} row", slot.name()));
            assert_eq!(cell, usize::from(slot.cell), "{}", slot.name());
            let usable = |a: &Byml, f: &Name| get(a, f) == Some(Byml::Bool(true));
            let game: Vec<_> = get(&entries[cell], field::ACTOR)
                .unwrap()
                .as_array()
                .unwrap()
                .iter()
                .map(|a| {
                    [
                        (field::IS_USABLE_CHILD, CHILD),
                        (field::IS_USABLE_ADULT, ADULT),
                    ]
                    .into_iter()
                    .filter(|&(f, _)| usable(a, f))
                    .fold(0, |ages, (_, age)| ages | age)
                })
                .collect();
            let ages: Vec<_> = slot.items.iter().map(|&(_, a)| a).collect();
            assert_eq!(game, ages, "{}", slot.name());
        }
    }

    #[test]
    fn a_seed_cycles_where_link_can_hold_several() {
        let cycles = |new_game: NewGame| !Cycled::of(&new_game).is_empty();
        assert!(!cycles(NewGame::default()));
        assert!(cycles(NewGame {
            randomized: true,
            ..Default::default()
        }));
        for (item, want) in [
            (Item::ClaimCheck, true),
            (Item::KeatonMask, true),
            (Item::Slingshot, false),
        ] {
            let start = crate::starting::Start::of(&[item]);
            let new_game = NewGame {
                start,
                ..Default::default()
            };
            assert_eq!(cycles(new_game), want, "{item}");
        }
    }

    /// The table `cycled` writes, beside the game's, through the scratch
    /// folder `dir`: each test has its own, as they run side by side.
    fn written(dir: &str, cycled: &Cycled) -> Option<(BymlDoc, BymlDoc)> {
        let romfs = crate::game::dev_dump()?;
        let dir = scratch::dir(dir);
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let vanilla = BymlDoc::parse(&romfs.read(POUCH_TABLE).unwrap()).unwrap();
        // As a seed does: the feathers' cell comes first.
        crate::feathers::cell::write(&mut builder).unwrap();
        write(&mut builder, cycled).unwrap();
        let split = BymlDoc::parse(&builder.read(POUCH_TABLE).unwrap()).unwrap();
        Some((vanilla, split))
    }

    /// Each of `rows` holds one of `old`'s actors, in order, and is `old`
    /// otherwise.
    fn one_actor_each(rows: &[Byml], old: &Byml) {
        let actors = get(old, field::ACTOR).unwrap();
        let actors = actors.as_array().unwrap();
        assert_eq!(rows.len(), actors.len());
        for (i, row) in rows.iter().enumerate() {
            let one = get(row, field::ACTOR).unwrap();
            assert_eq!(one.as_array().unwrap(), &actors[i..=i]);
            let (mut a, mut b) = (row.as_map().unwrap().clone(), old.as_map().unwrap().clone());
            a.remove(field::ACTOR.get());
            b.remove(field::ACTOR.get());
            assert_eq!(a, b, "row {i} keeps the slot's pane and deal");
        }
    }

    #[test]
    fn the_trade_row_splits_into_one_row_per_item_in_place() {
        let Some((vanilla, split)) = written("zootr-menu-trade", &Cycled::default()) else {
            return;
        };
        let (old, new) = (list(&vanilla, &TRADE), list(&split, &TRADE));
        let n = TRADE.items.len();
        assert_eq!(new.len(), old.len() + n - 1);
        assert_eq!(new[..22], old[..22]);
        assert_eq!(new[22 + n..], old[23..]);
        one_actor_each(&new[22..22 + n], &old[22]);
    }

    #[test]
    fn hookshot_select_splits_its_row_too_and_the_trade_rows_follow() {
        let Some((vanilla, split)) = written("zootr-menu-every", &Cycled::every()) else {
            return;
        };
        let (old, new) = (list(&vanilla, &TRADE), list(&split, &TRADE));
        let n = TRADE.items.len();
        assert_eq!(new.len(), old.len() + n);
        assert_eq!(new[..7], old[..7]);
        one_actor_each(&new[7..9], &old[7]);
        assert_eq!(new[9..23], old[8..22]);
        one_actor_each(&new[23..23 + n], &old[22]);
        assert_eq!(new[23 + n..], old[23..]);
    }

    /// Each slot's first and last cell, as `cycled`'s table writes them.
    fn cells(cycled: &Cycled) -> Vec<(u8, u8)> {
        let actors = cycled.actors();
        (cycled.specs(&actors).iter())
            .map(|s| (s.cell, s.last))
            .collect()
    }

    #[test]
    fn a_split_moves_the_cells_after_it_on_its_page() {
        assert_eq!(cells(&Cycled::default()), [(22, 35), (12, 12)]);
        let every = [(23, 36), (12, 12), (7, 8), (15, 15)];
        assert_eq!(cells(&Cycled::every()), every);
    }

    #[test]
    fn a_slot_s_arrows_are_counted_from_its_page_s_end() {
        let from_end = |cycled: &Cycled| -> Vec<u8> {
            let actors = cycled.actors();
            cycled.specs(&actors).iter().map(|s| s.arrows).collect()
        };
        assert_eq!(from_end(&Cycled::default()), [4, 4]);
        // Trade and Hookshot share a page, the masks and feathers the other.
        assert_eq!(from_end(&Cycled::every()), [8, 8, 4, 4]);
    }

    #[test]
    fn the_hookshot_slot_is_hookshot_select_s() {
        let on = |ids: &[Setting]| Cycled::with(true, &Words::of(ids.iter().copied()));
        assert_eq!(on(&[]).slots.len(), 2);
        assert_eq!(on(&[Setting::HookshotSelect]).slots.len(), 3);
    }

    #[test]
    fn a_both_ages_toggle_opens_its_item_in_the_slot_to_the_child() {
        let on = |ids: &[Setting]| {
            let mut ids = Words::of(ids.iter().copied());
            ids.insert(Setting::HookshotSelect);
            Cycled::with(true, &ids).actors()[2]
                .iter()
                .map(|a| a.1)
                .collect::<Vec<_>>()
        };
        assert_eq!(on(&[]), [ADULT, ADULT]);
        assert_eq!(on(&[Setting::BothAgesHookshot]), [ADULT, BOTH]);
        assert_eq!(on(&[Setting::BothAgesLongshot]), [BOTH, ADULT]);
    }

    #[test]
    fn trade_kinds_run_from_the_claim_check_down_to_the_weird_egg() {
        let kinds: Vec<_> = Cycled::default().actors()[0].iter().map(|a| a.2).collect();
        assert_eq!((kinds[0], kinds[13]), (44, 31));
    }

    #[test]
    fn the_longshot_and_hookshot_kinds_are_the_game_s_less_one() {
        let kinds: Vec<_> = Cycled::every().actors()[2].iter().map(|a| a.2).collect();
        assert_eq!(kinds, [6, 5]);
    }

    #[test]
    fn each_mask_has_its_own_icon_frame() {
        let mut frames: Vec<_> = Cycled::default().actors()[1].iter().map(|a| a.2).collect();
        frames.sort();
        assert_eq!(frames, (12..20).collect::<Vec<_>>());
    }
}
