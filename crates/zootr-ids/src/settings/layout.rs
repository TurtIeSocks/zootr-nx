//! Where each setting shows: the app's panels and their sections.

/// The settings panels, by name.
pub mod group {
    /// How items are placed, how the story starts, what stands open and
    /// where doors lead.
    pub const LOGIC: &str = "Logic & Access";
    /// Which places become checks, what the pool holds, and what dungeons
    /// give.
    pub const SHUFFLES: &str = "Shuffles";
    /// Changes to how Link plays and what plays out: nothing shuffled,
    /// nothing opened.
    pub const ENHANCEMENTS: &str = "Enhancements";
    /// What a new save starts holding or having done.
    pub const INVENTORY: &str = "Inventory";
    /// Tricks a seasoned player does that logic leaves out by default.
    pub const PRO: &str = "Pro";
}

/// Every panel, in the order the app lists them.
pub const GROUPS: [&str; 5] = [
    group::LOGIC,
    group::SHUFFLES,
    group::ENHANCEMENTS,
    group::INVENTORY,
    group::PRO,
];

/// Where a setting shows: its panel, and the section of that panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub group: &'static str,
    pub section: &'static str,
    /// A line under the section's title.
    pub about: &'static str,
    /// The section's toggles show as one checklist, not a row each.
    pub list: bool,
}

/// Every section, by panel.
pub mod place {
    use super::{Place, group};

    const fn rows(group: &'static str, section: &'static str, about: &'static str) -> Place {
        Place {
            group,
            section,
            about,
            list: false,
        }
    }

    const fn list(group: &'static str, section: &'static str, about: &'static str) -> Place {
        Place {
            group,
            section,
            about,
            list: true,
        }
    }

    pub const LOGIC: Place = rows(
        group::LOGIC,
        "Logic",
        "How items are placed and where Link's story starts",
    );
    pub const WIN_CONDITION: Place = rows(
        group::LOGIC,
        "Win Condition",
        "What stands between Link and Ganondorf",
    );
    pub const NPC_SOULS: Place = list(
        group::LOGIC,
        "NPC Souls",
        "Whose souls are in the pool. A person is a grey stone statue until Link holds theirs: no talk, no trade, no gift",
    );
    pub const ENEMY_SOULS: Place = list(
        group::LOGIC,
        "Enemy Souls",
        "Whose souls are in the pool. Until Link holds its soul, an enemy is a grey stone statue, or not there at all. Whatever waits on beating it waits for the soul",
    );
    pub const AREA_ACCESS: Place = rows(
        group::LOGIC,
        "Area Access",
        "What stands open from the start, and at which age",
    );
    pub const ENTRANCES: Place = rows(
        group::LOGIC,
        "Entrances",
        "Where doors, warps and spawns lead",
    );
    pub const CHECKS: Place = rows(
        group::SHUFFLES,
        "Checks",
        "Which places and people give a check",
    );
    pub const ECONOMY: Place = rows(
        group::SHUFFLES,
        "Shops & Merchants",
        "What shops, scrubs and merchants sell, and what they and the Great Fairies ask",
    );
    pub const BREAKABLES: Place = rows(
        group::SHUFFLES,
        "Breakables",
        "Things Link breaks, cuts or bonks that give a check once",
    );
    pub const ITEM_POOL: Place = rows(
        group::SHUFFLES,
        "Item Pool",
        "Items that join the pool or change how it gives them",
    );
    pub const DUNGEONS: Place = rows(
        group::SHUFFLES,
        "Dungeons",
        "What bosses and dungeons give, and where keys can land",
    );
    pub const DREAM_WORLD: Place = rows(
        group::SHUFFLES,
        "Dream World",
        "The Hall of Fallen Foes and its Boss Rush, a side area only the remake has",
    );
    pub const HINTS: Place = rows(group::SHUFFLES, "Hints", "What gossip stones tell Link");
    pub const ENEMIES: Place = rows(group::SHUFFLES, "Enemies", "Which enemy stands where");
    pub const ENEMY_KINDS: Place = list(
        group::SHUFFLES,
        "Enemy Kinds",
        "The kinds Shuffled enemies draw from, all on by default",
    );
    pub const COMFORT: Place = rows(
        group::ENHANCEMENTS,
        "Comfort",
        "Fewer stops, pop-ups and waits",
    );
    pub const TIME_SAVERS: Place = rows(
        group::ENHANCEMENTS,
        "Time Savers",
        "Shorter minigames, waits and collections",
    );
    pub const GAMEPLAY: Place = rows(
        group::ENHANCEMENTS,
        "Gameplay",
        "Changes to what Link can do",
    );
    pub const RESOURCE_DROPS: Place = rows(
        group::ENHANCEMENTS,
        "Resource Drops",
        "What pots, grass and the like drop, in any game",
    );
    pub const RESOURCE_POOL: Place = rows(
        group::ENHANCEMENTS,
        "Resource Pool",
        "The ammo and rupees a randomizer's checks hold",
    );
    pub const DIFFICULTY: Place = rows(
        group::ENHANCEMENTS,
        "Difficulty",
        "How hard fights are. 100% is vanilla",
    );
    pub const BOTH_AGES: Place = rows(group::LOGIC, "Both Ages", "Items either Link can use");
    pub const CUTSCENES: Place = rows(
        group::ENHANCEMENTS,
        "Cutscenes",
        "Skip the cutscenes that only play, all at once or by name",
    );
    pub const CUTSCENE_AREAS: Place = list(
        group::ENHANCEMENTS,
        "Cutscenes by Area",
        "Every cutscene in an area that only plays, changing nothing",
    );
    /// The grid, which draws on its own rather than as a section.
    pub const START: Place = rows(
        group::INVENTORY,
        "Starting Inventory",
        "What a new game starts with",
    );
    pub const LENS_OF_TRUTH: Place = rows(
        group::PRO,
        "Lens of Truth",
        "Places logic expects Link through without the Lens of Truth, all off by default",
    );
    pub const GORON_TUNIC: Place = rows(
        group::PRO,
        "Goron Tunic",
        "Hot places logic expects Link through on the heat timer, all off by default",
    );
    pub const ZORA_TUNIC: Place = rows(
        group::PRO,
        "Zora Tunic",
        "Underwater places logic expects Link through on the drowning timer, all off by default",
    );
    pub const TRICKS: Place = rows(
        group::PRO,
        "Tricks",
        "What logic expects Link to manage without, all off by default",
    );

    /// Every section, in the order the app shows them.
    pub const ALL: [Place; 29] = [
        LOGIC,
        WIN_CONDITION,
        NPC_SOULS,
        ENEMY_SOULS,
        AREA_ACCESS,
        ENTRANCES,
        BOTH_AGES,
        CHECKS,
        ECONOMY,
        BREAKABLES,
        ITEM_POOL,
        DUNGEONS,
        DREAM_WORLD,
        HINTS,
        ENEMIES,
        ENEMY_KINDS,
        COMFORT,
        TIME_SAVERS,
        GAMEPLAY,
        RESOURCE_DROPS,
        RESOURCE_POOL,
        DIFFICULTY,
        CUTSCENES,
        CUTSCENE_AREAS,
        START,
        LENS_OF_TRUTH,
        GORON_TUNIC,
        ZORA_TUNIC,
        TRICKS,
    ];
}
