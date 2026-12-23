//! The tracker's grid: its cells, row by row, and what one holds.

use serde::{Deserialize, Serialize};

use crate::buildings::{BUILDINGS, COUNT, TIERS};
use crate::joined::joined;
use crate::known::{Name, actor, field, flag, flow, item, ours};

use Section::*;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum Section {
    Inventory,
    Trade,
    Masks,
    Equipment,
    Upgrades,
    Quest,
    Songs,
    Stones,
    Medallions,
    Souls,
    DoorKeys,
    Dungeons,
    /// The bosses a goal can ask beaten: the goal builder's alone, never
    /// in the tracker's layout ([`Section::ALL`]).
    Bosses,
}

impl Section {
    pub const ALL: [Section; 12] = [
        Section::Inventory,
        Section::Trade,
        Section::Masks,
        Section::Equipment,
        Section::Upgrades,
        Section::Quest,
        Section::Songs,
        Section::Stones,
        Section::Medallions,
        Section::Souls,
        Section::DoorKeys,
        Section::Dungeons,
    ];
}

/// The dungeons the Dungeons section has a row for, in game order: the
/// `DungeonInfo` member, which is also the dungeon's Banc folder, its name,
/// and the short name randomizer players use.
pub(crate) const DUNGEONS: [(&Name, &str, &str); 12] = [
    (flag::INSIDE_THE_DEKU_TREE, "Deku Tree", "DT"),
    (flag::DODONGO_CAVERN, "Dodongo's Cavern", "DC"),
    (flag::INSIDE_JABU_JABU_BELLY, "Jabu-Jabu's Belly", "JB"),
    (flag::FOREST_TEMPLE, "Forest Temple", "FoT"),
    (flag::FIRE_TEMPLE, "Fire Temple", "FiT"),
    (flag::WATER_TEMPLE, "Water Temple", "WaT"),
    (flag::SHADOW_TEMPLE, "Shadow Temple", "ShT"),
    (flag::SPIRIT_TEMPLE, "Spirit Temple", "SpT"),
    (flow::BOTTOM_OF_THE_WELL, "Bottom of the Well", "BotW"),
    (flag::ICE_CAVERN, "Ice Cavern", "IC"),
    (
        flag::GERUDO_TRAINING_GROUND,
        "Gerudo Training Ground",
        "GTG",
    ),
    (flag::INSIDE_GANON_CASTLE, "Ganon's Castle", "GC"),
];

/// The key ring's icon, which the icon builder paints: the dump has none.
pub const KEY_RING: &str = "Item_Rando_KeyRing";

/// Counted from the checks alone: no pouch entry holds it, and a new game
/// gets it as hearts, never as a grid item. Drawn only with counts.
pub(crate) const CHECKS_ONLY: &Name = actor::OBJ_HEART_CONTAINER;

/// A tier the game holds as an item of our own wherever the save has it,
/// and that item: a shuffled Kokiri Wallet is our copy, and the game's own
/// then holds no rupees.
pub(crate) const STAND_INS: [(&Name, &Name); 1] = [(item::WALLET_SMALL, ours::name::KOKIRI_WALLET)];

/// One cell of the grid.
#[derive(Clone, Copy)]
pub(crate) struct Slot {
    pub(crate) section: Section,
    pub(crate) label: &'static str,
    /// What fills it, lowest tier first. Held is a `StockNum` above 0, or
    /// `IsGet` for what the pouch doesn't keep.
    pub(crate) tiers: &'static [&'static Name],
    /// Drawn instead of the held tier.
    pub(crate) icon: Option<&'static Name>,
    /// Shown as a number.
    pub(crate) count: Option<&'static Name>,
    /// Held one tier at a time: an egg or what hatches from it.
    pub(crate) exclusive: bool,
}

impl Slot {
    /// Every icon the cell can draw: its own, else one for each tier.
    pub(crate) fn icons(&self) -> &[&'static Name] {
        match &self.icon {
            Some(icon) => std::slice::from_ref(icon),
            None => self.tiers,
        }
    }

    /// Every actor whose value the cell reads: its tiers, and its count's.
    pub(crate) fn actors(&self) -> impl Iterator<Item = &'static Name> + Clone + '_ {
        self.tiers.iter().chain(&self.count).copied()
    }
}

