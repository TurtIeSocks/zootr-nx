//! The people the story meets.

use oot_api::{Ability, Check};

use super::{Npc, check, event, item};
use crate::known::actor;
use crate::known::ours::name;
use crate::living::Soul;
use crate::settings::Setting;
use crate::vocab::{Event, Item};

pub(super) const PEOPLE: [Npc; 13] = [
    Npc {
        soul: Soul {
            item: Item::SariaSoul,
            actor: name::SOUL_SARIA,
            shown: actor::NPC_KOKIRI_SARIA_CHILD,
            english: "Saria's Soul",
            wakes: "Saria",
            setting: Setting::NpcSoulsStory,
            word: Ability::SoulSaria,
        },
        rests: &[
            check(Check::LWGiftFromSaria),
            check(Check::SFMSongFromSaria),
            item(Item::SariasSong),
        ],
    },
    Npc {
        soul: Soul {
            item: Item::DaruniaSoul,
            actor: name::SOUL_DARUNIA,
            shown: actor::NPC_GORON_DARUNIA_CHILD,
            english: "Darunia's Soul",
            wakes: "Darunia",
            setting: Setting::NpcSoulsStory,
            word: Ability::SoulDarunia,
        },
        rests: &[check(Check::GCDaruniasJoy), item(Item::GoronBracelet)],
    },
    // Carried inside Jabu-Jabu: the ways past her pads ask it.
    Npc {
        soul: Soul {
            item: Item::RutoSoul,
            actor: name::SOUL_RUTO,
            shown: actor::NPC_ZORA_RUTO_CHILD_001,
            english: "Ruto's Soul",
            wakes: "Ruto",
            setting: Setting::NpcSoulsStory,
            word: Ability::SoulRuto,
        },
        rests: &[],
    },
    Npc {
        soul: Soul {
            item: Item::NabooruSoul,
            actor: name::SOUL_NABOORU,
            shown: actor::NPC_GERUDO_NABOORU_ADULT,
            english: "Nabooru's Soul",
            wakes: "Nabooru",
            setting: Setting::NpcSoulsStory,
            word: Ability::SoulNabooru,
        },
        rests: &[],
    },
    Npc {
        soul: Soul {
            item: Item::ZeldaSoul,
            actor: name::SOUL_ZELDA,
            shown: actor::NPC_HYLIA_ZELDA_CHILD,
            english: "Zelda's Soul",
            wakes: "Zelda",
            setting: Setting::NpcSoulsStory,
            word: Ability::SoulZelda,
        },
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
        soul: Soul {
            item: Item::SheikSoul,
            actor: name::SOUL_SHEIK,
            shown: actor::NPC_HYLIA_SHEIK_ADULT,
            english: "Sheik's Soul",
            wakes: "Sheik",
            setting: Setting::NpcSoulsStory,
            word: Ability::SoulSheik,
        },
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
        soul: Soul {
            item: Item::ImpaSoul,
            actor: name::SOUL_IMPA,
            shown: actor::NPC_HYLIA_IMPA_CHILD,
            english: "Impa's Soul",
            wakes: "Impa",
            setting: Setting::NpcSoulsStory,
            word: Ability::SoulImpa,
        },
        rests: &[
            check(Check::HCSongFromImpa),
            item(Item::ZeldasLullaby).unless(Setting::MetZelda),
            event(Event::MetZelda).unless(Setting::MetZelda),
        ],
    },
    Npc {
        soul: Soul {
            item: Item::GreatFairiesSoul,
            actor: name::SOUL_GREAT_FAIRIES,
            shown: actor::DEMO_NPC_GREAT_FAIRY_001,
            english: "Great Fairies' Soul",
            wakes: "the Great Fairies",
            setting: Setting::NpcSoulsStory,
            word: Ability::SoulGreatFairies,
        },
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
        soul: Soul {
            item: Item::MidoSoul,
            actor: name::SOUL_MIDO,
            shown: actor::NPC_KOKIRI_MIDO_CHILD,
            english: "Mido's Soul",
            wakes: "Mido",
            setting: Setting::NpcSoulsStory,
            word: Ability::SoulMido,
        },
        rests: &[],
    },
    // His seat in the way to the fountain asks it too.
    Npc {
        soul: Soul {
            item: Item::KingZoraSoul,
            actor: name::SOUL_KING_ZORA,
            shown: actor::NPC_ZORA_KING_ZORA_ADULT,
            english: "King Zora's Soul",
            wakes: "King Zora",
            setting: Setting::NpcSoulsStory,
            word: Ability::SoulKingZora,
        },
        rests: &[
            check(Check::ZDKingZoraThawed),
            item(Item::ZoraTunicPickup),
            check(Check::ZDTradePrescription),
            item(Item::ClaimCheck),
        ],
    },
    // Asleep at the castle too: `courtyard` asks it.
    Npc {
        soul: Soul {
            item: Item::TalonSoul,
            actor: name::SOUL_TALON,
            shown: actor::NPC_HYLIA_TALON_CHILD,
            english: "Talon's Soul",
            wakes: "Talon",
            setting: Setting::NpcSoulsStory,
            word: Ability::SoulTalon,
        },
        rests: &[
            check(Check::LLRTalonsChickens),
            check(Check::KakTradePocketCucco),
            event(Event::TalonHome),
            item(Item::ClaimCheck),
        ],
    },
    Npc {
        soul: Soul {
            item: Item::MalonSoul,
            actor: name::SOUL_MALON,
            shown: actor::NPC_HYLIA_MALON_CHILD,
            english: "Malon's Soul",
            wakes: "Malon",
            setting: Setting::NpcSoulsStory,
            word: Ability::SoulMalon,
        },
        rests: &[
            check(Check::HCMalonEgg),
            item(Item::Cucco).unless(Setting::MetZelda),
            check(Check::LLRSongFromMalon),
            item(Item::EponasSong),
        ],
    },
    Npc {
        soul: Soul {
            item: Item::WindmillManSoul,
            actor: name::SOUL_WINDMILL_MAN,
            shown: actor::NPC_HYLIA_009_CHILD,
            english: "Windmill Man's Soul",
            wakes: "the man in Kakariko Village's windmill",
            setting: Setting::NpcSoulsStory,
            word: Ability::SoulWindmillMan,
        },
        rests: &[check(Check::KakSongFromWindmill), item(Item::SongOfStorms)],
    },
];
