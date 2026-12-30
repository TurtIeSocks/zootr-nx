//! What counts as the item arriving: the flags, stock and get-item
//! message [`Watch`] reads, and the names an item lands as.

use anyhow::{Context, Result};
use ounce_formats::{BymlDoc, Fields, paths};
use ounce_romfs::Romfs;

use crate::dev::Dev;
use crate::live;
use zootr_content::hunt::piece::PIECE;
use zootr_content::map_copies;
use zootr_game::actors;
use zootr_game::copies;
use zootr_game::gamedata;
use zootr_game::gamedata::{GameData, got_flag, got_item};
use zootr_game::known::ours::name as ours;
use zootr_game::known::{FlagName, ItemName, Name, field, flag};
use zootr_game::savefile::Change;
use zootr_hook::saved::TRIFORCE_PIECES;
use zootr_ids::progressive::Lines;
use zootr_ids::settings::{Bombchus, Sizes};
use zootr_ids::{ammo, keys, low, progressive};
use zootr_logic::holders::silver;

/// The item's IsGet flags and stock, and the get-item message, to tell
/// when it lands.
pub(super) struct Watch {
    pub(super) item: ItemName,
    /// The names `item` lands as, [`owned_as`].
    pub(super) items: Vec<ItemName>,
    /// The `IsGet` flags, taken away before the spot so they can change.
    pub(super) flags: Vec<u32>,
    /// Its count: the pouch's, or the one a key or our own item adds to.
    pub(super) stock: Option<u32>,
    /// [`MESSAGE`], emptied before the spot.
    pub(super) message: u32,
}

/// The item a get-item window last named. A chest's rupee leaves its
/// `IsGet` alone once Link has had one, so this is the sure sign.
pub(super) const MESSAGE: &FlagName = flag::UI_MESSAGE_TARGET_ACTOR_NAME;

/// Whether `named` can stand in for `item`, ammo Link can't fire yet: the
/// supply he's lowest on, in any pack, or a rupee.
pub(super) fn swapped(item: &ItemName, named: &ItemName) -> bool {
    let supplies = || {
        [Sizes::Vanilla, Sizes::Normal, Sizes::Plentiful]
            .into_iter()
            .flat_map(|packs| {
                low::supplies(Lines {
                    packs,
                    ..Lines::widest(false)
                })
            })
    };
    ammo::NEEDS.iter().any(|(ammo, _)| *ammo == item)
        && (named.contains("Rupee") || supplies().any(|(s, _)| s == named))
}

/// Whether Link has nothing that fires `item`, so something may stand in
/// for it. Bombchus want a bomb bag in a seed that holds no Bombchu Bag.
pub(super) fn unfired(dev: &Dev, gd: &GameData, item: &ItemName) -> Result<bool> {
    let read = |name: &ItemName| now(dev, gd, live::hash(&got_flag(name))?);
    let bombchus = match read(ours::BOMBCHU_BAG_SMALL)?.as_str() {
        "?" => Bombchus::BombBag,
        _ => Bombchus::Bag,
    };
    let lines = Lines {
        bombchus,
        magic_apart: true,
        ..Lines::widest(false)
    };
    let Some((_, fires)) = ammo::need(item, lines) else {
        return Ok(false);
    };
    for name in ammo::pouches(fires, lines) {
        if read(name)? == "true" {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The value a change ends on: its last ` -> ` part, unquoted.
fn target(change: &str) -> &str {
    let to = change.rsplit(" -> ").next().unwrap_or(change);
    to.trim_matches('"')
}

/// The item `changes` say a get-item window named, a get copy as what it
/// copies: a chest drops a medallion as its copy, and the medallion lands.
pub(super) fn named(changes: &[Change]) -> Option<ItemName> {
    let c = changes.iter().find(|c| c.name == MESSAGE)?;
    let to = target(&c.change);
    (!to.is_empty()).then(|| *copies::undropped(&ItemName::of(to)))
}

/// Whether `c` is the harness's own `item`, given to wield or to trade: its
/// get flag, or the get window naming it. A giver who takes an item names
/// it there too, after the one given (Granny, other machine, 2026-12-29).
pub(super) fn wielded(c: &Change, item: &ItemName) -> bool {
    c.name == got_flag(item) || (c.name == MESSAGE && *item == target(&c.change))
}

/// A rupee lying on the floor, which Link can pick up beside any spot. A
/// chest's rupee names its chest drop in the get window instead.
pub(super) const FLOOR_RUPEE: &str = "Obj_Rupee_";

/// A get other than the spot's own, as [`got_other`] finds it.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Other {
    /// An `IsGet` flag turned on: the item it's for.
    Flag(ItemName),
    /// The item a get window named.
    Window(ItemName),
}

impl Other {
    fn item(&self) -> &ItemName {
        match self {
            Other::Flag(item) | Other::Window(item) => item,
        }
    }
}

/// As the report names it: the flag, or the window's value and its item.
impl std::fmt::Display for Other {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Other::Flag(item) => f.write_str(&got_flag(item)),
            Other::Window(item) => write!(f, "{MESSAGE} {item}"),
        }
    }
}

