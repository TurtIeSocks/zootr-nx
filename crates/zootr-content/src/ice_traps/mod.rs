//! Ice traps: junk swapped for copies that pass for an item logic needs,
//! say "FOOL!" at the get, and freeze Link. See
//! `docs/superpowers/specs/2026-11-18-ice-traps-design.md`. The freeze
//! itself is [`freeze`], its ice [`look`].

mod freeze;
mod get;
mod look;
mod names;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, LazyLock, Mutex};

use anyhow::{Context, Result, ensure};
use ounce_romfs::Romfs;

pub(crate) use freeze::adult_effects;
pub use freeze::{event, flow, sensor, thaw};
pub use get::one_page;
#[cfg(any(test, feature = "fixture"))]
pub use look::SHELLS;
pub use look::look;
pub use names::item_names;
pub use names::{Trick, Words};

use crate::copies::MADE;
use crate::foreign::{Foreign, Owner};
use crate::items::Category;
use crate::known::{ItemName, item};
use crate::per_dump::PerDump;
use crate::rng::Rng;
use crate::settings::{IceTrapNames, IceTraps};

/// What a trap's get says, in every language.
pub const FOOL: &str = "FOOL!";

/// A trap before its disguise, as the pool deals it. Every disguise's
/// name starts with it too, which is how the hook freezes Link for each.
/// In an Archipelago seed it's also the copy the room's traps give
/// ([`received`]).
pub const POOLED: &str = zootr_hook::traps::ITEM;
/// What a trap is called where it isn't disguised: the spoiler, the
/// Archipelago item, and the room's traps as they arrive.
pub const NAME: &str = "Ice Trap";
/// What the copy the room's traps give passes for: what Link holds up
/// before "FOOL!".
const RECEIVED_SHOWS: &ItemName = item::HOOKSHOT;
/// The most disguises a seed's traps take, one actor each.
const MOST: usize = 999;
/// Each disguise's actor, in the order the seed draws them.
pub static DISGUISED: LazyLock<Vec<String>> =
    LazyLock::new(|| (1..=MOST).map(|n| format!("{POOLED}{n:03}")).collect());
/// Keeps the traps' rolls apart from the fill's, which starts from the
/// same seed.
const SALT: u64 = 0x1ce7_7a95_f001_0001;
/// The pouch categories that are junk: rupees, ammo and recovery.
const JUNK: [Category; 3] = [Category::Rupee, Category::Ammo, Category::Recovery];

/// [`POOLED`] as the item the pool holds.
pub fn pooled() -> ItemName {
    ItemName::of(POOLED)
}

/// Whether `item` is a trap, disguised or not.
pub fn is_trap(item: &ItemName) -> bool {
    item.starts_with(POOLED)
}

/// Whether the seed holds any trap, so it needs the sensor, its event and
/// the hook's freeze.
pub fn springs(foreign: &[Foreign]) -> bool {
    actors(foreign).next().is_some()
}

/// Each trap's actor in `foreign`.
pub fn actors(foreign: &[Foreign]) -> impl Iterator<Item = &ItemName> {
    (foreign.iter())
        .filter(|f| matches!(f.owner, Owner::Trap { .. }))
        .map(|f| &f.actor)
}

/// The item `item` passes for, if it's one of the traps in `foreign`.
pub fn shows<'a>(foreign: &'a [Foreign], item: &ItemName) -> Option<&'a ItemName> {
    (foreign.iter())
        .find(|f| f.actor == *item && matches!(f.owner, Owner::Trap { .. }))
        .map(|f| &f.shows)
}

/// The items among `items` that are junk and logic doesn't name in
/// `needed`: what the pouch files under [`JUNK`], and what [`swap`] may
/// trap.
pub fn junk<'a>(
    romfs: &Romfs,
    items: impl Iterator<Item = &'a ItemName>,
    needed: &BTreeSet<&str>,
) -> Result<BTreeSet<&'a ItemName>> {
    let mut out = BTreeSet::new();
    for item in items.collect::<BTreeSet<_>>() {
        if needed.contains(item.get()) || item.starts_with(MADE) {
            continue;
        }
        if is_junk(romfs, item)? {
            out.insert(item);
        }
    }
    Ok(out)
}

/// Whether the pouch files `item` under [`JUNK`]. Kept per dump, an item
/// at a time: the answer is in the item's pack, and the export asks for
/// every item of every seed's pool.
fn is_junk(romfs: &Romfs, item: &ItemName) -> Result<bool> {
    static KEPT: PerDump<Arc<Mutex<HashMap<ItemName, bool>>>> = PerDump::new();
    let kept = KEPT.get(romfs, || Ok(Default::default()))?;
    let known = |kept: &Mutex<HashMap<ItemName, bool>>| {
        let kept = kept.lock().unwrap_or_else(|e| e.into_inner());
        kept.get(item).copied()
    };
    if let Some(junk) = known(&kept) {
        return Ok(junk);
    }
    let junk = crate::items::get(romfs, item)?.is_some_and(|i| JUNK.contains(&i.category()));
    let mut kept = kept.lock().unwrap_or_else(|e| e.into_inner());
    kept.insert(*item, junk);
    Ok(junk)
}

