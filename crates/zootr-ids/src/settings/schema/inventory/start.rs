//! The Starting Inventory section: what a new game starts with.

use crate::settings::{
    self, DungeonRewards, Kind, LinksPocket, Place, Requires, Role, Setting, SettingDef, place,
    schema,
};

use super::INVENTORY_GROUP;

pub(crate) const START_PLACE: Place = place::rows(
    Role::Extras,
    INVENTORY_GROUP,
    "Starting Inventory",
    "What a new game starts with",
);

pub(super) fn defs() -> Vec<SettingDef> {
    vec![start_def(), pocket_def()]
}

/// The starting inventory.
fn start_def() -> SettingDef {
    SettingDef {
        kind: Kind::Inventory {
            default: crate::starting::Start::default(),
        },
        ..settings::toggle(
            Setting::StartInventory,
            START_PLACE,
            "Starting Inventory",
            "What a new game starts with. Each item leaves the shuffle, and wherever it was found holds the Starting Item Filler instead. The Scarecrow's Song comes with a melody: L R L R L R L R",
        )
    }
}

/// Link's Pocket, whose picks of a reward wait until the rewards move.
fn pocket_def() -> SettingDef {
    let def = schema::base(
        settings::choice(
            Setting::LinksPocket,
            START_PLACE,
            "Link's Pocket",
            "A check Link is given as a new game starts. Stone or Medallion puts one of the nine dungeon rewards there, Stone one of the three Spiritual Stones, Medallion one of the six medallions and Anything any item. The first three wait on Dungeon Rewards at Bosses or Anywhere",
            LinksPocket::label,
        ),
        LinksPocket::Off,
    )
        .all_at(LinksPocket::Anything);
    let rewards = [Requires::not(DungeonRewards::Vanilla)];
    SettingDef {
        randomizes: true,
        ..schema::picks_need(def, &rewards, LinksPocket::is_reward)
    }
}