const fn slot(section: Section, label: &'static str, tiers: &'static [&'static Name]) -> Slot {
    Slot {
        section,
        label,
        tiers,
        icon: None,
        count: None,
        exclusive: false,
    }
}

/// An egg's cell: the egg, then what hatches from it, never both.
const fn hatch(label: &'static str, tiers: &'static [&'static Name]) -> Slot {
    Slot {
        exclusive: true,
        ..slot(Trade, label, tiers)
    }
}

const fn ammo(
    label: &'static str,
    tiers: &'static [&'static Name],
    icon: Option<&'static Name>,
    count: &'static Name,
) -> Slot {
    Slot {
        icon,
        count: Some(count),
        ..slot(Inventory, label, tiers)
    }
}

const fn bottle(label: &'static str, tiers: &'static [&'static Name]) -> Slot {
    Slot {
        icon: Some(item::BOTTLE),
        ..slot(Inventory, label, tiers)
    }
}

pub(crate) const OCARINAS: &[&Name] = &[item::OCARINA_FAIRY, item::OCARINA_TIME];
/// The strength line: the Power Bracelet lifts nothing by grade.
pub(crate) const STRENGTH: &[&Name] = &[
    ours::name::POWER_BRACELET,
    actor::ARMOR_CHILD_GAUNTLET_GORON,
    actor::ARMOR_ADULT_GAUNTLET_SILVER,
    actor::ARMOR_ADULT_GAUNTLET_GOLD,
];
pub(crate) const SCALES: &[&Name] = &[
    ours::name::BRONZE_SCALE,
    item::SCALE_SILVER,
    item::SCALE_GOLD,
];

/// The pause screen's order, row by row, then the buildings' keys.
pub(crate) const GRID: &[Slot] = &joined::<_, { PAUSE.len() + COUNT }>(PAUSE, &DOOR_KEYS);

const DOOR_KEYS: [Slot; COUNT] = {
    let mut slots = [PAUSE[0]; COUNT];
    let mut i = 0;
    while i < COUNT {
        slots[i] = slot(DoorKeys, BUILDINGS[i].english, &TIERS[i]);
        i += 1;
    }
    slots
};

#[rustfmt::skip]
const PAUSE: &[Slot] = &[
    ammo("Deku Sticks", &[item::STICK_BAG_SMALL, item::STICK_BAG_MEDIUM, item::STICK_BAG_LARGE], Some(item::DEKU_STICK), item::DEKU_STICK),
    ammo("Deku Nuts", &[item::NUT_BAG_SMALL, item::NUT_BAG_MEDIUM, item::NUT_BAG_LARGE], Some(item::DEKU_NUT), item::DEKU_NUT),
    ammo("Bombs", &[item::BOMB_BAG_SMALL, item::BOMB_BAG_MEDIUM, item::BOMB_BAG_LARGE], Some(item::BOMB), item::BOMB),
    ammo("Fairy Bow", &[actor::WEAPON_RANGE_BOW], None, item::ARROW_NORMAL),
    slot(Inventory, "Fire Arrow", &[item::ARROW_FIRE]),
    slot(Inventory, "Din's Fire", &[item::DIN_FIRE]),
    ammo("Slingshot", &[actor::WEAPON_RANGE_SLING_SHOT], None, item::DEKU_SEED),
    slot(Inventory, "Ocarina", OCARINAS),
    ammo("Bombchus", &[item::BOMBCHU], None, item::BOMBCHU),
    slot(Inventory, "Hookshot", &[item::HOOKSHOT, item::LONGSHOT]),
    slot(Inventory, "Ice Arrow", &[item::ARROW_ICE]),
    slot(Inventory, "Farore's Wind", &[item::FARORE_WIND]),
    slot(Inventory, "Boomerang", &[item::BOOMERANG]),
    slot(Inventory, "Lens of Truth", &[actor::ARMOR_GLASS_TRUTH]),
    ammo("Magic Beans", &[item::MAGIC_BEAN], None, item::MAGIC_BEAN),
    slot(Inventory, "Megaton Hammer", &[item::HAMMER]),
    slot(Inventory, "Light Arrow", &[item::ARROW_LIGHT]),
    slot(Inventory, "Nayru's Love", &[item::NAYRU_LOVE]),
    bottle("Bottle", &[field::BOTTLE_A]),
    bottle("Bottle", &[field::BOTTLE_B]),
    bottle("Bottle", &[field::BOTTLE_C]),
    bottle("Bottle", &[field::BOTTLE_D]),
    bottle("Bottle", &[field::BOTTLE_E]),
    ammo("Business Scrub Seeds", &[item::SCRUB_BUSINESS_SEED], None, item::SCRUB_BUSINESS_SEED),
    // Link can hold every trade item at once, so each has a cell, but
    // an egg shares its cell with what hatches from it.
    hatch("Weird Egg", &[item::WEIRD_EGG, item::ALARM_CUCCO]),
    slot(Trade, "Zelda's Letter", &[item::ZELDA_LETTER]),
    hatch("Pocket Egg", &[item::POCKET_EGG, item::POCKET_CUCCO]),
    slot(Trade, "Cojiro", &[item::COJIRO_CUCCO]),
    slot(Trade, "Odd Mushroom", &[item::ODD_MUSHROOM]),
    slot(Trade, "Odd Potion", &[item::ODD_POWDER]),
    slot(Trade, "Poacher's Saw", &[item::POACHER_SAW]),
    slot(Trade, "Broken Goron's Sword", &[item::BROKEN_SWORD]),
    slot(Trade, "Prescription", &[item::PRESCRIPTION]),
    slot(Trade, "Eyeball Frog", &[item::EYEBALL_FROG]),
    slot(Trade, "Eye Drops", &[item::EYE_DROP]),
    slot(Trade, "Claim Check", &[item::CLAIM_CHECK]),
    // Link can hold every mask at once (the mask slot), so each has a cell.
    slot(Masks, "Keaton Mask", &[actor::ARMOR_CHILD_MASK_KEATON]),
    slot(Masks, "Skull Mask", &[actor::ARMOR_CHILD_MASK_SKULL]),
    slot(Masks, "Spooky Mask", &[actor::ARMOR_CHILD_MASK_SPOOKY]),
    slot(Masks, "Bunny Hood", &[actor::ARMOR_CHILD_MASK_BUNNY]),
    slot(Masks, "Goron Mask", &[actor::ARMOR_CHILD_MASK_GORON]),
    slot(Masks, "Zora Mask", &[actor::ARMOR_CHILD_MASK_ZORA]),
    slot(Masks, "Gerudo Mask", &[actor::ARMOR_CHILD_MASK_GERUDO]),
    slot(Masks, "Mask of Truth", &[actor::ARMOR_CHILD_MASK_TRUTH]),
    slot(Equipment, "Kokiri Sword", &[actor::WEAPON_SWORD_KOKIRI]),
    slot(Equipment, "Master Sword", &[actor::WEAPON_SWORD_MASTER]),
    slot(Equipment, "Biggoron's Sword", &[actor::WEAPON_SWORD_GIANT, actor::WEAPON_SWORD_BIGGORON]),
    slot(Equipment, "Deku Shield", &[actor::WEAPON_SHIELD_DEKU]),
    slot(Equipment, "Hylian Shield", &[actor::WEAPON_SHIELD_HYLIAN]),
    slot(Equipment, "Mirror Shield", &[actor::WEAPON_SHIELD_MIRROR]),
    slot(Equipment, "Kokiri Tunic", &[actor::ARMOR_ADULT_NORMAL]),
    slot(Equipment, "Goron Tunic", &[actor::ARMOR_ADULT_GORON]),
    slot(Equipment, "Zora Tunic", &[actor::ARMOR_ADULT_ZORA]),
    slot(Equipment, "Iron Boots", &[actor::ARMOR_ADULT_HEAVY_BOOT]),
    slot(Equipment, "Hover Boots", &[actor::ARMOR_ADULT_HOVER_BOOT]),
    slot(Upgrades, "Strength", STRENGTH),
    slot(Upgrades, "Scale", SCALES),
    slot(Upgrades, "Wallet", &[item::WALLET_SMALL, item::WALLET_MEDIUM, item::WALLET_LARGE]),
    slot(Upgrades, "Bomb Bag", &[item::BOMB_BAG_SMALL, item::BOMB_BAG_MEDIUM, item::BOMB_BAG_LARGE]),
    slot(Upgrades, "Bombchu Bag", &[ours::name::BOMBCHU_BAG_SMALL, ours::name::BOMBCHU_BAG_MEDIUM, ours::name::BOMBCHU_BAG_LARGE]),
    slot(Upgrades, "Quiver", &[item::QUIVER_SMALL, item::QUIVER_MEDIUM, item::QUIVER_LARGE]),
    slot(Upgrades, "Bullet Bag", &[item::BULLET_BAG_SMALL, item::BULLET_BAG_MEDIUM, item::BULLET_BAG_LARGE]),
    slot(Upgrades, "Stick Capacity", &[item::STICK_BAG_SMALL, item::STICK_BAG_MEDIUM, item::STICK_BAG_LARGE]),
    slot(Upgrades, "Nut Capacity", &[item::NUT_BAG_SMALL, item::NUT_BAG_MEDIUM, item::NUT_BAG_LARGE]),
    Slot { count: Some(actor::OBJ_HEART_PIECE), ..slot(Quest, "Heart Pieces", &[actor::OBJ_HEART_PIECE]) },
    Slot { count: Some(CHECKS_ONLY), ..slot(Quest, "Heart Containers", &[CHECKS_ONLY]) },
    slot(Quest, "Magic", &[ours::name::MAGIC_METER, item::FAIRY_BLESS_MP_DOUBLE]),
    slot(Quest, "Improved Spin", &[item::FAIRY_BLESS_MP]),
    slot(Quest, "Double Defense", &[item::FAIRY_BLESS_DEFENSE_DOUBLE]),
    slot(Quest, "Gerudo Card", &[item::TOKEN_GERUDO]),
    slot(Quest, "Stone of Agony", &[item::AGONY_STONE]),
    slot(Quest, "Roc's Feather", &[ours::name::ROCS_FEATHER]),
    Slot { count: Some(item::TOKEN_GOLD), ..slot(Quest, "Gold Skulltulas", &[item::TOKEN_GOLD]) },
    slot(Songs, "Zelda's Lullaby", &[item::MELODY_ZELDA_LULLABY]),
    slot(Songs, "Epona's Song", &[item::MELODY_EPONA_SONG]),
    slot(Songs, "Saria's Song", &[item::MELODY_SARIA_SONG]),
    slot(Songs, "Sun's Song", &[item::MELODY_SUN_SONG]),
    slot(Songs, "Song of Time", &[item::MELODY_TIME_SONG]),
    slot(Songs, "Song of Storms", &[item::MELODY_STORM_SONG]),
    slot(Songs, "Minuet of Forest", &[item::MELODY_FOREST_MINUET]),
    slot(Songs, "Bolero of Fire", &[item::MELODY_FIRE_BOLERO]),
    slot(Songs, "Serenade of Water", &[item::MELODY_WATER_SERENADE]),
    slot(Songs, "Requiem of Spirit", &[item::MELODY_SPIRIT_REQUIEM]),
    slot(Songs, "Nocturne of Shadow", &[item::MELODY_SHADOW_NOCTURNE]),
    slot(Songs, "Prelude of Light", &[item::MELODY_LIGHT_PRELUDE]),
    slot(Songs, "Scarecrow's Song", &[item::MELODY_SCARECROW_SONG]),
    slot(Stones, "Kokiri Emerald", &[item::STONE_FOREST]),
    slot(Stones, "Goron Ruby", &[item::STONE_FIRE]),
    slot(Stones, "Zora Sapphire", &[item::STONE_WATER]),
    slot(Medallions, "Forest", &[item::MEDAL_FOREST]),
    slot(Medallions, "Fire", &[item::MEDAL_FIRE]),
    slot(Medallions, "Water", &[item::MEDAL_WATER]),
    slot(Medallions, "Spirit", &[item::MEDAL_SPIRIT]),
    slot(Medallions, "Shadow", &[item::MEDAL_SHADOW]),
    slot(Medallions, "Light", &[item::MEDAL_LIGHT]),
    slot(Souls, "Gohma's Soul", &[ours::name::SOUL_GOHMA]),
    slot(Souls, "King Dodongo's Soul", &[ours::name::SOUL_KING_DODONGO]),
    slot(Souls, "Barinade's Soul", &[ours::name::SOUL_BARINADE]),
    slot(Souls, "Phantom Ganon's Soul", &[ours::name::SOUL_PHANTOM_GANON]),
    slot(Souls, "Volvagia's Soul", &[ours::name::SOUL_VOLVAGIA]),
    slot(Souls, "Morpha's Soul", &[ours::name::SOUL_MORPHA]),
    slot(Souls, "Bongo Bongo's Soul", &[ours::name::SOUL_BONGO_BONGO]),
    slot(Souls, "Twinrova's Soul", &[ours::name::SOUL_TWINROVA]),
    slot(Souls, "Ganon's Soul", &[ours::name::SOUL_GANON]),
];

/// The tiers of grid cell `at`, lowest first: none past the grid.
pub fn tiers_at(at: usize) -> &'static [&'static Name] {
    GRID.get(at).map_or(&[], |s| s.tiers)
}

/// One actor of the grid, as a new game can start holding it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Held {
    pub actor: &'static Name,
    /// A count that isn't one of its cell's tiers, like the bombs a bag
    /// holds. A count that is, like a Gold Skulltula's, is the item itself.
    pub ammo: bool,
}

