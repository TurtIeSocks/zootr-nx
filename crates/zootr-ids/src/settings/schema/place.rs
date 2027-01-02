//! Where a setting shows: its panel, and the section of that panel. Each
//! panel's sections are the ones its own module says, in the order it says
//! them.

use std::sync::LazyLock;

use super::{access, enemies, enhancements, hints, inventory, logic, pool, pro, shops, shuffles};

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
    /// [`super::super::randomized`].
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

/// A section whose settings show as a row each.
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

/// A section whose toggles show as one checklist.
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

/// Every panel, in the order the app lists them.
pub const GROUPS: [&str; 10] = [
    logic::LOGIC_GROUP,
    access::ACCESS_GROUP,
    shuffles::SHUFFLES_GROUP,
    pool::POOL_GROUP,
    shops::SHOPS_GROUP,
    hints::HINTS_GROUP,
    enemies::ENEMIES_GROUP,
    enhancements::ENHANCEMENTS_GROUP,
    inventory::INVENTORY_GROUP,
    pro::PRO_GROUP,
];

static ALL: LazyLock<Vec<Place>> = LazyLock::new(|| {
    [
        &logic::SECTIONS[..],
        &access::SECTIONS[..],
        &shuffles::SECTIONS[..],
        &pool::SECTIONS[..],
        &shops::SECTIONS[..],
        &hints::SECTIONS[..],
        &enemies::SECTIONS[..],
        &enhancements::SECTIONS[..],
        &inventory::SECTIONS[..],
        &pro::SECTIONS[..],
    ]
    .concat()
});

