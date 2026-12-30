//! Where each setting shows: the app's panels and their sections.

use super::Setting;

/// The settings panels, by name.
pub mod group {
    /// How items are placed, what beating the game takes and what either
    /// Link can use.
    pub const LOGIC: &str = "Logic";
    /// What stands open from the start and where doors lead.
    pub const ACCESS: &str = "Access";
    /// Which places, people and things become checks, and what dungeons
    /// give.
    pub const SHUFFLES: &str = "Shuffles";
    /// What the pool holds, and what Link does or carries only once he
    /// finds it.
    pub const POOL: &str = "Item Pool";
    /// What each seller's checks are and ask.
    pub const SHOPS: &str = "Shops";
    /// Who tells Link where things are.
    pub const HINTS: &str = "Hints";
    /// Who stands where, and how hard they fight.
    pub const ENEMIES: &str = "Enemies";
    /// Changes to how Link plays and what plays out: nothing shuffled,
    /// nothing opened.
    pub const ENHANCEMENTS: &str = "Enhancements";
    /// What a new save starts holding or having done.
    pub const INVENTORY: &str = "Inventory";
    /// Tricks a seasoned player does that logic leaves out by default.
    pub const PRO: &str = "Pro";
}

/// Every panel, in the order the app lists them.
pub const GROUPS: [&str; 10] = [
    group::LOGIC,
    group::ACCESS,
    group::SHUFFLES,
    group::POOL,
    group::SHOPS,
    group::HINTS,
    group::ENEMIES,
    group::ENHANCEMENTS,
    group::INVENTORY,
    group::PRO,
];

/// What a section's settings do to a game. The panel says nothing of it: a
/// section can move to another and still do the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Say what is shuffled, and how. Every shuffle on turns these on.
    Shuffles,
    /// Change what a seed asks of Link, or where he can go.
    Rules,
    /// Change what Link can do, which logic follows, in any game.
    Abilities,
    /// Change how any game plays, or what Link starts with. Randomize
    /// leaves these alone.
    Extras,
}

impl Role {
    /// Whether one off its default makes the game a randomizer: see
    /// [`super::randomized`].
    pub const fn randomizes(self) -> bool {
        matches!(self, Self::Shuffles | Self::Rules)
    }

    /// Whether the app's Randomize rolls them.
    pub const fn rolled(self) -> bool {
        !matches!(self, Self::Extras)
    }
}

/// Where a setting shows: its panel, and the section of that panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub group: &'static str,
    pub section: &'static str,
    /// A line under the section's title.
    pub about: &'static str,
    /// The section's toggles show as one checklist, not a row each.
    pub list: bool,
    pub role: Role,
}

/// Every section, by panel.
pub mod place {
    use super::Role::{Abilities, Extras, Rules, Shuffles};
    use super::{Place, Role, group};

    const fn rows(
        role: Role,
        group: &'static str,
        section: &'static str,
        about: &'static str,
    ) -> Place {
        Place {
            group,
            section,
            about,
            list: false,
            role,
        }
    }

    const fn list(
        role: Role,
        group: &'static str,
        section: &'static str,
        about: &'static str,
    ) -> Place {
        Place {
            group,
            section,
            about,
            list: true,
            role,
        }
    }