/// Swap `how` much of the junk among `items` for traps, picked by `seed`.
/// `needed` is what logic names, never junk.
pub fn swap(
    romfs: &Romfs,
    items: &mut [ItemName],
    needed: &BTreeSet<&str>,
    how: IceTraps,
    seed: u64,
) -> Result<()> {
    if how == IceTraps::Off {
        return Ok(());
    }
    let junk = junk(romfs, items.iter(), needed)?;
    let mut at: Vec<usize> = (0..items.len())
        .filter(|&i| junk.contains(&items[i]))
        .collect();
    Rng::new(seed ^ SALT).shuffle(&mut at);
    for &i in at.iter().take(how.of(at.len())) {
        items[i] = pooled();
    }
    Ok(())
}

/// The items among `items` logic names in `needed`, or with no logic
/// those that aren't junk: what a trap passes for, and what grows a chest
/// whose size matches its contents (`chest_size`).
pub fn wanted<'a>(
    romfs: &Romfs,
    items: impl Iterator<Item = &'a ItemName>,
    needed: Option<&BTreeSet<&str>>,
) -> Result<BTreeSet<&'a ItemName>> {
    let items: BTreeSet<&ItemName> = items.collect();
    Ok(match needed {
        Some(needed) => items
            .into_iter()
            .filter(|i| needed.contains(i.get()))
            .collect(),
        // Junk only matters with no logic to say what's needed.
        None => {
            let junk = junk(romfs, items.iter().copied(), &BTreeSet::new())?;
            items.into_iter().filter(|i| !junk.contains(i)).collect()
        }
    })
}

/// Dress each trap among `items`, one a check, as an item logic needs (`needed`), or
/// with no logic any item that isn't junk, drawn by `seed` from those the
/// seed places. Each disguise is one copy, named `how`, returned to write.
pub fn disguise(
    romfs: &Romfs,
    items: &mut [&mut ItemName],
    needed: Option<&BTreeSet<&str>>,
    how: IceTrapNames,
    seed: u64,
) -> Result<Vec<Foreign>> {
    let traps: Vec<usize> = (0..items.len()).filter(|&i| *items[i] == *POOLED).collect();
    if traps.is_empty() {
        return Ok(vec![]);
    }
    let placed = items.iter().map(|i| &**i);
    // A trap never passes for an item the seed makes, like a key ring.
    let shown: Vec<ItemName> = (wanted(romfs, placed, needed)?.into_iter())
        .filter(|i| !i.starts_with(MADE))
        .copied()
        .collect();
    ensure!(!shown.is_empty(), "no item for a trap to pass for");
    let mut rng = Rng::new(seed ^ SALT ^ 1);
    // The names roll on their own, so the disguises stay as they were.
    let mut names = Rng::new(seed ^ SALT ^ 2);
    let mut actors: BTreeMap<ItemName, ItemName> = BTreeMap::new();
    let mut copies = vec![];
    for i in traps {
        let shows = *rng.pick(&shown);
        let next = actors.len();
        let actor = match actors.get(&shows) {
            Some(actor) => *actor,
            None => {
                let actor = DISGUISED.get(next).context("too many disguises")?;
                let actor = ItemName::of(actor);
                let label = label(romfs, &shows)?;
                copies.push(Foreign {
                    actor,
                    shows,
                    model: None,
                    owner: Owner::Trap {
                        label,
                        trick: Trick {
                            how,
                            roll: names.next_u64(),
                        },
                    },
                });
                *actors.entry(shows).or_insert(actor)
            }
        };
        *items[i] = actor;
    }
    Ok(copies)
}

/// The label of `shows`' name, which it must have.
fn label(romfs: &Romfs, shows: &ItemName) -> Result<String> {
    crate::names::name_label(romfs, shows)?.with_context(|| format!("{shows} has no name"))
}

