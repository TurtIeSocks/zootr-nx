//! The presets and toggles older versions had, each as the setting it became.

use serde_json::Value;

use crate::settings::{
    BIG_POES, Bridge, CUCCOS, DoorOfTime, DungeonRewards, Enemies, FAIRIES, GerudoFortress,
    MapsCompasses, OpenForest, Percent, Pick, Scrubs, Setting, Settings, StoneHints, Trials,
};
/// The toggle that raised the bridge at six medallions, before [`Setting::RainbowBridge`]
/// chose how the bridge rises.
const BRIDGE_MEDALLIONS: &str = "bridge-medallions";

/// The preset that put the bridge up, saved as `true` under the id
/// [`Setting::RainbowBridge`] took over.
const BRIDGE_UP: &str = Setting::RainbowBridge.word();

/// The preset that brought every barrier down, before [`Setting::GanonsTrials`].
const TRIALS_DONE: &str = "trials-done";

/// The preset that opened the Door of Time and gave the stones, the
/// Ocarina of Time and the Song of Time, saved as `true` under the id
/// [`Setting::DoorOfTime`] took over. Its gifts are dropped.
const DOOR_UP: &str = Setting::DoorOfTime.word();

/// The toggle that opened the Door of Time, on by default, before
/// [`Setting::DoorOfTime`] chose Open or Closed.
const OPEN_DOOR: &str = "open-door-of-time";

/// The presets that freed the four carpenters, and that counted the first
/// as all four, before [`Setting::GerudoFortress`].
const CARPENTERS_FREED: &str = "carpenters-freed";
const CARPENTERS_FAST: &str = "carpenters-fast";

/// The preset that started the trade quest at its last step with the
/// Claim Check in hand, for early debugging. Dropped, as the pool holds
/// the Claim Check.
const CLAIM_CHECK: &str = "claim-check";

/// The preset that started the world clock. Dropped: every randomizer's
/// runs ([`crate::settings::randomized`]).
const CLOCK: &str = "clock";

/// The preset that started with Zelda met, before [`Setting::MetZelda`].
const ZELDA_DONE: &str = "zelda-done";

/// The toggle that hid enemies for the harness's seeds, before
/// [`Setting::Enemies`] chose None.
const QUIET_ENEMIES: &str = "quiet-enemies";

/// The toggle that let the first magic item turn the meter on, before
/// [`Setting::ShuffleMagicMeter`] with the opposite sense. Its off pooled the
/// Magic Meter, and was the default.
pub(super) const MAGIC_WITH_FIRST_ITEM: &str = "magic-with-first-item";

/// The toggle that had Link run half again as fast in the Bunny Hood,
/// before [`Setting::BunnyHoodSpeed`] said how fast.
const BUNNY_HOOD: &str = "bunny-hood";

/// The toggle that had Anju want one cucco, before [`Setting::AnjuCuccoCount`] counted
/// them.
const ANJU_ONE_CUCCO: &str = "anju-one-cucco";

/// The toggle that had the first Big Poe sold pay both rewards, before
/// [`Setting::BigPoeCount`] counted them.
const ONE_BIG_POE: &str = "one-big-poe";
/// The two hints told in the reveal, before Sheik told where the Light
/// Arrows are ([`Setting::SheikLightArrowsHint`]).
const ZELDA_ARROWS: &str = "zelda-light-arrows-hint";
const GANONDORF_ARROWS: &str = "ganondorf-hint";

/// The trick that had logic expect Link past ReDeads without the Sun's Song,
/// before [`Setting::RedeadsNeedSunsSong`] with the opposite sense.
const REDEADS_NO_SONG: &str = "trick-redeads-no-suns-song";

/// The toggles that opened items to both ages by kind, before one toggle
/// per item, and the Both Ages toggles each became.
const AGELESS: [(&str, &[Setting]); 3] = [
    (
        "ageless-weapons",
        &[
            Setting::BothAgesKokiriSword,
            Setting::BothAgesMasterSword,
            Setting::BothAgesDekuShield,
            Setting::BothAgesMirrorShield,
        ],
    ),
    (
        "ageless-items",
        &[
            Setting::BothAgesBow,
            Setting::BothAgesSlingshot,
            Setting::BothAgesHammer,
            Setting::BothAgesHookshot,
            Setting::BothAgesLongshot,
            Setting::BothAgesBoomerang,
            Setting::BothAgesDekuSticks,
            Setting::BothAgesGiantsKnife,
            Setting::BothAgesBiggoronSword,
        ],
    ),
    (
        "ageless-gear",
        &[
            Setting::BothAgesIronBoots,
            Setting::BothAgesHoverBoots,
            Setting::BothAgesZoraTunic,
            Setting::BothAgesGoronTunic,
        ],
    ),
];

