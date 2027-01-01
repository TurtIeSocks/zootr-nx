//! The People & Quests section: what people hand over, teach and pay that
//! becomes a check.

use crate::settings::{
    self, Frogs, Kind, Place, Role, Setting, SettingDef, TOKEN_REWARDS, place, schema,
};

use super::SHUFFLES_GROUP;

pub(crate) const PEOPLE_PLACE: Place = place::rows(
    Role::Shuffles,
    SHUFFLES_GROUP,
    "People & Quests",
    "What people hand over, teach and pay that becomes a check",
);

/// What the House of Skulltula pays with each of [`TOKEN_REWARDS`] off. Only
/// the 100's says what logic makes of it, as it's off unless turned on.
const PAYS: [&str; TOKEN_REWARDS.len()] = [
    "Adult's Wallet as always",
    "Shard of Agony as always",
    "Giant's Wallet as always",
    "Bombchus as always",
    "Heart Piece as always",
    "Gold Rupee as always, and logic never sends Link for all 100",
];

/// A toggle for each of the House of Skulltula's rewards, all on but the
/// 100's.
fn token_reward_defs() -> impl Iterator<Item = SettingDef> {
    TOKEN_REWARDS.into_iter().zip(PAYS).map(|((tokens, id), pays)| {
        let every = tokens == 100;
        let asks = if every { "all " } else { "" };
        let label = format!("{tokens}-Token Reward");
        let description = format!(
            "With NPC gifts on, the House of Skulltula's reward for {asks}{tokens} tokens is a check too. Off, it pays its {pays}",
        );
        let def = SettingDef {
            kind: Kind::Toggle { default: !every },
            ..settings::toggle(id, PEOPLE_PLACE, label.leak(), description.leak())
        };
        settings::requires(Setting::NpcGifts, def)
    })
}

pub(super) fn defs() -> Vec<SettingDef> {
    let mut defs = vec![settings::toggle(
        Setting::NpcGifts,
        PEOPLE_PLACE,
        "NPC Gifts",
        "What people hand over becomes a check: their gifts, minigame prizes, the House of Skulltula's rewards and the Great Fairies' upgrades. The frogs of Zora's River have a setting of their own",
    )];
    defs.extend(token_reward_defs());
    defs.extend([
        settings::toggle(
            Setting::Songs,
            PEOPLE_PLACE,
            "Songs",
            "Twelve songs become checks, given without the lesson: Zelda's Lullaby, Epona's Song, Saria's Song, the Sun's Song, the Song of Time, the Song of Storms and Sheik's six. The Scarecrow's Song stays where it is",
        ),
        schema::base(
            settings::choice(
                Setting::Frogs,
                PEOPLE_PLACE,
                "Frogs",
                "What the frogs of Zora's River give becomes a check. Heart Pieces: the one for the Song of Storms and the one for winning their own game, which they offer after all six songs. All Seven: those two, and one each for Zelda's Lullaby, Saria's Song, Epona's Song, the Sun's Song and the Song of Time, which still pay their rupees too",
                Frogs::label,
            ),
            Frogs::Off,
        )
        .all_at(Frogs::All),
        settings::toggle(
            Setting::TradeChain,
            PEOPLE_PLACE,
            "Adult Trade Quest",
            "Each trade on the way to Biggoron's sword becomes a check, from Anju's Pocket Egg to Biggoron's Claim Check, and the ten trade items join the pool. Showing an item to the one who wants it gives that check, whatever order Link finds them in. Grog or Fado waits at the stump by which item Link holds. The Pocket Cucco still hatches from the egg",
        ),
        settings::toggle(
            Setting::RunningRace,
            PEOPLE_PLACE,
            "Running Man's Race",
            "The running man's prize for Link's first win becomes a check. Later wins still pay a Red Rupee. Logic expects it only with Gerudo Fortress Freed, since he offers the race once the valley bridge is fixed",
        ),
        settings::toggle(
            Setting::Beggar,
            PEOPLE_PLACE,
            "Beggar",
            "The first bottled bug, fish or Blue Fire Link sells the Beggar, in the Market or Kakariko, also gives a check. Off, he only pays, as in the game",
        ),
        settings::toggle(
            Setting::FishermansHat,
            PEOPLE_PLACE,
            "Fisherman's Hat",
            "Handing the fishing pond owner back the hat Link snagged gives a check. Off, he only thanks Link, as in the game",
        ),
    ]);
    defs
}