/// The first get outside `wanted` that `changes` show: an `IsGet` flag
/// turned on, else the item a get window named. A flag turned off is a load
/// or a reset, and a floor rupee a pickup beside the spot, never its get.
/// A `windowed` holder (any but a broken one) gives through a get window,
/// so a flag with no window beside it is a pickup Link walked over: a
/// recovery heart by a chest in Jabu-Jabu's Belly that never opened
/// (other machine, 2026-11-17).
pub(super) fn got_other(changes: &[Change], wanted: &[String], windowed: bool) -> Option<Other> {
    let window = named(changes);
    let flag = changes.iter().find_map(|c| {
        let item = got_item(&c.name)?;
        let got = !item.starts_with(FLOOR_RUPEE)
            && !wanted.contains(&c.name)
            && c.turned_on() == Some(true);
        got.then(|| Other::Flag(ItemName::of(item)))
    });
    let flag = flag.filter(|_| !windowed || window.is_some());
    let named = window.filter(|n| !n.starts_with(FLOOR_RUPEE));
    flag.or_else(|| named.map(Other::Window))
}

/// Whether `other`, what [`got_other`] found, is the get of an item that
/// lands as one of `names`.
pub(super) fn lands_as(other: &Other, names: &[ItemName]) -> bool {
    names.contains(other.item())
}