/// Every section, in the order the app shows them.
pub fn all() -> &'static [Place] {
    &ALL
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prices::{Part, Seller};
    use crate::settings::schema::{
        access, enhancements, hints, inventory, logic, pool, pro, shops, shuffles,
    };
    use crate::settings::tricks::{self, TrickAt};
    use crate::settings::{Kind, Setting, def, favorites, schema};

    #[test]
    fn the_schema_lists_each_panel_once_in_panel_order() {
        let mut groups: Vec<&str> = schema().iter().map(|d| d.group).collect();
        groups.dedup();
        assert_eq!(groups, GROUPS);
    }

    #[test]
    fn every_section_is_on_a_panel_and_each_setting_in_a_section() {
        assert!(all().iter().all(|p| GROUPS.contains(&p.group)));
        for d in schema() {
            let shown = (d.group, d.section, d.section_about, d.list);
            let is = |p: &Place| (p.group, p.section, p.about, p.list) == shown;
            assert!(all().iter().any(is), "{}", d.id);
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
        assert_eq!(at(Setting::ChestSize), is(enhancements::COMFORT_PLACE));
        for id in favorites::COMFORTS {
            assert_eq!(at(id), is(enhancements::COMFORT_PLACE), "{id}");
        }
        assert_eq!(at(Setting::StartInventory), is(inventory::START_PLACE));
        assert_eq!(
            at(Setting::BunnyHoodSpeed),
            is(enhancements::GAMEPLAY_PLACE)
        );
        assert_eq!(
            at(Setting::BlueFireArrows),
            is(enhancements::GAMEPLAY_PLACE)
        );
        assert_eq!(at(Setting::SkipCutscenes), is(enhancements::COMFORT_PLACE));
        assert_eq!(at(Setting::TrickDeku3fNoRange), is(pro::TRICKS_PLACE));
        assert_eq!(at(Setting::TrickReverseMirageDesert), is(pro::TRICKS_PLACE));
        assert_eq!(at(Setting::TrickLakeBeanHover), is(pro::TRICKS_PLACE));
        assert_eq!(at(Setting::TrickDekuWaterRoom), is(pro::TRICKS_PLACE));
        assert_eq!(
            at(Setting::TrickDekuBasementDinsFire),
            is(pro::TRICKS_PLACE)
        );
        assert_eq!(at(Setting::TrickDcTorchesBow), is(pro::TRICKS_PLACE));
        assert_eq!(at(Setting::TrickDcBabyDodongoWall), is(pro::TRICKS_PLACE));
        // Logic, Access, Shuffles, Item Pool, Shops and Hints, row by row.
        let rows = |p: Place| {
            (schema().iter())
                .filter(|d| (d.group, d.section) == is(p))
                .map(|d| d.id)
                .collect::<Vec<_>>()
        };
        // Both Ages, the souls and the enemies' drops: every toggle off.
        let toggles = [
            logic::BOTH_AGES_PLACE,
            pool::BOSS_SOULS_PLACE,
            pool::NPC_SOULS_PLACE,
            pool::ENEMY_SOULS_PLACE,
            pool::DOG_SOULS_PLACE,
            shuffles::ENEMY_DROPS_PLACE,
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
            rows(logic::LOGIC_PLACE),
            [
                Setting::Logic,
                Setting::StartingAge,
                Setting::RedeadsNeedSunsSong,
                Setting::ChildStoryNeeds,
                Setting::AdultStoryNeeds
            ]
        );
        assert_eq!(
            rows(logic::WIN_CONDITION_PLACE),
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
        assert_eq!(
            rows(access::AREA_PLACE),
            [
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
            ]
        );
        assert_eq!(
            rows(shuffles::DUNGEONS_PLACE),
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
            rows(access::ENTRANCES_PLACE),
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
            rows(access::EXTRAS_PLACE),
            [
                Setting::LockOverworldDoors,
                Setting::MixedEntrancePools,
                Setting::DecoupledEntrances
            ]
        );
        assert_eq!(
            rows(shuffles::WORLD_PLACE),
            [
                Setting::Chests,
                Setting::Freestanding,
                Setting::LooseItems,
                Setting::ButterflyFairies,
                Setting::LooseFairies,
                Setting::FairyFountainFairies,
                Setting::GossipStoneFairies,
                Setting::BeanSproutFairies,
                Setting::SongSpotFairies,
                Setting::Cows,
                Setting::Signs,
                Setting::Fishsanity,
                Setting::MasterSwordShuffle,
                Setting::GoldSkulltulas,
                Setting::MergeAges
            ]
        );
        assert_eq!(
            rows(shuffles::PEOPLE_PLACE),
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
            rows(shuffles::DOGS_PLACE),
            [Setting::Dogs, Setting::DogsInDungeons]
        );
        assert_eq!(
            rows(shuffles::BREAKABLES_PLACE),
            [
                Setting::Pots,
                Setting::Crates,
                Setting::Rocks,
                Setting::SmashableWalls,
                Setting::Grass,
                Setting::TallGrass,
                Setting::FieldGrass,
                Setting::Bushes,
                Setting::Trees,
                Setting::Hives
            ]
        );
        assert_eq!(
            rows(shuffles::ENEMY_DROPS_PLACE),
            [
                Setting::EnemyDropsSmall,
                Setting::EnemyDropsTough,
                Setting::EnemyDropsMiniBosses
            ]
        );
        assert_eq!(
            rows(shuffles::DREAM_WORLD_PLACE),
            [Setting::BossRushChests, Setting::DreamBreakables]
        );
        assert_eq!(
            rows(pool::POOL_PLACE),
            [
                Setting::ProgressiveItems,
                Setting::Bombchus,
                Setting::ShuffleMasks,
                Setting::IceTraps,
                Setting::IceTrapNames
            ]
        );
        assert_eq!(
            rows(pool::ABILITIES_PLACE),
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
            rows(pool::BOSS_SOULS_PLACE),
            [Setting::ShuffleBossSouls, Setting::ShuffleGanonsSoul]
        );
        assert_eq!(rows(pool::NPC_SOULS_PLACE), crate::npcs::SETTINGS);
        assert_eq!(rows(pool::ENEMY_SOULS_PLACE), crate::foes::SETTINGS);
        assert_eq!(rows(pool::DOG_SOULS_PLACE), [Setting::DogSouls]);
        // Each seller's prices sit under the rows they wait on.
        let sold = |before: &[Setting], seller: Seller, after: &[Setting]| {
            [before, &Part::ALL.map(|p| seller.id(p)), after].concat()
        };
        assert_eq!(
            rows(shops::SHOPS_PLACE),
            sold(
                &[Setting::Shopsanity, Setting::ShopSlots],
                Seller::Shop,
                &[Setting::GateShopShields]
            )
        );
        assert_eq!(
            rows(shops::SCRUBS_PLACE),
            sold(&[Setting::Scrubs], Seller::Scrub, &[])
        );
        assert_eq!(
            rows(shops::MERCHANTS_PLACE),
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
        assert_eq!(
            rows(shops::GREAT_FAIRIES_PLACE),
            sold(&[], Seller::Fairy, &[])
        );
        assert_eq!(
            rows(hints::GOSSIP_STONES_PLACE),
            [
                Setting::Hints,
                Setting::HintDistribution,
                Setting::HintClarity,
                Setting::BarrenHints,
                Setting::EntranceHints
            ]
        );
        assert_eq!(
            rows(hints::REWARD_HINTS_PLACE),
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
            rows(hints::ITEM_HINTS_PLACE),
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
        assert_eq!(
            at(Setting::FastFishing),
            is(enhancements::TIME_SAVERS_PLACE)
        );
        assert_eq!(
            at(Setting::DampeFirstDig),
            is(enhancements::TIME_SAVERS_PLACE)
        );
        assert_eq!(
            at(Setting::AnjuCuccoCount),
            is(enhancements::TIME_SAVERS_PLACE)
        );
        assert_eq!(
            at(Setting::BowlingAllPrizes),
            is(enhancements::TIME_SAVERS_PLACE)
        );
        assert_eq!(
            at(Setting::MemoryGameOneRound),
            is(enhancements::TIME_SAVERS_PLACE)
        );
        assert_eq!(
            at(Setting::FastTheater),
            is(enhancements::TIME_SAVERS_PLACE)
        );
        assert_eq!(at(Setting::FastSongs), is(enhancements::TIME_SAVERS_PLACE));
        assert_eq!(
            at(Setting::FishingAnySize),
            is(enhancements::TIME_SAVERS_PLACE)
        );
        assert_eq!(
            at(Setting::BigPoeCount),
            is(enhancements::TIME_SAVERS_PLACE)
        );
        assert_eq!(
            at(Setting::ChestGameSureWin),
            is(enhancements::TIME_SAVERS_PLACE)
        );
        assert_eq!(
            at(Setting::TalonOneCucco),
            is(enhancements::TIME_SAVERS_PLACE)
        );
        assert_eq!(
            at(Setting::SkipEponaRace),
            is(enhancements::TIME_SAVERS_PLACE)
        );
        assert_eq!(
            at(Setting::BiggoronNoClock),
            is(enhancements::TIME_SAVERS_PLACE)
        );
        assert_eq!(
            at(Setting::OwlAlwaysFlies),
            is(enhancements::TIME_SAVERS_PLACE)
        );
        for id in rows(enhancements::TIME_SAVERS_PLACE) {
            let d = def(id);
            let off = match d.kind {
                Kind::Number { default, max, .. } => default == max,
                ref kind => matches!(kind, Kind::Toggle { default: false }),
            };
            assert!(off, "{id}");
        }
        // Pro: every trick off, so default logic stays strict.
        for section in all().iter().filter(|p| p.group == pro::PRO_GROUP) {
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
            all()
                .iter()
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
                "Tricks",
                "Explosives"
            ]
        );
        let differ: Vec<Setting> = (schema().iter())
            .filter(|d| {
                let is = |p: &Place| (p.group, p.section) == (d.group, d.section);
                let role = all().iter().copied().find(is).unwrap().role;
                (d.randomizes, d.rolled, d.shuffles)
                    != (role.randomizes(), role.rolled(), role == Role::Shuffles)
            })
            .map(|d| d.id)
            .collect();
        // Each deals a check from a section that doesn't.
        assert_eq!(
            differ,
            [
                Setting::DungeonShortcuts,
                Setting::LockOverworldDoors,
                Setting::LinksPocket
            ]
        );
    }
}
