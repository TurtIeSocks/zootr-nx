//! The people, enemies and dogs whose souls are shuffled: what stays out of
//! Link's reach with all else in his bags.

use std::collections::HashSet;

use oot_api::Check;
use zootr_edits::pool;
use zootr_game::known::{ItemName, item};
use zootr_ids::dogs::Dog;
use zootr_ids::living::{self, SOULS, Soul};
use zootr_ids::npcs::{NPCS, What};
use zootr_ids::settings::{
    Beans, Frogs, NewGame, OpenForest, Setting, Settings, ShopSlots, favorites,
};
use zootr_ids::vocab::Item;

use super::*;

/// A check behind each person who stands in a way, each enemy, and the lost
/// dog.
const BEHIND: [(Item, Check); 46] = [
    (Item::RutoSoul, Check::Jabu1FCompassChest),
    (Item::MidoSoul, Check::DekuTree2FMapChest),
    (Item::KingZoraSoul, Check::JabuB1MapChest),
    (Item::TalonSoul, Check::HCZeldasLetter),
    (Item::WindmillManSoul, Check::BotWB2MapChest),
    (Item::MaskSalesmanSoul, Check::LWDekuTheaterSkullMask),
    (Item::StumpSkullKidSoul, Check::LWDekuTheaterMaskOfTruth),
    (Item::RunningManSoul, Check::LWDekuTheaterMaskOfTruth),
    (
        Item::PierreSoul,
        Check::ForestTemple1FGSRaisedIslandCourtyard,
    ),
    (Item::HylianGuardsSoul, Check::LWDekuTheaterMaskOfTruth),
    (Item::GraveyardBoySoul, Check::LWDekuTheaterMaskOfTruth),
    (Item::ExitGuardSoul, Check::LWGiftFromSaria),
    (Item::GerudoSoul, Check::GerudoTrainingGroundEyeStatueChest),
    (Item::NabooruSoul, Check::SpiritTemple3FTwinrovaHeart),
    (Item::StalfosSoul, Check::ForestTemple1FFirstStalfosChest),
    (Item::WolfosSoul, Check::SFMWolfosGrottoChest),
    (
        Item::LizalfosSoul,
        Check::DodongosCavern1FLowerLizalfosChest,
    ),
    (Item::DinolfosSoul, Check::GerudoTrainingGroundBeamosChest),
    (Item::RedeadSoul, Check::ShadowTempleB1MapChest),
    (Item::GibdoSoul, Check::ShadowTempleB3AfterWindEnemyChest),
    (
        Item::LikeLikeSoul,
        Check::ShadowTempleB3InvisibleBladesVisibleChest,
    ),
    (
        Item::IronKnuckleSoul,
        Check::SpiritTempleSilverGauntletsChest,
    ),
    (Item::FreezardSoul, Check::IceCavernCompassChest),
    (
        Item::TorchSlugSoul,
        Check::GerudoTrainingGroundHammerRoomClearChest,
    ),
    (Item::FloormasterSoul, Check::ForestTemple1FFloormasterChest),
    (Item::ArmosSoul, Check::SpiritTemple1FChildBridgeChest),
    (Item::AnubisSoul, Check::SpiritTemple4FBossKeyChest),
    (Item::BeamosSoul, Check::GerudoTrainingGroundBeamosChest),
    (Item::DarkLinkSoul, Check::WaterTemple3FLongshotChest),
    (Item::BigOctoSoul, Check::Jabu2FBarinadeHeart),
    (Item::FlareDancerSoul, Check::FireTemple1FFlareDancerChest),
    (Item::DeadHandSoul, Check::ShadowTempleB1HoverBootsChest),
    (Item::PoeSistersSoul, Check::ForestTempleB2PhantomGanonHeart),
    (Item::GerudoThiefSoul, Check::GFHideoutGerudoMembershipCard),
    (Item::KeeseSoul, Check::GanonsCastleTowerBossKeyChest),
    (Item::SkulltulaSoul, Check::BotWB1CompassChest),
    (Item::SkullwalltulaSoul, Check::DekuTree3FCompassChest),
    (Item::GoldSkulltulaSoul, Check::DekuTree3FGSCompassRoom),
    (Item::DekuScrubSoul, Check::KFStormsGrottoChest),
    (Item::ShabomSoul, Check::Jabu1FCompassChest),
    (Item::BubbleSoul, Check::ForestTemple1FFloormasterChest),
    (Item::PoeSoul, Check::Market5BigPoes),
    (Item::SpikeSoul, Check::WaterTemple1FTorchesChest),
    (Item::StingerSoul, Check::Jabu1FBoomerangChest),
    (Item::ParasiticTentacleSoul, Check::Jabu2FBarinadeHeart),
    (Item::RichardSoul, Check::MarketLostDog),
];

