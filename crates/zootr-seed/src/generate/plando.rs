//! What a plando can pin, for the app's Plando page.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use anyhow::Result;
use ounce_romfs::Romfs;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::Spot;
use crate::checks::ItemCheck;
use crate::grid::Section;
use crate::known::ItemName;
use crate::map::pins::{self, Floors, LEFT_OUT, Pin};
use crate::progressive::{self, Line, Lines};
use crate::seed_names::SeedNames;
use crate::settings::{self, NewGame, Setting, Settings, group};
use crate::shuffle::{self, Fixed, Placement};
use crate::tracker::Got;
use crate::{keys, places};

/// A check a plando can pin an item to, named as a seed's report names it.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PlandoCheck {
    #[serde(with = "crate::spots::u64_text")]
    #[cfg_attr(feature = "specta", specta(type = String))]
    pub hash: u64,
    pub area: String,
    /// Its name (`Spot::name`).
    pub place: String,
    /// Its stable name (`check_names`), which the exclusion list keeps it
    /// by. None where its region hasn't been named: it can't be listed.
    pub name: Option<String>,
    /// What it holds in the vanilla game.
    pub vanilla: String,
    /// The setting that would deal it, when these settings don't: a
    /// toggle's id, or a choice's pick as `id=pick`.
    pub needs: Option<String>,
}

/// An item a plando can pin.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PlandoItem {
    pub actor: String,
    pub name: String,
    /// A progressive line's levels by name, lowest first, which its row's
    /// tip lists and a search for any of them finds. Empty outside a line.
    pub levels: Vec<String>,
    /// The Items grid's art for it, as found pins draw it.
    pub got: Option<Got>,
    /// The Items page's section it shows in. None for a pickup (rupees,
    /// ammo, refills), which the page doesn't show.
    pub section: Option<Section>,
    /// Its place in the Items page's order, pickups last: the lists sort
    /// by it.
    #[serde(skip)]
    order: (usize, usize),
}

impl PlandoItem {
    fn new(actor: &ItemName, name: String, levels: Vec<String>) -> Self {
        let place = crate::inventory::place(actor);
        let section = place.map(|(s, _)| s);
        let rank = |s| Section::ALL.iter().position(|&a| a == s).unwrap_or(0);
        let pickup = crate::inventory::pickups::order(actor);
        let order = match (place, pickup) {
            (Some((s, at)), _) => (rank(s), at),
            (None, Some(at)) => (Section::ALL.len(), at),
            (None, None) => (Section::ALL.len() + 1, 0),
        };
        Self {
            actor: actor.to_string(),
            name,
            levels,
            got: crate::inventory::pickups::art(actor),
            section,
            order,
        }
    }

    /// The lists' order: the Items page's, then by name.
    fn key(&self) -> (usize, usize, &str, &str) {
        (self.order.0, self.order.1, &self.name, &self.actor)
    }
}

/// Why a plando can't pin an item with these settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "kebab-case")]
pub enum Outside {
    /// Link starts with it, so it left the pool.
    Started,
    /// No check these settings shuffle holds it.
    NotDealt,
}

/// An item the game has that these settings' pool doesn't, and why.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct OutsideItem {
    pub item: PlandoItem,
    pub why: Outside,
}

/// What a plando can pick from with these settings, and why the deal
/// refuses `fixed`, if it does.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PlandoOptions {
    /// Each check once, by area then place: the dealt ones, then those one
    /// more setting would deal.
    pub checks: Vec<PlandoCheck>,
    /// The pool's items once each, by name. A progressive line is named by
    /// every level it gives.
    pub items: Vec<PlandoItem>,
    /// Every other item a seed can deal, by name: what these settings
    /// leave out of the pool, so a picker can say why it can't be pinned.
    pub outside: Vec<OutsideItem>,
    /// Why the deal refuses `fixed`, if it does.
    pub error: Option<String>,
}

