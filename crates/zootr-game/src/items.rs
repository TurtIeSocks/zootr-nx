//! The item catalogue: every actor pack whose ActorParam points at a
//! PouchContentParam, which is what makes an actor something Link can own.

use std::fmt;

use anyhow::Result;
use ounce_formats::{BymlMap, par_map};
use ounce_romfs::{ActorPack, Romfs, pack_file};
pub use zootr_raw::params::{component, follow, plain, scalar, show};

use crate::flags::pack_actors;
use crate::known::{ItemName, field};

/// The pouch's `Category` of an item, declared in the order of their names,
/// which lists sort by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Category {
    /// One [`CATEGORIES`] doesn't name.
    Unknown,
    Ammo,
    Boots,
    Head,
    Item,
    Key,
    Ranged,
    Recovery,
    Rupee,
    Shield,
    Sword,
    Tunic,
}

impl fmt::Display for Category {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(match self {
            Self::Unknown => "?",
            Self::Ammo => "ammo",
            Self::Boots => "boots",
            Self::Head => "head",
            Self::Item => "item",
            Self::Key => "key",
            Self::Ranged => "ranged",
            Self::Recovery => "recovery",
            Self::Rupee => "rupee",
            Self::Shield => "shield",
            Self::Sword => "sword",
            Self::Tunic => "tunic",
        })
    }
}

/// `Category` hashes, named by their members since the real enum names
/// aren't known. Swords have no `Category` at all.
const CATEGORIES: &[(u32, Category)] = &[
    (957554845, Category::Item),
    (1879595265, Category::Key),
    (1399920009, Category::Ranged),
    (1499870550, Category::Ammo),
    (995674644, Category::Rupee),
    (1343561467, Category::Recovery),
    (4046851590, Category::Head),
    (3520794636, Category::Shield),
    (2000767247, Category::Boots),
    (318723218, Category::Tunic),
];

pub struct Item {
    pub item: ItemName,
    pub pouch: BymlMap,
    /// Set for items that go on a button.
    pub assignable: Option<BymlMap>,
}

impl Item {
    /// The item's pouch category, [`Category::Sword`] when it has none.
    pub fn category(&self) -> Category {
        let hash = self.field("Category");
        CATEGORIES
            .iter()
            .find(|(h, _)| h.to_string() == hash)
            .map_or(
                if hash == "-" {
                    Category::Sword
                } else {
                    Category::Unknown
                },
                |c| c.1,
            )
    }

    /// A field as text, `-` when missing.
    pub fn field(&self, key: &str) -> String {
        self.pouch.get(key).map_or("-".into(), scalar)
    }
}

fn load(romfs: &Romfs, item: &ItemName) -> Result<Option<Item>> {
    let pack = ActorPack::load(romfs, item)?;
    let Some(param) = pack.actor_param()? else {
        return Ok(None);
    };
    let Some(pouch) = follow(&pack, &param, field::POUCH_CONTENT_REF)? else {
        return Ok(None);
    };
    let assignable = match follow(&pack, &param, field::GAME_PARAMETER_TABLE_REF)? {
        Some(table) => follow(&pack, &table, field::ASSIGNABLE_ITEM_PARAM)?,
        None => None,
    };
    Ok(Some(Item {
        item: *item,
        pouch,
        assignable,
    }))
}

/// Every pouch item, sorted by actor name.
pub fn scan(romfs: &Romfs) -> Result<Vec<Item>> {
    let actors = pack_actors(romfs)?;
    (par_map(&actors, |actor| load(romfs, &ItemName::of(actor))).into_iter())
        .filter_map(Result::transpose)
        .collect()
}

/// `item` as a pouch item, `None` when it's no actor or not one.
pub fn get(romfs: &Romfs, item: &ItemName) -> Result<Option<Item>> {
    match romfs.root().join(pack_file(item)).is_file() {
        true => load(romfs, item),
        false => Ok(None),
    }
}
