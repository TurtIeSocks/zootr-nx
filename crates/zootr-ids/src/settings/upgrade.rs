//! Settings saved by older versions, read as the current ones.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::difficulty::Percent;
use super::{
    BIG_POES, Beans, Bombchus, BossKeys, Bridge, CUCCOS, DoorOfTime, DungeonKeys, DungeonRewards,
    Enemies, Frogs, GerudoFortress, MapsCompasses, OpenForest, Pick, Scrubs, Settings, Sizes, Skip,
    StoneHints, Trials,
};

use crate::prices::{Mode, Part, Seller};
use crate::settings::Setting;
use crate::starting::{self, Start};
use crate::vocab::Item;

/// The one price every Business Scrub asked, and every merchant check
/// (or `vanilla`, each his own), before each seller's price block.
const SCRUB_PRICE: &str = "scrub-price";
const MERCHANT_PRICE: &str = "merchant-price";

/// The toggle that left every item in place, before it became
/// [`SHUFFLE_ITEMS`] with the opposite sense.
const VANILLA_CHESTS: &str = "vanilla-chests";

/// The hidden toggle that shuffled items at all, before every seed did.
/// Off, every check kept its own item. Defaulted off with the rest, so
/// a seed with Chests on kept every chest's item (#531).
const SHUFFLE_ITEMS: &str = "shuffle-items";

/// The toggle that gave bombchus their own cap, before [`Setting::Bombchus`] chose
/// between that, the bomb bag's and Bombchu Bags.
const FREE_BOMBCHUS: &str = "free-bombchus";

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
/// runs ([`super::randomized`]).
const CLOCK: &str = "clock";

/// The preset that started with Zelda met, before [`Setting::MetZelda`].
const ZELDA_DONE: &str = "zelda-done";

/// The toggle that hid enemies for the harness's seeds, before
/// [`Setting::Enemies`] chose None.
const QUIET_ENEMIES: &str = "quiet-enemies";

/// The toggle that let the first magic item turn the meter on, before
/// [`Setting::ShuffleMagicMeter`] with the opposite sense. Its off pooled the
/// Magic Meter, and was the default.
const MAGIC_WITH_FIRST_ITEM: &str = "magic-with-first-item";

/// The toggle that had Link run half again as fast in the Bunny Hood,
/// before [`Setting::BunnyHoodSpeed`] said how fast.
const BUNNY_HOOD: &str = "bunny-hood";

/// The toggle that had Anju want one cucco, before [`Setting::AnjuCuccoCount`] counted
/// them.
const ANJU_ONE_CUCCO: &str = "anju-one-cucco";

/// The toggle that had the first Big Poe sold pay both rewards, before
/// [`Setting::BigPoeCount`] counted them.
const ONE_BIG_POE: &str = "one-big-poe";

