//! The people whose souls are shuffled: what stays out of Link's reach with
//! all else in his bags.

use std::collections::HashSet;

use oot_api::Check;
use zootr_edits::pool;
use zootr_game::known::{ItemName, item};
use zootr_ids::npcs::{NPCS, Npc, SETTINGS, What};
use zootr_ids::settings::{Beans, Frogs, NewGame, Setting, Settings, ShopSlots, favorites};
use zootr_ids::vocab::Item;

use super::*;

/// A check behind each person who stands in a way.
const BEHIND: [(Item, Check); 12] = [
    (Item::RutoSoul, Check::Jabu1FCompassChest),
    (Item::MidoSoul, Check::DekuTree2FMapChest),
    (Item::KingZoraSoul, Check::JabuB1MapChest),
    (Item::TalonSoul, Check::HCZeldasLetter),
    (Item::WindmillManSoul, Check::BotWB2MapChest),
    (Item::MaskSalesmanSoul, Check::LWDekuTheaterSkullMask),
    (Item::SkullKidsSoul, Check::LWDekuTheaterMaskOfTruth),
    (Item::RunningManSoul, Check::LWDekuTheaterMaskOfTruth),
    (
        Item::PierreSoul,
        Check::ForestTemple1FGSRaisedIslandCourtyard,
    ),
    (Item::HylianGuardsSoul, Check::LWDekuTheaterMaskOfTruth),
    (Item::HyliansSoul, Check::LWDekuTheaterMaskOfTruth),
    (Item::GerudoSoul, Check::GerudoTrainingGroundEyeStatueChest),
];

/// Who gives nothing and stands in no way.
const IDLE: [Item; 5] = [
    Item::NabooruSoul,
    Item::ZorasSoul,
    Item::KaeporaSoul,
    Item::KnowItAllBrothersSoul,
    Item::HoneyAndDarlingSoul,
];

#[test]
fn each_soul_alone_keeps_back_all_that_rests_on_its_person() {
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
    ]);
    settings.extend(SETTINGS.map(|id| (id, true.into())));
    let new_game = NewGame::from_settings(&favorites::randomizer_and(settings)).unwrap();
    let checks = dealt(&new_game);
    let world = world_of(&new_game);
    // The souls are among what the shuffles add.
    let added = pool::added(&new_game);
    let got = |without: Option<&Npc>| -> HashSet<u64> {
        let held = |i: &&ItemName| without.is_none_or(|w| w.soul.actor != *i);
        let mut have = all_of(&new_game, &checks);
        added.iter().filter(held).for_each(|i| have.add(i));
        // A seed deals it for Malon's egg.
        have.add(item::ALARM_CUCCO);
        world.play(&have, &Default::default()).reached
    };
    let all = got(None);
    let mut wrong = Vec::new();
    for npc in &NPCS {
        let without = got(Some(npc));
        let rests = npc.rests.iter().filter_map(|r| match r.what {
            What::Check(check) => Some(check),
            _ => None,
        });
        let past = BEHIND.iter().filter(|(item, _)| *item == npc.soul.item);
        for check in rests.chain(past.map(|&(_, check)| check)) {
            let hash = check.hash();
            if !all.contains(&hash) {
                wrong.push(format!("{check:?} is never reached"));
            } else if without.contains(&hash) {
                wrong.push(format!("{check:?} doesn't wait for {}", npc.soul.english));
            }
        }
        let free = all.iter().all(|h| without.contains(h));
        if free != IDLE.contains(&npc.soul.item) {
            wrong.push(format!("{} keeps back all or nothing", npc.soul.english));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