/// Each toggle that dealt several kinds of thing, and the one per kind it
/// became: the ageless kinds above, and the fairies, which became a switch
/// for each kind.
pub(super) const SPLIT: [(&str, &[Setting]); 4] =
    [AGELESS[0], AGELESS[1], AGELESS[2], ("fairies", &FAIRIES)];

/// Presets the CLI still takes by their old names, and toggles by their
/// old ids: see [`renamed`] and [`dropped`].
pub const OLD_PRESETS: [&str; 9] = [
    Setting::OpenForest.word(),
    BRIDGE_UP,
    ZELDA_DONE,
    TRIALS_DONE,
    DOOR_UP,
    CARPENTERS_FREED,
    CARPENTERS_FAST,
    CLAIM_CHECK,
    CLOCK,
];
pub const OLD_TOGGLES: [&str; 14] = [
    BRIDGE_MEDALLIONS,
    QUIET_ENEMIES,
    OPEN_DOOR,
    MAGIC_WITH_FIRST_ITEM,
    BUNNY_HOOD,
    ANJU_ONE_CUCCO,
    ONE_BIG_POE,
    REDEADS_NO_SONG,
    ZELDA_ARROWS,
    GANONDORF_ARROWS,
    SPLIT[0].0,
    SPLIT[1].0,
    SPLIT[2].0,
    SPLIT[3].0,
];

/// Each old preset and toggle, in the order the upgrade reads them: where
/// two set one choice, the first wins.
const OLD: [&str; 23] = [
    Setting::OpenForest.word(),
    BRIDGE_UP,
    ZELDA_DONE,
    BRIDGE_MEDALLIONS,
    TRIALS_DONE,
    DOOR_UP,
    OPEN_DOOR,
    CARPENTERS_FREED,
    CARPENTERS_FAST,
    CLAIM_CHECK,
    CLOCK,
    Setting::Scrubs.word(),
    Setting::Hints.word(),
    Setting::MapsCompasses.word(),
    Setting::DungeonRewards.word(),
    QUIET_ENEMIES,
    MAGIC_WITH_FIRST_ITEM,
    BUNNY_HOOD,
    ANJU_ONE_CUCCO,
    ONE_BIG_POE,
    REDEADS_NO_SONG,
    ZELDA_ARROWS,
    GANONDORF_ARROWS,
];

/// The setting old preset or toggle `old` became, with its value, when it
/// was `on`. Most leave nothing when off.
fn became(old: &str, on: bool) -> Option<(Setting, Value)> {
    if let Some(id) = Setting::from_word(old) {
        return Some((id, was_toggle(id, on)?.into()));
    }
    let door = |open| match open {
        true => DoorOfTime::Open,
        false => DoorOfTime::Closed,
    };
    let chose = |Pick(id, option)| Some((id, Value::from(option)));
    match (old, on) {
        (ZELDA_DONE, true) => Some((Setting::MetZelda, true.into())),
        (BRIDGE_MEDALLIONS, true) => chose(Bridge::SixMedallions.pick()),
        (ZELDA_ARROWS | GANONDORF_ARROWS, true) => {
            Some((Setting::SheikLightArrowsHint, true.into()))
        }
        (TRIALS_DONE, true) => chose(Trials::Done.pick()),
        (OPEN_DOOR, on) => chose(door(on).pick()),
        (CARPENTERS_FREED, true) => chose(GerudoFortress::Freed.pick()),
        (CARPENTERS_FAST, true) => chose(GerudoFortress::Fast.pick()),
        (QUIET_ENEMIES, true) => chose(Enemies::None.pick()),
        (QUIET_ENEMIES, false) => chose(Enemies::Vanilla.pick()),
        (MAGIC_WITH_FIRST_ITEM, on) => Some((Setting::ShuffleMagicMeter, (!on).into())),
        (REDEADS_NO_SONG, on) => Some((Setting::RedeadsNeedSunsSong, (!on).into())),
        (BUNNY_HOOD, on) => {
            let speed = if on { 150 } else { Percent::VANILLA.0 };
            Some((Setting::BunnyHoodSpeed, speed.into()))
        }
        (ONE_BIG_POE, on) => Some((Setting::BigPoeCount, if on { 1 } else { BIG_POES }.into())),
        (ANJU_ONE_CUCCO, on) => Some((Setting::AnjuCuccoCount, if on { 1 } else { CUCCOS }.into())),
        _ => None,
    }
}

