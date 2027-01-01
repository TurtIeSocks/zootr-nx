//! The NPC Souls section: whose souls are in the pool. Which people each
//! toggle covers is `npcs`'.

use crate::settings::{self, Place, Role, Setting, SettingDef, place};

use super::POOL_GROUP;

pub const NPC_SOULS_PLACE: Place = place::rows(
    Role::Rules,
    POOL_GROUP,
    "NPC Souls",
    "Whose souls are in the pool. A person is a grey stone statue until Link holds theirs: no talk, no trade, no gift",
);

pub(super) fn defs() -> Vec<SettingDef> {
    vec![
        settings::toggle(
            Setting::NpcSoulsStory,
            NPC_SOULS_PLACE,
            "NPC Souls: Story",
            "Saria, Darunia, Ruto, Nabooru, Zelda, Sheik, Impa, the Great Fairies, Mido, King Zora, Talon, Malon and the windmill man",
        ),
        settings::toggle(
            Setting::NpcSoulsQuests,
            NPC_SOULS_PLACE,
            "NPC Souls: Quests",
            "The Happy Mask Salesman, the Poe collector, Grog, Fado, the carpenters' boss, Biggoron, the lake scientist, the rolling Goron, the Skull Kids, the frogs, Anju, Ingo, the man on the roof, the dog lady, the Skulltula family, the running man, Link the Goron, Pierre and Bonooru",
        ),
        settings::toggle(
            Setting::NpcSoulsGames,
            NPC_SOULS_PLACE,
            "NPC Souls: Games",
            "The shooting gallery man, the Bombchu Bowling lady, the Treasure Chest Shop's man, the diving game Zora, Dampé, the horseback archery Gerudo and the fishing pond's owner",
        ),
        settings::toggle(
            Setting::NpcSoulsMerchants,
            NPC_SOULS_PLACE,
            "NPC Souls: Merchants",
            "The Kokiri, potion, bazaar, Goron, Zora and Bombchu shopkeepers, the bean seller, the carpet seller, Medigoron, Granny, the beggar and the Business Scrubs",
        ),
        settings::toggle(
            Setting::NpcSoulsOthers,
            NPC_SOULS_PLACE,
            "NPC Souls: Everyone Else",
            "Each of the Kokiri and the Hylians, one soul a person, and the Hylian guards, the Gerudo, the Gorons, the Zoras, the four carpenters, Kaepora Gaebora, the know-it-all brothers and Honey and Darling. Guards and Gerudo still catch Link without theirs",
        ),
    ]
}