    pub const LOGIC: Place = rows(
        Rules,
        group::LOGIC,
        "Logic",
        "How items are placed and where Link's story starts",
    );
    pub const WIN_CONDITION: Place = rows(
        Rules,
        group::LOGIC,
        "Win Condition",
        "What stands between Link and Ganondorf",
    );
    pub const BOTH_AGES: Place = rows(
        Abilities,
        group::LOGIC,
        "Both Ages",
        "Items either Link can use",
    );
    pub const AREA_ACCESS: Place = rows(
        Rules,
        group::ACCESS,
        "Area Access",
        "What stands open from the start, and at which age",
    );
    pub const ENTRANCES: Place = rows(
        Rules,
        group::ACCESS,
        "Entrances",
        "Where doors, warps and spawns lead",
    );
    pub const WORLD: Place = rows(
        Shuffles,
        group::SHUFFLES,
        "World",
        "Which places and things in the world give a check",
    );
    pub const PEOPLE: Place = rows(
        Shuffles,
        group::SHUFFLES,
        "People & Quests",
        "What people hand over, teach and pay that becomes a check",
    );
    pub const DOGS: Place = rows(
        Shuffles,
        group::SHUFFLES,
        "Dogs",
        "Where Richard and the Market's strays are",
    );
    pub const BREAKABLES: Place = rows(
        Shuffles,
        group::SHUFFLES,
        "Breakables",
        "Things Link breaks, cuts or bonks that give a check once",
    );
    pub const ENEMY_DROPS: Place = rows(
        Shuffles,
        group::SHUFFLES,
        "Enemy Drops",
        "Whose first defeat gives a check. A Triforce piece floats over an enemy that holds one until Link picks up what it dropped",
    );
    pub const DUNGEONS: Place = rows(
        Shuffles,
        group::SHUFFLES,
        "Dungeons",
        "What bosses and dungeons give, and where keys can land",
    );
    pub const DREAM_WORLD: Place = rows(
        Shuffles,
        group::SHUFFLES,
        "Dream World",
        "The Hall of Fallen Foes and its Boss Rush, a side area only the remake has",
    );
    pub const POOL: Place = rows(
        Shuffles,
        group::POOL,
        "Pool",
        "Items that join the pool or change how it gives them",
    );
    pub const ABILITIES: Place = rows(
        Shuffles,
        group::POOL,
        "Abilities & Bags",
        "What Link does or carries only once he finds it",
    );
    pub const BOSS_SOULS: Place = rows(
        Rules,
        group::POOL,
        "Boss Souls",
        "Whose souls are in the pool. A boss isn't there to fight until Link holds its soul",
    );
    pub const NPC_SOULS: Place = rows(
        Rules,
        group::POOL,
        "NPC Souls",
        "Whose souls are in the pool. A person is a grey stone statue until Link holds theirs: no talk, no trade, no gift",
    );
    pub const ENEMY_SOULS: Place = rows(
        Rules,
        group::POOL,
        "Enemy Souls",
        "Whose souls are in the pool. Until Link holds its soul, an enemy is a grey stone statue, or not there at all. Whatever waits on beating it waits for the soul",
    );
    pub const DOG_SOULS: Place = rows(
        Rules,
        group::POOL,
        "Dog Souls",
        "Whether the 12 dogs' souls are in the pool. Until Link holds its soul, a dog is a grey stone statue where it would stand",
    );
    pub const RESOURCE_POOL: Place = rows(
        Extras,
        group::POOL,
        "Resource Pool",
        "The ammo and rupees a randomizer's checks hold",
    );
    pub const SHOPS: Place = rows(
        Shuffles,
        group::SHOPS,
        "Shops",
        "What the eight shops sell and ask",
    );
    pub const SCRUBS: Place = rows(
        Shuffles,
        group::SHOPS,
        "Scrubs",
        "What Business Scrubs sell and ask",
    );
    pub const MERCHANTS: Place = rows(
        Shuffles,
        group::SHOPS,
        "Merchants",
        "What people who sell one thing sell and ask",
    );
    pub const GREAT_FAIRIES: Place = rows(
        Shuffles,
        group::SHOPS,
        "Great Fairies",
        "What the Great Fairies ask",
    );
    pub const GOSSIP_STONES: Place = rows(
        Shuffles,
        group::HINTS,
        "Gossip Stones",
        "What gossip stones tell Link",
    );
    pub const REWARD_HINTS: Place = rows(
        Shuffles,
        group::HINTS,
        "Reward Hints",
        "Who says what a reward is before Link earns it",
    );
    pub const ITEM_HINTS: Place = rows(
        Shuffles,
        group::HINTS,
        "Item Hints",
        "Who says where an item is",
    );
    pub const ENEMIES: Place = rows(
        Shuffles,
        group::ENEMIES,
        "Enemies",
        "Which enemy stands where",
    );
    pub const ENEMY_KINDS: Place = list(
        Shuffles,
        group::ENEMIES,
        "Enemy Kinds",
        "The kinds Shuffled enemies draw from, all on by default",
    );
    pub const DIFFICULTY: Place = rows(
        Extras,
        group::ENEMIES,
        "Difficulty",
        "How hard fights are. 100% is vanilla",
    );
    pub const COMFORT: Place = rows(
        Extras,
        group::ENHANCEMENTS,
        "Comfort",
        "Fewer stops, pop-ups and waits",
    );
    pub const TIME_SAVERS: Place = rows(
        Extras,
        group::ENHANCEMENTS,
        "Time Savers",
        "Shorter minigames, waits and collections",
    );
    pub const GAMEPLAY: Place = rows(
        Extras,
        group::ENHANCEMENTS,
        "Gameplay",
        "Changes to what Link can do",
    );
    pub const RESOURCE_DROPS: Place = rows(
        Extras,
        group::ENHANCEMENTS,
        "Resource Drops",
        "What pots, grass and the like drop, in any game",
    );
    /// The grid, which draws on its own rather than as a section.
    pub const START: Place = rows(
        Extras,
        group::INVENTORY,
        "Starting Inventory",
        "What a new game starts with",
    );
    pub const LENS_OF_TRUTH: Place = rows(
        Extras,
        group::PRO,
        "Lens of Truth",
        "Places logic expects Link through without the Lens of Truth, all off by default",
    );
    pub const GORON_TUNIC: Place = rows(
        Extras,
        group::PRO,
        "Goron Tunic",
        "Hot places logic expects Link through on the heat timer, all off by default",
    );
    pub const ZORA_TUNIC: Place = rows(
        Extras,
        group::PRO,
        "Zora Tunic",
        "Underwater places logic expects Link through on the drowning timer, all off by default",
    );
    pub const TRICKS: Place = rows(
        Extras,
        group::PRO,
        "Tricks",
        "What logic expects Link to manage without, all off by default",
    );

