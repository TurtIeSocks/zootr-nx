//! The tracker's grid: its cells, row by row, and what one holds.

use serde::{Deserialize, Serialize};

use crate::ammo::BOMBCHU_BAGS;
use crate::bottles::FIELDS;
use crate::buildings::{self, BUILDINGS};
use crate::joined::joined;
use crate::known::{ItemName, item, ours};
use crate::living::{self, SOULS};
use crate::npcs::NPCS;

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
    NpcSouls,
    EnemySouls,
    DogSouls,
    DoorKeys,
    Dungeons,
    /// The bosses a goal can ask beaten: the goal builder's alone, never
    /// in the tracker's layout ([`Section::ALL`]).
    Bosses,
}

impl Section {
    pub const ALL: [Section; 15] = [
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
        Section::NpcSouls,
        Section::EnemySouls,
        Section::DogSouls,
        Section::DoorKeys,
        Section::Dungeons,
    ];
}

/// The key ring's icon, which the icon builder paints: the dump has none.
pub const KEY_RING: &str = "Item_Rando_KeyRing";

/// Counted from the checks alone: no pouch entry holds it, and a new game
/// gets it as hearts, never as a grid item. Drawn only with counts.
pub const CHECKS_ONLY: &ItemName = item::OBJ_HEART_CONTAINER;

/// A tier the game holds as an item of our own wherever the save has it,
/// and that item: a shuffled Kokiri Wallet is our copy, and the game's own
/// then holds no rupees.
pub const STAND_INS: [(&ItemName, &ItemName); 1] =
    [(item::WALLET_SMALL, ours::name::KOKIRI_WALLET)];

/// One cell of the grid.
#[derive(Clone, Copy)]
pub struct Slot {
    pub section: Section,
    pub label: &'static str,
    /// What fills it, lowest tier first. Held is a `StockNum` above 0, or
    /// `IsGet` for what the pouch doesn't keep.
    pub tiers: &'static [&'static ItemName],
    /// Drawn instead of the held tier.
    pub icon: Option<&'static ItemName>,
    /// Shown as a number.
    pub count: Option<&'static ItemName>,
    /// Held one tier at a time: an egg or what hatches from it.
    pub exclusive: bool,
}

impl Slot {
    /// Every icon the cell can draw: its own, else one for each tier.
    pub fn icons(&self) -> &[&'static ItemName] {
        match &self.icon {
            Some(icon) => std::slice::from_ref(icon),
            None => self.tiers,
        }
    }

    /// Every actor whose value the cell reads: its tiers, and its count's.
    pub fn actors(&self) -> impl Iterator<Item = &'static ItemName> + Clone + '_ {
        self.tiers.iter().chain(&self.count).copied()
    }
}