/// Every actor in the grid once, in its order: each cell's tiers lowest
/// first, then its count.
pub fn held() -> Vec<Held> {
    let mut out: Vec<Held> = Vec::new();
    for s in GRID.iter().filter(|s| !s.tiers.contains(&CHECKS_ONLY)) {
        let tiers = s.tiers.iter().map(|&actor| Held { actor, ammo: false });
        let count =
            (s.count.filter(|c| !s.tiers.contains(c))).map(|actor| Held { actor, ammo: true });
        for h in tiers.chain(count) {
            if !out.iter().any(|o| o.actor == h.actor) {
                out.push(h);
            }
        }
    }
    out
}

/// The cell `actor` fills.
fn cell(actor: &Name) -> Option<&'static Slot> {
    GRID.iter().find(|s| s.tiers.contains(&actor))
}

/// The section of the cell `actor` fills.
pub fn section(actor: &Name) -> Option<Section> {
    cell(actor).map(|s| s.section)
}

/// The tiers below `actor` in its cell, which holding it holds too: none
/// in an egg's cell, held one tier at a time.
pub fn below(actor: &Name) -> Vec<&'static Name> {
    let tiers = (cell(actor).filter(|s| !s.exclusive)).map_or(&[][..], |s| s.tiers);
    tiers.iter().take_while(|&&t| t != actor).copied().collect()
}