    /// Every section, in the order the app shows them.
    pub const ALL: [Place; 38] = [
        LOGIC,
        WIN_CONDITION,
        BOTH_AGES,
        AREA_ACCESS,
        ENTRANCES,
        WORLD,
        PEOPLE,
        DOGS,
        BREAKABLES,
        ENEMY_DROPS,
        DUNGEONS,
        DREAM_WORLD,
        POOL,
        ABILITIES,
        BOSS_SOULS,
        NPC_SOULS,
        ENEMY_SOULS,
        DOG_SOULS,
        RESOURCE_POOL,
        SHOPS,
        SCRUBS,
        MERCHANTS,
        GREAT_FAIRIES,
        GOSSIP_STONES,
        REWARD_HINTS,
        ITEM_HINTS,
        ENEMIES,
        ENEMY_KINDS,
        DIFFICULTY,
        COMFORT,
        TIME_SAVERS,
        GAMEPLAY,
        RESOURCE_DROPS,
        START,
        LENS_OF_TRUTH,
        GORON_TUNIC,
        ZORA_TUNIC,
        TRICKS,
    ];
}

/// The rows of the sections that mix presets and settings, or settings
/// from far apart in [`super::schema`], in the order they show.
pub(super) const ORDER: [Setting; 27] = [
    Setting::OpenForest,
    Setting::OpenForestAdult,
    Setting::MetZelda,
    Setting::KakarikoGate,
    Setting::KakarikoGateLetter,
    Setting::KingZoraMoved,
    Setting::JabuOpen,
    Setting::RutoInJabu,
    Setting::AdultJabuJabu,
    Setting::OpenWaterfall,
    Setting::AdultDekuTree,
    Setting::LakeRefilled,
    Setting::ZorasDomainThawed,
    Setting::EarlyFireArrows,
    Setting::DoorOfTime,
    Setting::GerudoFortress,
    Setting::DungeonShortcuts,
    Setting::DungeonRewards,
    Setting::MapsCompasses,
    Setting::BossHearts,
    Setting::Keys,
    Setting::KeyRings,
    Setting::SpareSmallKeys,
    Setting::BossKeys,
    Setting::FortressKeys,
    Setting::LockOverworldDoors,
    Setting::SilverRupees,
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prices::{Part, Seller};
    use crate::settings::tricks::{self, TrickAt};
    use crate::settings::{Kind, def, favorites, schema};

    #[test]
    fn the_schema_lists_each_panel_once_in_panel_order() {
        let mut groups: Vec<&str> = schema().iter().map(|d| d.group).collect();
        groups.dedup();
        assert_eq!(groups, GROUPS);
    }

    #[test]
    fn every_section_is_on_a_panel_and_each_setting_in_a_section() {
        assert!(place::ALL.iter().all(|p| GROUPS.contains(&p.group)));
        for d in schema() {
            let shown = (d.group, d.section, d.section_about, d.list);
            let is = |p: &Place| (p.group, p.section, p.about, p.list) == shown;
            assert!(place::ALL.iter().any(is), "{}", d.id);
            // A checklist holds only toggles.
            assert!(!d.list || matches!(d.kind, Kind::Toggle { .. }), "{}", d.id);
        }
    }

    #[test]
    fn each_setting_sits_in_its_section() {
        let at = |id: Setting| {
            let d = def(id);
            (d.group, d.section)
        };
        let is = |p: Place| (p.group, p.section);
        assert_eq!(at(Setting::ChestSize), is(place::COMFORT));
        for id in favorites::COMFORTS {
            assert_eq!(at(id), is(place::COMFORT), "{id}");
        }
        assert_eq!(at(Setting::StartInventory), is(place::START));
        assert_eq!(at(Setting::BunnyHoodSpeed), is(place::GAMEPLAY));
        assert_eq!(at(Setting::BlueFireArrows), is(place::GAMEPLAY));
        assert_eq!(at(Setting::SkipCutscenes), is(place::COMFORT));
        assert_eq!(at(Setting::TrickDeku3fNoRange), is(place::TRICKS));
        assert_eq!(at(Setting::TrickReverseMirageDesert), is(place::TRICKS));
        assert_eq!(at(Setting::TrickLakeBeanHover), is(place::TRICKS));
        assert_eq!(at(Setting::TrickDekuWaterRoom), is(place::TRICKS));
        assert_eq!(at(Setting::TrickDekuBasementDinsFire), is(place::TRICKS));
        assert_eq!(at(Setting::TrickDcTorchesBow), is(place::TRICKS));
        assert_eq!(at(Setting::TrickDcBabyDodongoWall), is(place::TRICKS));
        // Logic, Access, Shuffles, Item Pool, Shops and Hints, row by row.
        let rows = |p: Place| {
            (schema().iter())
                .filter(|d| (d.group, d.section) == is(p))
                .map(|d| d.id)
                .collect::<Vec<_>>()
        };
        // Both Ages, the souls and the enemies' drops: every toggle off.
        let toggles = [
            place::BOTH_AGES,
            place::BOSS_SOULS,
            place::NPC_SOULS,
            place::ENEMY_SOULS,
            place::DOG_SOULS,
            place::ENEMY_DROPS,
        ]
        .map(rows)
        .concat();
        for d in schema().iter().filter(|d| toggles.contains(&d.id)) {
            assert!(
                matches!(d.kind, Kind::Toggle { default: false }),
                "{}",
                d.id
            );
        }
        assert_eq!(
            rows(place::LOGIC),
            [
                Setting::Logic,
                Setting::StartingAge,
                Setting::RedeadsNeedSunsSong,
                Setting::ChildStoryNeeds,
                Setting::AdultStoryNeeds
            ]
        );
        assert_eq!(
            rows(place::WIN_CONDITION),
            [
                Setting::WinCondition,
                Setting::TriforcePieces,
                Setting::TriforcePiecesNeeded,
                Setting::RainbowBridge,
                Setting::BridgeGoal,
                Setting::GanonsTrials,
                Setting::GanonsTrialsCount,
                Setting::TrialsNeedMedallions,
                Setting::GanonsBossKey,
                Setting::GanonsBossKeyGoal
            ]
        );
        assert_eq!(rows(place::AREA_ACCESS), ORDER[..17]);
        assert_eq!(rows(place::DUNGEONS), ORDER[17..]);
        assert_eq!(
            rows(place::ENTRANCES),
            [
                Setting::ShuffleDungeonEntrances,
                Setting::ShuffleOverworldEntrances,
                Setting::ShuffleBossEntrances,
                Setting::ShuffleInteriorEntrances,
                Setting::ShuffleGrottoEntrances,
                Setting::ShuffleSpawns,
                Setting::ShuffleWarpSongs,
                Setting::ShuffleOwlDrops,
                Setting::MixedEntrancePools,
                Setting::DecoupledEntrances
            ]
        );
        assert_eq!(
            rows(place::WORLD),
            [
                Setting::Chests,
                Setting::Freestanding,
                Setting::LooseItems,
                Setting::ButterflyFairies,
                Setting::Fairies,
                Setting::Cows,
                Setting::Signs,
                Setting::Fishsanity,
                Setting::MasterSwordShuffle,
                Setting::GoldSkulltulas,
                Setting::MergeAges
            ]
        );
        assert_eq!(
            rows(place::PEOPLE),
            [
                Setting::NpcGifts,
                Setting::TenTokenReward,
                Setting::TwentyTokenReward,
                Setting::ThirtyTokenReward,
                Setting::FortyTokenReward,
                Setting::FiftyTokenReward,
                Setting::HundredTokenReward,
                Setting::Songs,
                Setting::Frogs,
                Setting::TradeChain,
                Setting::RunningRace,
                Setting::Beggar,
                Setting::FishermansHat
            ]
        );
        assert_eq!(rows(place::DOGS), [Setting::Dogs, Setting::DogsInDungeons]);
        assert_eq!(
            rows(place::BREAKABLES),
            [
                Setting::Pots,
                Setting::Crates,
                Setting::Rocks,
                Setting::Grass,
                Setting::Bushes,
                Setting::Trees,
                Setting::Hives
            ]
        );
        assert_eq!(
            rows(place::ENEMY_DROPS),
            [
                Setting::EnemyDropsSmall,
                Setting::EnemyDropsTough,
                Setting::EnemyDropsMiniBosses
            ]
        );
        assert_eq!(
            rows(place::DREAM_WORLD),
            [Setting::BossRushChests, Setting::DreamBreakables]
        );
        assert_eq!(
            rows(place::POOL),
            [
                Setting::ProgressiveItems,
                Setting::Bombchus,
                Setting::ShuffleMasks,
                Setting::IceTraps,
                Setting::IceTrapNames
            ]
        );
        assert_eq!(
            rows(place::ABILITIES),
            [
                Setting::ShuffleNutBag,
                Setting::ShuffleStickBag,
                Setting::ShuffleKokiriWallet,
                Setting::FullWallets,
                Setting::ShuffleLift,
                Setting::ShuffleSwim,
                Setting::ShuffleJump,
                Setting::ShuffleMagicMeter
            ]
        );
        assert_eq!(
            rows(place::BOSS_SOULS),
            [Setting::ShuffleBossSouls, Setting::ShuffleGanonsSoul]
        );
        assert_eq!(rows(place::NPC_SOULS), crate::npcs::SETTINGS);
        assert_eq!(rows(place::ENEMY_SOULS), crate::foes::SETTINGS);
        assert_eq!(rows(place::DOG_SOULS), [Setting::DogSouls]);
        // Each seller's prices sit under the rows they wait on.
        let sold = |before: &[Setting], seller: Seller, after: &[Setting]| {
            [before, &Part::ALL.map(|p| seller.id(p)), after].concat()
        };
        assert_eq!(
            rows(place::SHOPS),
            sold(
                &[Setting::Shopsanity, Setting::ShopSlots],
                Seller::Shop,
                &[Setting::GateShopShields]
            )
        );
        assert_eq!(
            rows(place::SCRUBS),
            sold(&[Setting::Scrubs], Seller::Scrub, &[])
        );
        assert_eq!(
            rows(place::MERCHANTS),
            sold(
                &[
                    Setting::Merchants,
                    Setting::EarlyGranny,
                    Setting::Beans,
                    Setting::PlantBeans
                ],
                Seller::Merchant,
                &[]
            )
        );
        assert_eq!(rows(place::GREAT_FAIRIES), sold(&[], Seller::Fairy, &[]));
        assert_eq!(
            rows(place::GOSSIP_STONES),
            [
                Setting::Hints,
                Setting::HintDistribution,
                Setting::HintClarity,
                Setting::BarrenHints,
                Setting::EntranceHints
            ]
        );
        assert_eq!(
            rows(place::REWARD_HINTS),
            [
                Setting::TenTokenHint,
                Setting::TwentyTokenHint,
                Setting::ThirtyTokenHint,
                Setting::FortyTokenHint,
                Setting::FiftyTokenHint,
                Setting::HundredTokenHint,
                Setting::MaskShopHint
            ]
        );
        assert_eq!(
            rows(place::ITEM_HINTS),
            [
                Setting::DampesDiary,
                Setting::AltarHint,
                Setting::SheikLightArrowsHint,
                Setting::OcarinaOfTimeHint,
                Setting::MidoHint,
                Setting::BiggoronHint,
                Setting::StoneBirdHint,
                Setting::BossDoorHints
            ]
        );
        // Time Savers: Fast Fishing, then each minigame's, all off.
        assert_eq!(at(Setting::FastFishing), is(place::TIME_SAVERS));
        assert_eq!(at(Setting::DampeFirstDig), is(place::TIME_SAVERS));
        assert_eq!(at(Setting::AnjuCuccoCount), is(place::TIME_SAVERS));
        assert_eq!(at(Setting::BowlingAllPrizes), is(place::TIME_SAVERS));
        assert_eq!(at(Setting::MemoryGameOneRound), is(place::TIME_SAVERS));
        assert_eq!(at(Setting::FastTheater), is(place::TIME_SAVERS));
        assert_eq!(at(Setting::FastSongs), is(place::TIME_SAVERS));
        assert_eq!(at(Setting::FishingAnySize), is(place::TIME_SAVERS));
        assert_eq!(at(Setting::BigPoeCount), is(place::TIME_SAVERS));
        assert_eq!(at(Setting::ChestGameSureWin), is(place::TIME_SAVERS));
        assert_eq!(at(Setting::TalonOneCucco), is(place::TIME_SAVERS));
        assert_eq!(at(Setting::SkipEponaRace), is(place::TIME_SAVERS));
        assert_eq!(at(Setting::BiggoronNoClock), is(place::TIME_SAVERS));
        assert_eq!(at(Setting::OwlAlwaysFlies), is(place::TIME_SAVERS));
        for id in rows(place::TIME_SAVERS) {
            let d = def(id);
            let off = match d.kind {
                Kind::Number { default, max, .. } => default == max,
                ref kind => matches!(kind, Kind::Toggle { default: false }),
            };
            assert!(off, "{id}");
        }
        // Pro: every trick off, so default logic stays strict.
        for section in place::ALL.iter().filter(|p| p.group == group::PRO) {
            assert!(section.about.ends_with("all off by default"));
            let listed = rows(*section);
            assert!(!listed.is_empty(), "{}", section.section);
            for id in listed {
                let d = def(id);
                assert!(matches!(d.kind, Kind::Toggle { default: false }), "{id}");
            }
        }
        // An item's own toggle leads its section, then its places.
        for item in tricks::ITEMS {
            let places = item.places().map(TrickAt::setting);
            let listed: Vec<_> = [item.everywhere].into_iter().chain(places).collect();
            assert_eq!(rows(item.section), listed);
        }
    }

    /// What each section's settings answer, so that moving one to another
    /// panel or section can't change it unseen.
    #[test]
    fn each_setting_answers_as_its_section_does_but_two() {
        let answers = |role: Role| {
            place::ALL
                .into_iter()
                .filter(move |p| p.role == role)
                .map(|p| p.section)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            answers(Role::Rules),
            [
                "Logic",
                "Win Condition",
                "Area Access",
                "Entrances",
                "Boss Souls",
                "NPC Souls",
                "Enemy Souls",
                "Dog Souls"
            ]
        );
        assert_eq!(answers(Role::Abilities), ["Both Ages"]);
        assert_eq!(
            answers(Role::Extras),
            [
                "Resource Pool",
                "Difficulty",
                "Comfort",
                "Time Savers",
                "Gameplay",
                "Resource Drops",
                "Starting Inventory",
                "Lens of Truth",
                "Goron Tunic",
                "Zora Tunic",
                "Tricks"
            ]
        );
        let differ: Vec<Setting> = (schema().iter())
            .filter(|d| {
                let is = |p: &Place| (p.group, p.section) == (d.group, d.section);
                let role = place::ALL.into_iter().find(is).unwrap().role;
                (d.randomizes, d.rolled, d.shuffles)
                    != (role.randomizes(), role.rolled(), role == Role::Shuffles)
            })
            .map(|d| d.id)
            .collect();
        // Each deals a check from a section that doesn't.
        assert_eq!(differ, [Setting::DungeonShortcuts, Setting::LinksPocket]);
    }
}
