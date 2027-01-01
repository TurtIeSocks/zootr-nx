//! The Win Condition section: what stands between Link and Ganondorf.

use crate::settings::{
    self, Bridge, GanonsBossKey, GoalPreset, Hunt, Place, Requires, Role, Setting, SettingDef,
    Trials, WinCondition, place, schema,
};

use super::LOGIC_GROUP;

pub(crate) const WIN_CONDITION_PLACE: Place = place::rows(
    Role::Rules,
    LOGIC_GROUP,
    "Win Condition",
    "What stands between Link and Ganondorf",
);

pub(super) fn defs() -> Vec<SettingDef> {
    vec![
        schema::base(
            settings::choice(
                Setting::WinCondition,
                WIN_CONDITION_PLACE,
                "Win Condition",
                "How Link wins. With Defeat Ganon, he wins by beating Ganon, as in the game. With Triforce Hunt, Triforce pieces join the pool in place of junk, and the ending plays the moment he holds enough of them, wherever he is. His file saves as won first, and loads again past the ending. With Dog Hunt, Link greets all 12 dogs instead, and the ending plays after the last. Richard counts once he's missing, which takes the Kakariko gate open, and the Market's dogs are out at night. Beating Ganon still plays the ending too",
                WinCondition::label,
            ),
            WinCondition::DefeatGanon,
        ),
        settings::any_of(
            &[Requires::is(WinCondition::TriforceHunt)],
            settings::number(
                Setting::TriforcePieces,
                WIN_CONDITION_PLACE,
                "Triforce Pieces",
                "How many Triforce pieces the pool holds with Triforce Hunt. Each takes a junk item's place",
                (1, Hunt::MOST, 1),
                Hunt::TOTAL,
            ),
        ),
        settings::any_of(
            &[Requires::is(WinCondition::TriforceHunt)],
            settings::number(
                Setting::TriforcePiecesNeeded,
                WIN_CONDITION_PLACE,
                "Triforce Pieces Needed",
                "How many Triforce pieces Link needs to win with Triforce Hunt. No more than the pool holds",
                (1, Hunt::MOST, 1),
                Hunt::NEEDED,
            ),
        ),
        schema::base(
            settings::choice(
                Setting::RainbowBridge,
                WIN_CONDITION_PLACE,
                "Rainbow Bridge",
                "What raises the bridge to Ganon's Castle. With Vanilla, Link walks onto the ledge once Zelda has given him the Light Arrows, as in the game. With Open, the bridge stands from the start. Every other option is a goal, and the bridge rises once Link walks onto the ledge with it met, without the Light Arrows first: Six Medallions, Stones and Medallions (all nine), Every Boss (the eight dungeon bosses) or Skulltula Hunt (50 Gold Skulltula tokens). Random rolls one of those four from the seed. With Custom, the bridge waits on a goal of your own",
                Bridge::label,
            ),
            Bridge::Vanilla,
        ),
        settings::any_of(
            &[Requires::is(Bridge::Custom)],
            settings::goal(
                Setting::BridgeGoal,
                WIN_CONDITION_PLACE,
                "Bridge Goal",
                "The bridge's goal with Custom, in the logic's words: `item:` and `beat:` words, `and`, `or`, brackets, `item:NAME*N` for a count, and `N of` a group (medallions, stones, rewards, bosses, dungeons, songs) or a bracketed list. For example `2 of medallions and beat:gohma`",
                GoalPreset::SIX_MEDALLIONS,
            ),
        ),
        schema::base(
            settings::choice(
                Setting::GanonsTrials,
                WIN_CONDITION_PLACE,
                "Ganon's Trials",
                "How many of Ganon's Castle's six trials stand between Link and the tower. With All Six, he clears each one, as in the game. With Done, all six barriers are down from the start. With Set Number, Trials Standing says how many stay up, and the seed chooses which. With Random, the seed rolls that number from 0 to 6, and chooses which",
                Trials::label,
            ),
            Trials::AllSix,
        )
        .all_at(Trials::Done),
        settings::any_of(
            &[Requires::is(Trials::Number)],
            settings::number(
                Setting::GanonsTrialsCount,
                WIN_CONDITION_PLACE,
                "Trials Standing",
                "How many trials stay up with Set Number. The others start cleared. At 6 it plays as All Six, and at 0 as Done",
                (0, 6, 1),
                3,
            ),
        ),
        settings::toggle(
            Setting::TrialsNeedMedallions,
            WIN_CONDITION_PLACE,
            "Trials Need Medallions",
            "Each trial's door in Ganon's Castle is barred until Link holds that trial's medallion. A at the bars says which medallion opens them and where it waits. With the Rainbow Bridge on six medallions this adds nothing, since Link has them all by then. Off, the trials are open from the lobby, as in the game",
        ),
        schema::base(
            settings::choice(
                Setting::GanonsBossKey,
                WIN_CONDITION_PLACE,
                "Ganon's Boss Key",
                "With Keys, Ganon's Castle's boss key goes as Small Keys deal it. Every other option is a goal: the key leaves the pool, and Link gets it the moment the goal is met, wherever he is, as Six Medallions, Stones and Medallions (all nine), Every Boss (the eight dungeon bosses) or Skulltula Hunt (50 Gold Skulltula tokens) say. Random rolls one of those four from the seed. Its chest becomes a check. With Custom, the key waits on a goal of your own",
                GanonsBossKey::label,
            ),
            GanonsBossKey::Keys,
        ),
        settings::any_of(
            &[Requires::is(GanonsBossKey::Custom)],
            settings::goal(
                Setting::GanonsBossKeyGoal,
                WIN_CONDITION_PLACE,
                "Ganon's Boss Key Goal",
                "The goal that gives Ganon's Boss Key with Custom, in the words Bridge Goal takes",
                GoalPreset::SIX_MEDALLIONS,
            ),
        ),
    ]
}