/// The checks `settings` deal, the items their pool holds, and whether the
/// deal takes `fixed`.
pub fn options(romfs: &Romfs, settings: &Settings, fixed: &Fixed) -> Result<PlandoOptions> {
    let new_game = crate::start_edits::new_game(settings)?;
    let every = crate::holders::roster::all(romfs)?;
    let dealt = crate::holders::roster::dealt_of(romfs, every.clone(), &new_game)?;
    let mut seen = BTreeSet::new();
    let unique: Vec<_> = dealt.iter().filter(|c| seen.insert(c.hash)).collect();
    let skipped = skipped(romfs, &every, settings, &seen)?;
    let listed = (unique.iter().map(|c| (*c, None)))
        .chain(skipped.values().map(|(id, c)| (c, Some(id.clone()))))
        .filter(|(c, _)| pinnable(c));
    let (listed, needs): (Vec<&ItemCheck>, Vec<Option<String>>) = listed.unzip();
    let pool = pool_of(&dealt, &new_game)?;
    let mut unstarted = settings.clone();
    unstarted.remove(Setting::StartInventory);
    let unstarted = dealt_pool(romfs, &every, &unstarted)?;
    let lines = Lines::of(&new_game);
    // With progressive items on, a line is one item: a level outside the
    // pool is its line's, which the pool holds or lists once outside.
    let line = |a: &str| lines.progressive.then(|| progressive::named(a)).flatten();
    let mut lined: Vec<&Line> = pool.iter().filter_map(|a| line(a)).collect();
    let outside: BTreeMap<ItemName, Outside> =
        (dealt_pool(romfs, &every, &crate::settings::every_shuffle())?.into_iter())
            .filter(|a| !pool.contains(a))
            .filter(|a| match line(a) {
                Some(l) if lined.contains(&l) => false,
                Some(l) => {
                    lined.push(l);
                    true
                }
                None => true,
            })
            .map(|a| {
                let why = if unstarted.contains(&a) {
                    Outside::Started
                } else {
                    Outside::NotDealt
                };
                (a, why)
            })
            .collect();
    let levels = progressive::LINES
        .iter()
        .flat_map(|l| l.iter())
        .map(|(d, _)| d.get());
    let actors = (listed.iter().map(|c| c.item.get()))
        .chain(pool.iter().chain(outside.keys()).map(|i| i.get()))
        .chain(levels);
    let names = SeedNames::load(romfs, actors)?
        .packs(&new_game.packs)?
        .progressive(lines);
    let at = |c| Placement {
        check: c,
        item: *keys::pooled(c),
    };
    let mut spots: Vec<Spot> = listed.iter().map(|c| Spot::new(&at(c), &names)).collect();
    places::fill(romfs, &mut spots)?;
    let mut checks: Vec<PlandoCheck> = (spots.iter().zip(needs))
        .map(|(s, needs)| PlandoCheck {
            hash: s.hash,
            area: s.area_name.clone(),
            place: s.name().to_owned(),
            name: crate::check_names::of(s.hash).map(str::to_owned),
            vanilla: names.item(&s.vanilla),
            needs,
        })
        .collect();
    checks.sort_by(|a, b| (&a.area, &a.place, a.hash).cmp(&(&b.area, &b.place, b.hash)));
    let pooled = |actor: &ItemName| {
        let line = lines.climbs(actor).and_then(|_| line(actor));
        pool_item(&names, lines, line, actor)
    };
    let item = |actor: &ItemName| pool_item(&names, lines, line(actor), actor);
    let mut items: Vec<PlandoItem> = pool.iter().map(pooled).collect();
    items.sort_by(|a, b| a.key().cmp(&b.key()));
    let mut outside: Vec<OutsideItem> = (outside.iter())
        .map(|(a, &why)| OutsideItem { item: item(a), why })
        .collect();
    outside.sort_by(|a, b| a.item.key().cmp(&b.item.key()));
    let error = shuffle::deal(&dealt, fixed, &new_game).err();
    Ok(PlandoOptions {
        checks,
        items,
        outside,
        error: error.map(|e| format!("{e:#}")),
    })
}

/// Every check any settings deal, as a report's spots, and where each
/// stands on the map: the Plando page's map, built once from the dump.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PlandoPins {
    pub spots: Vec<Spot>,
    /// One a map placing it, none in a map with no drawing.
    pub pins: Vec<Pin>,
}

/// [`PlandoPins`] from the dump: every check [`options`] picks from, for
/// any settings, on the dungeon `floors` the caller already read.
pub fn pins(romfs: &Romfs, floors: &HashMap<String, Floors>) -> Result<PlandoPins> {
    // Every shuffle on adds the holders a setting reads (pots, Skulltulas),
    // and the vanilla set keeps checks a mode replaces (the fortress keys).
    let new_game = crate::start_edits::new_game(&crate::settings::every_shuffle())?;
    let every = (crate::holders::roster::dealt(romfs, &new_game)?)
        .into_iter()
        .chain(crate::holders::roster::all(romfs)?);
    let mut seen = BTreeSet::new();
    let unique: Vec<_> = (every.filter(|c| seen.insert(c.hash)))
        .filter(pinnable)
        .collect();
    let names = SeedNames::load(romfs, unique.iter().map(|c| c.item.get()))?;
    let mut spots: Vec<Spot> = (unique.iter())
        .map(|c| {
            let at = Placement {
                check: c,
                item: *keys::pooled(c),
            };
            Spot::new(&at, &names)
        })
        .collect();
    places::fill(romfs, &mut spots)?;
    let mut pins = pins::pins_on(romfs, floors, &spots)?;
    pins.retain(|p| !LEFT_OUT.contains(&p.map.as_str()));
    Ok(PlandoPins { spots, pins })
}

