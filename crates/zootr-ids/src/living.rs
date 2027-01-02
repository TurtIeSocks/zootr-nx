//! The souls of those who live in the game (NPC souls spec, enemy souls
//! spec): who each one wakes, the setting that shuffles it, and the rule word
//! that asks for it. What rests on each is its own table's: [`crate::npcs`],
//! [`crate::foes`] and [`crate::dogs`].

use oot_api::Ability;

use crate::dogs;
use crate::foes::{self, FOES};
use crate::joined::alone;
use crate::known::{ActorName, ItemName};
use crate::npcs::{self, NPCS};
use crate::settings::{NewGame, Setting};
use crate::vocab::Item;

/// The soul of one person or kind, or of several who share it.
#[derive(Clone, Copy)]
pub struct Soul {
    /// It, as the rules and a starting inventory call it.
    pub item: Item,
    /// Its actor.
    pub actor: &'static ItemName,
    /// Whoever it wakes, as it shows them.
    pub shown: &'static ActorName,
    /// It, as the item list calls it.
    pub english: &'static str,
    /// Who its get says it wakes.
    pub wakes: &'static str,
    /// The toggle that puts it in the pool.
    pub setting: Setting,
    /// The rule word that asks for it.
    pub word: Ability,
}

impl Soul {
    /// Whether `new_game` shuffles it.
    pub fn shuffled(&self, new_game: &NewGame) -> bool {
        new_game.on.has(self.setting)
    }

    /// Whether no rule asks for it in `new_game`'s Archipelago world.
    pub fn idle(&self, new_game: &NewGame) -> bool {
        match woken_by(self.item) {
            Some(by) => !new_game.on.has(by),
            None => IDLE.contains(&self.item),
        }
    }
}

/// How many there are.
pub const COUNT: usize = DOGS_FROM + dogs::SOULS.len();

/// Where the dogs' start.
pub(crate) const DOGS_FROM: usize = NPCS.len() + FOES.len();

/// Every one, in the order the tracker lists them: the people's, the
/// enemies', then the dogs'.
pub const SOULS: [Soul; COUNT] = {
    let mut souls = [NPCS[0].soul; COUNT];
    let mut i = 0;
    while i < COUNT {
        souls[i] = match i {
            _ if i < NPCS.len() => NPCS[i].soul,
            _ if i < DOGS_FROM => FOES[i - NPCS.len()].soul,
            _ => dogs::SOULS[i - DOGS_FROM],
        };
        i += 1;
    }
    souls
};

/// Each one's actor, in [`SOULS`]' order.
pub const ACTORS: [&ItemName; COUNT] = {
    let mut actors = [SOULS[0].actor; COUNT];
    let mut i = 0;
    while i < COUNT {
        actors[i] = SOULS[i].actor;
        i += 1;
    }
    actors
};

/// [`ACTORS`] as each soul's only tier.
pub static TIERS: [[&ItemName; 1]; COUNT] = alone(ACTORS);

pub(crate) static ALL: [Soul; COUNT] = SOULS;

/// The souls no rule asks for under any Archipelago option, in the order of
/// [`by_turn`]: Link starts with the first of them when a world's pool is
/// short. The export checks it against its rules.
pub const IDLE: [Item; 46] = [
    Item::StalchildSoul,
    Item::GohmaEggSoul,
    Item::SwordTeacherSoul,
    Item::RupeeSingerSoul,
    Item::ShieldFanSoul,
    Item::ShopRoofKokiriSoul,
    Item::FairyFanSoul,
    Item::TrainingGroundKokiriSoul,
    Item::DrainpipeMansFriendSoul,
    Item::DrainpipeManSoul,
    Item::CastleGazerSoul,
    Item::OldStorytellerSoul,
    Item::ShoutingManSoul,
    Item::BeardedGuySoul,
    Item::TownGuideSoul,
    Item::WindowShopperSoul,
    Item::BigSpenderSoul,
    Item::CarefulShopperSoul,
    Item::SaleSeekerSoul,
    Item::FineGoodsSellerSoul,
    Item::CheapGoodsSellerSoul,
    Item::DeliveryManSoul,
    Item::RestockingRunnerSoul,
    Item::OverfedManSoul,
    Item::DamselSeekerSoul,
    Item::RetiredSoldierSoul,
    Item::MaskLoverSoul,
    Item::DogLoverSoul,
    Item::TownGossipSoul,
    Item::HurriedHylianSoul,
    Item::SaleGrabberSoul,
    Item::StandoffishHylianSoul,
    Item::HagglerSoul,
    Item::UndecidedShopperSoul,
    Item::PickyShopperSoul,
    Item::OverwhelmedShopperSoul,
    Item::TempleGuideSoul,
    Item::ItchyDancerSoul,
    Item::BugAndFishSellerSoul,
    Item::CuccoGirlSoul,
    Item::MilkLoverSoul,
    Item::ImpasHousemateSoul,
    Item::KakarikoGreeterSoul,
    Item::ZorasSoul,
    Item::KnowItAllBrothersSoul,
    Item::HoneyAndDarlingSoul,
];