/// The toggles that opened items to both ages by kind, before one toggle
/// per item, and the Both Ages toggles each became.
const SPLIT: [(&str, &[Setting]); 3] = [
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
pub const OLD_TOGGLES: [&str; 10] = [
    BRIDGE_MEDALLIONS,
    QUIET_ENEMIES,
    OPEN_DOOR,
    MAGIC_WITH_FIRST_ITEM,
    BUNNY_HOOD,
    ANJU_ONE_CUCCO,
    ONE_BIG_POE,
    SPLIT[0].0,
    SPLIT[1].0,
    SPLIT[2].0,
];

/// Each old preset and toggle, in the order the upgrade reads them: where
/// two set one choice, the first wins.
const OLD: [&str; 20] = [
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
        (TRIALS_DONE, true) => chose(Trials::Done.pick()),
        (OPEN_DOOR, on) => chose(door(on).pick()),
        (CARPENTERS_FREED, true) => chose(GerudoFortress::Freed.pick()),
        (CARPENTERS_FAST, true) => chose(GerudoFortress::Fast.pick()),
        (QUIET_ENEMIES, true) => chose(Enemies::None.pick()),
        (QUIET_ENEMIES, false) => chose(Enemies::Vanilla.pick()),
        (MAGIC_WITH_FIRST_ITEM, on) => Some((Setting::ShuffleMagicMeter, (!on).into())),
        (BUNNY_HOOD, on) => Some((Setting::BunnyHoodSpeed, if on { 150 } else { 100 }.into())),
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

/// Toggles that started a new game with items, before the starting
/// inventory, and the items each became.
const STARTING: [(&str, &[Item]); 9] = [
    ("start-kokiri-sword", &[Item::KokiriSword]),
    ("start-deku-shield", &[Item::DekuShield]),
    ("start-slingshot", &[Item::Slingshot]),
    ("start-bomb-bag", &[Item::BombBag]),
    ("start-fairy-ocarina", &[Item::FairyOcarina]),
    (
        "warp-kit",
        &[
            Item::FairyOcarina,
            Item::MinuetOfForest,
            Item::BoleroOfFire,
            Item::SerenadeOfWater,
            Item::RequiemOfSpirit,
            Item::NocturneOfShadow,
            Item::PreludeOfLight,
        ],
    ),
    ("nut-bag", &[Item::NutBag]),
    ("stick-bag", &[Item::StickBag]),
    ("magic", &[Item::MagicMeter]),
];

/// Which defaults a file's settings were saved under, kept in the file
/// beside them. A file without one is from before the defaults went
/// vanilla.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SettingsVersion(u32);

impl SettingsVersion {
    /// The randomizer's defaults ([`randomizer_defaults`]).
    pub const RANDOMIZER: Self = Self(1);
    /// Every setting at the game's own behavior.
    pub const VANILLA: Self = Self(2);
    /// Items always shuffle: [`SHUFFLE_ITEMS`] is gone.
    pub const SHUFFLED: Self = Self(3);
    /// The bean seller left [`Setting::Merchants`] for [`Setting::Beans`].
    pub const BEANS: Self = Self(4);
    /// The temples' boss keys left [`Setting::Keys`] for [`Setting::BossKeys`].
    pub const BOSS_KEYS: Self = Self(5);
    /// Granny's shop opens early only with [`Setting::EarlyGranny`] on.
    pub const EARLY_GRANNY: Self = Self(6);
    /// [`MAGIC_WITH_FIRST_ITEM`] became [`Setting::ShuffleMagicMeter`], off by
    /// default as the game plays.
    pub const MAGIC_METER: Self = Self(7);
    /// What every seed did became settings, off by default:
    /// [`super::favorites::COMFORTS`].
    pub const COMFORTS: Self = Self(8);
    /// So did Return to Start, the last of them.
    pub const RETURN: Self = Self(9);
    /// The frogs' two heart pieces left [`Setting::NpcGifts`] for [`Setting::Frogs`].
    pub const FROGS: Self = Self(10);
    /// [`Setting::OpenForest`] left adult Mido to [`Setting::OpenForestAdult`].
    pub const FOREST_BY_AGE: Self = Self(11);
    /// A randomizer's ammo comes in packs of one size ([`Setting::PackSizes`]).
    pub const PACKS: Self = Self(12);
    pub const CURRENT: Self = Self::PACKS;

    /// What a file that names no version was saved under.
    pub fn unwritten() -> Self {
        Self::RANDOMIZER
    }
}

/// A new file's settings are current.
impl Default for SettingsVersion {
    fn default() -> Self {
        Self::CURRENT
    }
}

/// A settings map saved before the vanilla defaults that set nothing, as
/// it loads now: the defaults of its day, and what every seed did.
#[cfg(any(test, feature = "fixture"))]
pub fn before_vanilla() -> Settings {
    let mut settings = Settings::new();
    upgrade(&mut settings, SettingsVersion::RANDOMIZER);
    settings
}

/// Every setting the defaults had on before they went vanilla, at its value
/// then. The Randomizer favorite started as these and has changed since, so
/// they're written out here: an old seed takes nothing newer. The hood ran at
/// Link's own speed.
fn randomizer_defaults() -> Settings {
    let start = Start::of(&[Item::MasterSword]);
    Settings::from([
        (Setting::Chests, true.into()),
        (Setting::Scrubs, Scrubs::All.into()),
        (Setting::ProgressiveItems, true.into()),
        (Setting::QuietNavi, true.into()),
        (Setting::Skip(Skip::Intro), true.into()),
        (Setting::Skip(Skip::Arrivals), true.into()),
        (Setting::Menus, true.into()),
        (Setting::NoTutorials, true.into()),
        (Setting::NoPickupTexts, true.into()),
        (Setting::DoorOfTime, DoorOfTime::Open.into()),
        (Setting::Bombchus, Bombchus::Free.into()),
        (Setting::BunnyHoodSpeed, Percent::VANILLA.0.into()),
        (
            Setting::StartInventory,
            serde_json::to_value(start).expect("a map"),
        ),
    ])
}

/// Keeps the game's packs in the `settings` of a seed made before
/// [`Setting::PackSizes`], saved under `from`: its deal holds them. A preset without
/// the setting takes today's default instead.
pub fn keep_packs(settings: &mut Settings, from: SettingsVersion) {
    if from < SettingsVersion::PACKS && super::randomized(settings) {
        settings.or_set(Setting::PackSizes, Sizes::Vanilla);
    }
}

/// Brings saved `settings` (the config, a history entry, a share code),
/// saved under `from`'s defaults, up to date, so an old seed builds as it
/// did. True when they shuffled nothing ([`SHUFFLE_ITEMS`] off), which a
/// seed now keeps as its `vanilla` extra.
pub fn upgrade(settings: &mut Settings, from: SettingsVersion) -> bool {
    let vanilla = settings.take(VANILLA_CHESTS).map(|v| v == true);
    let shuffled = settings.take(SHUFFLE_ITEMS).map(|v| v == true);
    let kept = from < SettingsVersion::SHUFFLED
        && !shuffled
            .or(vanilla.map(|v| !v))
            .unwrap_or(from < SettingsVersion::VANILLA);
    if let Some(free) = settings.take(FREE_BOMBCHUS) {
        let chosen = match free == true {
            true => Bombchus::Free,
            false => Bombchus::BombBag,
        };
        settings.or_set(Setting::Bombchus, chosen);
    }
    // Left out, the first magic item didn't turn the meter on.
    if from < SettingsVersion::MAGIC_METER && settings.old(MAGIC_WITH_FIRST_ITEM).is_none() {
        settings.or_set(Setting::ShuffleMagicMeter, true);
    }
    old_toggles(settings);
    for (old, new) in SPLIT {
        if settings.take(old) == Some(true.into()) {
            for id in new {
                settings.or_set(*id, true);
            }
        }
    }
    if let Some(start) = settings.get_mut(Setting::StartInventory) {
        starting::upgrade(start);
    }
    let on: Vec<&[Item]> = (STARTING.iter())
        .filter_map(|(id, items)| (settings.take(id)? == true).then_some(*items))
        .collect();
    // One that doesn't read stays as it is: making the seed says why.
    if !on.is_empty()
        && let Ok(mut start) = Start::from_settings(settings)
    {
        for &item in on.into_iter().flatten() {
            start.at_least(item, 1);
        }
        let value = serde_json::to_value(start).expect("a map");
        settings.set(Setting::StartInventory, value);
    }
    // One price for all became the block's Fixed. A merchant's own price
    // is the block's default, Vanilla, so `vanilla` leaves nothing.
    for (old, seller) in [
        (SCRUB_PRICE, Seller::Scrub),
        (MERCHANT_PRICE, Seller::Merchant),
    ] {
        let price = settings.take(old);
        if let Some(n) = price
            .as_ref()
            .and_then(Value::as_str)
            .and_then(|p| p.parse::<i32>().ok())
        {
            settings.or_set(seller.id(Part::Mode), Mode::Fixed);
            settings.or_set(seller.id(Part::Fixed), n);
        }
    }
    // Merchants dealt the bean seller's check too.
    if from < SettingsVersion::BEANS && settings.get(Setting::Merchants) == Some(&true.into()) {
        settings.or_set(Setting::Beans, Beans::Shuffled);
    }
    // Keys dealt the boss keys too.
    let bosses = BossKeys::following(super::chosen::<DungeonKeys>(settings, Setting::Keys));
    if from < SettingsVersion::BOSS_KEYS && bosses != BossKeys::default() {
        settings.or_set(Setting::BossKeys, bosses);
    }
    // Merchants opened Granny's shop from the start.
    if from < SettingsVersion::EARLY_GRANNY
        && settings.get(Setting::Merchants) == Some(&true.into())
    {
        settings.or_set(Setting::EarlyGranny, true);
    }
    if from < SettingsVersion::FROGS {
        frogs_with_gifts(settings);
    }
    // Open Forest moved adult Mido aside too. Its `true` reads as Open by now.
    let forest = super::chosen::<OpenForest>(settings, Setting::OpenForest);
    if from < SettingsVersion::FOREST_BY_AGE && forest == OpenForest::Open {
        settings.or_set(Setting::OpenForestAdult, true);
    }
    if from < SettingsVersion::RETURN {
        settings.or_set(Setting::ReturnToStart, true);
    }
    if from < SettingsVersion::COMFORTS {
        for id in super::favorites::COMFORTS {
            settings.or_set(id, true);
        }
        // Every seed dropped Biggoron's wait too.
        settings.or_set(Setting::BiggoronNoClock, true);
    }
    // A setting left at the randomizer's default keeps it.
    if from < SettingsVersion::VANILLA {
        settings.fill(randomizer_defaults());
    }
    kept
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

/// NPC Gifts dealt the frogs' heart pieces too, before [`Setting::Frogs`].
pub fn frogs_with_gifts(settings: &mut Settings) {
    if settings.get(Setting::NpcGifts) == Some(&true.into()) {
        let hearts = Frogs::HeartPieces.word();
        settings.or_set(Setting::Frogs, hearts);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{place, schema};

    #[test]
    fn business_scrubs_on_or_off_becomes_all_or_off() {
        for (on, pick) in [(true, Scrubs::All), (false, Scrubs::Off)] {
            let mut s = Settings::from([(Setting::Scrubs, on.into())]);
            upgrade(&mut s, SettingsVersion::CURRENT);
            assert_eq!(s, Settings::from([(Setting::Scrubs, pick.into())]));
        }
    }

    /// The defaults as they were, to the setting: one the Randomizer
    /// favorite took on since stays out of a seed made before it.
    #[test]
    fn settings_from_before_the_vanilla_defaults_take_only_what_was_on_then() {
        let start = Start::of(&[Item::MasterSword]);
        let want = Settings::from([
            (Setting::Chests, true.into()),
            (Setting::Scrubs, Scrubs::All.into()),
            (Setting::ProgressiveItems, true.into()),
            (Setting::QuietNavi, true.into()),
            (Setting::Skip(Skip::Intro), true.into()),
            (Setting::Skip(Skip::Arrivals), true.into()),
            (Setting::Menus, true.into()),
            (Setting::NoTutorials, true.into()),
            (Setting::NoPickupTexts, true.into()),
            (Setting::DoorOfTime, DoorOfTime::Open.into()),
            (Setting::Bombchus, Bombchus::Free.into()),
            (Setting::BunnyHoodSpeed, 100.into()),
            (
                Setting::StartInventory,
                serde_json::to_value(start).unwrap(),
            ),
            // What every seed did, a setting since.
            (Setting::ShuffleMagicMeter, true.into()),
            (Setting::BiggoronNoClock, true.into()),
            (Setting::KeepProgress, true.into()),
            (Setting::KeyColors, true.into()),
            (Setting::MenuCycling, true.into()),
            (Setting::RandomizerTab, true.into()),
            (Setting::ReturnToStart, true.into()),
        ]);
        assert_eq!(before_vanilla(), want);
    }

    /// Every seed dropped Biggoron's wait until it was a setting, first
    /// released after [`SettingsVersion::EARLY_GRANNY`].
    #[test]
    fn older_settings_keep_no_clock_for_biggoron() {
        let saved = |from| {
            let mut s = Settings::new();
            upgrade(&mut s, from);
            s.get(Setting::BiggoronNoClock).cloned()
        };
        assert_eq!(saved(SettingsVersion::VANILLA), Some(true.into()));
        assert_eq!(saved(SettingsVersion::EARLY_GRANNY), Some(true.into()));
        assert_eq!(saved(SettingsVersion::COMFORTS), None);
        let mut off = Settings::from([(Setting::BiggoronNoClock, false.into())]);
        upgrade(&mut off, SettingsVersion::EARLY_GRANNY);
        assert_eq!(off.get(Setting::BiggoronNoClock), Some(&false.into()));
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

    #[test]
    fn one_price_for_all_becomes_the_block_s_fixed_price() {
        let upgraded = |pairs: &[(&str, &str)]| {
            let mut s = Settings::spelled(pairs.iter().map(|&(id, v)| (id, v.into())));
            upgrade(&mut s, SettingsVersion::CURRENT);
            s
        };
        let fixed = |seller: Seller, n: i32| {
            Settings::from([
                (seller.id(Part::Mode), "fixed".into()),
                (seller.id(Part::Fixed), n.into()),
            ])
        };
        assert_eq!(upgraded(&[(SCRUB_PRICE, "90")]), fixed(Seller::Scrub, 90));
        assert_eq!(
            upgraded(&[(MERCHANT_PRICE, "20")]),
            fixed(Seller::Merchant, 20)
        );
        assert_eq!(upgraded(&[(MERCHANT_PRICE, "vanilla")]), Settings::new());
        // A block already set wins.
        let mut both = fixed(Seller::Scrub, 60);
        both.lay(Settings::spelled([(SCRUB_PRICE, "10".into())]));
        upgrade(&mut both, SettingsVersion::CURRENT);
        assert_eq!(both, fixed(Seller::Scrub, 60));
    }

    /// `old`'s toggles, upgraded.
    fn up(old: &[(&str, bool)]) -> Settings {
        let mut s = Settings::spelled(old.iter().map(|&(id, on)| (id, on.into())));
        upgrade(&mut s, SettingsVersion::CURRENT);
        s
    }

    /// Each old kind toggle turns on its items, and between them every
    /// Both Ages toggle there was once.
    #[test]
    fn the_kind_toggles_become_one_toggle_per_item() {
        let mut every: Vec<Setting> = SPLIT
            .iter()
            .flat_map(|(_, new)| new.iter().copied())
            .collect();
        every.sort_unstable();
        // The gauntlets came after the split.
        let since = [
            Setting::BothAgesSilverGauntlets,
            Setting::BothAgesGoldenGauntlets,
        ];
        let mut toggles: Vec<_> = (schema().into_iter())
            .filter(|d| d.section == place::BOTH_AGES.section)
            .map(|d| d.id)
            .filter(|id| !since.contains(id))
            .collect();
        toggles.sort_unstable();
        assert_eq!(every, toggles);
        for (old, new) in SPLIT {
            let on: Settings = new.iter().map(|&id| (id, true.into())).collect();
            assert_eq!(up(&[(old, true)]), on, "{old}");
            assert_eq!(up(&[(old, false)]), Settings::new(), "{old} off");
        }
        // A toggle saved off since stays off.
        let kept = up(&[
            (SPLIT[2].0, true),
            (Setting::BothAgesGoronTunic.word(), false),
        ]);
        assert_eq!(kept.get(Setting::BothAgesGoronTunic), Some(&false.into()));
        assert_eq!(kept.get(Setting::BothAgesZoraTunic), Some(&true.into()));
    }

    /// Magic with the First Item becomes Shuffle the Magic Meter with the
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

    /// Merchants on from before Beans deals the bean seller's check still,
    /// and a newer Merchants on doesn't.
    #[test]
    fn old_merchants_shuffle_the_beans_too() {
        let saved = |from| {
            let mut s = Settings::from([(Setting::Merchants, true.into())]);
            upgrade(&mut s, from);
            s.get(Setting::Beans).cloned()
        };
        let shuffled = Some(Beans::Shuffled.into());
        assert_eq!(saved(SettingsVersion::SHUFFLED), shuffled);
        assert_eq!(saved(SettingsVersion::BEANS), None);
        let mut off = Settings::from([(Setting::Merchants, false.into())]);
        upgrade(&mut off, SettingsVersion::SHUFFLED);
        assert_eq!(off.get(Setting::Beans), None);
    }

    /// NPC Gifts on from before Frogs still deals their heart pieces, and a
    /// newer NPC Gifts on doesn't.
    #[test]
    fn old_gifts_shuffle_the_frogs_heart_pieces_too() {
        let saved = |on: bool, from| {
            let mut s = Settings::from([(Setting::NpcGifts, on.into())]);
            upgrade(&mut s, from);
            s.get(Setting::Frogs).cloned()
        };
        let hearts = Some(Frogs::HeartPieces.into());
        assert_eq!(saved(true, SettingsVersion::RETURN), hearts);
        assert_eq!(saved(false, SettingsVersion::RETURN), None);
        assert_eq!(saved(true, SettingsVersion::FROGS), None);
    }

    /// Merchants on from before Early Granny's Shop keeps her shop open
    /// from the start, and a newer Merchants on doesn't.
    #[test]
    fn old_merchants_open_grannys_shop_early() {
        let saved = |from| {
            let mut s = Settings::from([(Setting::Merchants, true.into())]);
            upgrade(&mut s, from);
            s.get(Setting::EarlyGranny).cloned()
        };
        assert_eq!(saved(SettingsVersion::BEANS), Some(true.into()));
        assert_eq!(saved(SettingsVersion::BOSS_KEYS), Some(true.into()));
        assert_eq!(saved(SettingsVersion::EARLY_GRANNY), None);
    }

    /// Open Forest on from before it split by age keeps adult Mido out of
    /// the way too, and a newer Open Forest on doesn't.
    #[test]
    fn old_open_forest_opens_it_for_both_ages() {
        let saved = |on: bool, from| {
            let mut s = Settings::from([(Setting::OpenForest, on.into())]);
            upgrade(&mut s, from);
            s.get(Setting::OpenForestAdult).cloned()
        };
        assert_eq!(saved(true, SettingsVersion::FROGS), Some(true.into()));
        assert_eq!(saved(true, SettingsVersion::RANDOMIZER), Some(true.into()));
        assert_eq!(saved(false, SettingsVersion::FROGS), None);
        assert_eq!(saved(true, SettingsVersion::FOREST_BY_AGE), None);
    }

    /// Keys from before Boss Keys put the boss keys where they put the
    /// small keys, and a newer Keys leaves them alone.
    #[test]
    fn old_keys_take_the_boss_keys_along() {
        let saved = |keys: DungeonKeys, from| {
            let mut s = Settings::from([(Setting::Keys, keys.into())]);
            upgrade(&mut s, from);
            s.get(Setting::BossKeys).cloned()
        };
        let old = SettingsVersion::BEANS;
        let is = |b: BossKeys| Some(b.into());
        assert_eq!(saved(DungeonKeys::Rings, old), is(BossKeys::Shuffled));
        assert_eq!(saved(DungeonKeys::Singles, old), is(BossKeys::Shuffled));
        assert_eq!(saved(DungeonKeys::Mixed, old), is(BossKeys::Shuffled));
        assert_eq!(saved(DungeonKeys::Start, old), is(BossKeys::Start));
        assert_eq!(saved(DungeonKeys::Vanilla, old), None);
        assert_eq!(saved(DungeonKeys::Rings, SettingsVersion::BOSS_KEYS), None);
        // A Boss Keys already saved stays.
        let mut kept = Settings::from([
            (Setting::Keys, DungeonKeys::Rings.into()),
            (Setting::BossKeys, BossKeys::Vanilla.into()),
        ]);
        upgrade(&mut kept, old);
        let vanilla = is(BossKeys::Vanilla);
        assert_eq!(kept.get(Setting::BossKeys).cloned(), vanilla);
    }

    /// Every word an old starting toggle became is one `--start` takes.
    #[test]
    fn quiet_enemies_becomes_the_enemies_choice() {
        let is = |e: Enemies| Settings::from([(Setting::Enemies, e.into())]);
        assert_eq!(up(&[(QUIET_ENEMIES, true)]), is(Enemies::None));
        assert_eq!(up(&[(QUIET_ENEMIES, false)]), is(Enemies::Vanilla));
        assert_eq!(renamed(QUIET_ENEMIES).unwrap(), "--setting enemies=none");
    }

    #[test]
    fn a_new_game_can_start_with_what_every_old_toggle_gave() {
        for item in STARTING.iter().flat_map(|(_, items)| *items) {
            assert!(starting::startable(item.word()).is_ok(), "{item}");
        }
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

    #[test]
    fn free_bombchus_becomes_the_bombchus_choice() {
        let up = |free: bool| {
            let mut s = Settings::spelled([(FREE_BOMBCHUS, free.into())]);
            upgrade(&mut s, SettingsVersion::CURRENT);
            s
        };
        let chosen = |v: &str| Settings::from([(Setting::Bombchus, v.into())]);
        assert_eq!(up(true), chosen("free"));
        assert_eq!(up(false), chosen("bomb-bag"));
    }

    #[test]
    fn shuffle_items_off_before_it_went_reads_as_kept_items() {
        let up = |id: &str, on: bool, from: SettingsVersion| {
            let mut s = Settings::spelled([(id, on.into())]);
            let kept = upgrade(&mut s, from);
            assert_eq!(s.old(id), None, "{s:?}");
            kept
        };
        let v = SettingsVersion::VANILLA;
        assert!(up(VANILLA_CHESTS, true, v) && !up(VANILLA_CHESTS, false, v));
        assert!(up(SHUFFLE_ITEMS, false, v) && !up(SHUFFLE_ITEMS, true, v));
        assert!(!up(SHUFFLE_ITEMS, false, SettingsVersion::CURRENT));
        // Unset, it defaulted off under the vanilla defaults (#531), on
        // under the randomizer's.
        assert!(upgrade(&mut Settings::new(), v));
        assert!(!upgrade(&mut Settings::new(), SettingsVersion::RANDOMIZER));
        assert!(!upgrade(&mut Settings::new(), SettingsVersion::CURRENT));
    }

    #[test]
    fn starting_toggles_become_the_starting_inventory() {
        let mut s = Settings::spelled([
            ("start-kokiri-sword", true.into()),
            ("start-slingshot", false.into()),
            ("start-bomb-bag", true.into()),
            ("warp-kit", true.into()),
            ("magic", true.into()),
            (
                Setting::StartInventory.word(),
                serde_json::json!({ "bombs": 20 }),
            ),
        ]);
        upgrade(&mut s, SettingsVersion::CURRENT);
        let start = Start::from_settings(&s).unwrap();
        let words: Vec<_> = start.0.keys().map(String::as_str).collect();
        assert_eq!(words.len(), 11, "{words:?}");
        for item in [
            Item::KokiriSword,
            Item::FairyOcarina,
            Item::PreludeOfLight,
            Item::MagicMeter,
        ] {
            assert_eq!(start.count(item), 1, "{item}");
        }
        assert_eq!(start.count(Item::Bombs), 20);
        assert!(!start.holds(Item::Slingshot));
        assert_eq!(s.len(), 1, "{s:?}");
    }

    /// An inventory that doesn't read stays as saved, so making the seed
    /// says what's wrong with it.
    #[test]
    fn starting_toggles_leave_an_unreadable_inventory_alone() {
        let bad = serde_json::json!({ "fake-item": 1 });
        let mut s = Settings::spelled([
            ("start-kokiri-sword", true.into()),
            (Setting::StartInventory.word(), bad.clone()),
        ]);
        upgrade(&mut s, SettingsVersion::CURRENT);
        assert_eq!(s.get(Setting::StartInventory), Some(&bad));
        assert!(Start::from_settings(&s).is_err());
    }
}