/// The items whose `IsGet` tells `item` landed: itself, a chest item's
/// field twin, which its get sets instead (a chest rupee sets
/// the floor rupee's flag), and every level of its upgrade line, as the
/// hook gives the next level Link lacks (a small bag lands as
/// the medium one once he has a bag).
pub(super) fn twins(item: &ItemName) -> Vec<ItemName> {
    let twin = item.strip_prefix("TBox_");
    let twin = twin.map(|rest| ItemName::of(&format!("Obj_{rest}")));
    let names = std::iter::once(*item).chain(twin);
    let names = names.chain(progressive::levels(item));
    let mut out = Vec::new();
    for name in names {
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// Whether `item`'s window alone tells it came: a chest's rupee has no flag,
/// and ammo's stays off, as does either's at Link's limit.
pub(super) fn flagless(item: &ItemName) -> bool {
    ammo::NEEDS.iter().any(|(ammo, _)| *ammo == item) || item.contains("Rupee")
}

/// Why what a get window showed and what Link got disagree, `names` the
/// values the item changes: the window names another item while they
/// changed, or names it while an `IsGet` taken away before the spot stayed
/// off, unless its window alone tells it ([`flagless`]). An item
/// named last whose own `IsGet` turned on is a second get, and agrees: Link
/// swam into the Fairy by the Water Temple's rupee after its song (other
/// machine, 2026-12-29).
pub(super) fn mismatch(watch: &Watch, names: &[String], changes: &[Change]) -> Option<String> {
    let shown = named(changes)?;
    // An item of ours has a flag the game's data doesn't name.
    let own = live::hash(&got_flag(shown)).ok();
    let got = (changes.iter())
        .any(|c| (c.name != MESSAGE && names.contains(&c.name)) || own == Some(c.hash));
    if watch.items.contains(&shown) {
        let missed = !got && !watch.flags.is_empty() && !flagless(&watch.item);
        missed.then(|| format!("the window named {shown}, and nothing of it changed"))
    } else {
        let own = got_flag(shown);
        let second = (changes.iter()).any(|c| c.name == own && c.turned_on() == Some(true));
        let other = !shown.starts_with(FLOOR_RUPEE) && !swapped(&watch.item, &shown);
        (got && other && !second)
            .then(|| format!("the window named {shown}, and {} landed", watch.item))
    }
}

/// The pouch row fields naming the gear a pickup is owned as.
pub(super) const GEAR: [&Name; 2] = [field::ADULT_EQUIPMENT, field::CHILD_EQUIPMENT];

/// The pouch table, parsed for [`owned_as`].
pub(super) fn pouch_table(romfs: &Romfs) -> Result<BymlDoc> {
    let table = actors::POUCH_ACTOR_INFO;
    BymlDoc::parse(&romfs.read(table)?).with_context(|| table.to_owned())
}

/// [`twins`], the gear its pouch row says `item` is owned as (a pickup's
/// actor and its gear's flag can differ), and the `Item_` row of an `Obj_`
/// pickup that counts the same thing: a Deku Stick in a pot lands as the
/// stick's `Item_` row.
pub(super) fn owned_as(pouch: &BymlDoc, item: &ItemName) -> Result<Vec<ItemName>> {
    let mut out = twins(item);
    let Ok(row) = actors::row(pouch, item) else {
        return Ok(out);
    };
    for path in GEAR.iter().filter_map(|k| row.text(k)) {
        let gear = ItemName::of(paths::stem(path));
        if !out.contains(&gear) {
            out.push(gear);
        }
    }
    let counts = |row: &ounce_formats::BymlMap| -> Option<String> {
        row.text(field::MAX_NUM_GAME_DATA).map(|s| s.to_string())
    };
    let count = counts(&row);
    let item_row = item.strip_prefix("Obj_");
    let item_row = item_row.map(|rest| ItemName::of(&format!("Item_{rest}")));
    if let Some(other) = item_row.filter(|o| count.is_some() && !out.contains(o))
        && actors::row(pouch, &other).is_ok_and(|o| counts(&o) == count)
    {
        out.push(other);
    }
    Ok(out)
}

/// The count `item` adds to where the pouch keeps none: a small key's or a
/// key ring's, a silver rupee's or its pouch's, or a Triforce Piece's.
pub(super) fn counter(item: &ItemName) -> Option<String> {
    let key = || keys::copy_flag(item).filter(|_| keys::is_small(item));
    let silver = || silver::copy_of(item).map(|(nn, _)| silver::count(nn));
    let piece = || (item == PIECE).then(|| TRIFORCE_PIECES.name().to_owned());
    key().or_else(silver).or_else(piece)
}

/// The value `hash` has now, `?` for one this seed doesn't hold: it keeps
/// only those of our own items it deals.
pub(super) fn now(dev: &Dev, gd: &GameData, hash: u32) -> Result<String> {
    match dev.game().get(gd, hash) {
        Err(e) if e.is::<live::Unheld>() => Ok("?".into()),
        now => now,
    }
}

impl Watch {
    pub(super) fn new(gd: &GameData, pouch: &BymlDoc, item: &ItemName) -> Result<Self> {
        let items = owned_as(pouch, item)?;
        let flags = (items.iter())
            .filter(|t| gamedata::has_got_flag(gd, t))
            .map(got_flag)
            // A boss key's or a map's copy has no flag of its own: its
            // dungeon keeps it.
            .chain(keys::copy_flag(item).filter(|_| keys::is_boss(item)))
            .chain(map_copies::copy_flag(item))
            .map(|flag| live::hash(&flag))
            .collect::<Result<_>>()?;
        let stock = match counter(item) {
            Some(count) => Some(live::hash(&count)?),
            None => gamedata::stock(gd, item)?,
        };
        let message = live::hash(MESSAGE)?;
        Ok(Self {
            item: *item,
            items,
            flags,
            stock,
            message,
        })
    }

    pub(super) fn hashes(&self) -> impl Iterator<Item = u32> + '_ {
        let message = std::iter::once(self.message);
        self.flags.iter().copied().chain(self.stock).chain(message)
    }

    pub(super) fn names(&self, gd: &GameData) -> Vec<String> {
        self.hashes().map(|h| gd.name(h)).collect()
    }

    pub(super) fn read(&self, dev: &Dev, gd: &GameData) -> Result<Vec<String>> {
        self.hashes().map(|h| now(dev, gd, h)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ounce_formats::BOOL;
    use zootr_game::known::{flag, item};

    /// A change as the save reports it: an `IsGet` flag is a Bool.
    fn change(name: &str, change: &str) -> Change {
        Change {
            hash: 0,
            name: name.into(),
            label: None,
            kind: if got_item(name).is_some() { BOOL } else { "" }.into(),
            change: change.into(),
        }
    }

    #[test]
    fn a_chest_item_is_watched_with_its_field_twin() {
        needs_names!();
        assert_eq!(
            twins(item::T_BOX_RUPEE_RED),
            [item::T_BOX_RUPEE_RED, item::OBJ_RUPEE_RED]
        );
        let item_a = ItemName::of("Item_A");
        assert_eq!(twins(&item_a), [item_a]);
    }

    #[test]
    fn an_upgrade_is_watched_at_every_level_of_its_line() {
        needs_names!();
        let names = twins(item::RANGE_BOW);
        assert_eq!(names[0], item::RANGE_BOW);
        for n in [
            item::WEAPON_RANGE_BOW,
            item::QUIVER_MEDIUM,
            item::QUIVER_LARGE,
        ] {
            assert!(names.contains(n), "{n} in {names:?}");
        }
        assert_eq!(
            twins(item::SCALE_SILVER),
            [
                item::SCALE_SILVER,
                zootr_content::bronze_scale::SCALE,
                item::SCALE_GOLD
            ]
        );
    }

    #[test]
    fn a_gear_pickup_is_watched_as_the_gear_it_is_owned_as() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let pouch = pouch_table(&romfs).unwrap();
        let names = owned_as(&pouch, item::OBJ_ARMOR_GORON).unwrap();
        assert_eq!(names, [item::OBJ_ARMOR_GORON, item::ARMOR_ADULT_GORON]);
        let item_a = ItemName::of("Item_A");
        assert_eq!(owned_as(&pouch, &item_a).unwrap(), [item_a]);
    }

    #[test]
    fn a_pickup_is_watched_as_the_item_row_counting_the_same_thing() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let pouch = pouch_table(&romfs).unwrap();
        let obj = |i: &ItemName| ItemName::of(&format!("Obj_{}", i.strip_prefix("Item_").unwrap()));
        for i in [item::DEKU_STICK, item::DEKU_NUT, item::BOMB] {
            let names = owned_as(&pouch, &obj(i)).unwrap();
            assert!(names.contains(i), "{names:?}");
        }
    }

    /// Granny gives bombs, whose get says nothing, then takes the mushroom.
    #[test]
    fn what_a_giver_takes_is_no_window() {
        needs_names!();
        let (bombs, shown) = (item::BOMB_BUNDLE_SMALL, item::ODD_MUSHROOM);
        let taken = change(MESSAGE, &format!(r#""" -> "{shown}""#));
        let mut changes = vec![change(&got_flag(bombs), "false -> true"), taken];
        changes.retain(|c| !wielded(c, shown));
        assert_eq!(named(&changes), None);
        assert_eq!(changes.len(), 1, "the bombs landed");
    }

    #[test]
    fn the_harness_blue_fire_is_told_apart() {
        needs_names!();
        let fire = item::BOTTLE_BLUE_FIRE;
        assert!(wielded(&change(&got_flag(fire), "false -> true"), fire));
        assert!(wielded(
            &change(MESSAGE, &format!(r#""" -> "{fire}""#)),
            fire
        ));
        let chest = format!(r#""{fire}" -> "{}""#, item::T_BOX_RUPEE_BLUE);
        assert!(!wielded(&change(MESSAGE, &chest), fire));
        assert!(!wielded(
            &change(&got_flag(item::OBJ_RUPEE_RED), "false -> true"),
            fire
        ));
    }

    #[test]
    fn a_get_copys_window_names_what_it_copies() {
        needs_names!();
        let medal = item::MEDAL_FOREST;
        let copy = copies::chest_drop(medal);
        assert_ne!(copy, *medal);
        let got = [change(MESSAGE, &format!(r#""" -> "{copy}""#))];
        assert_eq!(named(&got), Some(*medal));
    }

    #[test]
    fn a_get_message_names_its_item() {
        needs_names!();
        let got = [
            change(&got_flag(item::OBJ_RUPEE_RED), "false -> true"),
            change(
                MESSAGE,
                &format!(
                    r#""{}" -> "{}""#,
                    item::OBJ_HEART_CONTAINER,
                    item::T_BOX_RUPEE_BLUE
                ),
            ),
        ];
        assert_eq!(named(&got), Some(*item::T_BOX_RUPEE_BLUE));
        let cleared = [change(
            MESSAGE,
            &format!(r#""{}" -> """#, item::T_BOX_RUPEE_BLUE),
        )];
        assert_eq!(named(&cleared), None);
        assert_eq!(named(&got[..1]), None);
    }

    #[test]
    fn what_a_window_shows_and_what_link_gets_must_agree() {
        needs_names!();
        let (boot, heart) = (*item::HOVER_BOOT, *item::OBJ_HEART_CONTAINER);
        let watch = |item: ItemName| Watch {
            item,
            items: vec![item],
            flags: vec![1],
            stock: None,
            message: 2,
        };
        let names = [got_flag(boot), MESSAGE.to_string()];
        let got = change(&got_flag(boot), "false -> true");
        let window = |shown: &ItemName| change(MESSAGE, &format!(r#""" -> "{shown}""#));
        let said = |changes: &[Change]| mismatch(&watch(boot), &names, changes);
        assert_eq!(said(&[got.clone(), window(&boot)]), None);
        assert!(
            said(&[got.clone(), window(&heart)]).is_some(),
            "shows another"
        );
        let second = change(&got_flag(heart), "false -> true");
        assert_eq!(said(&[got.clone(), second, window(&heart)]), None, "two");
        assert!(said(&[window(&boot)]).is_some(), "shown, never got");
        // A rupee lying beside the spot is no window of the spot's.
        assert_eq!(said(&[got.clone(), window(item::OBJ_RUPEE_GREEN)]), None);
        assert_eq!(said(&[got]), None, "no window");
        // A chest's rupee is told by its window alone.
        let rupee = *item::T_BOX_RUPEE_RED;
        let got = [window(&rupee)];
        assert_eq!(mismatch(&watch(rupee), &names, &got), None);
        // The bomb bundle's get adds bombs and sets no flag of its own.
        let bombs = *item::BOMB_BUNDLE_SMALL;
        assert_eq!(mismatch(&watch(bombs), &names, &[window(&bombs)]), None);
        let mut counted = watch(boot);
        counted.flags.clear();
        assert_eq!(mismatch(&counted, &names, &[window(&boot)]), None, "full");
    }

    #[test]
    fn only_a_flag_turned_on_is_another_get() {
        let wanted = [got_flag(item::HOVER_BOOT)];
        let lost = [change(
            &got_flag(item::OBJ_HEART_CONTAINER),
            "true -> false",
        )];
        assert_eq!(got_other(&lost, &wanted, false), None);
        let got = [change("IsGet.Item_A", "false -> true")];
        let item_a = || Other::Flag(ItemName::of("Item_A"));
        assert_eq!(got_other(&got, &wanted, false), Some(item_a()));
        assert_eq!(item_a().to_string(), "IsGet.Item_A", "as reported");
        let ours = [change(&got_flag(item::HOVER_BOOT), "false -> true")];
        assert_eq!(got_other(&ours, &wanted, false), None);
        assert_eq!(got_other(&got, &wanted, true), None, "no window, a pickup");
    }

    #[test]
    fn beside_a_whole_holder_a_flag_counts_only_with_a_window() {
        needs_names!();
        let wanted = [got_flag(item::HOVER_BOOT)];
        let window = [
            change("IsGet.Item_A", "false -> true"),
            change(MESSAGE, r#""" -> "Item_A""#),
        ];
        assert_eq!(
            got_other(&window, &wanted, true),
            Some(Other::Flag(ItemName::of("Item_A")))
        );
    }

    #[test]
    fn another_get_is_told_to_be_an_items_by_its_names() {
        needs_names!();
        let names = twins(item::T_BOX_RUPEE_RED);
        let flag = Other::Flag(*item::OBJ_RUPEE_RED);
        assert!(lands_as(&flag, &names));
        let window = Other::Window(*item::T_BOX_RUPEE_RED);
        assert!(lands_as(&window, &names));
        assert!(!lands_as(&Other::Flag(ItemName::of("Item_A")), &names));
    }

    #[test]
    fn a_rupee_off_the_floor_is_not_another_get() {
        needs_names!();
        let wanted = [got_flag(item::NUT_BAG_MEDIUM)];
        let floor = [
            change(&got_flag(item::OBJ_RUPEE_GREEN), "false -> true"),
            change(MESSAGE, &format!(r#""" -> "{}""#, item::OBJ_RUPEE_GREEN)),
        ];
        assert_eq!(got_other(&floor, &wanted, false), None);
        let chest = [
            change(&got_flag(item::OBJ_RUPEE_GREEN), "false -> true"),
            change(MESSAGE, &format!(r#""" -> "{}""#, item::T_BOX_RUPEE_GREEN)),
        ];
        let got = got_other(&chest, &wanted, false);
        assert_eq!(got, Some(Other::Window(*item::T_BOX_RUPEE_GREEN)));
        assert_eq!(
            got.map(|o| o.to_string()).as_deref(),
            Some(
                format!(
                    "{} {}",
                    flag::UI_MESSAGE_TARGET_ACTOR_NAME,
                    item::T_BOX_RUPEE_GREEN
                )
                .as_str()
            )
        );
    }

    #[test]
    fn ammo_link_cant_fire_comes_as_a_rupee_or_a_supply() {
        needs_names!();
        let bombs = item::BOMB_BUNDLE_SMALL;
        assert!(swapped(bombs, item::T_BOX_DEKU_NUT_BUNDLE));
        assert!(swapped(bombs, item::OBJ_HEART));
        assert!(!swapped(bombs, item::HOOKSHOT));
        assert!(!swapped(item::HOOKSHOT, item::OBJ_HEART));
        assert!(swapped(
            item::T_BOX_ARROW_BUNDLE_MEDIUM,
            item::T_BOX_RUPEE_RED
        ));
        assert!(!swapped(
            item::T_BOX_ARROW_BUNDLE_MEDIUM,
            &ItemName::of("Item_A")
        ));
        assert!(!swapped(item::T_BOX_RUPEE_BLUE, item::T_BOX_RUPEE_RED));
    }
}