/// The option choice `id` reads an old `on` or off as, when it took over a
/// toggle's or a preset's id.
pub fn was_toggle(id: Setting, on: bool) -> Option<&'static str> {
    Some(match (id, on) {
        // The preset cleared Mido and the exit. Off is Closed, so it still
        // wins over a favorite's pick.
        (Setting::OpenForest, true) => OpenForest::Open.word(),
        (Setting::OpenForest, false) => OpenForest::Closed.word(),
        (Setting::RainbowBridge, true) => Bridge::Open.word(),
        (Setting::DoorOfTime, true) => DoorOfTime::Open.word(),
        // Business Scrubs picks which scrubs now: on was all of them.
        (Setting::Scrubs, true) => Scrubs::All.word(),
        (Setting::Scrubs, false) => Scrubs::Off.word(),
        // Gossip stones pick how they speak now: on was always.
        (Setting::Hints, true) => StoneHints::Always.word(),
        (Setting::Hints, false) => StoneHints::Off.word(),
        // Maps and compasses pick where each copy lands now: on moved them to
        // any check.
        (Setting::MapsCompasses, true) => MapsCompasses::Anywhere.word(),
        (Setting::MapsCompasses, false) => MapsCompasses::Vanilla.word(),
        // Dungeon rewards pick where they land now: on dealt them to any check.
        (Setting::DungeonRewards, true) => DungeonRewards::Anywhere.word(),
        (Setting::DungeonRewards, false) => DungeonRewards::Vanilla.word(),
        _ => return None,
    })
}

/// Why old preset `old` became nothing, for the one line the CLI prints.
pub fn dropped(old: &str) -> Option<&'static str> {
    match old {
        CLAIM_CHECK => Some("the Claim Check comes from the pool, so nothing replaces it"),
        CLOCK => Some("the clock runs from the start in every randomizer"),
        _ => None,
    }
}

/// What old preset or toggle `old` on is now, as the CLI takes it.
pub fn renamed(old: &str) -> Option<String> {
    renamed_as(old, true)
}

/// What old preset or toggle `old` set to `on` is now, as the CLI takes it.
pub fn renamed_as(old: &str, on: bool) -> Option<String> {
    if let Some((_, new)) = SPLIT.iter().find(|(id, _)| *id == old) {
        let each = new.iter().map(|id| format!("--setting {id}={on}"));
        return Some(each.collect::<Vec<_>>().join(" "));
    }
    became(old, on).map(|(id, value)| match value.as_str() {
        Some(option) => format!("--setting {id}={option}"),
        None => format!("--setting {id}={value}"),
    })
}

