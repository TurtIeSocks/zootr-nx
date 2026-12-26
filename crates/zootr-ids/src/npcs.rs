//! The people whose souls a seed can shuffle (NPC souls spec): each one's
//! soul, the pick that puts it in the pool, and what rests on them, which
//! logic asks the soul for.

use oot_api::{Ability, Check};

use crate::joined::alone;
use crate::known::ours::name;
use crate::known::{ActorName, ItemName, actor};
use crate::settings::{NewGame, NpcSouls, Setting};
use crate::vocab::{Event, Item};

/// One person, or several who share a soul.
pub struct Npc {
    /// Their soul, as the rules and a starting inventory call it.
    pub item: Item,
    /// Their soul's actor.
    pub actor: &'static ItemName,
    /// Them, as their soul shows them.
    pub shown: &'static ActorName,
    /// Their soul, as the item list calls it.
    pub english: &'static str,
    /// Who their soul's get says it wakes.
    pub wakes: &'static str,
    /// The first pick that shuffles it.
    pub since: NpcSouls,
    /// The rule word that asks for it.
    pub word: Ability,
    /// What Link gets from them, or from a scene they're in. A way they
    /// stand in asks [`Self::word`] on its own link.
    pub rests: &'static [Rests],
}

/// Something that rests on a person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rests {
    pub what: What,
    /// The preset that hands it over or skips it, soul or none.
    pub unless: Option<Setting>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Check(Check),
    /// The vanilla source of an item, while its check isn't dealt.
    Item(Item),
    /// The story event's source.
    Event(Event),
}

impl What {
    /// What its source gives, as a rule file's entry holds it.
    pub fn id(self) -> Option<String> {
        match self {
            Self::Check(_) => None,
            Self::Item(item) => item.held().map(|a| a.get().to_owned()),
            Self::Event(event) => Some(event.id()),
        }
    }
}

const fn check(check: Check) -> Rests {
    Rests::of(What::Check(check))
}

const fn item(item: Item) -> Rests {
    Rests::of(What::Item(item))
}

const fn event(event: Event) -> Rests {
    Rests::of(What::Event(event))
}

impl Rests {
    const fn of(what: What) -> Self {
        Self { what, unless: None }
    }

    /// This, but for a seed with `preset` on.
    const fn unless(self, preset: Setting) -> Self {
        Self {
            unless: Some(preset),
            ..self
        }
    }

    /// The rule that asks `word` for it.
    pub fn needs(&self, word: Ability) -> String {
        match self.unless {
            Some(preset) => format!("setting:{preset} or {word}"),
            None => word.to_string(),
        }
    }
}

/// How many people have a soul.
pub const COUNT: usize = NPCS.len();