/// Whether a plando may pin `c`: not one the maintainer keeps out for good
/// (the Treasure Chest Game's room chests, Dampe's repeat prizes), which
/// the deal keeps vanilla under every setting.
fn pinnable(c: &ItemCheck) -> bool {
    !crate::ledger::kept_out(c)
}

/// The items `new_game` deals over `dealt` with nothing pinned, once each.
fn pool_of(dealt: &[ItemCheck], new_game: &NewGame) -> Result<BTreeSet<ItemName>> {
    let free = Fixed::new();
    let deal = shuffle::deal(dealt, &free, new_game)?;
    Ok(deal.items.into_iter().collect())
}

/// [`pool_of`] what `settings` deal of `every`.
fn dealt_pool(
    romfs: &Romfs,
    every: &[ItemCheck],
    settings: &Settings,
) -> Result<BTreeSet<ItemName>> {
    let new_game = crate::start_edits::new_game(settings)?;
    pool_of(
        &crate::holders::roster::dealt_of(romfs, every.to_vec(), &new_game)?,
        &new_game,
    )
}

/// `actor` in the picker: as its `line`'s label, naming each level the
/// seed's line gives, or as itself.
fn pool_item(names: &SeedNames, lines: Lines, line: Option<&Line>, actor: &ItemName) -> PlandoItem {
    let Some(line) = line else {
        return PlandoItem::new(actor, names.item(actor), vec![]);
    };
    let levels = lines.line(actor).unwrap_or(line.levels).iter();
    let levels = levels.map(|(drop, _)| names.item(drop)).collect();
    PlandoItem::new(actor, line.label.to_owned(), levels)
}

/// The choices whose picks the list offers, as it does a toggle.
const PICKS: [Setting; 1] = [Setting::Frogs];