/// Every tier of the cell `actor` fills, lowest first.
pub fn tiers_of(actor: &Name) -> &'static [&'static Name] {
    cell(actor).map_or(&[], |s| s.tiers)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The masks, in the game's order.
    const MASKS: [&Name; 8] = [
        actor::ARMOR_CHILD_MASK_KEATON,
        actor::ARMOR_CHILD_MASK_SKULL,
        actor::ARMOR_CHILD_MASK_SPOOKY,
        actor::ARMOR_CHILD_MASK_BUNNY,
        actor::ARMOR_CHILD_MASK_GORON,
        actor::ARMOR_CHILD_MASK_ZORA,
        actor::ARMOR_CHILD_MASK_GERUDO,
        actor::ARMOR_CHILD_MASK_TRUTH,
    ];

    /// Every trade item's cell, child then adult, as the Trade section
    /// lists them: an egg's holds what hatches from it too.
    const TRADE: [&[&Name]; 12] = [
        &[item::WEIRD_EGG, item::ALARM_CUCCO],
        &[item::ZELDA_LETTER],
        &[item::POCKET_EGG, item::POCKET_CUCCO],
        &[item::COJIRO_CUCCO],
        &[item::ODD_MUSHROOM],
        &[item::ODD_POWDER],
        &[item::POACHER_SAW],
        &[item::BROKEN_SWORD],
        &[item::PRESCRIPTION],
        &[item::EYEBALL_FROG],
        &[item::EYE_DROP],
        &[item::CLAIM_CHECK],
    ];

    #[test]
    fn each_trade_item_has_a_cell_in_trade_an_egg_s_shared_with_its_hatch() {
        let trade: Vec<_> = GRID.iter().filter(|s| s.section == Trade).collect();
        let held: Vec<_> = trade.iter().map(|s| s.tiers).collect();
        assert_eq!(held, TRADE);
        let eggs: Vec<_> = trade
            .iter()
            .filter(|s| s.exclusive)
            .map(|s| s.label)
            .collect();
        assert_eq!(eggs, ["Weird Egg", "Pocket Egg"]);
    }

    #[test]
    fn a_hatch_holds_nothing_below_it() {
        assert!(below(item::ALARM_CUCCO).is_empty());
        assert!(below(item::POCKET_CUCCO).is_empty());
        assert_eq!(below(item::LONGSHOT), [item::HOOKSHOT]);
    }

    #[test]
    fn each_mask_has_a_cell_of_its_own_in_masks() {
        let masks: Vec<_> = (GRID.iter())
            .filter(|s| s.section == Masks)
            .map(|s| s.tiers.to_vec())
            .collect();
        assert_eq!(masks, MASKS.map(|a| vec![a]));
        let elsewhere = (GRID.iter())
            .filter(|s| s.section != Masks)
            .any(|s| MASKS.iter().any(|m| s.tiers.contains(m)));
        assert!(!elsewhere);
    }

    #[test]
    fn the_grid_has_a_cell_for_each_of_the_five_bottles() {
        let bottles: Vec<_> = (GRID.iter())
            .filter(|s| s.icon == Some(item::BOTTLE))
            .map(|s| s.tiers.to_vec())
            .collect();
        let slots = [
            field::BOTTLE_A,
            field::BOTTLE_B,
            field::BOTTLE_C,
            field::BOTTLE_D,
            field::BOTTLE_E,
        ];
        assert_eq!(bottles, slots.map(|b| vec![b]));
    }
}