/// The copy an Archipelago seed with traps gives for each trap the room
/// sends, so its sensor and the hook's freeze are in whether or not any of
/// its own checks hold one.
pub fn received(romfs: &Romfs) -> Result<Foreign> {
    let shows = RECEIVED_SHOWS;
    let label = label(romfs, shows)?;
    Ok(Foreign {
        actor: pooled(),
        shows: *shows,
        model: None,
        owner: Owner::Trap {
            label,
            trick: Trick::PLAIN,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::known::item;

    #[test]
    fn wanted_keeps_an_item_the_seed_makes_and_logic_needs() {
        let Some(romfs) = dev_dump() else { return };
        let kept = [crate::magic::meter::METER, item::HOOKSHOT];
        let items = [kept[0], kept[1], item::T_BOX_RUPEE_RED];
        let needed = kept.map(|i| i.get()).into();
        let wanted = wanted(&romfs, items.into_iter(), Some(&needed)).unwrap();
        assert_eq!(wanted, kept.into());
    }

    #[test]
    fn each_setting_swaps_its_share_of_the_junk() {
        let of = |how: IceTraps| [0, 1, 10, 11, 21].map(|n| how.of(n));
        assert_eq!(of(IceTraps::Off), [0; 5]);
        assert_eq!(of(IceTraps::Some), [0, 1, 1, 2, 3]);
        assert_eq!(of(IceTraps::Lots), [0, 1, 5, 6, 11]);
        assert_eq!(of(IceTraps::Mayhem), [0, 1, 10, 11, 21]);
    }

    #[test]
    fn a_trap_is_named_as_one_disguised_or_not() {
        assert!(is_trap(&pooled()) && is_trap(&ItemName::of(&DISGUISED[0])));
        let ring = crate::keys::ring(crate::dungeon::Dungeon::ForestTemple);
        assert!(!is_trap(&crate::foreign::actor(1)) && !is_trap(&ring));
    }

    /// Ten Red Rupees, a Recovery Heart and the Hookshot, swapped.
    fn swapped(how: IceTraps, needed: &BTreeSet<&str>, seed: u64) -> Option<Vec<ItemName>> {
        let romfs = dev_dump()?;
        let mut items = vec![*item::T_BOX_RUPEE_RED; 10];
        items.extend([*item::OBJ_HEART, *item::HOOKSHOT]);
        swap(&romfs, &mut items, needed, how, seed).unwrap();
        Some(items)
    }

    fn traps(items: &[ItemName]) -> usize {
        items.iter().filter(|i| **i == *POOLED).count()
    }

    #[test]
    fn only_junk_logic_leaves_alone_becomes_traps() {
        let none = BTreeSet::new();
        let Some(off) = swapped(IceTraps::Off, &none, 7) else {
            return;
        };
        assert_eq!(traps(&off), 0);
        let some = swapped(IceTraps::Some, &none, 7).unwrap();
        assert_eq!(traps(&some), 2);
        let mayhem = swapped(IceTraps::Mayhem, &none, 7).unwrap();
        assert_eq!(traps(&mayhem), 11);
        assert_eq!(mayhem.last(), Some(item::HOOKSHOT));
        let heart = BTreeSet::from([item::OBJ_HEART.get()]);
        let kept = swapped(IceTraps::Mayhem, &heart, 7).unwrap();
        assert_eq!(traps(&kept), 10);
        assert!(kept.contains(item::OBJ_HEART));
    }

    #[test]
    fn the_same_seed_swaps_the_same_junk() {
        let none = BTreeSet::new();
        let Some(one) = swapped(IceTraps::Lots, &none, 7) else {
            return;
        };
        assert_eq!(swapped(IceTraps::Lots, &none, 7).unwrap(), one);
        let others = (8..20).map(|seed| swapped(IceTraps::Lots, &none, seed).unwrap());
        assert!(others.into_iter().any(|o| o != one), "the seed picks");
    }

    #[test]
    fn traps_pass_for_items_logic_needs_one_copy_each() {
        let Some(romfs) = dev_dump() else { return };
        let dealt_items = [pooled(), *item::HOOKSHOT, pooled(), *item::BOOMERANG];
        let dealt = |needed: &BTreeSet<&str>, seed| {
            let mut items = dealt_items;
            let mut each: Vec<_> = items.iter_mut().collect();
            let how = IceTrapNames::Similar;
            let copies = disguise(&romfs, &mut each, Some(needed), how, seed).unwrap();
            (items, copies)
        };
        let hookshot = BTreeSet::from([item::HOOKSHOT.get()]);
        let (placed, copies) = dealt(&hookshot, 7);
        assert_eq!(placed[0], placed[2], "one disguise, one copy");
        assert!(is_trap(&placed[0]) && placed[0] != pooled());
        let [copy] = &copies[..] else {
            panic!("{copies:?}")
        };
        assert_eq!((copy.actor, copy.shows), (placed[0], *item::HOOKSHOT));
        assert_eq!(shows(&copies, &placed[0]), Some(item::HOOKSHOT));
        assert_eq!(shows(&copies, &placed[1]), None);
        assert!(matches!(&copy.owner, Owner::Trap { label, .. } if label.ends_with("_Name")));
        let both = BTreeSet::from([item::HOOKSHOT.get(), item::BOOMERANG.get()]);
        assert_eq!(dealt(&both, 7).0, dealt(&both, 7).0, "the seed picks");
    }
}
