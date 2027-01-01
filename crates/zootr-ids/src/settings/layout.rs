//! Where each setting shows: the app's panels and their sections.

use super::{Setting, schema};

/// Every panel, in the order the app lists them.
pub const GROUPS: [&str; 10] = [
    schema::LOGIC_GROUP,
    schema::ACCESS_GROUP,
    schema::SHUFFLES_GROUP,
    schema::POOL_GROUP,
    schema::SHOPS_GROUP,
    schema::HINTS_GROUP,
    schema::ENEMIES_GROUP,
    schema::ENHANCEMENTS_GROUP,
    schema::INVENTORY_GROUP,
    schema::PRO_GROUP,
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
    /// Change how any game plays, or what Link starts with.
    /// Randomize leaves these alone.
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

/// Every section, in the order the app shows them. Each is owned by the
/// schema module that defines its settings.
pub mod place {
    use crate::settings::schema;

    use super::{Place, Role};

    pub const fn rows(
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

    pub const fn list(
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

    /// Every section, in the order the app shows them.
    pub const ALL: [Place; 39] = [
        schema::LOGIC_PLACE,
        schema::WIN_CONDITION_PLACE,
        schema::BOTH_AGES_PLACE,
        schema::AREA_PLACE,
        schema::ENTRANCES_PLACE,
        schema::EXTRAS_PLACE,
        schema::WORLD_PLACE,
        schema::PEOPLE_PLACE,
        schema::DOGS_PLACE,
        schema::BREAKABLES_PLACE,
        schema::ENEMY_DROPS_PLACE,
        schema::DUNGEONS_PLACE,
        schema::DREAM_WORLD_PLACE,
        schema::POOL_PLACE,
        schema::ABILITIES_PLACE,
        schema::BOSS_SOULS_PLACE,
        schema::NPC_SOULS_PLACE,
        schema::ENEMY_SOULS_PLACE,
        schema::DOG_SOULS_PLACE,
        schema::RESOURCE_POOL_PLACE,
        schema::SHOPS_PLACE,
        schema::SCRUBS_PLACE,
        schema::MERCHANTS_PLACE,
        schema::GREAT_FAIRIES_PLACE,
        schema::GOSSIP_STONES_PLACE,
        schema::REWARD_HINTS_PLACE,
        schema::ITEM_HINTS_PLACE,
        schema::ENEMIES_PLACE,
        schema::ENEMY_KINDS_PLACE,
        schema::DIFFICULTY_PLACE,
        schema::COMFORT_PLACE,
        schema::TIME_SAVERS_PLACE,
        schema::GAMEPLAY_PLACE,
        schema::RESOURCE_DROPS_PLACE,
        schema::START_PLACE,
        schema::LENS_OF_TRUTH_PLACE,
        schema::GORON_TUNIC_PLACE,
        schema::ZORA_TUNIC_PLACE,
        schema::TRICKS_PLACE,
    ];
}

/// The rows of the sections that mix presets and settings, or settings
/// from far apart in [`super::schema`], in the order they show.
pub(super) const ORDER: [Setting; 29] = [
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
    Setting::MixedEntrancePools,
    Setting::DecoupledEntrances,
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
        assert_eq!(at(Setting::ChestSize), is(schema::COMFORT_PLACE));
        for id in favorites::COMFORTS {
            assert_eq!(at(id), is(schema::COMFORT_PLACE), "{id}");
        }
        assert_eq!(at(Setting::StartInventory), is(schema::START_PLACE));
        assert_eq!(at(Setting::BunnyHoodSpeed), is(schema::GAMEPLAY_PLACE));
        assert_eq!(at(Setting::BlueFireArrows), is(schema::GAMEPLAY_PLACE));
        assert_eq!(at(Setting::SkipCutscenes), is(schema::COMFORT_PLACE));
        assert_eq!(at(Setting::TrickDeku3fNoRange), is(schema::TRICKS_PLACE));
        assert_eq!(at(Setting::TrickReverseMirageDesert), is(schema::TRICKS_PLACE));
        assert_eq!(at(Setting::TrickLakeBeanHover), is(schema::TRICKS_PLACE));
        assert_eq!(at(Setting::TrickDekuWaterRoom), is(schema::TRICKS_PLACE));
        assert_eq!(at(Setting::TrickDekuBasementDinsFire), is(schema::TRICKS_PLACE));
        assert_eq!(at(Setting::TrickDcTorchesBow), is(schema::TRICKS_PLACE));
        assert_eq!(at(Setting::TrickDcBabyDodongoWall), is(schema::TRICKS_PLACE));
        // Logic, Access, Shuffles, Item Pool, Shops and Hints, row by row.
        let rows = |p: Place| {
            (schema().iter())
                .filter(|d| (d.group, d.section) == is(p))
                .map(|d| d.id)
                .collect::<Vec<_>>()
        };
        // Both Ages, the souls and the enemies' drops: every toggle off.
        let toggles = [
            schema::BOTH_AGES_PLACE,
            schema::BOSS_SOULS_PLACE,
            schema::NPC_SOULS_PLACE,
            schema::ENEMY_SOULS_PLACE,
            schema::DOG_SOULS_PLACE,
            schema::ENEMY_DROPS_PLACE,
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
            rows(schema::LOGIC_PLACE),
            [
                Setting::Logic,
                Setting::StartingAge,
                Setting::RedeadsNeedSunsSong,
                Setting::ChildStoryNeeds,
                Setting::AdultStoryNeeds
            ]
        );
        assert_eq!(
            rows(schema::WIN_CONDITION_PLACE),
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
        assert_eq!(rows(schema::AREA_PLACE), ORDER[..17]);
        assert_eq!(
            rows(schema::DUNGEONS_PLACE),
            [
                Setting::DungeonRewards,
                Setting::MapsCompasses,
                Setting::BossHearts,
                Setting::Keys,
                Setting::KeyRings,
                Setting::SpareSmallKeys,
                Setting::BossKeys,
                Setting::FortressKeys,
                Setting::SilverRupees
            ]
        );
        assert_eq!(
            rows(schema::ENTRANCES_PLACE),
            [
                Setting::ShuffleDungeonEntrances,
                Setting::ShuffleOverworldEntrances,
                Setting::ShuffleBossEntrances,
                Setting::ShuffleInteriorEntrances,
                Setting::ShuffleGrottoEntrances,
                Setting::ShuffleSpawns,
                Setting::ShuffleWarpSongs,
                Setting::ShuffleOwlDrops
            ]
        );
        assert_eq!(
            rows(schema::EXTRAS_PLACE),
            [
                Setting::LockOverworldDoors,
                Setting::MixedEntrancePools,
                Setting::DecoupledEntrances
            ]
        );
        assert_eq!(
            rows(schema::WORLD_PLACE),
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
            rows(schema::PEOPLE_PLACE),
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
        assert_eq!(
            rows(schema::DOGS_PLACE),
            [Setting::Dogs, Setting::DogsInDungeons]
        );
        assert_eq!(
            rows(schema::BREAKABLES_PLACE),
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
            rows(schema::ENEMY_DROPS_PLACE),
            [
                Setting::EnemyDropsSmall,
                Setting::EnemyDropsTough,
                Setting::EnemyDropsMiniBosses
            ]
        );
        assert_eq!(
            rows(schema::DREAM_WORLD_PLACE),
            [Setting::BossRushChests, Setting::DreamBreakables]
        );
        assert_eq!(
            rows(schema::POOL_PLACE),
            [
                Setting::ProgressiveItems,
                Setting::Bombchus,
                Setting::ShuffleMasks,
                Setting::IceTraps,
                Setting::IceTrapNames
            ]
        );
        assert_eq!(
            rows(schema::ABILITIES_PLACE),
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
            rows(schema::BOSS_SOULS_PLACE),
            [Setting::ShuffleBossSouls, Setting::ShuffleGanonsSoul]
        );
        assert_eq!(rows(schema::NPC_SOULS_PLACE), crate::npcs::SETTINGS);
        assert_eq!(rows(schema::ENEMY_SOULS_PLACE), crate::foes::SETTINGS);
        assert_eq!(rows(schema::DOG_SOULS_PLACE), [Setting::DogSouls]);
        // Each seller's prices sit under the rows they wait on.
        let sold = |before: &[Setting], seller: Seller, after: &[Setting]| {
            [before, &Part::ALL.map(|p| seller.id(p)), after].concat()
        };
        assert_eq!(
            rows(schema::SHOPS_PLACE),
            sold(
                &[Setting::Shopsanity, Setting::ShopSlots],
                Seller::Shop,
                &[Setting::GateShopShields]
            )
        );
        assert_eq!(
            rows(schema::SCRUBS_PLACE),
            sold(&[Setting::Scrubs], Seller::Scrub, &[])
        );
        assert_eq!(
            rows(schema::MERCHANTS_PLACE),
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
        assert_eq!(rows(schema::GREAT_FAIRIES_PLACE), sold(&[], Seller::Fairy, &[]));
        assert_eq!(
            rows(schema::GOSSIP_STONES_PLACE),
            [
                Setting::Hints,
                Setting::HintDistribution,
                Setting::HintClarity,
                Setting::BarrenHints,
                Setting::EntranceHints
            ]
        );
        assert_eq!(
            rows(schema::REWARD_HINTS_PLACE),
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
            rows(schema::ITEM_HINTS_PLACE),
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
        assert_eq!(at(Setting::FastFishing), is(schema::TIME_SAVERS_PLACE));
        assert_eq!(at(Setting::DampeFirstDig), is(schema::TIME_SAVERS_PLACE));
        assert_eq!(at(Setting::AnjuCuccoCount), is(schema::TIME_SAVERS_PLACE));
        assert_eq!(at(Setting::BowlingAllPrizes), is(schema::TIME_SAVERS_PLACE));
        assert_eq!(at(Setting::MemoryGameOneRound), is(schema::TIME_SAVERS_PLACE));
        assert_eq!(at(Setting::FastTheater), is(schema::TIME_SAVERS_PLACE));
        assert_eq!(at(Setting::FastSongs), is(schema::TIME_SAVERS_PLACE));
        assert_eq!(at(Setting::FishingAnySize), is(schema::TIME_SAVERS_PLACE));
        assert_eq!(at(Setting::BigPoeCount), is(schema::TIME_SAVERS_PLACE));
        assert_eq!(at(Setting::ChestGameSureWin), is(schema::TIME_SAVERS_PLACE));
        assert_eq!(at(Setting::TalonOneCucco), is(schema::TIME_SAVERS_PLACE));
        assert_eq!(at(Setting::SkipEponaRace), is(schema::TIME_SAVERS_PLACE));
        assert_eq!(at(Setting::BiggoronNoClock), is(schema::TIME_SAVERS_PLACE));
        assert_eq!(at(Setting::OwlAlwaysFlies), is(schema::TIME_SAVERS_PLACE));
        for id in rows(schema::TIME_SAVERS_PLACE) {
            let d = def(id);
            let off = match d.kind {
                Kind::Number { default, max, .. } => default == max,
                ref kind => matches!(kind, Kind::Toggle { default: false }),
            };
            assert!(off, "{id}");
        }
        // Pro: every trick off, so default logic stays strict.
        for section in place::ALL.iter().filter(|p| p.group == schema::PRO_GROUP) {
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
                "Extras",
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
