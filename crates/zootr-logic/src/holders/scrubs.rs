//! The business scrubs: which placements are scrubs, and what each one sells
//! in the vanilla game. What a seed writes at them is `scrubs`.

use oot_api::{Check, Placement};

use crate::checks::{self, Filler, ItemCheck};
use crate::flows;
use crate::known::{AreaName, EntryName, FlagName, FlowName, ItemName, area, flag, flow, item};
use crate::settings::Scrubs;

/// The flow they all sell through.
pub const FLOW: &FlowName = flow::ENEMY_SCRUB_BUSINESS_COMMON;
pub const HOLDER: &str = "Business Scrub";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Branch {
    /// Sells once through the pouch root, picked by the placement's item.
    Pouch,
    /// Hyrule Field's heart piece, sold at the end of its riddle talk.
    Secret,
    /// Sold consumables on repeat. As a check, it runs its own entry into
    /// the pouch root `ROOT`.
    Shop,
}

pub struct Scrub {
    /// The entry point the placement's vanilla talk runs, for a one-time
    /// scrub.
    pub talk: &'static EntryName,
    /// The area it stands in, for the spoiler.
    pub area: &'static AreaName,
    /// Tells the scrubs of one area apart.
    pub name: &'static str,
    /// The spot's own.
    pub check: Check,
    /// The other age's, where each has its own.
    pub copy: Option<Placement>,
    pub branch: Branch,
    pub item: &'static ItemName,
    /// The Bool the vanilla sale sets, which spots may share. A repeat spot
    /// sells forever and has none.
    pub vanilla_sold: Option<&'static FlagName>,
    /// Whether the placements run their talk entry when hit, too.
    pub attacked: bool,
    /// What its first item sells for in the vanilla game: what Vanilla
    /// scrub prices ask. A dungeon scrub and the bug buyer roll their
    /// stock, so theirs is 30, a potion's.
    pub vanilla: i32,
}

/// The empty name, which no entry point has: a scrub that talks to no one.
const NO_TALK: &EntryName = &EntryName(crate::n!(0xcbf29ce484222325));
/// What a repeat spot brings to the pool, since its ammo can't sit in a
/// chest unguarded.
pub const RED: &ItemName = item::T_BOX_RUPEE_RED;

const fn shop(area: &'static AreaName, name: &'static str, check: Check, attacked: bool) -> Scrub {
    Scrub {
        talk: NO_TALK,
        area,
        name,
        check,
        copy: None,
        branch: Branch::Shop,
        item: RED,
        vanilla_sold: None,
        attacked,
        vanilla: 0,
    }
}

const fn pouch(
    area: &'static AreaName,
    name: &'static str,
    check: Check,
    talk: &'static EntryName,
    item: &'static ItemName,
    sold: &'static FlagName,
    attacked: bool,
) -> Scrub {
    Scrub {
        talk,
        area,
        name,
        check,
        copy: None,
        branch: Branch::Pouch,
        item,
        vanilla_sold: Some(sold),
        attacked,
        vanilla: 0,
    }
}

impl Scrub {
    /// Whether `scrubs` makes this one a check: One-Time Only leaves the
    /// repeat sellers theirs.
    pub fn dealt(&self, scrubs: Scrubs) -> bool {
        match scrubs {
            Scrubs::Off => false,
            Scrubs::OneTime => self.branch != Branch::Shop,
            Scrubs::All => true,
        }
    }

    /// This scrub, with `copy` at its spot for the adult.
    const fn with_copy(self, copy: Placement) -> Self {
        Self {
            copy: Some(copy),
            ..self
        }
    }

    /// This scrub, asking `rupees` in the vanilla game.
    const fn asking(self, rupees: i32) -> Self {
        Self {
            vanilla: rupees,
            ..self
        }
    }
}