/// The souls only one setting's checks ask for in an Archipelago world,
/// which are as good as [`IDLE`] while it's off.
pub const WOKEN: [(Item, Setting); 13] = [
    (Item::GuaySoul, Setting::EnemyDropsSmall),
    (Item::TektiteSoul, Setting::EnemyDropsSmall),
    (Item::DekuBabaSoul, Setting::EnemyDropsSmall),
    (Item::LeeverSoul, Setting::EnemyDropsSmall),
    (Item::OctorokSoul, Setting::EnemyDropsSmall),
    (Item::ShellBladeSoul, Setting::EnemyDropsSmall),
    (Item::BiriSoul, Setting::EnemyDropsSmall),
    (Item::BariSoul, Setting::EnemyDropsSmall),
    (Item::TailpasaranSoul, Setting::EnemyDropsSmall),
    (Item::DodongoSoul, Setting::EnemyDropsTough),
    (Item::PeahatSoul, Setting::EnemyDropsTough),
    (Item::MoblinSoul, Setting::EnemyDropsTough),
    (Item::WallmasterSoul, Setting::EnemyDropsTough),
];

/// The setting that wakes `item`, if it's one of [`WOKEN`].
pub fn woken_by(item: Item) -> Option<Setting> {
    let mut woken = WOKEN.iter();
    woken.find(|(i, _)| *i == item).map(|&(_, by)| by)
}

/// Every one, in the order Link starts with those nothing waits on when a
/// pool is short: the enemies' first, the dogs', then the people's.
pub fn by_turn() -> impl Iterator<Item = &'static Soul> {
    let (people, others) = ALL.split_at(NPCS.len());
    others.iter().chain(people)
}

/// Every toggle that shuffles some of these souls.
pub fn settings() -> impl Iterator<Item = Setting> {
    (npcs::SETTINGS.into_iter())
        .chain(foes::SETTINGS)
        .chain([Setting::DogSouls])
}

/// The souls `new_game` shuffles.
pub fn waiting(new_game: &NewGame) -> impl Iterator<Item = &'static Soul> + use<'_> {
    ALL.iter().filter(|s| s.shuffled(new_game))
}

/// The soul `item` is.
pub fn soul_of(item: &ItemName) -> Option<&'static Soul> {
    ALL.iter().find(|s| s.actor == item)
}

/// What the item list calls the soul `item`.
pub fn english(item: &ItemName) -> Option<&'static str> {
    soul_of(item).map(|s| s.english)
}

/// Whether `item` is one of [`SOULS`].
pub fn is_soul(item: &ItemName) -> bool {
    soul_of(item).is_some()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn no_two_souls_share_a_name() {
        let names: BTreeSet<&str> = (ALL.iter())
            .flat_map(|s| {
                [
                    s.item.word(),
                    s.actor.get(),
                    s.english,
                    s.wakes,
                    s.word.word(),
                ]
            })
            .collect();
        assert_eq!(names.len(), 5 * COUNT);
    }

    #[test]
    fn the_rules_ask_for_each_soul_by_its_own_name() {
        for s in &ALL {
            assert_eq!(s.item.held(), Some(s.actor), "{}", s.item);
            let slug = s.item.word().trim_end_matches("-soul");
            assert_eq!(s.word.word(), format!("soul-{slug}"));
        }
    }
}
