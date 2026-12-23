//! Business scrubs as checks: each sells the seed's item, once.
//!
//! The spots and what they sell are `holders::scrubs`. Which of them a seed
//! edits is in `edits`, the placement fields and seller lines it writes in
//! `placements`, and the edits to the shared flow in `events` and `sales`.
use std::sync::LazyLock;

use crate::known::{
    ActorName, EntryName, FlagName, FlowName, ItemName, Name, actor, entry, field, flag, flow,
    item, scene,
};

/// The placed actor every Business Scrub check is.
pub const ACTOR: &ActorName = actor::ENEMY_SCRUB_BUSINESS;
/// Copies the placement's items into `TEMP`, then dispatches on it.
pub const ROOT: &EntryName = entry::SIMPLE_SHOP_ROOT_ENEMY_SCRUB_BUSINESS_POUCH;
const SECRET: &str = "Secret";
/// Takes the rupees, grants `ActorName` and sends the scrub off.
const ONE_TIME: &EntryName = entry::SIMPLE_SHOP_SUB_SCRUB_BUSINESS_ONE_TIME;
/// `ONE_TIME` with the get event swapped for the plain grant.
pub const PLAIN_ONE_TIME: &str = "Rando_ScrubPlainOneTime";
/// The vanilla get event, which shows the item in Link's hands.
const SHOW: &EntryName = entry::GET_IN_EVENT_NOT_TURN_2_D_SHOP;
const SHOW_FLOW: &FlowName = scene::SY_GET_IN_EVENT;
/// The plain grant with a get window, by item name.
const GRANT: (&FlowName, &EntryName) = (
    flow::GET_POUCH_CONTENT,
    entry::GET_POUCH_CONTENT_BY_ACTOR_NAME,
);
const PAY: (&ActorName, &EntryName) = (
    actor::POUCH_SYSTEM_ACTOR,
    entry::EVENT_TRIGGER_ADD_GAME_DATA_INT_TO_RUPEE,
);
/// Shows or hides the hearts during a sale: on only for a heart.
const HEART_GAUGE: (&ActorName, &EntryName) = (
    actor::UI_SYSTEM_ACTOR,
    entry::EVENT_TRIGGER_SET_DISPLAY_HEART_GAUGE,
);
const WAIT_PAID: (&ActorName, &EntryName) =
    (actor::UI_SYSTEM_ACTOR, entry::EVENT_WAIT_STABLE_NUM_DISPLAY);
const PRICE: &FlagName = flag::SIMPLE_SHOP_PRICE;
/// The sale call's price, which `PRICE` takes and the seller line shows.
const PRICE_PARAM: &str = "Price";
/// Set by a sale Link paid for, and asked after the pouch root returns.
const BOUGHT: &FlagName = flag::SCRUB_BUSINESS_BUY_SUCCESS;
/// A one-time talk: the pouch root, then whether Link paid, then its sold
/// flag. Each spot's entry copies the last two.
const SOLD_LIKE: &FlowName = flow::ENEMY_SCRUB_BUSINESS_DEKU_STICK_POUCH_01;
/// What the scrub's talk starts with, to find the talk's `TEMP` write.
const WRITE_ITEM: (&ActorName, &EntryName) = (
    ACTOR,
    entry::EVENT_SCRUB_BUSINESS_WRITE_GAME_DATA_BANC_ITEM_NAME,
);
const SET_STRING: (&ActorName, &EntryName) = (
    actor::GAME_DATA_ACTOR,
    entry::EVENT_TRIGGER_SET_GAME_DATA_STRING64,
);
const TEMP: &FlagName = flag::SCRUB_BUSINESS_TEMP_ITEM_NAME_00;
const SELECTED: &FlagName = flag::SHOP_SELECT_ITEM_NAME;
pub(crate) const HEART: &ItemName = item::OBJ_HEART_PIECE;
/// The vanilla chain's first compare.
const HEAD: &ItemName = HEART;
const ITEM: &Name = field::SCRUB_BUSINESS_SHOP_ITEM_ACTOR_NAME0;
const TALK: &Name = field::TALK_EVENT_NAME;
const NAME: &Name = field::ACTOR_NAME;
const ATTACKED: &Name = field::ATTACKED_EVENT_NAME;
const SELLER: &Name = field::SELLER_MESSAGE_ID;
/// The message file holding the seller lines.
pub(crate) static TEXT: LazyLock<String> =
    LazyLock::new(|| format!("{}/{}", field::EVENT_FLOW_MSG, field::ENEMY_EVENT));
/// The vanilla line naming the heart piece and its price, which each new
/// line copies.
pub(crate) const PRICED: &FlowName = flow::ENEMY_SCRUB_BUSINESS_HEART_01;
/// A seller line naming no item, copied where the priced line can't be.
const NEUTRAL: &Name = field::ENEMY_SCRUB_BUSINESS_GREETING_06;
/// The riddle scrub's lines as an adult, each saying a fairy bought the
/// heart piece it had.
const SOLD_OUT: [&Name; 3] = [
    field::ENEMY_SCRUB_BUSINESS_SECRET_07,
    field::ENEMY_SCRUB_BUSINESS_SECRET_10,
    field::ENEMY_SCRUB_BUSINESS_SECRET_11,
];
/// A pouch scrub's talk, whose event rows each new talk copies: it calls
/// every flow a sale does.
const LIKE: &FlowName = flow::ENEMY_SCRUB_BUSINESS_BOMB_01;

mod edits;
mod events;
mod placements;
mod sales;
#[cfg(test)]
mod tests;

#[cfg(test)]
use crate::gifts::levels::Level;
pub use crate::holders::scrubs::*;
pub use placements::{events, fields, flags, gone, leaves, lines, sold_out};
pub use sales::write;
