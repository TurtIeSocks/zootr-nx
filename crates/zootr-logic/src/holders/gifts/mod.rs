//! The checks an NPC hands over in an event flow rather than a chest: who
//! gives each ([`GIFTS`]), what it is and how it reaches Link ([`How`]),
//! which a new game deals, and which its opening gives. What a seed writes to
//! give another item is `gifts`'.

pub mod call;
mod found;
pub mod givers;
mod lookup;
mod offerings;
mod pocket;
mod table;

use crate::known::{FlagName, FlowName, ItemName, MapName, actor, flow, item, scene};
use crate::settings::{At, DungeonRewards, Frogs, GerudoFortress, LinksPocket, Setting, Words};

pub use call::Call;
use call::said;
pub use found::OWN;
use givers::{granny, pedestal};
pub use lookup::*;
pub use offerings::{OFFERINGS, Offering, offering, offerings};
pub use pocket::{pinned, pocket};
pub use table::GIFTS;

/// A check an NPC gives.
pub struct Gift {
    pub flow: &'static FlowName,
    /// Banc folder, for the spoiler.
    pub area: &'static MapName,
    pub giver: &'static str,
    pub item: &'static ItemName,
    pub how: How,
    /// The setting that deals it, or none when it's always a check.
    pub setting: Option<At>,
}

/// How a gift reaches Link, which says how the seed gives another item.
pub enum How {
    /// Rename the item in the grant and the "You got" window.
    InPlace,
    /// Replace the cutscene with a grant, then `then` if any, then its
    /// save changes.
    Cut { then: Option<&'static ItemName> },
    /// Rename the item in each call to `call` that names it, as
    /// `Flowchart::Entry`, or `::Entry` for one in the same flow, with `|`
    /// between calls when one gift goes through several. `found` is the
    /// Bool set once it's given, if the game sets one.
    Calls {
        call: &'static [Call],
        found: Option<&'static FlagName>,
    },
    /// For a cutscene that can't hold the grant: each call to `call` naming
    /// the item is emptied, and `caller`, the flow that starts the cutscene,
    /// grants the new item with its window right after the transition. A
    /// cutscene skip that swapped the transition for the scene's played flag
    /// gets the grant right after that instead, the vanilla item included,
    /// since the scene no longer plays.
    Later {
        call: &'static [Call],
        caller: &'static FlowName,
        found: &'static FlagName,
    },
    /// No grant in the vanilla game: `trade_chain` adds one, of the dealt
    /// item, to the giver's flow and to each flow in `also`, where the same
    /// giver stands in another place.
    Added { also: &'static [&'static FlowName] },
    /// The Master Sword pedestal (`pedestal`): the first pull's grant, or
    /// the swap's or the opening's once the door is open.
    Pedestal,
    /// A sale of one item. The call to `call` at `price` that sells `sold`
    /// sells the dealt item instead, and `by` says what else the
    /// sale needs around it (`sales`).
    Sale {
        call: &'static [Call],
        sold: &'static ItemName,
        price: i32,
        found: Option<&'static FlagName>,
        by: Merchant,
    },
    /// No grant in the vanilla game: the seed adds one of the dealt item,
    /// once, as `by` thanks Link (`rewards`). Given whenever dealt, its
    /// vanilla item too.
    Reward { by: Payer },
    /// A `Reward` for one of the songs the frogs pay for (`frogs`). They
    /// share a flow, so the hash names the giver too.
    Frogs { song: Song },
    /// Granny's shop (`granny`): open from the start, her first sale the
    /// dealt item at Merchant Price with no bottle needed. Like every sale,
    /// edited whenever dealt, her own item too, since her shop is shut
    /// until then.
    Shop,
    /// Link's Pocket (`pocket`): no giver and no scene, the opening grants
    /// it. Never the game's own, so given whenever dealt.
    Opening,
}

/// Who makes a [`How::Sale`].
#[derive(Clone, Copy)]
pub enum Merchant {
    Medigoron,
    BeanSeller,
    Carpet,
}

/// Who pays a [`How::Reward`], where the vanilla game only thanks Link.
#[derive(Clone, Copy)]
pub enum Payer {
    Beggar,
    FishingPond,
}

/// A song the frogs pay for, numbered as the game numbers the melodies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Song {
    Lullaby,
    Epona,
    Saria,
    Sun,
    Time,
}

/// Scenes with a grant that a cutscene skip can cut, and the flow that starts
/// each: the skip swaps the transition for the scene's played flag, and the
/// grant is made right after it. Saria's gift is cut by the Saria skip,
/// Impa's lullaby by `cutscenes::IMPA`, the Great Deku Tree's death by
/// `cutscenes::DEKU_DEATH`, the rest by the rule in `cut`, which keeps
/// Sheik's Bolero, Minuet and Serenade: the sweep still starts those through
/// their callers.
pub const SKIPPED_IN: [(&FlowName, &FlowName); 19] = [
    (scene::MELODY_GET_ZELDA, flow::DOOR_OF_TIME),
    (scene::KOKIRI_0155, flow::GOTO_HYRULE_CASTLE),
    (scene::KOKIRI_0130, ESCAPE),
    (scene::GORON_0030, flow::GET_STONE_OF_FIRE),
    (scene::DEATH_MT_TRAIL_0025, ESCAPE),
    (scene::ZORA_FOUNTAIN_0030, ESCAPE),
    (scene::AWAKE_FOREST_GET, ESCAPE),
    (scene::AWAKE_FIRE_GET, ESCAPE),
    (scene::AWAKE_WATER_GET, ESCAPE),
    (scene::AWAKE_SHADOW_GET, ESCAPE),
    (scene::AWAKE_SPIRIT_GET, ESCAPE),
    (scene::SAGE_ROOM_0005, flow::DOOR_OF_TIME),
    (scene::MELODY_GET_FOREST, flow::SAGE_OF_FOREST),
    (scene::MELODY_GET_FIRE, flow::SAGE_OF_FIRE),
    (scene::MELODY_GET_WATER, flow::SAGE_OF_WATER),
    (scene::MELODY_GET_SHADOW, scene::SY_BANC_CHANGE_ARRIVE),
    (scene::MELODY_GET_SHINE, flow::ALL_SAGE),
    (scene::MELODY_GET_STORM, actor::NPC_HYLIA_009_ADULT.flow()),
    (scene::TIME_TEMPLE_0130, flow::ALL_SAGE),
];