/// Everyone with a soul, in the order the tracker lists them.
pub const NPCS: [Npc; 32] = [
    Npc {
        item: Item::SariaSoul,
        actor: name::SOUL_SARIA,
        shown: actor::NPC_KOKIRI_SARIA_CHILD,
        english: "Saria's Soul",
        wakes: "Saria",
        since: NpcSouls::Story,
        word: Ability::SoulSaria,
        rests: &[
            check(Check::LWGiftFromSaria),
            check(Check::SFMSongFromSaria),
            item(Item::SariasSong),
        ],
    },
    Npc {
        item: Item::DaruniaSoul,
        actor: name::SOUL_DARUNIA,
        shown: actor::NPC_GORON_DARUNIA_CHILD,
        english: "Darunia's Soul",
        wakes: "Darunia",
        since: NpcSouls::Story,
        word: Ability::SoulDarunia,
        rests: &[check(Check::GCDaruniasJoy), item(Item::GoronBracelet)],
    },
    // Carried inside Jabu-Jabu: the ways past her pads ask it.
    Npc {
        item: Item::RutoSoul,
        actor: name::SOUL_RUTO,
        shown: actor::NPC_ZORA_RUTO_CHILD_001,
        english: "Ruto's Soul",
        wakes: "Ruto",
        since: NpcSouls::Story,
        word: Ability::SoulRuto,
        rests: &[],
    },
    Npc {
        item: Item::NabooruSoul,
        actor: name::SOUL_NABOORU,
        shown: actor::NPC_GERUDO_NABOORU_ADULT,
        english: "Nabooru's Soul",
        wakes: "Nabooru",
        since: NpcSouls::Story,
        word: Ability::SoulNabooru,
        rests: &[],
    },
    Npc {
        item: Item::ZeldaSoul,
        actor: name::SOUL_ZELDA,
        shown: actor::NPC_HYLIA_ZELDA_CHILD,
        english: "Zelda's Soul",
        wakes: "Zelda",
        since: NpcSouls::Story,
        word: Ability::SoulZelda,
        rests: &[
            check(Check::HCZeldasLetter),
            item(Item::ZeldasLetter).unless(Setting::MetZelda),
            // Impa waits past Zelda's scene.
            check(Check::HCSongFromImpa),
            item(Item::ZeldasLullaby).unless(Setting::MetZelda),
            event(Event::MetZelda).unless(Setting::MetZelda),
            check(Check::HFOcarinaOfTimeItem),
            check(Check::HFSongFromOcarinaOfTime),
            item(Item::SongOfTime),
            event(Event::MoatScene),
            check(Check::MarketToTLightArrowsCutscene),
            item(Item::LightArrows),
        ],
    },
    Npc {
        item: Item::SheikSoul,
        actor: name::SOUL_SHEIK,
        shown: actor::NPC_HYLIA_SHEIK_ADULT,
        english: "Sheik's Soul",
        wakes: "Sheik",
        since: NpcSouls::Story,
        word: Ability::SoulSheik,
        rests: &[
            check(Check::SFMSheikInForest),
            item(Item::MinuetOfForest),
            check(Check::DMCSheikInCrater),
            item(Item::BoleroOfFire),
            check(Check::IceCavernSheikInIceCavern),
            item(Item::SerenadeOfWater),
            check(Check::ColossusSheikAtColossus),
            item(Item::RequiemOfSpirit),
            check(Check::KakSheikInKakariko),
            item(Item::NocturneOfShadow),
            check(Check::MarketSheikAtTemple),
            item(Item::PreludeOfLight),
            event(Event::PreludeScene),
        ],
    },
    Npc {
        item: Item::ImpaSoul,
        actor: name::SOUL_IMPA,
        shown: actor::NPC_HYLIA_IMPA_CHILD,
        english: "Impa's Soul",
        wakes: "Impa",
        since: NpcSouls::Story,
        word: Ability::SoulImpa,
        rests: &[
            check(Check::HCSongFromImpa),
            item(Item::ZeldasLullaby).unless(Setting::MetZelda),
            event(Event::MetZelda).unless(Setting::MetZelda),
        ],
    },
    Npc {
        item: Item::GreatFairiesSoul,
        actor: name::SOUL_GREAT_FAIRIES,
        shown: actor::DEMO_NPC_GREAT_FAIRY_001,
        english: "Great Fairies' Soul",
        wakes: "the Great Fairies",
        since: NpcSouls::Story,
        word: Ability::SoulGreatFairies,
        rests: &[
            check(Check::DMCGreatFairyReward),
            check(Check::DMTGreatFairyReward),
            item(Item::DinsFire),
            check(Check::ColossusGreatFairyReward),
            check(Check::HCGreatFairyReward),
            item(Item::ImprovedSpin),
            check(Check::OGCGreatFairyReward),
            check(Check::ZFGreatFairyReward),
        ],
    },
    // In two ways, child and adult: each asks it.
    Npc {
        item: Item::MidoSoul,
        actor: name::SOUL_MIDO,
        shown: actor::NPC_KOKIRI_MIDO_CHILD,
        english: "Mido's Soul",
        wakes: "Mido",
        since: NpcSouls::Story,
        word: Ability::SoulMido,
        rests: &[],
    },
    // His seat in the way to the fountain asks it too.
    Npc {
        item: Item::KingZoraSoul,
        actor: name::SOUL_KING_ZORA,
        shown: actor::NPC_ZORA_KING_ZORA_ADULT,
        english: "King Zora's Soul",
        wakes: "King Zora",
        since: NpcSouls::Story,
        word: Ability::SoulKingZora,
        rests: &[
            check(Check::ZDKingZoraThawed),
            item(Item::ZoraTunicPickup),
            check(Check::ZDTradePrescription),
            item(Item::ClaimCheck),
        ],
    },
    // Asleep at the castle too: `courtyard` asks it.
    Npc {
        item: Item::TalonSoul,
        actor: name::SOUL_TALON,
        shown: actor::NPC_HYLIA_TALON_CHILD,
        english: "Talon's Soul",
        wakes: "Talon",
        since: NpcSouls::Story,
        word: Ability::SoulTalon,
        rests: &[
            check(Check::LLRTalonsChickens),
            check(Check::KakTradePocketCucco),
            item(Item::ClaimCheck),
        ],
    },
    Npc {
        item: Item::MalonSoul,
        actor: name::SOUL_MALON,
        shown: actor::NPC_HYLIA_MALON_CHILD,
        english: "Malon's Soul",
        wakes: "Malon",
        since: NpcSouls::Story,
        word: Ability::SoulMalon,
        rests: &[
            check(Check::HCMalonEgg),
            item(Item::Cucco).unless(Setting::MetZelda),
            check(Check::LLRSongFromMalon),
            item(Item::EponasSong),
        ],
    },
    Npc {
        item: Item::WindmillManSoul,
        actor: name::SOUL_WINDMILL_MAN,
        shown: actor::NPC_HYLIA_009_CHILD,
        english: "Windmill Man's Soul",
        wakes: "the man in Kakariko Village's windmill",
        since: NpcSouls::Story,
        word: Ability::SoulWindmillMan,
        rests: &[check(Check::KakSongFromWindmill), item(Item::SongOfStorms)],
    },
    // The masks he lends: `mask-shop` asks it.
    Npc {
        item: Item::MaskSalesmanSoul,
        actor: name::SOUL_MASK_SALESMAN,
        shown: actor::NPC_HYLIA_023_SHOP_CHILD,
        english: "Mask Salesman's Soul",
        wakes: "the Happy Mask Salesman",
        since: NpcSouls::Quests,
        word: Ability::SoulMaskSalesman,
        rests: &[],
    },
    Npc {
        item: Item::PoeCollectorSoul,
        actor: name::SOUL_POE_COLLECTOR,
        shown: actor::NPC_HYLIA_048_BOTTLE_SHOP,
        english: "Poe Collector's Soul",
        wakes: "the Poe collector",
        since: NpcSouls::Quests,
        word: Ability::SoulPoeCollector,
        rests: &[
            check(Check::Market5BigPoes),
            check(Check::MarketBigPoes1000Points),
        ],
    },
    Npc {
        item: Item::GrogSoul,
        actor: name::SOUL_GROG,
        shown: actor::NPC_HYLIA_017_CHILD,
        english: "Grog's Soul",
        wakes: "Grog",
        since: NpcSouls::Quests,
        word: Ability::SoulGrog,
        rests: &[check(Check::LWTradeCojiro), item(Item::ClaimCheck)],
    },
    Npc {
        item: Item::FadoSoul,
        actor: name::SOUL_FADO,
        shown: actor::NPC_KOKIRI_FADO_CHILD,
        english: "Fado's Soul",
        wakes: "Fado",
        since: NpcSouls::Quests,
        word: Ability::SoulFado,
        rests: &[check(Check::LWTradeOddPotion), item(Item::ClaimCheck)],
    },
    Npc {
        item: Item::CarpenterBossSoul,
        actor: name::SOUL_CARPENTER_BOSS,
        shown: actor::NPC_HYLIA_012_CHILD,
        english: "Carpenter Boss's Soul",
        wakes: "the carpenters' boss",
        since: NpcSouls::Quests,
        word: Ability::SoulCarpenterBoss,
        rests: &[check(Check::GVTradeSaw), item(Item::ClaimCheck)],
    },
    Npc {
        item: Item::BiggoronSoul,
        actor: name::SOUL_BIGGORON,
        shown: actor::NPC_GORON_BIGGORON_ADULT,
        english: "Biggoron's Soul",
        wakes: "Biggoron",
        since: NpcSouls::Quests,
        word: Ability::SoulBiggoron,
        rests: &[
            check(Check::DMTBiggoron),
            check(Check::DMTTradeBrokenSword),
            check(Check::DMTTradeEyedrops),
            item(Item::ClaimCheck),
        ],
    },
    Npc {
        item: Item::LakeScientistSoul,
        actor: name::SOUL_LAKE_SCIENTIST,
        shown: actor::NPC_HYLIA_045_CHILD,
        english: "Lake Scientist's Soul",
        wakes: "the scientist at Lake Hylia",
        since: NpcSouls::Quests,
        word: Ability::SoulLakeScientist,
        rests: &[
            check(Check::LHLabDive),
            check(Check::LHLabTradeEyeballFrog),
            item(Item::ClaimCheck),
        ],
    },
    Npc {
        item: Item::RollingGoronSoul,
        actor: name::SOUL_ROLLING_GORON,
        shown: actor::NPC_GORON_006_CHILD,
        english: "Rolling Goron's Soul",
        wakes: "the Goron rolling through Goron City",
        since: NpcSouls::Quests,
        word: Ability::SoulRollingGoron,
        rests: &[check(Check::GCRollingGoronAsChild)],
    },
    // One buys a mask too: `mask-of-truth` asks it.
    Npc {
        item: Item::SkullKidsSoul,
        actor: name::SOUL_SKULL_KIDS,
        shown: actor::NPC_SKULL_KID_CHILD,
        english: "Skull Kids' Soul",
        wakes: "the Skull Kids",
        since: NpcSouls::Quests,
        word: Ability::SoulSkullKids,
        rests: &[check(Check::LWSkullKid), check(Check::LWOcarinaMemoryGame)],
    },
    Npc {
        item: Item::FrogsSoul,
        actor: name::SOUL_FROGS,
        shown: actor::ANIMAL_FROG_BLUE,
        english: "Frogs' Soul",
        wakes: "the Fabulous Five Froggish Tenors",
        since: NpcSouls::Quests,
        word: Ability::SoulFrogs,
        rests: &[
            check(Check::ZRFrogsZeldasLullaby),
            check(Check::ZRFrogsEponasSong),
            check(Check::ZRFrogsSariasSong),
            check(Check::ZRFrogsSunsSong),
            check(Check::ZRFrogsSongOfTime),
            check(Check::ZRFrogsInTheRain),
            check(Check::ZRFrogsOcarinaGame),
        ],
    },
    Npc {
        item: Item::AnjuSoul,
        actor: name::SOUL_ANJU,
        shown: actor::NPC_HYLIA_049_CHILD,
        english: "Anju's Soul",
        wakes: "Anju",
        since: NpcSouls::Quests,
        word: Ability::SoulAnju,
        rests: &[
            check(Check::KakAnjuAsChild),
            item(Item::Bottle),
            check(Check::KakAnjuAsAdult),
            item(Item::ClaimCheck),
        ],
    },
    // Epona is won from him: `epona` asks it.
    Npc {
        item: Item::IngoSoul,
        actor: name::SOUL_INGO,
        shown: actor::NPC_HYLIA_INGO_001_CHILD,
        english: "Ingo's Soul",
        wakes: "Ingo",
        since: NpcSouls::Quests,
        word: Ability::SoulIngo,
        rests: &[],
    },
    Npc {
        item: Item::ManOnTheRoofSoul,
        actor: name::SOUL_MAN_ON_THE_ROOF,
        shown: actor::NPC_HYLIA_001_CHILD,
        english: "Man on the Roof's Soul",
        wakes: "the man on the roof in Kakariko Village",
        since: NpcSouls::Quests,
        word: Ability::SoulManOnTheRoof,
        rests: &[check(Check::KakManOnRoof)],
    },
    Npc {
        item: Item::DogLadySoul,
        actor: name::SOUL_DOG_LADY,
        shown: actor::NPC_HYLIA_052_CHILD,
        english: "Dog Lady's Soul",
        wakes: "the lady who lost her dog",
        since: NpcSouls::Quests,
        word: Ability::SoulDogLady,
        rests: &[check(Check::MarketLostDog)],
    },
    Npc {
        item: Item::SkulltulaFamilySoul,
        actor: name::SOUL_SKULLTULA_FAMILY,
        shown: actor::NPC_HYLIA_024,
        english: "Skulltula Family's Soul",
        wakes: "the family in the House of Skulltula",
        since: NpcSouls::Quests,
        word: Ability::SoulSkulltulaFamily,
        rests: &[
            check(Check::Kak10GoldSkulltulaReward),
            check(Check::Kak20GoldSkulltulaReward),
            check(Check::Kak30GoldSkulltulaReward),
            check(Check::Kak40GoldSkulltulaReward),
            check(Check::Kak50GoldSkulltulaReward),
            check(Check::Kak100GoldSkulltulaReward),
        ],
    },
    // He buys a mask too: `mask-of-truth` asks it.
    Npc {
        item: Item::RunningManSoul,
        actor: name::SOUL_RUNNING_MAN,
        shown: actor::NPC_HYLIA_RUNNING_MAN_CHILD,
        english: "Running Man's Soul",
        wakes: "the running man",
        since: NpcSouls::Quests,
        word: Ability::SoulRunningMan,
        rests: &[check(Check::GVRunningManRace)],
    },
    // Darunia's room opens once he's stopped: its link asks it too.
    Npc {
        item: Item::LinkTheGoronSoul,
        actor: name::SOUL_LINK_THE_GORON,
        shown: actor::NPC_GORON_DARUNIA_JR_ADULT,
        english: "Link the Goron's Soul",
        wakes: "Link the Goron",
        since: NpcSouls::Quests,
        word: Ability::SoulLinkTheGoron,
        rests: &[
            check(Check::GCRollingGoronAsAdult),
            item(Item::GoronTunicPickup),
        ],
    },
    // Hooked onto wherever his song calls him: `scarecrows-song` asks it.
    Npc {
        item: Item::PierreSoul,
        actor: name::SOUL_PIERRE,
        shown: actor::NPC_PIERRE,
        english: "Pierre's Soul",
        wakes: "Pierre the scarecrow",
        since: NpcSouls::Quests,
        word: Ability::SoulPierre,
        rests: &[],
    },
    Npc {
        item: Item::BonooruSoul,
        actor: name::SOUL_BONOORU,
        shown: actor::NPC_BONOORU,
        english: "Bonooru's Soul",
        wakes: "Bonooru the scarecrow",
        since: NpcSouls::Quests,
        word: Ability::SoulBonooru,
        rests: &[
            check(Check::LHSongFromBonooru),
            event(Event::RecordedScarecrowsSong),
        ],
    },
];