const fn slot(section: Section, label: &'static str, tiers: &'static [&'static ItemName]) -> Slot {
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
const fn hatch(label: &'static str, tiers: &'static [&'static ItemName]) -> Slot {
    Slot {
        exclusive: true,
        ..slot(Trade, label, tiers)
    }
}

const fn ammo(
    label: &'static str,
    tiers: &'static [&'static ItemName],
    icon: Option<&'static ItemName>,
    count: &'static ItemName,
) -> Slot {
    Slot {
        icon,
        count: Some(count),
        ..slot(Inventory, label, tiers)
    }
}

const fn bottle(label: &'static str, tiers: &'static [&'static ItemName]) -> Slot {
    Slot {
        icon: Some(item::BOTTLE),
        ..slot(Inventory, label, tiers)
    }
}

/// Both ocarinas, the Fairy's first.
pub const BOTH_OCARINAS: [&ItemName; 2] = [item::OCARINA_FAIRY, item::OCARINA_TIME];
pub const OCARINAS: &[&ItemName] = &BOTH_OCARINAS;
/// Each upgrade's bags, smallest first.
pub const STICK_BAGS: [&ItemName; 3] = [
    item::STICK_BAG_SMALL,
    item::STICK_BAG_MEDIUM,
    item::STICK_BAG_LARGE,
];
pub const NUT_BAGS: [&ItemName; 3] = [
    item::NUT_BAG_SMALL,
    item::NUT_BAG_MEDIUM,
    item::NUT_BAG_LARGE,
];
pub const BOMB_BAGS: [&ItemName; 3] = [
    item::BOMB_BAG_SMALL,
    item::BOMB_BAG_MEDIUM,
    item::BOMB_BAG_LARGE,
];
/// The strength line: the Power Bracelet lifts nothing by grade.
pub const STRENGTH: &[&ItemName] = &[
    ours::name::POWER_BRACELET,
    item::ARMOR_CHILD_GAUNTLET_GORON,
    item::ARMOR_ADULT_GAUNTLET_SILVER,
    item::ARMOR_ADULT_GAUNTLET_GOLD,
];
pub const SCALES: &[&ItemName] = &[
    ours::name::BRONZE_SCALE,
    item::SCALE_SILVER,
    item::SCALE_GOLD,
];

/// The pause screen's order, row by row, then the people's, enemies' and dogs'
/// souls and the buildings' keys.
pub const GRID: &[Slot] =
    &joined::<_, { WITH_SOULS.len() + buildings::COUNT }>(WITH_SOULS, &DOOR_KEYS);

const WITH_SOULS: &[Slot] = &joined::<_, { PAUSE.len() + living::COUNT }>(PAUSE, &LIVING);

const LIVING: [Slot; living::COUNT] = {
    let mut slots = [PAUSE[0]; living::COUNT];
    let mut i = 0;
    while i < living::COUNT {
        let section = match i {
            _ if i < NPCS.len() => NpcSouls,
            _ if i < living::DOGS_FROM => EnemySouls,
            _ => DogSouls,
        };
        slots[i] = slot(section, SOULS[i].english, &living::TIERS[i]);
        i += 1;
    }
    slots
};

const DOOR_KEYS: [Slot; buildings::COUNT] = {
    let mut slots = [PAUSE[0]; buildings::COUNT];
    let mut i = 0;
    while i < buildings::COUNT {
        slots[i] = slot(DoorKeys, BUILDINGS[i].english, &buildings::TIERS[i]);
        i += 1;
    }
    slots
};

#[rustfmt::skip]
const PAUSE: &[Slot] = &[
    ammo("Deku Sticks", &STICK_BAGS, Some(item::DEKU_STICK), item::DEKU_STICK),
    ammo("Deku Nuts", &NUT_BAGS, Some(item::DEKU_NUT), item::DEKU_NUT),
    ammo("Bombs", &BOMB_BAGS, Some(item::BOMB), item::BOMB),
    ammo("Fairy Bow", &[item::WEAPON_RANGE_BOW], None, item::ARROW_NORMAL),
    slot(Inventory, "Fire Arrow", &[item::ARROW_FIRE]),
    slot(Inventory, "Din's Fire", &[item::DIN_FIRE]),
    ammo("Slingshot", &[item::WEAPON_RANGE_SLING_SHOT], None, item::DEKU_SEED),
    slot(Inventory, "Ocarina", OCARINAS),
    ammo("Bombchus", &[item::BOMBCHU], None, item::BOMBCHU),
    slot(Inventory, "Hookshot", &[item::HOOKSHOT, item::LONGSHOT]),
    slot(Inventory, "Ice Arrow", &[item::ARROW_ICE]),
    slot(Inventory, "Farore's Wind", &[item::FARORE_WIND]),
    slot(Inventory, "Boomerang", &[item::BOOMERANG]),
    slot(Inventory, "Lens of Truth", &[item::ARMOR_GLASS_TRUTH]),
    ammo("Magic Beans", &[item::MAGIC_BEAN], None, item::MAGIC_BEAN),
    slot(Inventory, "Megaton Hammer", &[item::HAMMER]),
    slot(Inventory, "Light Arrow", &[item::ARROW_LIGHT]),
    slot(Inventory, "Nayru's Love", &[item::NAYRU_LOVE]),
    bottle("Bottle", &[FIELDS[0]]),
    bottle("Bottle", &[FIELDS[1]]),
    bottle("Bottle", &[FIELDS[2]]),
    bottle("Bottle", &[FIELDS[3]]),
    bottle("Bottle", &[FIELDS[4]]),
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
    slot(Masks, "Keaton Mask", &[item::ARMOR_CHILD_MASK_KEATON]),
    slot(Masks, "Skull Mask", &[item::ARMOR_CHILD_MASK_SKULL]),
    slot(Masks, "Spooky Mask", &[item::ARMOR_CHILD_MASK_SPOOKY]),
    slot(Masks, "Bunny Hood", &[item::ARMOR_CHILD_MASK_BUNNY]),
    slot(Masks, "Goron Mask", &[item::ARMOR_CHILD_MASK_GORON]),
    slot(Masks, "Zora Mask", &[item::ARMOR_CHILD_MASK_ZORA]),
    slot(Masks, "Gerudo Mask", &[item::ARMOR_CHILD_MASK_GERUDO]),
    slot(Masks, "Mask of Truth", &[item::ARMOR_CHILD_MASK_TRUTH]),
    slot(Equipment, "Kokiri Sword", &[item::WEAPON_SWORD_KOKIRI]),
    slot(Equipment, "Master Sword", &[item::WEAPON_SWORD_MASTER]),
    slot(Equipment, "Biggoron's Sword", &[item::WEAPON_SWORD_GIANT, item::WEAPON_SWORD_BIGGORON]),
    slot(Equipment, "Deku Shield", &[item::WEAPON_SHIELD_DEKU]),
    slot(Equipment, "Hylian Shield", &[item::WEAPON_SHIELD_HYLIAN]),
    slot(Equipment, "Mirror Shield", &[item::WEAPON_SHIELD_MIRROR]),
    slot(Equipment, "Kokiri Tunic", &[item::ARMOR_ADULT_NORMAL]),
    slot(Equipment, "Goron Tunic", &[item::ARMOR_ADULT_GORON]),
    slot(Equipment, "Zora Tunic", &[item::ARMOR_ADULT_ZORA]),
    slot(Equipment, "Iron Boots", &[item::ARMOR_ADULT_HEAVY_BOOT]),
    slot(Equipment, "Hover Boots", &[item::ARMOR_ADULT_HOVER_BOOT]),
    slot(Upgrades, "Strength", STRENGTH),
    slot(Upgrades, "Scale", SCALES),
    slot(Upgrades, "Wallet", &[item::WALLET_SMALL, item::WALLET_MEDIUM, item::WALLET_LARGE]),
    slot(Upgrades, "Bomb Bag", &BOMB_BAGS),
    slot(Upgrades, "Bombchu Bag", &BOMBCHU_BAGS),
    slot(Upgrades, "Quiver", &[item::QUIVER_SMALL, item::QUIVER_MEDIUM, item::QUIVER_LARGE]),
    slot(Upgrades, "Bullet Bag", &[item::BULLET_BAG_SMALL, item::BULLET_BAG_MEDIUM, item::BULLET_BAG_LARGE]),
    slot(Upgrades, "Stick Capacity", &STICK_BAGS),
    slot(Upgrades, "Nut Capacity", &NUT_BAGS),
    Slot { count: Some(item::OBJ_HEART_PIECE), ..slot(Quest, "Heart Pieces", &[item::OBJ_HEART_PIECE]) },
    Slot { count: Some(CHECKS_ONLY), ..slot(Quest, "Heart Containers", &[CHECKS_ONLY]) },
    slot(Quest, "Magic", &[ours::name::MAGIC_METER, item::FAIRY_BLESS_MP_DOUBLE]),
    slot(Quest, "Improved Spin", &[item::FAIRY_BLESS_MP]),
    slot(Quest, "Double Defense", &[item::FAIRY_BLESS_DEFENSE_DOUBLE]),
    slot(Quest, "Gerudo Card", &[item::TOKEN_GERUDO]),
    slot(Quest, "Stone of Agony", &[item::AGONY_STONE]),
    slot(Quest, "Feather", &[ours::name::KOKIRIS_FEATHER, ours::name::ROCS_FEATHER]),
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
pub fn tiers_at(at: usize) -> &'static [&'static ItemName] {
    GRID.get(at).map_or(&[], |s| s.tiers)
}

/// One actor of the grid, as a new game can start holding it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Held {
    pub actor: &'static ItemName,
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
fn cell(actor: &ItemName) -> Option<&'static Slot> {
    GRID.iter().find(|s| s.tiers.contains(&actor))
}

/// The section of the cell `actor` fills.
pub fn section(actor: &ItemName) -> Option<Section> {
    cell(actor).map(|s| s.section)
}

/// The tiers below `actor` in its cell, which holding it holds too: none
/// in an egg's cell, held one tier at a time.
pub fn below(actor: &ItemName) -> Vec<&'static ItemName> {
    let tiers = (cell(actor).filter(|s| !s.exclusive)).map_or(&[][..], |s| s.tiers);
    tiers.iter().take_while(|&&t| t != actor).copied().collect()
}

/// Every tier of the cell `actor` fills, lowest first.
pub fn tiers_of(actor: &ItemName) -> &'static [&'static ItemName] {
    cell(actor).map_or(&[], |s| s.tiers)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The masks, in the game's order.
    const MASKS: [&ItemName; 8] = [
        item::ARMOR_CHILD_MASK_KEATON,
        item::ARMOR_CHILD_MASK_SKULL,
        item::ARMOR_CHILD_MASK_SPOOKY,
        item::ARMOR_CHILD_MASK_BUNNY,
        item::ARMOR_CHILD_MASK_GORON,
        item::ARMOR_CHILD_MASK_ZORA,
        item::ARMOR_CHILD_MASK_GERUDO,
        item::ARMOR_CHILD_MASK_TRUTH,
    ];

    /// Every trade item's cell, child then adult, as the Trade section
    /// lists them: an egg's holds what hatches from it too.
    const TRADE: [&[&ItemName]; 12] = [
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
        assert_eq!(bottles, FIELDS.map(|b| vec![b]));
    }
}
