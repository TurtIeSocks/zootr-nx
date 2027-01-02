//! Settings saved by older versions, read as the current ones.

mod cutscenes;
mod keys;
mod souls;
mod toggles;
mod version;

use serde_json::Value;

use super::{
    Beans, Bombchus, BossKeys, ChildStory, DoorOfTime, DungeonKeys, Frogs, OpenForest, Settings,
    Sizes,
};

use crate::prices::{Mode, Part, Seller};
use crate::settings::Setting;
use crate::starting::{self, Start};
use crate::vocab::Item;

pub use cutscenes::old_skips;
pub use keys::old_keys;
use toggles::{MAGIC_WITH_FIRST_ITEM, SPLIT};
pub use toggles::{
    OLD_PRESETS, OLD_TOGGLES, dropped, old_toggles, renamed, renamed_as, was_toggle,
};
pub use version::SettingsVersion;
#[cfg(any(test, feature = "fixture"))]
pub use version::before_vanilla;
use version::randomizer_defaults;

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

/// Keeps what the `settings` of a seed saved under `from` were dealt with and
/// didn't say: the game's packs before [`Setting::PackSizes`], and the Sun's
/// Song for ReDeads before [`Setting::RedeadsNeedSunsSong`]. A preset without
/// either setting takes today's default instead.
pub fn keep_deal(settings: &mut Settings, from: SettingsVersion) {
    if !super::randomized(settings) {
        return;
    }
    if from < SettingsVersion::PACKS {
        settings.or_set(Setting::PackSizes, Sizes::Vanilla);
    }
    if from < SettingsVersion::REDEADS {
        settings.or_set(Setting::RedeadsNeedSunsSong, true);
    }
}

/// Whether a seed with `settings`, saved under `from`, was dealt while beaten
/// bosses brought Zelda's escape: a stone may lie behind it. Settings with no
/// seed take the stones.
pub fn boss_moat(settings: &Settings, from: SettingsVersion) -> bool {
    from < SettingsVersion::MOAT_STONES && super::randomized(settings)
}