/// Each soul's actor, in [`NPCS`]' order.
pub const ACTORS: [&ItemName; COUNT] = {
    let mut actors = [NPCS[0].actor; COUNT];
    let mut i = 0;
    while i < COUNT {
        actors[i] = NPCS[i].actor;
        i += 1;
    }
    actors
};

/// [`ACTORS`] as each soul's only tier.
pub static TIERS: [[&ItemName; 1]; COUNT] = alone(ACTORS);

impl Npc {
    /// Whether `pick` shuffles their soul.
    pub fn shuffled(&self, pick: NpcSouls) -> bool {
        self.since as u8 <= pick as u8
    }
}

/// The people whose souls `new_game` shuffles.
pub fn waiting(new_game: &NewGame) -> impl Iterator<Item = &'static Npc> + use<> {
    let pick = new_game.npc_souls;
    NPCS.iter().filter(move |n| n.shuffled(pick))
}

/// Whoever `item` is the soul of.
pub fn woken_by(item: &ItemName) -> Option<&'static Npc> {
    NPCS.iter().find(|n| n.actor == item)
}

/// What the item list calls the soul `item`.
pub fn english(item: &ItemName) -> Option<&'static str> {
    woken_by(item).map(|n| n.english)
}

/// Whether `item` is a person's soul.
pub fn is_soul(item: &ItemName) -> bool {
    woken_by(item).is_some()
}