pub const SCRUBS: [Scrub; 15] = [
    pouch(
        area::KOKIRI_FOREST,
        "sticks",
        Check::KFDekuScrubNearBridge,
        flow::ENEMY_SCRUB_BUSINESS_DEKU_STICK_POUCH_01.entry(),
        item::STICK_BAG_MEDIUM,
        flag::LOST_WOOD_ENEMY_SCRUB_BUSINESS_DEKU_STICK_POUCH_01,
        false,
    )
    .with_copy(Placement::KFDekuScrubNearBridgeAdult)
    .asking(40),
    pouch(
        area::LOST_WOOD,
        "sticks",
        Check::LWDekuScrubNearBridge,
        flow::ENEMY_SCRUB_BUSINESS_DEKU_STICK_POUCH_01.entry(),
        item::STICK_BAG_MEDIUM,
        flag::LOST_WOOD_ENEMY_SCRUB_BUSINESS_DEKU_STICK_POUCH_01,
        false,
    )
    .with_copy(Placement::LWDekuScrubNearBridgeAdult)
    .asking(40),
    pouch(
        area::LOST_WOOD,
        "nuts",
        Check::LWDekuScrubGrottoFront,
        flow::ENEMY_SCRUB_BUSINESS_DEKU_NUTS_POUCH_01.entry(),
        item::NUT_BAG_MEDIUM,
        flag::LOSTWOOD_ENEMY_SCRUB_BUSINESS_DEKU_NUTS_POUCH_01,
        false,
    )
    .with_copy(Placement::LWDekuScrubGrottoFrontAdult)
    .asking(40),
    pouch(
        area::DEATH_MOUNTAIN_CRATER,
        "heart piece",
        Check::DMCDekuScrub,
        flow::ENEMY_SCRUB_BUSINESS_HEART_02.entry(),
        item::OBJ_HEART_PIECE,
        flag::DEATH_MOUNTAIN_ENEMY_SCRUB_BUSINESS_HEART_PIECE_01,
        true,
    )
    .asking(100),
    Scrub {
        talk: NO_TALK,
        area: area::HYRULE_FIELD,
        name: "heart piece",
        check: Check::HFDrawbridgeGrottoDekuScrub,
        copy: Some(Placement::HFDrawbridgeGrottoDekuScrubAdult),
        branch: Branch::Secret,
        item: item::OBJ_HEART_PIECE,
        vanilla_sold: Some(flag::HYRULE_FIELD_ENEMY_SCRUB_BUSINESS_HEART_PIECE_01),
        attacked: false,
        vanilla: 100,
    },
    shop(
        area::HYRULE_FIELD,
        "seeds",
        Check::LLRDekuScrubGrottoCenter,
        false,
    )
    .asking(15),
    shop(
        area::HYRULE_FIELD,
        "nuts",
        Check::LLRDekuScrubGrottoLeft,
        false,
    )
    .asking(20),
    shop(
        area::HYRULE_FIELD,
        "bombs",
        Check::LLRDekuScrubGrottoRight,
        false,
    )
    .asking(35),
    shop(
        area::LOST_WOOD,
        "rock grotto",
        Check::LWDekuScrubGrottoRear,
        false,
    )
    .with_copy(Placement::LWDekuScrubGrottoRearAdult)
    .asking(15),
    shop(
        area::LOST_WOOD,
        "potions",
        Check::LWDekuScrubNearDekuTheaterRight,
        true,
    )
    .with_copy(Placement::LWDekuScrubNearDekuTheaterRightChild)
    .asking(30),
    shop(
        area::LOST_WOOD,
        "bug buyer",
        Check::LWDekuScrubNearDekuTheaterLeft,
        true,
    )
    .asking(30),
    shop(
        area::DODONGO_CAVERN,
        "",
        Check::DodongosCavern1FDekuScrubSideRoomNearDodongos,
        true,
    )
    .asking(30),
    shop(
        area::INSIDE_JABU_JABU_BELLY,
        "",
        Check::JabuB1DekuScrub,
        true,
    )
    .asking(30),
    shop(area::BOTTOM_OF_THE_WELL, "", Check::BotWB1DekuScrub, false).asking(30),
    shop(
        area::SHADOW_TEMPLE,
        "",
        Check::ShadowTempleB3DekuScrub,
        false,
    )
    .asking(30),
];

impl Scrub {
    pub fn hash(&self) -> u64 {
        self.check.hash()
    }

    /// Each of the spot's placements by its hash.
    pub fn hashes(&self) -> impl Iterator<Item = u64> + use<> {
        std::iter::once(self.hash()).chain(self.copy.map(|p| p.hash()))
    }

    /// The Bool set once Link buys here, shared by every copy of the spot.
    pub fn flag(&self) -> String {
        format!("Rando_ScrubSold_{}", self.hash())
    }

    /// The Bool set once Link buys here: the spot's own, which its entry
    /// sets, or the riddle scrub's vanilla one.
    pub fn sold(&self) -> Option<String> {
        match self.branch {
            Branch::Secret => self.vanilla_sold.map(|f| f.to_string()),
            _ => Some(self.flag()),
        }
    }

    fn holder(&self) -> String {
        match self.name {
            "" => HOLDER.into(),
            name => format!("{HOLDER}, {name}"),
        }
    }
}

/// One check per scrub.
pub fn checks() -> Vec<ItemCheck> {
    SCRUBS
        .iter()
        .map(|s| ItemCheck {
            filler: (s.item == RED).then_some(Filler::Refills),
            ..checks::event_check(flows::rel(FLOW), s.area, s.hash(), s.holder(), s.item)
        })
        .collect()
}

/// The scrub who sells `check`, if one does.
pub fn of(check: &ItemCheck) -> Option<&'static Scrub> {
    at(check.hash)
}

/// The scrub whose check is `hash`.
pub fn at(hash: u64) -> Option<&'static Scrub> {
    SCRUBS.iter().find(|s| s.hash() == hash)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::known::field;

    #[test]
    fn scrubs_are_placed_where_the_table_says() {
        let Some(romfs) = dev_dump() else { return };
        let placed = checks::banc_files(&romfs).unwrap();
        let mut found = std::collections::HashSet::new();
        for rel in placed {
            let doc = checks::load_banc(&romfs, &rel).unwrap();
            let fields: Vec<String> = SCRUBS
                .iter()
                .flat_map(|s| {
                    s.hashes()
                        .map(|h| format!("{h}.Dynamic.{}=x", field::TALK_EVENT_NAME))
                })
                .collect();
            let mut root = doc.root;
            found.extend(checks::set_fields(&mut root, &fields).unwrap());
        }
        for s in &SCRUBS {
            for h in s.hashes() {
                assert!(found.contains(&h), "{} {} {h}", s.area, s.name);
            }
        }
    }
}
