//! The Bool that marks a gift given, the one the tracker reads for it: the
//! game's own, or one the seed adds.

use super::givers::*;
use super::{Gift, How};
use crate::flags::played_flag;
use crate::known::{FlagName, FlowName, actor, flow};
use crate::settings::{At, Beans, Setting};

impl Gift {
    /// The GameData Bool set once it's given: a cutscene's played flag, an
    /// NPC's own, or one the seed adds. The opening's gifts set none.
    pub fn found(&self) -> Option<String> {
        if let Some(own) = self.own() {
            return Some(own.into());
        }
        if self.is_pedestal() {
            return Some(pedestal::GOT.into());
        }
        if let Some(added) = self.added() {
            return Some(added);
        }
        let flag = |found: &FlagName| match found == SCENE_PLAYED {
            true => played_flag(self.flow),
            false => found.to_string(),
        };
        match self.how {
            How::Calls { found, .. } | How::Sale { found, .. } => found.map(flag),
            How::Later { found, .. } => Some(flag(found)),
            // The opening's end marks the pocket, as every check given there.
            How::Added { .. } | How::Opening => None,
            _ => Some(flag(SCENE_PLAYED)),
        }
    }

    /// The Bool the seed adds and sets right after its grant, for a gift
    /// the game marks with nothing of its own.
    pub fn added(&self) -> Option<String> {
        let none = matches!(self.how, How::Calls { found: None, .. }) || self.is_reward();
        (none && self.own().is_none()).then(|| format!("Rando_Gift_{:016x}", self.hash()))
    }

    /// The Bool its edits add, from [`OWN`]: by its flow and setting, since
    /// Granny's flow holds her trade too.
    pub fn own(&self) -> Option<&'static str> {
        (OWN.iter())
            .find(|(flow, setting, _)| *flow == self.flow && self.setting == Some(*setting))
            .map(|(.., own)| *own)
    }
}

/// The Bools the gifts' edits add, each set once its gift is given: the
/// gift's flow, the setting that adds it, the Bool.
pub const OWN: [(&FlowName, At, &str); 7] = [
    (MEDIGORON.flow(), At::On(Setting::Merchants), MEDIGORON_SOLD),
    (
        CARPET_MERCHANT.flow(),
        At::On(Setting::Merchants),
        CARPET_SOLD,
    ),
    (BEAN_SELLER.flow(), Beans::Shuffled.at(), BEAN_SELLER_SOLD),
    (granny::GRANNY, At::On(Setting::Merchants), granny::SOLD),
    (flow::SAGE_OF_WATER, At::On(Setting::NpcGifts), zora::GIVEN),
    (
        actor::NPC_HYLIA_TALON_ADULT_KAKARIKO.flow(),
        At::On(Setting::TradeChain),
        TALON_GAVE,
    ),
    (
        kokiri_shop::FLOW,
        At::On(Setting::NpcGifts),
        kokiri_shop::GIVEN,
    ),
];