#[test]
fn each_soul_alone_keeps_back_all_that_rests_on_it() {
    if no_names() {
        return;
    }
    let mut settings = Settings::from([
        (Setting::NpcGifts, true.into()),
        (Setting::Songs, true.into()),
        (Setting::TradeChain, true.into()),
        (Setting::Frogs, Frogs::All.into()),
        (Setting::GoldSkulltulas, true.into()),
        (Setting::HundredTokenReward, true.into()),
        (Setting::RunningRace, true.into()),
        (Setting::Fishsanity, true.into()),
        (Setting::LooseItems, true.into()),
        (Setting::FishermansHat, true.into()),
        (Setting::Shopsanity, true.into()),
        (Setting::ShopSlots, ShopSlots::Eight.into()),
        (Setting::Merchants, true.into()),
        (Setting::Beans, Beans::Shuffled.into()),
        (Setting::Beggar, true.into()),
        (Setting::MetZelda, false.into()),
        (Setting::BossHearts, true.into()),
        (Setting::OpenForest, OpenForest::Closed.into()),
    ]);
    settings.extend(living::settings().map(|id| (id, true.into())));
    let new_game = NewGame::from_settings(&favorites::randomizer_and(settings)).unwrap();
    let checks = dealt(&new_game);
    let world = world_of(&new_game);
    // The souls are among what the shuffles add.
    let added = pool::added(&new_game);
    let got = |without: Option<&Soul>| -> HashSet<u64> {
        let held = |i: &&ItemName| without.is_none_or(|w| w.actor != *i);
        let mut have = all_of(&new_game, &checks);
        added.iter().filter(held).for_each(|i| have.add(i));
        // A seed deals it for Malon's egg.
        have.add(item::ALARM_CUCCO);
        world.play(&have, &Default::default()).reached
    };
    let all = got(None);
    // Rules ask for these two under other settings.
    let idle = [Item::KaeporaSoul, Item::BabyDodongoSoul];
    let woken = living::WOKEN.map(|(item, _)| item);
    // Only a Dog Hunt asks for a stray's.
    let strays = Dog::ALL.iter().filter(|d| d.stray().is_some());
    let strays: Vec<Item> = strays.map(|d| d.soul().item).collect();
    let idle = [&living::IDLE[..], &woken, &idle, &strays].concat();
    let mut wrong = Vec::new();
    for soul in &SOULS {
        let without = got(Some(soul));
        let person = NPCS.iter().find(|n| n.soul.item == soul.item);
        let rests = person.map(|n| n.rests).unwrap_or_default();
        let rests = rests.iter().filter_map(|r| match r.what {
            What::Check(check) => Some(check),
            _ => None,
        });
        let past = BEHIND.iter().filter(|(item, _)| *item == soul.item);
        for check in rests.chain(past.map(|&(_, check)| check)) {
            let hash = check.hash();
            if !all.contains(&hash) {
                wrong.push(format!("{check:?} is never reached"));
            } else if without.contains(&hash) {
                wrong.push(format!("{check:?} doesn't wait for {}", soul.english));
            }
        }
        let free = all.iter().all(|h| without.contains(h));
        if free != idle.contains(&soul.item) {
            wrong.push(format!("{} keeps back all or nothing", soul.english));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The Compass Chest's ladder in Dodongo's Cavern is shut by the Armos's
/// statue. Only the Hookshot gets an adult past it, and a child waits for
/// the soul.
#[test]
fn a_stone_armos_shuts_the_compass_chest_s_ladder() {
    if no_names() {
        return;
    }
    let world = world(&[Setting::EnemySoulsTough].map(At::On));
    let gets = |items: &[Item], era: Era| {
        let mut have = Have::default();
        (items.iter()).for_each(|i| have.add(i.held().unwrap().get()));
        let chest = Check::DodongosCavern1FCompassChest;
        let mut copies = (world.locations.iter()).filter(|l| l.hash == chest);
        copies.any(|l| world.places[l.place].1 == era && l.need.met(&have, era))
    };
    for era in [Era::Child, Era::Adult] {
        assert!(!gets(&[], era) && gets(&[Item::ArmosSoul], era), "{era:?}");
    }
    assert!(gets(&[Item::Hookshot], Era::Adult));
    assert!(!gets(&[Item::Hookshot], Era::Child));
}
