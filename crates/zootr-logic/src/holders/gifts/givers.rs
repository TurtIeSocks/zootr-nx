//! What the table says of a giver that the edits of his flow say too: the
//! flow, the call that gives, and the Bool that marks it.

use super::call::{Call, HAND_OVER, call, get, local};
use crate::known::{
    ActorName, FlagName, FlowName, ItemName, actor, entry, flag, flow, item, scene,
};

/// A heart piece, which many of them give.
pub const HEART: &ItemName = item::OBJ_HEART_PIECE;

/// Biggoron, who hands over the sword three days after the claim check.
pub const BIGGORON: &ActorName = actor::NPC_GORON_BIGGORON_ADULT;

/// Stands for the played flag of the gift's own scene, `HavePlayedEvent.`
/// then its flow, which the game's name tables don't list.
pub const SCENE_PLAYED: &FlagName = flag::HAVE_PLAYED_EVENT;

/// Rauru's scene, which the open Door of Time skips.
pub const RAURU: &FlowName = scene::SAGE_ROOM_0005;

/// The scene of Zelda's letter.
pub const ZELDA: &FlowName = scene::HRL_CASTLE_0050;
/// The scene of Impa's lullaby.
pub const IMPA: &FlowName = scene::MELODY_GET_ZELDA;
/// The flow of Malon's Weird Egg.
pub const MALON: &FlowName = flow::GOTO_HYRULE_CASTLE;
/// The scene of the Gerudo membership card.
pub const CARD_SCENE: &FlowName = scene::GERUDO_0025;

/// Medigoron, who sells the Giant's Knife once.
pub const MEDIGORON: &ActorName = actor::NPC_GORON_MEDIGORON_ADULT;

/// The call that starts his sale.
pub const MEDIGORON_SALE: Call = call(
    flow::SIMPLE_SHOP,
    entry::SIMPLE_SHOP_ROOT_NPC_GORON_MEDIGORON_ADULT,
);

/// The Bool Medigoron's sale sets, so that a sale of anything else still
/// happens once.
pub const MEDIGORON_SOLD: &str = "Randomizer_Medigoron";

/// The bean seller, whose first sale is a check.
pub const BEAN_SELLER: &ActorName = actor::NPC_HYLIA_047_CHILD;

/// The Bool his sale sets, for the tracker: the game's own, set by the
/// shop, is unsaved and clears on the next map load (#1432).
pub const BEAN_SELLER_SOLD: &str = "Randomizer_BeanSeller";

/// The carpet merchant in the Haunted Wasteland, whose first sale is a
/// check.
pub const CARPET_MERCHANT: &ActorName = actor::NPC_HYLIA_044_ADULT;

/// The plain sale only he calls.
pub const CARPET_SALE: Call = call(flow::SIMPLE_SHOP, entry::SIMPLE_SHOP_ROOT);

/// What he sells: ten Bombchus, shown by the shop's stand-in.
pub const CARPET_BOMBCHUS: &ItemName = item::SHOP_BOMBCHU_BUNDLE_01;

/// The Bool the seed sets beside the shop's own, which the save keeps:
/// his check sells once, and the tracker keeps it ticked (#1432).
pub const CARPET_SOLD: &str = "Randomizer_CarpetMerchant";

/// Set once either Talon has given his check. A new game adds it.
pub const TALON_GAVE: &str = "Randomizer_TalonGave";

pub mod cucco {
    //! Talon's cucco game.

    use super::*;

    pub const FLOW: &FlowName = flow::MINIGAME_FIND_OUT_CUCCO;

    /// The plain hand-over, and the first win's one call to it.
    pub const CALL: &[Call] = &[HAND_OVER];

    /// What the first win gives, the gift's vanilla item.
    pub const MILK: &ItemName = item::BOTTLE_MILK;

    /// Set by the first win.
    pub const CLEARED: &FlagName = flag::IS_CLEAR_MINIGAME_FIND_OUT_CUCCO;
}

pub mod granny {
    //! Granny's potion shop.

    use super::*;

    /// Her flow.
    pub const GRANNY: &FlowName = actor::NPC_HYLIA_053_ADULT.flow();

    /// The Bool her check's sale sets, so that it sells once.
    pub const SOLD: &str = "Randomizer_Granny";

    /// What a Blue Potion costs.
    pub const PRICE: i32 = 100;
}

pub mod kokiri_shop {
    //! The Kokiri shopkeeper, who hands Link a Deku Shield.

    use super::*;

    pub const FLOW: &FlowName = actor::NPC_KOKIRI_001_SHOP_CHILD.flow();

    /// The Bool set once the shopkeeper's gift is given.
    pub const GIVEN: &str = "Randomizer_KokiriShopGift";

    /// The gift's grant, in both the first and the repeat gift.
    pub const CALL: [Call; 1] = [get(entry::GET_IN_EVENT_MASK)];
}

pub mod pedestal {
    //! The Master Sword's pedestal.

    use super::*;

    /// The Door of Time's flow, whose first pull grants the sword.
    pub const FLOW: &FlowName = flow::DOOR_OF_TIME;

    /// The plain swap a pull runs with the door open.
    pub const SWAP: &FlowName = flow::MARKET_CHILD_FIELD_CHILD_TO_ADULT;

    /// What every pull starts: the first with the door closed, else the swap.
    pub const PULL: &FlowName = flow::MARKET_CHILD_DOOR_OF_TIME_DRAW;

    /// Set once the pedestal's gift is given.
    pub const GOT: &str = "Randomizer_MasterSwordPedestal";
}

pub mod potion {
    //! The potion shop's bottle tutorial.

    use super::*;

    pub const FLOW: &FlowName = actor::NPC_HYLIA_020_SHOP_CHILD.flow();

    /// The call that gives the bottle.
    pub const CALL: &[Call] = &[get(entry::GET_IN_EVENT_NOT_TURN_FIXED_CAMERA_WARP_LINK)];

    /// Set once the bug is caught, the tutorial's end.
    pub const CLEARED: &FlagName = flag::MARKET_ITEM_BOTTLE_TUTORIAL_EVENT_CLEARED;
}

pub mod rolling {
    //! The rolling Goron as a child, who picks his bag by the one Link holds:
    //! the Large bag over the Medium, the Medium over the small, and nothing
    //! without a bag. A moved gift has one call, so he goes straight to it.

    use super::*;

    pub const FLOW: &FlowName = actor::NPC_GORON_006_CHILD.flow();

    pub const CALL: &[Call] = &[local(
        entry::NPC_COMMON_HAND_OVER_NPC_TO_PLAYER_NO_DISPLAY_BOMB_BAG,
    )];

    /// What he gives Link holding the small bag, the gift's vanilla item.
    pub const BAG: &ItemName = item::BOMB_BAG_MEDIUM;
}

pub mod zora {
    //! King Zora, whose gift is granted as he thaws.

    /// The Bool the melt or the shop sets once the King's item is given.
    pub const GIVEN: &str = "Randomizer_KingZora";
}