/// The checks `settings` don't deal that one more setting would, by hash,
/// with that setting's id, or its pick as a rule spells it (`frogs=all`):
/// each toggle on the Shuffles and Dungeons panels that's off, turned on
/// alone, and each pick of [`PICKS`]. The first in the schema wins a check
/// two would deal. `every` is what [`crate::holders::roster::all`] gave.
fn skipped(
    romfs: &Romfs,
    every: &[ItemCheck],
    settings: &Settings,
    dealt: &BTreeSet<u64>,
) -> Result<BTreeMap<u64, (String, ItemCheck)>> {
    let on = settings::toggles_on(settings);
    let off: Vec<(String, Setting, Value)> = (settings::schema().iter())
        .filter(|d| d.group == group::SHUFFLES)
        .flat_map(|d| match &d.kind {
            settings::Kind::Toggle { .. } => vec![(d.id.to_string(), d.id, true.into())],
            settings::Kind::Choice { options, .. } if PICKS.contains(&d.id) => (options.iter())
                .map(|o| {
                    (
                        settings::value_word(d.id, &o.id),
                        d.id,
                        o.id.as_str().into(),
                    )
                })
                .collect(),
            _ => vec![],
        })
        .filter(|(word, ..)| !on.contains(word))
        .collect();
    // Each setting reads its own holders from the dump, so they read at once.
    let dealt_with = |id: Setting, value: &Value| -> Result<Vec<ItemCheck>> {
        let more = settings.clone().with(id, value.clone());
        crate::holders::roster::dealt_of(
            romfs,
            every.to_vec(),
            &crate::start_edits::new_game(&more)?,
        )
    };
    let each: Vec<Result<Vec<ItemCheck>>> = std::thread::scope(|scope| {
        let jobs: Vec<_> = (off.iter())
            .map(|(_, id, value)| scope.spawn(move || dealt_with(*id, value)))
            .collect();
        jobs.into_iter()
            .map(|job| job.join().unwrap_or_else(|p| std::panic::resume_unwind(p)))
            .collect()
    });
    let mut out = BTreeMap::new();
    for ((word, ..), checks) in off.iter().zip(each) {
        for check in checks? {
            if !dealt.contains(&check.hash) && !out.contains_key(&check.hash) {
                out.insert(check.hash, (word.clone(), check));
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::{ItemName, item};
    use crate::settings::At;

    #[test]
    fn every_item_a_plando_can_pin_has_art() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let every = crate::settings::every_shuffle();
        let got = options(&romfs, &every, &Fixed::new()).unwrap();
        let bare: Vec<_> = (got.items.iter().filter(|i| i.got.is_none()))
            .map(|i| format!("{} {}", i.actor, i.name))
            .collect();
        assert_eq!(bare, Vec::<String>::new(), "items the drawer draws bare");
        assert!(got.outside.iter().all(|o| o.item.got.is_some()));
    }

    #[test]
    fn a_bag_and_a_filled_bottle_show_themselves() {
        let Some(_romfs) = crate::game::dev_dump() else {
            return;
        };
        let icon = |actor: &ItemName| match PlandoItem::new(actor, String::new(), vec![]).got {
            Some(Got::Item { icon, .. }) => icon,
            other => panic!("{actor:?}: {other:?}"),
        };
        // Not the Bombs cell's bomb, nor an empty bottle.
        assert_eq!(icon(item::BOMB_BAG_SMALL), item::BOMB_BAG_SMALL.get());
        assert_eq!(icon(item::BOTTLE_MILK), item::BOTTLE_MILK.get());
    }

    #[test]
    fn items_list_in_the_items_pages_order_pickups_last() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let every = crate::settings::every_shuffle();
        let got = options(&romfs, &every, &Fixed::new()).unwrap();
        let rank = |s: Option<Section>| {
            s.map_or(Section::ALL.len(), |s| {
                Section::ALL.iter().position(|&a| a == s).unwrap()
            })
        };
        let ranks: Vec<_> = got.items.iter().map(|i| rank(i.section)).collect();
        assert!(ranks.is_sorted(), "{ranks:?}");
        let bag = got
            .items
            .iter()
            .find(|i| i.actor == item::BOMB_BAG_SMALL.get());
        assert_eq!(bag.and_then(|i| i.section), Some(Section::Upgrades));
    }

    #[test]
    fn items_left_out_of_the_pool_say_why() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut settings = crate::settings::favorites::randomizer();
        settings.set(Setting::Chests, true);
        settings.set(Setting::ProgressiveItems, false);
        let start = serde_json::json!({ "hover-boots": 1 });
        settings.set(Setting::StartInventory, start);
        let got = options(&romfs, &settings, &Fixed::new()).unwrap();
        let rows = got.items.iter().chain(got.outside.iter().map(|o| &o.item));
        let rows: Vec<_> = rows.collect();
        assert!(rows.iter().all(|i| i.levels.is_empty()), "no line row");
        assert!(
            rows.iter().any(|i| i.actor == item::LONGSHOT),
            "each level its own"
        );
        let why = |actor: &ItemName| {
            got.outside
                .iter()
                .find(|o| o.item.actor == actor.get())
                .map(|o| o.why)
        };
        assert!(got.items.iter().all(|i| i.actor != item::HOVER_BOOT.get()));
        assert_eq!(why(item::HOVER_BOOT), Some(Outside::Started));
        assert_eq!(why(item::MELODY_ZELDA_LULLABY), Some(Outside::NotDealt));
        assert!(
            got.items
                .iter()
                .all(|i| got.outside.iter().all(|o| o.item.actor != i.actor))
        );
    }

    #[test]
    fn options_name_each_check_once_and_report_a_refused_deal() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let settings = crate::settings::favorites::randomizer();
        let got = options(&romfs, &settings, &Fixed::new()).unwrap();
        assert_eq!(got.error, None);
        let hashes: BTreeSet<u64> = got.checks.iter().map(|c| c.hash).collect();
        assert_eq!(hashes.len(), got.checks.len(), "one row a check");
        assert!(
            got.checks
                .iter()
                .all(|c| !c.area.is_empty() && !c.place.is_empty())
        );
        let named: Vec<_> = got.checks.iter().filter(|c| c.name.is_some()).collect();
        assert!(!named.is_empty(), "the exclusion list keeps checks by name");
        for c in named {
            let name = c.name.as_deref().unwrap();
            assert_eq!(crate::check_names::named(name), Some(c.hash), "{name}");
        }
        assert!(got.items.iter().any(|i| i.actor == item::SWORD_KOKIRI));
        let hookshot = got.items.iter().find(|i| i.actor == item::HOOKSHOT);
        assert!(
            matches!(hookshot.unwrap().got, Some(Got::Item { .. })),
            "a grid item carries its art"
        );
        let strength = got.items.iter().find(|i| i.actor == item::GAUNTLET_GORON);
        let strength = strength.unwrap();
        assert_eq!(strength.name, "Progressive Strength Upgrade");
        assert_eq!(
            strength.levels,
            ["Goron Bracelet", "Silver Gauntlets", "Golden Gauntlets"],
            "a progressive line names each level it gives"
        );
        let levels = |items: &mut dyn Iterator<Item = &PlandoItem>| {
            items.filter(|i| i.actor == item::LONGSHOT).count()
        };
        let outside = &mut got.outside.iter().map(|o| &o.item);
        assert_eq!(
            levels(&mut got.items.iter()) + levels(outside),
            0,
            "no level row"
        );
        let gift = |c: &&PlandoCheck| c.needs.as_deref() == Some(Setting::NpcGifts.word());
        assert!(
            got.checks
                .iter()
                .filter(gift)
                .any(|c| c.area == "Goron City"),
            "a check NPC gifts would deal is listed"
        );
        let by = |needs: At| {
            let frogs = |c: &&PlandoCheck| c.needs.as_deref() == Some(&*needs.word());
            got.checks.iter().filter(frogs).count()
        };
        assert_eq!(
            by(settings::Frogs::HeartPieces.at()),
            2,
            "the least pick that deals it"
        );
        assert_eq!(by(settings::Frogs::All.at()), 5);
        let dealt = got.checks.iter().find(|c| c.needs.is_none()).unwrap();
        let first = dealt.hash;
        let fine = Fixed::from([(first, got.items[0].actor.clone())]);
        assert_eq!(options(&romfs, &settings, &fine).unwrap().error, None);
        let gone = Fixed::from([(1, item::SWORD_KOKIRI.to_string())]);
        let error = options(&romfs, &settings, &gone).unwrap().error.unwrap();
        assert!(error.contains("no check with hash 1"), "{error}");
    }

    #[test]
    fn pins_place_every_check_a_plando_can_name() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = std::path::Path::new(crate::game::DEV_DUMP);
        let floors = crate::map::pins::dungeon_floors(&romfs, game).unwrap();
        let got = pins(&romfs, &floors).unwrap();
        let json = serde_json::to_vec(&got).unwrap();
        let back: PlandoPins = serde_json::from_slice(&json).unwrap();
        assert_eq!(back, got, "the app's disk cache gives back what it kept");
        let settings = crate::settings::favorites::randomizer();
        let listed = options(&romfs, &settings, &Fixed::new()).unwrap().checks;
        let spots: BTreeSet<u64> = got.spots.iter().map(|s| s.hash).collect();
        let missing: Vec<_> = (listed.iter())
            .filter(|c| !spots.contains(&c.hash))
            .map(|c| format!("{} {}", c.area, c.place))
            .collect();
        assert!(
            missing.is_empty(),
            "options lists checks pins lack: {missing:?}"
        );
        assert!(
            got.spots.iter().all(|s| s.kind.is_some()),
            "each spot has its kind"
        );
        let pinned: BTreeSet<u64> = got.pins.iter().map(|p| p.hash).collect();
        let on_map = listed.iter().filter(|c| pinned.contains(&c.hash)).count();
        assert!(
            on_map * 10 >= listed.len() * 9,
            "{on_map} of {} on the map",
            listed.len()
        );
        assert!(
            got.pins.iter().any(|p| p.floor.is_some()),
            "dungeon pins keep floors"
        );
        assert!(got.pins.iter().all(|p| !LEFT_OUT.contains(&p.map.as_str())));
        let kept_out: BTreeSet<u64> = (crate::holders::roster::all(&romfs).unwrap().iter())
            .filter(|c| crate::ledger::kept_out(c))
            .map(|c| c.hash)
            .collect();
        assert!(
            !kept_out.is_empty(),
            "the Treasure Chest Game's room chests"
        );
        assert!(got.spots.iter().all(|s| !kept_out.contains(&s.hash)));
        let every = crate::settings::every_shuffle();
        let options = options(&romfs, &every, &Fixed::new()).unwrap();
        assert!(options.checks.iter().all(|c| !kept_out.contains(&c.hash)));
    }
}