/// Everyone the check `hash` rests on, each with how.
pub fn behind_check(hash: u64) -> impl Iterator<Item = (&'static Npc, &'static Rests)> {
    behind(move |what| matches!(what, What::Check(c) if c.hash() == hash))
}

/// Everyone the vanilla source of `id` rests on, each with how: an item's
/// actor, or an event's id.
pub fn behind_source(id: &str) -> impl Iterator<Item = (&'static Npc, &'static Rests)> {
    behind(move |what| what.id().as_deref() == Some(id))
}

fn behind(is: impl Fn(What) -> bool) -> impl Iterator<Item = (&'static Npc, &'static Rests)> {
    let rests = |n: &'static Npc| n.rests.iter().map(move |r| (n, r));
    NPCS.iter().flat_map(rests).filter(move |(_, r)| is(r.what))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn no_two_souls_share_a_name() {
        let names: BTreeSet<&str> = (NPCS.iter())
            .flat_map(|n| {
                [
                    n.item.word(),
                    n.actor.get(),
                    n.english,
                    n.wakes,
                    n.word.word(),
                ]
            })
            .collect();
        assert_eq!(names.len(), 5 * COUNT);
    }

    #[test]
    fn the_rules_ask_for_the_soul_each_person_has() {
        for n in &NPCS {
            assert_eq!(n.item.held(), Some(n.actor), "{}", n.item);
            let slug = n.item.word().trim_end_matches("-soul");
            assert_eq!(n.word.word(), format!("soul-{slug}"));
        }
    }

    #[test]
    fn off_shuffles_nobody_and_each_pick_keeps_the_last_ones() {
        let picked = |pick| NPCS.iter().filter(|n| n.shuffled(pick)).count();
        assert_eq!(picked(NpcSouls::Off), 0);
        assert_eq!(picked(NpcSouls::Story), 13);
        assert_eq!(picked(NpcSouls::Quests), 32);
    }

    #[test]
    fn nothing_rests_on_a_person_twice() {
        for n in &NPCS {
            let twice = |r: &Rests| n.rests.iter().filter(|o| o.what == r.what).count() > 1;
            assert!(!n.rests.iter().any(twice), "{}", n.english);
        }
    }
}
