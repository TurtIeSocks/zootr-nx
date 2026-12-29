//! The sign under shelf goods that says how many a sale gives ("x10"). It's
//! a placement of its own, which the goods name by a `Reference` link. A
//! check slot's sign says the count of what the slot sells: the game's own
//! where it has that count, one of ours ([`super::tags`]) where it doesn't,
//! and one stood there ([`super::boards::sign`]) where the slot has none. A
//! sale of one gets no sign, like the vanilla goods that sell one. Each step
//! of a stepped slot gets a copy of the sign, gated like the step's goods,
//! as a step may sell another count.

use anyhow::Result;
use ounce_formats::Byml;

use crate::actors::{Tables, row};
use crate::beans;
use crate::checks::{dst, is_reference};
use crate::foreign::Foreign;
use crate::known::{ActorName, ItemName, actor, field};

/// The signs that say a count, by the count, two digits.
pub(super) const COUNTED: &str = "Shop_Board_Bundle_";
/// A sign as it's placed, until its count is known.
pub(super) const ANY_SIGN: &ActorName = actor::SHOP_BOARD_BUNDLE_05;
/// The Bool a sign with nothing to say waits on. Nothing sets it.
pub const BLANK: &str = "ZootrNoShopSign";

/// Drops goods placement `hash`'s links to the signs `away` says never
/// stand, so all it names can hear it's sold out, and has the rest say
/// they're its own. Whether `actor` changed.
pub(super) fn settle(actor: &mut Byml, hash: u64, away: impl Fn(u64) -> bool) -> Result<bool> {
    let Some(Byml::Array(links)) = actor.as_mut_map()?.get_mut("Links") else {
        return Ok(false);
    };
    links.retain(|l| !(is_reference(l) && dst(l).is_some_and(&away)));
    for link in links {
        link.as_mut_map()?.insert("Src".into(), Byml::U64(hash));
    }
    Ok(true)
}

/// Points `actor`'s sign link at `to` where it named `from`.
pub(super) fn relink(actor: &mut Byml, from: u64, to: u64) -> Result<bool> {
    let Some(Byml::Array(links)) = actor.as_mut_map()?.get_mut("Links") else {
        return Ok(false);
    };
    let mut moved = false;
    for link in links
        .iter_mut()
        .filter(|l| is_reference(l) && dst(l) == Some(from))
    {
        link.as_mut_map()?.insert("Dst".into(), Byml::U64(to));
        moved = true;
    }
    Ok(moved)
}

/// How many of an item a sale gives, when it's more than one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Several(pub(super) u32);

impl Several {
    /// The sign that says it: the game's, or ours by the same name.
    pub(super) fn sign(self) -> String {
        format!("{COUNTED}{:02}", self.0)
    }
}

/// How many of `item` a sale gives, for its sign to say. A copy (`foreign`
/// holds them) says as many as the item it shows: its own row counts none,
/// and a red rupee with no sign would be a trap giving itself away. The pack
/// of beans has no row yet when the shelves are read.
pub(super) fn several(tables: &Tables, foreign: &[Foreign], item: &ItemName) -> Option<Several> {
    let copied = foreign.iter().find(|f| f.actor == *item);
    let shown = beans::given(copied.map_or(item, |f| &f.shows));
    let count = match shown == beans::PACK_ACTOR {
        true => u32::try_from(beans::PACK).ok(),
        false => row(&tables.pouch, shown)
            .ok()
            .and_then(|r| r.get(field::BUNDLE_ACTOR_NUM.get())?.as_int::<u32>().ok()),
    };
    count.filter(|&n| n > 1).map(Several)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::known::item;

    #[test]
    fn a_sign_says_any_count_a_sale_gives_but_one() {
        let Some(romfs) = dev_dump() else { return };
        let tables = Tables::load(&romfs).unwrap();
        let count = |i: &str| several(&tables, &[], &ItemName::of(i)).map(|n| n.0);
        assert_eq!(count(item::DEKU_STICK_BUNDLE_SMALL), Some(3));
        assert_eq!(count(item::T_BOX_RUPEE_RED), Some(20));
        assert_eq!(count(item::T_BOX_RUPEE_GOLD), Some(200));
        assert_eq!(count(item::ARROW_ICE), None);
        assert_eq!(count(item::T_BOX_RUPEE_GREEN), None);
        assert_eq!(several(&tables, &[], beans::PACK_ACTOR), Some(Several(10)));
        // Another player's rupee, or a trap that looks like one.
        let copy = Foreign {
            actor: *item::HOOKSHOT,
            shows: *item::T_BOX_RUPEE_RED,
            model: None,
            owner: crate::foreign::Owner::Player {
                item: String::new(),
                player: String::new(),
                progression: false,
            },
        };
        let copied = several(&tables, &[copy], item::HOOKSHOT);
        assert_eq!(copied, Some(Several(20)));
        assert_eq!(Several(3).sign(), format!("{COUNTED}03"));
        assert_eq!(Several(200).sign(), format!("{COUNTED}200"));
    }
}