/// Each old preset and toggle in `settings` as the setting it became.
pub fn old_toggles(settings: &mut Settings) {
    // A preset first: it won over the toggle.
    for old in OLD {
        // A choice's value is a string, so only a `true` or `false` is old.
        if !settings.old(old).is_some_and(Value::is_boolean) {
            continue;
        }
        let on = settings.take(old) == Some(true.into());
        if let Some((id, value)) = became(old, on) {
            settings.or_set(id, value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{SettingsVersion, upgrade};
    use super::*;
    use crate::settings::schema;

    /// `old`'s toggles, upgraded.
    fn up(old: &[(&str, bool)]) -> Settings {
        let mut s = Settings::spelled(old.iter().map(|&(id, on)| (id, on.into())));
        upgrade(&mut s, SettingsVersion::CURRENT);
        s
    }

    #[test]
    fn every_old_name_is_read_in_order() {
        let split = SPLIT.map(|(old, _)| old);
        let listed = OLD_PRESETS.iter().chain(&OLD_TOGGLES);
        for name in listed.filter(|n| !split.contains(n)) {
            assert!(OLD.contains(name), "{name}");
        }
    }

    #[test]
    fn business_scrubs_on_or_off_becomes_all_or_off() {
        for (on, pick) in [(true, Scrubs::All), (false, Scrubs::Off)] {
            let mut s = Settings::from([(Setting::Scrubs, on.into())]);
            upgrade(&mut s, SettingsVersion::CURRENT);
            assert_eq!(s, Settings::from([(Setting::Scrubs, pick.into())]));
        }
    }

    #[test]
    fn either_old_light_arrows_hint_becomes_sheiks() {
        let read = |zelda: bool, ganondorf: bool| {
            let mut s = Settings::spelled([
                (ZELDA_ARROWS, zelda.into()),
                (GANONDORF_ARROWS, ganondorf.into()),
            ]);
            upgrade(&mut s, SettingsVersion::CURRENT);
            s
        };
        let sheik = Settings::from([(Setting::SheikLightArrowsHint, true.into())]);
        for (zelda, ganondorf) in [(true, true), (true, false), (false, true)] {
            assert_eq!(read(zelda, ganondorf), sheik, "{zelda} {ganondorf}");
        }
        assert_eq!(read(false, false), Settings::new());
    }

    /// Off says so, as the game's own count.
    #[test]
    fn one_cucco_and_one_big_poe_become_counts() {
        let was = [
            (ANJU_ONE_CUCCO, Setting::AnjuCuccoCount, 7),
            (ONE_BIG_POE, Setting::BigPoeCount, 10),
        ];
        for (old, new, all) in was {
            for (on, count) in [(true, 1), (false, all)] {
                for from in [SettingsVersion::RANDOMIZER, SettingsVersion::CURRENT] {
                    let mut s = Settings::spelled([(old, on.into())]);
                    upgrade(&mut s, from);
                    assert_eq!(s.get(new), Some(&count.into()), "{old} {on} {from:?}");
                    assert_eq!(s.old(old), None);
                }
            }
        }
        assert_eq!(
            renamed(ANJU_ONE_CUCCO).unwrap(),
            "--setting anju-cucco-count=1"
        );
        assert_eq!(renamed(ONE_BIG_POE).unwrap(), "--setting big-poe-count=1");
    }

    /// Each old kind toggle turns on its items, and between them every
    /// Both Ages toggle there was once.
    #[test]
    fn the_kind_toggles_become_one_toggle_per_item() {
        let mut every: Vec<Setting> = AGELESS
            .iter()
            .flat_map(|(_, new)| new.iter().copied())
            .collect();
        every.sort_unstable();
        // The gauntlets came after the split.
        let since = [
            Setting::BothAgesSilverGauntlets,
            Setting::BothAgesGoldenGauntlets,
        ];
        let mut toggles: Vec<_> = (schema().iter())
            .filter(|d| d.section == crate::settings::BOTH_AGES_PLACE.section)
            .map(|d| d.id)
            .filter(|id| !since.contains(id))
            .collect();
        toggles.sort_unstable();
        assert_eq!(every, toggles);
        for (old, new) in AGELESS {
            let on: Settings = new.iter().map(|&id| (id, true.into())).collect();
            assert_eq!(up(&[(old, true)]), on, "{old}");
            assert_eq!(up(&[(old, false)]), Settings::new(), "{old} off");
        }
        // A toggle saved off since stays off.
        let kept = up(&[
            (AGELESS[2].0, true),
            (Setting::BothAgesGoronTunic.word(), false),
        ]);
        assert_eq!(kept.get(Setting::BothAgesGoronTunic), Some(&false.into()));
        assert_eq!(kept.get(Setting::BothAgesZoraTunic), Some(&true.into()));
    }

    /// On dealt every kind of fairy, so it turns on each kind's switch.
    #[test]
    fn the_fairy_toggle_becomes_one_switch_per_kind() {
        let on: Settings = FAIRIES.iter().map(|&id| (id, true.into())).collect();
        assert_eq!(up(&[("fairies", true)]), on);
        assert_eq!(up(&[("fairies", false)]), Settings::new());
        // A kind saved off since stays off.
        let kept = up(&[("fairies", true), (Setting::SongSpotFairies.word(), false)]);
        assert_eq!(kept.get(Setting::SongSpotFairies), Some(&false.into()));
        assert_eq!(kept.get(Setting::GossipStoneFairies), Some(&true.into()));
        let now = FAIRIES
            .iter()
            .map(|id| format!("--setting {id}=true"))
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(renamed("fairies").unwrap(), now);
    }

    /// Magic with the First Item becomes Magic Meter with the
    /// opposite sense, and a file from before it that left it out pooled
    /// the meter, as that toggle's off did.
    #[test]
    fn magic_with_the_first_item_becomes_the_magic_meter_left_out() {
        let saved = |first: Option<bool>, from| {
            let first = first.map(|on| (MAGIC_WITH_FIRST_ITEM, on.into()));
            let mut s = Settings::spelled(first);
            upgrade(&mut s, from);
            assert_eq!(s.old(MAGIC_WITH_FIRST_ITEM), None);
            s.get(Setting::ShuffleMagicMeter).cloned()
        };
        let old = SettingsVersion::EARLY_GRANNY;
        assert_eq!(saved(None, old), Some(true.into()));
        assert_eq!(saved(Some(false), old), Some(true.into()));
        assert_eq!(saved(Some(true), old), Some(false.into()));
        assert_eq!(
            saved(Some(true), SettingsVersion::RANDOMIZER),
            Some(false.into())
        );
        assert_eq!(saved(None, SettingsVersion::CURRENT), None);
        assert_eq!(
            renamed_as(MAGIC_WITH_FIRST_ITEM, true).unwrap(),
            "--setting shuffle-magic-meter=false"
        );
    }

    /// The new toggle has the opposite sense. Left out, a made seed's logic
    /// asked for the song, and a preset takes today's default.
    #[test]
    fn the_redeads_trick_becomes_its_opposite() {
        let saved = |trick: Option<bool>, from, made: bool| {
            let trick = trick.map(|on| (REDEADS_NO_SONG, on.into()));
            let chests = (Setting::Chests.word(), true.into());
            let mut s = Settings::spelled(trick.into_iter().chain([chests]));
            upgrade(&mut s, from);
            if made {
                super::super::keep_deal(&mut s, from);
            }
            assert_eq!(s.old(REDEADS_NO_SONG), None);
            s.get(Setting::RedeadsNeedSunsSong).map(|on| on == true)
        };
        let old = SettingsVersion::CUTSCENES;
        for made in [false, true] {
            assert_eq!(saved(Some(true), old, made), Some(false));
            assert_eq!(saved(Some(false), old, made), Some(true));
            assert_eq!(saved(None, SettingsVersion::CURRENT, made), None);
        }
        assert_eq!(saved(None, old, false), None);
        assert_eq!(saved(None, old, true), Some(true));
        assert_eq!(
            renamed_as(REDEADS_NO_SONG, true).unwrap(),
            "--setting redeads-need-suns-song=false"
        );
    }

    /// On was half again as fast, so it reads as 150, and off as the
    /// game's own speed.
    #[test]
    fn the_bunny_hood_toggle_becomes_its_speed() {
        for (on, speed) in [(true, 150), (false, 100)] {
            for from in [SettingsVersion::RANDOMIZER, SettingsVersion::CURRENT] {
                let mut s = Settings::spelled([(BUNNY_HOOD, on.into())]);
                upgrade(&mut s, from);
                assert_eq!(
                    s.get(Setting::BunnyHoodSpeed),
                    Some(&speed.into()),
                    "{on} {from:?}"
                );
                assert_eq!(s.old(BUNNY_HOOD), None);
            }
        }
        assert_eq!(
            renamed(BUNNY_HOOD).unwrap(),
            "--setting bunny-hood-speed=150"
        );
        // Silent, it ran at Link's own speed, whatever the favorite says now.
        let mut s = Settings::new();
        upgrade(&mut s, SettingsVersion::RANDOMIZER);
        assert_eq!(s.get(Setting::BunnyHoodSpeed), Some(&100.into()));
    }

    #[test]
    fn quiet_enemies_becomes_the_enemies_choice() {
        let is = |e: Enemies| Settings::from([(Setting::Enemies, e.into())]);
        assert_eq!(up(&[(QUIET_ENEMIES, true)]), is(Enemies::None));
        assert_eq!(up(&[(QUIET_ENEMIES, false)]), is(Enemies::Vanilla));
        assert_eq!(renamed(QUIET_ENEMIES).unwrap(), "--setting enemies=none");
    }

    #[test]
    fn the_bridge_toggle_and_the_quest_presets_become_the_win_condition() {
        let is = |new: &[(Setting, &str)]| -> Settings {
            new.iter().map(|&(id, v)| (id, v.into())).collect()
        };
        let six = (Setting::RainbowBridge, "six-medallions");
        let open = (Setting::RainbowBridge, "open");
        let done = (Setting::GanonsTrials, "done");
        assert_eq!(up(&[(BRIDGE_MEDALLIONS, true)]), is(&[six]));
        assert_eq!(up(&[(Setting::RainbowBridge.word(), true)]), is(&[open]));
        // The preset went after the toggle's edits, so it won.
        assert_eq!(
            up(&[
                (Setting::RainbowBridge.word(), true),
                (BRIDGE_MEDALLIONS, true)
            ]),
            is(&[open])
        );
        // The trials leave the bridge as it was: the game's own if unset.
        assert_eq!(up(&[(TRIALS_DONE, true)]), is(&[done]));
        let both = up(&[(TRIALS_DONE, true), (BRIDGE_MEDALLIONS, true)]);
        assert_eq!(both, is(&[six, done]));
        let off = [
            (BRIDGE_MEDALLIONS, false),
            (Setting::RainbowBridge.word(), false),
            (TRIALS_DONE, false),
        ];
        assert_eq!(up(&off), Settings::new());
        let mut current = is(&[open, done]);
        upgrade(&mut current, SettingsVersion::CURRENT);
        assert_eq!(current, is(&[open, done]));
        assert_eq!(
            renamed(BRIDGE_MEDALLIONS).unwrap(),
            "--setting rainbow-bridge=six-medallions"
        );
        assert_eq!(
            renamed(Setting::RainbowBridge.word()).unwrap(),
            "--setting rainbow-bridge=open"
        );
        assert_eq!(
            renamed(TRIALS_DONE).unwrap(),
            "--setting ganons-trials=done"
        );
    }

    /// Open Forest was a toggle that cleared Mido and the exit.
    #[test]
    fn the_forest_toggle_becomes_open_or_closed() {
        let forest = |v: &str| Settings::from([(Setting::OpenForest, v.into())]);
        assert_eq!(up(&[(Setting::OpenForest.word(), true)]), forest("open"));
        assert_eq!(up(&[(Setting::OpenForest.word(), false)]), forest("closed"));
        for pick in ["closed", "exit-only", "open"] {
            let mut current = forest(pick);
            upgrade(&mut current, SettingsVersion::CURRENT);
            assert_eq!(current, forest(pick));
        }
        assert_eq!(
            renamed(Setting::OpenForest.word()).unwrap(),
            "--setting open-forest=open"
        );
        assert_eq!(was_toggle(Setting::OpenForest, false), Some("closed"));
        let moved = Setting::from_word(OPEN_DOOR);
        assert_eq!(moved, None, "its id moved");
    }

    #[test]
    fn the_door_toggle_and_preset_become_the_door_of_time() {
        let door = |v: &str| Settings::from([(Setting::DoorOfTime, v.into())]);
        assert_eq!(up(&[(OPEN_DOOR, true)]), door("open"));
        assert_eq!(up(&[(OPEN_DOOR, false)]), door("closed"));
        assert_eq!(up(&[(DOOR_UP, true)]), door("open"));
        // The preset opened the door whatever the toggle said.
        assert_eq!(up(&[(DOOR_UP, true), (OPEN_DOOR, false)]), door("open"));
        assert_eq!(up(&[(DOOR_UP, false), (OPEN_DOOR, false)]), door("closed"));
        assert_eq!(up(&[(DOOR_UP, false)]), Settings::new());
        let mut current = door("closed");
        upgrade(&mut current, SettingsVersion::CURRENT);
        assert_eq!(current, door("closed"));
        assert_eq!(
            renamed_as(OPEN_DOOR, false).unwrap(),
            "--setting door-of-time=closed"
        );
        assert_eq!(renamed(DOOR_UP).unwrap(), "--setting door-of-time=open");
    }

    /// On dealt the stones and medallions to any check; off left each with
    /// its giver.
    #[test]
    fn the_rewards_toggle_becomes_where_each_reward_lands() {
        let rewards = |v: &str| Settings::from([(Setting::DungeonRewards, v.into())]);
        assert_eq!(
            up(&[(Setting::DungeonRewards.word(), true)]),
            rewards("anywhere")
        );
        assert_eq!(
            up(&[(Setting::DungeonRewards.word(), false)]),
            rewards("vanilla")
        );
        let mut current = rewards("bosses");
        upgrade(&mut current, SettingsVersion::CURRENT);
        assert_eq!(current, rewards("bosses"));
        assert_eq!(
            renamed_as(Setting::DungeonRewards.word(), true).unwrap(),
            "--setting dungeon-rewards=anywhere"
        );
    }

    /// On moved every map and compass to any check; off left each in its own
    /// chest.
    #[test]
    fn the_maps_toggle_becomes_where_each_copy_lands() {
        let maps = |v: &str| Settings::from([(Setting::MapsCompasses, v.into())]);
        assert_eq!(
            up(&[(Setting::MapsCompasses.word(), true)]),
            maps("anywhere")
        );
        assert_eq!(
            up(&[(Setting::MapsCompasses.word(), false)]),
            maps("vanilla")
        );
        let kept = maps("own-dungeon");
        let mut current = kept.clone();
        upgrade(&mut current, SettingsVersion::CURRENT);
        assert_eq!(current, kept);
    }

    #[test]
    fn the_carpenter_presets_become_the_gerudo_fortress() {
        let fortress = |v: &str| Settings::from([(Setting::GerudoFortress, v.into())]);
        assert_eq!(up(&[(CARPENTERS_FREED, true)]), fortress("freed"));
        assert_eq!(up(&[(CARPENTERS_FAST, true)]), fortress("fast"));
        // Freed wins over Fast.
        let both = up(&[(CARPENTERS_FAST, true), (CARPENTERS_FREED, true)]);
        assert_eq!(both, fortress("freed"));
        let off = up(&[(CARPENTERS_FAST, false), (CARPENTERS_FREED, false)]);
        assert_eq!(off, Settings::new());
        assert_eq!(
            renamed(CARPENTERS_FREED).unwrap(),
            "--setting gerudo-fortress=freed"
        );
    }

    #[test]
    fn the_zelda_preset_becomes_met_zelda() {
        let mut s = Settings::spelled([(ZELDA_DONE, true.into())]);
        upgrade(&mut s, SettingsVersion::CURRENT);
        assert_eq!(s, Settings::from([(Setting::MetZelda, true.into())]));
        let mut off = Settings::spelled([(ZELDA_DONE, false.into())]);
        upgrade(&mut off, SettingsVersion::CURRENT);
        assert_eq!(off, Settings::new());
        assert_eq!(renamed(ZELDA_DONE).unwrap(), "--setting met-zelda=true");
    }

    #[test]
    fn the_claim_check_preset_goes_with_a_note() {
        for on in [true, false] {
            let mut s = Settings::spelled([(CLAIM_CHECK, on.into())]);
            upgrade(&mut s, SettingsVersion::CURRENT);
            assert_eq!(s, Settings::new());
        }
        assert_eq!(renamed(CLAIM_CHECK), None);
        assert!(dropped(CLAIM_CHECK).unwrap().contains("pool"));
        assert_eq!(dropped(BRIDGE_UP), None);
    }

    #[test]
    fn the_clock_preset_goes_with_a_note() {
        for on in [true, false] {
            let mut s = Settings::spelled([(CLOCK, on.into())]);
            upgrade(&mut s, SettingsVersion::CURRENT);
            assert_eq!(s, Settings::new());
        }
        assert_eq!(renamed(CLOCK), None);
        assert!(dropped(CLOCK).unwrap().contains("randomizer"));
    }
}