/// Whether a seed with `settings`, saved under `from`, was dealt while a
/// Closed Door of Time asked for no song: the song may lie behind it.
pub fn songless_door(settings: &Settings, from: SettingsVersion) -> bool {
    (SettingsVersion::MOAT_STONES..SettingsVersion::STORY_NEEDS).contains(&from)
        && super::chosen::<DoorOfTime>(settings, Setting::DoorOfTime) == DoorOfTime::Closed
        && super::randomized(settings)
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
    old_skips(settings, from);
    old_toggles(settings);
    old_keys(settings);
    souls::groups(settings);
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
        settings.set(Setting::StartInventory, &start);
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
    if from < SettingsVersion::GRASS_KINDS {
        grass_kinds(settings);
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
    // The stones brought Zelda's escape in every randomizer.
    if from < SettingsVersion::STORY_NEEDS && super::randomized(settings) {
        settings.or_set(Setting::ChildStoryNeeds, ChildStory::Stones);
    }
    breakables_blast(settings, from);
    kept
}

/// A blast counted as breaking a breakable in every seed, until Pro made it
/// [`Setting::ExplosivesBreakables`]. A seed made before it keeps counting.
pub fn breakables_blast(settings: &mut Settings, from: SettingsVersion) {
    if from < SettingsVersion::EXPLOSIVE_BREAKABLES && super::randomized(settings) {
        settings.or_set(Setting::ExplosivesBreakables, true);
    }
}

/// NPC Gifts dealt the frogs' heart pieces too, before [`Setting::Frogs`].
pub fn frogs_with_gifts(settings: &mut Settings) {
    if settings.get(Setting::NpcGifts) == Some(&true.into()) {
        let hearts = Frogs::HeartPieces.word();
        settings.or_set(Setting::Frogs, hearts);
    }
}

/// Grass dealt every kind of shrub under [`Setting::Grass`], before the tall
/// ones and Hyrule Field's each took a toggle of their own.
pub fn grass_kinds(settings: &mut Settings) {
    if settings.get(Setting::Grass) == Some(&true.into()) {
        for id in [Setting::TallGrass, Setting::FieldGrass] {
            settings.or_set(id, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    /// Grass on from before it split by kind deals every kind, and a newer
    /// Grass on deals only its own.
    #[test]
    fn old_grass_shuffles_every_kind_too() {
        let saved = |on: bool, from| {
            let mut s = Settings::from([(Setting::Grass, on.into())]);
            upgrade(&mut s, from);
            [Setting::TallGrass, Setting::FieldGrass].map(|id| s.get(id).cloned())
        };
        let every = [Some(true.into()), Some(true.into())];
        assert_eq!(saved(true, SettingsVersion::STORY_NEEDS), every);
        assert_eq!(saved(false, SettingsVersion::STORY_NEEDS), [None, None]);
        assert_eq!(saved(true, SettingsVersion::GRASS_KINDS), [None, None]);
        // A kind saved off since stays off.
        let mut kept = Settings::from([
            (Setting::Grass, true.into()),
            (Setting::FieldGrass, false.into()),
        ]);
        upgrade(&mut kept, SettingsVersion::STORY_NEEDS);
        assert_eq!(kept.get(Setting::FieldGrass), Some(&false.into()));
        assert_eq!(kept.get(Setting::TallGrass), Some(&true.into()));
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
        let saved = |keys: &str, from| {
            let mut s = Settings::from([(Setting::Keys, keys.into())]);
            upgrade(&mut s, from);
            s.get(Setting::BossKeys).cloned()
        };
        let old = SettingsVersion::BEANS;
        let is = |b: BossKeys| Some(b.into());
        for shuffled in ["rings", "singles", "mixed"] {
            assert_eq!(saved(shuffled, old), is(BossKeys::Anywhere), "{shuffled}");
        }
        assert_eq!(saved(DungeonKeys::Start.word(), old), is(BossKeys::Start));
        assert_eq!(saved(DungeonKeys::Vanilla.word(), old), None);
        assert_eq!(saved("rings", SettingsVersion::BOSS_KEYS), None);
        // A Boss Keys already saved stays.
        let mut kept = Settings::from([
            (Setting::Keys, "rings".into()),
            (Setting::BossKeys, BossKeys::Vanilla.into()),
        ]);
        upgrade(&mut kept, old);
        let vanilla = is(BossKeys::Vanilla);
        assert_eq!(kept.get(Setting::BossKeys).cloned(), vanilla);
    }

    /// Every word an old starting toggle became is one `--start` takes.
    #[test]
    fn a_new_game_can_start_with_what_every_old_toggle_gave() {
        for item in STARTING.iter().flat_map(|(_, items)| *items) {
            assert!(starting::startable(item.word()).is_ok(), "{item}");
        }
    }

    /// A blast counted as breaking a breakable in every seed, until Pro made
    /// it a setting: an older randomizer's seed keeps it, a newer one doesn't,
    /// and a vanilla seed never does.
    #[test]
    fn old_randomizers_still_count_a_blast_as_breaking_a_breakable() {
        let saved = |from| {
            let mut s = Settings::from([(Setting::Chests, true.into())]);
            upgrade(&mut s, from);
            s.get(Setting::ExplosivesBreakables).cloned()
        };
        let on = Some(true.into());
        assert_eq!(
            saved(SettingsVersion::STORY_NEEDS),
            on,
            "a seed from before"
        );
        assert_eq!(saved(SettingsVersion::CURRENT), None, "a seed from after");
        let vanilla = Settings::from([(Setting::Chests, false.into())]);
        let mut vanilla = vanilla;
        upgrade(&mut vanilla, SettingsVersion::STORY_NEEDS);
        assert_eq!(vanilla.get(Setting::ExplosivesBreakables), None);
        // A saved off stays off.
        let mut off = Settings::from([
            (Setting::Chests, true.into()),
            (Setting::ExplosivesBreakables, false.into()),
        ]);
        upgrade(&mut off, SettingsVersion::STORY_NEEDS);
        assert_eq!(off.get(Setting::ExplosivesBreakables), Some(&false.into()));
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