/// The flow every dungeon's boss warp leaves through.
const ESCAPE: &FlowName = scene::SY_BANC_CHANGE_ESCAPE_DUNGEON;

/// Picks that deal another pick's gifts too, as (that pick, this one):
/// Frogs' All Seven its two heart pieces, Dungeon Rewards' Bosses the same
/// nine as Anywhere, and each pick of Link's Pocket the pocket.
const ALSO: [(At, At); 5] = [
    (Frogs::HeartPieces.at(), Frogs::All.at()),
    (DungeonRewards::Anywhere.at(), DungeonRewards::Bosses.at()),
    (
        LinksPocket::Anything.at(),
        LinksPocket::StoneOrMedallion.at(),
    ),
    (LinksPocket::Anything.at(), LinksPocket::Stone.at()),
    (LinksPocket::Anything.at(), LinksPocket::Medallion.at()),
];

impl Gift {
    /// A stable id that reads like a Banc hash, for plando and history.
    pub fn hash(&self) -> u64 {
        match self.how {
            How::Calls { call, .. } | How::Later { call, .. } | How::Sale { call, .. } => {
                crate::known::hash(&format!("{}{}{}", self.flow, said(call), self.item))
            }
            How::Opening => crate::known::hash(self.giver),
            How::Frogs { .. } => crate::known::hash(&format!("{}{}", self.flow, self.giver)),
            _ => crate::known::hash(self.flow),
        }
    }

    pub fn is_pedestal(&self) -> bool {
        matches!(self.how, How::Pedestal)
    }

    /// Whether the vanilla game has no grant for it, so the seed adds one
    /// (`rewards`).
    pub fn is_reward(&self) -> bool {
        matches!(self.how, How::Reward { .. } | How::Frogs { .. })
    }

    /// Whether a new game with `on` deals it: its setting is on, or a pick
    /// that deals it too ([`ALSO`]), and it's not the 100-token reward with
    /// that one turned off, nor the membership card's with no carpenter left
    /// to free for it.
    pub fn dealt(&self, on: &Words) -> bool {
        let also = |s| ALSO.iter().any(|(own, pick)| *own == s && on.has(*pick));
        self.setting.is_none_or(|s| on.has(s) || also(s))
            && !(self.is_hundred_tokens() && !on.has(Setting::HundredTokenReward))
            && !(self.item == super::carpenters::CARD && on.has(GerudoFortress::Freed))
    }

    /// Whether it's the House of Skulltula's reward for all 100 tokens.
    pub fn is_hundred_tokens(&self) -> bool {
        self.flow == flow::GATHERING_TOKEN_GOLD && self.item == item::OBJ_RUPEE_GOLD
    }

    /// The flow that starts its scene, when the grant can move there: a
    /// `Later` gift's caller, or the one a skip swaps a song's scene in.
    pub fn caller(&self) -> Option<&'static str> {
        match self.how {
            How::Later { caller, .. } => Some(caller.get()),
            How::Pedestal => Some(pedestal::SWAP.get()),
            _ => SKIPPED_IN
                .iter()
                .find(|s| s.0 == self.flow)
                .map(|s| s.1.get()),
        }
    }

    /// The items its scene grants: the gift's own, and the one a cut
    /// `then` hands over after it.
    pub fn items(&self) -> Vec<&'static str> {
        let then = match self.how {
            How::Cut { then } => then,
            _ => None,
        };
        std::iter::once(self.item)
            .chain(then)
            .map(|n| n.get())
            .collect()
    }

    /// What its sale asks in the vanilla game, if it's a sale: what
    /// Vanilla merchant prices ask.
    pub fn vanilla_price(&self) -> Option<i32> {
        match self.how {
            How::Sale { price, .. } => Some(price),
            How::Shop => Some(granny::PRICE),
            _ => None,
        }
    }

    /// Whether it's a sale, which keeps selling what it sold.
    pub fn is_sale(&self) -> bool {
        self.vanilla_price().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hundred_token_reward_needs_its_own_setting_too() {
        let house: Vec<&Gift> = GIFTS
            .iter()
            .filter(|g| g.flow == flow::GATHERING_TOKEN_GOLD)
            .collect();
        assert_eq!(house.iter().filter(|g| g.is_hundred_tokens()).count(), 1);
        let dealt = |ids: &[Setting]| {
            let on = ids.iter().map(|i| i.to_string()).collect();
            house.iter().filter(|g| g.dealt(&on)).count()
        };
        assert_eq!(
            dealt(&[Setting::NpcGifts, Setting::HundredTokenReward]),
            house.len()
        );
        assert_eq!(dealt(&[Setting::NpcGifts]), house.len() - 1);
        assert_eq!(dealt(&[Setting::HundredTokenReward]), 0);
        let defaults = crate::settings::toggles_on(&Default::default());
        assert!(!defaults.has(Setting::HundredTokenReward));
    }
}
