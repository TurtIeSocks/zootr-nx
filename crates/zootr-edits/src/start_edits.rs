//! What each feature adds to a new game for the settings that ask for it:
//! default edits, quest steps, placement fields and starting items.

use anyhow::Result;

use crate::pouch::Pouch;
use crate::settings::{
    BossEntrances, Bridge, DungeonEntrances, NewGame, OpenForest, Setting, Settings, StartingAge,
    Trials,
};
use crate::{beans, bridge, carpenters, cutscenes, full_wallets, gifts, goals, keys, map_copies};
use crate::{inventory, presets, time_savers};

/// The new game a seed with `settings` starts: what they say
/// ([`NewGame::from_settings`]), and each feature's own edits. A Custom
/// goal that doesn't parse fails it.
pub fn new_game(settings: &Settings) -> Result<NewGame> {
    let mut game = NewGame::from_settings(settings)?;
    goals::check_custom(&game)?;
    let picked = presets::picked(&game.on);
    start(&picked, &mut game)?;
    game.defaults = defaults(&picked, &game);
    game.progress = progress(&picked, &game);
    game.fields = [presets::fields(&picked), cutscenes::fields(&game)].concat();
    Ok(game)
}

/// `pouch` as a seed with `settings` writes it.
pub fn seeded(pouch: Pouch, settings: &Settings) -> Result<Pouch> {
    Ok(inventory::seeded(pouch, &new_game(settings)?))
}

/// The items Link starts with beyond the inventory's, `picked` the presets
/// that are on.
fn start(picked: &[Setting], game: &mut NewGame) -> Result<()> {
    let NewGame { start, on, .. } = game;
    presets::give(picked, start)?;
    gifts::egg::start_hatched(start, on.has(Setting::NpcGifts))?;
    if on.has(Setting::FullWallets) {
        full_wallets::fill(start, on.has(Setting::ShuffleKokiriWallet));
    }
    Ok(())
}

/// Every default edit. A later one wins.
fn defaults(picked: &[Setting], game: &NewGame) -> Vec<String> {
    let forest = game.on.pick::<OpenForest>();
    let mut out = presets::expand(picked, &[]);
    out.extend(presets::navi(
        forest != OpenForest::Closed || elsewhere(game),
    ));
    out.extend(keys::defaults(
        game.keys,
        game.boss_keys,
        game.fortress_keys,
        game.gerudo_fortress.jailed(),
        game.ganons_boss_key.preset().is_some(),
    ));
    out.extend(map_copies::defaults(game.maps));
    out.extend(game.start.defaults());
    out.extend(presets::forest(forest));
    if game.bridge == Bridge::Open {
        out.extend(bridge::open());
    }
    if game.trials == Trials::Done {
        out.extend(bridge::trials_done());
    }
    if game.on.has(Setting::MetZelda) {
        out.extend(presets::met_zelda());
    }
    out.extend(beans::defaults(game.beans, game.plant_beans, &game.start));
    out
}

/// Every quest step the opening moves on.
fn progress(picked: &[Setting], game: &NewGame) -> Vec<(String, String)> {
    [
        presets::forest_progress(game.on.pick()),
        presets::progress(picked),
        game.start.progress(),
        carpenters::start::progress(&game.on),
        time_savers::progress(&game.on),
    ]
    .concat()
}

/// Whether Link may start, or reach the Deku Tree, some other way than the
/// game's: an adult (Random not rolled yet counts), a moved start or a moved
/// door.
fn elsewhere(game: &NewGame) -> bool {
    !game.on.has(StartingAge::Child)
        || game.dungeon_entrances != DungeonEntrances::Off
        || game.boss_entrances != BossEntrances::Off
        || game.on.has(Setting::ShuffleOverworldEntrances)
        || game.on.has(Setting::ShuffleInteriorEntrances)
        || game.on.has(Setting::ShuffleGrottoEntrances)
        || game.on.has(Setting::ShuffleSpawns)
        || game.on.has(Setting::ShuffleWarpSongs)
        || game.on.has(Setting::ShuffleOwlDrops)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cutscenes::played_set;
    use crate::known::{ItemName, flag};
    use crate::settings::{
        BossKeys, DungeonKeys, FortressKeys, GerudoFortress, KeyRings, Kind, def,
    };

    /// What a randomizer's new game with no ability shuffled is handed:
    /// each ability's item.
    fn unshuffled_abilities() -> Vec<ItemName> {
        [
            crate::power_bracelet::BRACELET,
            crate::bronze_scale::SCALE,
            crate::feathers::KOKIRIS,
        ]
        .map(|a| *a)
        .to_vec()
    }

    /// Navi's guide flag, which the D-pad HUD and calling Navi wait on, is
    /// the game's to set in the Deku Tree, unless Link may never go there.
    #[test]
    fn navi_comes_early_only_when_link_may_skip_the_deku_tree() {
        let navi = crate::starting::navi_guide();
        let early = |settings: Settings| {
            let game = new_game(&settings).unwrap();
            game.defaults.contains(&navi)
        };
        assert!(!early(Settings::new()));
        for pick in [OpenForest::ExitOnly, OpenForest::Open] {
            let forest = Settings::new().with(Setting::OpenForest, pick);
            assert!(early(forest), "{pick:?}");
        }
        assert!(early(Settings::from([(
            Setting::ShuffleSpawns,
            true.into()
        )])));
        assert!(early(Settings::from([(Setting::NoTutorials, true.into())])));
    }

    #[test]
    fn toggles_map_to_preset_edits() {
        let mut settings = Settings::spelled([("fake-unknown", true.into())]);
        settings.extend([
            (Setting::KakarikoGate, true.into()),
            (Setting::SkipCutscenes, false.into()),
            (
                Setting::StartInventory,
                serde_json::json!({ "bomb-bag": 1, "kokiri-sword": 1, "rupees": 50 }),
            ),
            (Setting::ProgressiveItems, false.into()),
        ]);
        let game = new_game(&settings).unwrap();
        let rupees = format!("{}=50", crate::saved::RUPEES);
        let gate = format!("{}=true", flag::NPC_HYLIA_SOLDIER_003_GATE_OPEN);
        assert_eq!(game.defaults, [vec![gate], always(), vec![rupees]].concat());
        assert!(game.skips.is_empty());
        assert_eq!(game.start.0.len(), 3);
        assert!(!game.vanilla && !game.on.has(Setting::ProgressiveItems));
    }

    /// What every randomizer's new game writes, whatever its settings.
    fn always() -> Vec<String> {
        presets::expand(&[Setting::NoPickupTexts], &[])
    }

    /// [`always`], then [`key_defaults`].
    fn keyed(keys: DungeonKeys, bosses: BossKeys, fortress: FortressKeys) -> Vec<String> {
        [always(), key_defaults(keys, bosses, fortress)].concat()
    }

    /// What the key settings write, with every cell jailed.
    fn key_defaults(keys: DungeonKeys, bosses: BossKeys, fortress: FortressKeys) -> Vec<String> {
        keys::defaults(keys, bosses, fortress, 4, false)
    }

    #[test]
    fn keys_start_fills_the_counters() {
        let settings = Settings::from([(Setting::Keys, DungeonKeys::Start.into())]);
        let game = new_game(&settings).unwrap();
        assert_eq!(game.keys, DungeonKeys::Start);
        assert_eq!(
            game.defaults,
            keyed(DungeonKeys::Start, BossKeys::Vanilla, FortressKeys::Vanilla)
        );
        let settings = Settings::from([(Setting::BossKeys, BossKeys::Start.into())]);
        let game = new_game(&settings).unwrap();
        assert_eq!(game.boss_keys, BossKeys::Start);
        assert_eq!(
            game.defaults,
            keyed(DungeonKeys::Vanilla, BossKeys::Start, FortressKeys::Vanilla)
        );
        let settings = Settings::from([(Setting::FortressKeys, FortressKeys::Start.into())]);
        let game = new_game(&settings).unwrap();
        assert!(game.keys == DungeonKeys::Vanilla && game.fortress_keys == FortressKeys::Start);
        assert_eq!(
            game.defaults,
            keyed(DungeonKeys::Vanilla, BossKeys::Vanilla, FortressKeys::Start)
        );
        let game = new_game(&Settings::new()).unwrap();
        assert_eq!(game.keys, DungeonKeys::Vanilla);
        let dungeons = flag::DUNGEON_INFO.to_string();
        assert!(!game.defaults.iter().any(|d| d.starts_with(&dungeons)));
        let rings = Settings::from([
            (Setting::Keys, DungeonKeys::Anywhere.into()),
            (Setting::KeyRings, KeyRings::On.into()),
        ]);
        let settings = crate::settings::favorites::randomizer_and(rings);
        let game = new_game(&settings).unwrap();
        assert_eq!(game.key_rings, KeyRings::On);
        let of_dungeons = game.defaults.iter().filter(|d| d.starts_with(&dungeons));
        let shown = key_defaults(game.keys, BossKeys::Vanilla, game.fortress_keys);
        assert_eq!(
            of_dungeons.collect::<Vec<_>>(),
            shown.iter().collect::<Vec<_>>(),
            "each count shows, and holds no key"
        );
        let singles = Settings::from([(Setting::Keys, DungeonKeys::Anywhere.into())]);
        let game = new_game(&singles).unwrap();
        assert_eq!(game.keys, DungeonKeys::Anywhere);
        // Random rings deal copies too, so the key chests are checks.
        let mixed = Settings::from([
            (Setting::Keys, DungeonKeys::Anywhere.into()),
            (Setting::KeyRings, KeyRings::Random.into()),
        ]);
        let game = new_game(&mixed).unwrap();
        assert_eq!(game.key_rings, KeyRings::Random);
        assert!(game.keys.copies() && game.keys.moved());
        let def = def(Setting::Keys);
        let Kind::Choice {
            default, options, ..
        } = &def.kind
        else {
            panic!()
        };
        assert_eq!(default, "vanilla");
        let ids: Vec<_> = options.iter().map(|o| o.id.as_str()).collect();
        assert_eq!(ids, ["vanilla", "start", "own-dungeon", "anywhere"]);
    }

    #[test]
    fn shuffled_doors_clear_the_adult_deku_trees_debris() {
        needs_names!();
        let preset = presets::fields(&[Setting::AdultDekuTree]);
        let off = new_game(&Settings::new()).unwrap();
        assert!(!off.on.has(Setting::AdultDekuTree));
        assert!(!preset.iter().all(|f| off.fields.contains(f)));
        for at in [
            DungeonEntrances::On.at(),
            DungeonEntrances::OnGanon.at(),
            BossEntrances::On.at(),
        ] {
            let mut settings = Settings::new();
            settings.choose(at);
            let on = new_game(&settings).unwrap();
            assert!(on.on.has(Setting::AdultDekuTree), "{at}");
            assert!(preset.iter().all(|f| on.fields.contains(f)), "{at}");
        }
    }

    #[test]
    fn the_gerudo_fortress_choice_moves_the_quest_only_when_freed() {
        needs_names!();
        let with = |carpenters: GerudoFortress, gifts: bool| {
            let settings = Settings::new()
                .with(Setting::GerudoFortress, carpenters)
                .with(Setting::NpcGifts, gifts);
            new_game(&settings).unwrap()
        };
        let game = |carpenters| with(carpenters, false);
        let normal = game(GerudoFortress::Normal);
        assert_eq!(normal.gerudo_fortress, GerudoFortress::Normal);
        assert!(normal.progress.is_empty() && normal.give.is_empty());
        let fast = game(GerudoFortress::Fast);
        assert!(fast.progress.is_empty() && fast.give == unshuffled_abilities());
        assert!(fast.on.has(GerudoFortress::Fast));
        let freed = game(GerudoFortress::Freed);
        assert_eq!(
            freed.progress,
            crate::carpenters::start::progress(&freed.on)
        );
        assert!(!freed.progress.is_empty());
        assert!(with(GerudoFortress::Freed, true).progress.is_empty());
        assert!(freed.on.has(GerudoFortress::Freed) && !freed.on.has(GerudoFortress::Fast));
    }

    #[test]
    fn fortress_keysanity_deals_copies_and_starts_with_no_keys() {
        let settings = Settings::from([(Setting::FortressKeys, FortressKeys::Singles.into())]);
        let game = new_game(&settings).unwrap();
        assert_eq!(game.fortress_keys, FortressKeys::Singles);
        assert!(game.fortress_keys.moved() && game.fortress_keys.copies());
        assert_eq!(
            game.defaults,
            keyed(
                DungeonKeys::Vanilla,
                BossKeys::Vanilla,
                FortressKeys::Singles
            )
        );
    }

    /// The defaults `settings` add over a new game's own and [`always`].
    fn added(settings: &Settings) -> (NewGame, Vec<String>) {
        let base = [new_game(&Settings::new()).unwrap().defaults, always()].concat();
        let game = new_game(settings).unwrap();
        let added = (game.defaults.iter())
            .filter(|d| !base.contains(d))
            .cloned()
            .collect();
        (game, added)
    }

    /// Whether `edit` moves a quest step of `challenge`.
    fn steps(edit: &str, challenge: &crate::known::Name) -> bool {
        edit.starts_with(&format!("{}=", crate::steps::saved(challenge)))
    }

    #[test]
    fn an_open_bridge_writes_only_the_played_flag() {
        needs_names!();
        let open = Settings::from([(Setting::RainbowBridge, Bridge::Open.into())]);
        let (game, added) = added(&open);
        let played = played_set(crate::known::flow::GANON_CASTLE_ADULT_FIELD_RAINBOW);
        assert_eq!(added, [played]);
        assert_eq!(game.bridge, Bridge::Open);
        assert!(game.give == unshuffled_abilities() && game.progress.is_empty());
        for quest in [
            crate::known::flow::ALL_SAGE,
            crate::known::flow::DEFEAT_GANON,
        ] {
            assert!(!game.defaults.iter().any(|d| steps(d, quest)), "{quest}");
        }
    }

    #[test]
    fn trials_done_write_only_the_barrier_state() {
        needs_names!();
        let done = Settings::from([(Setting::GanonsTrials, Trials::Done.into())]);
        let (game, added) = added(&done);
        let field = crate::known::flag::INSIDE_GANON_CASTLE_DUNGEON_BARRIER_COUNT;
        assert!(added.contains(&format!("{field}=0")));
        let clear = crate::known::flag::INSIDE_GANON_CASTLE_IS_ALL_BARRIER_CLEAR;
        assert!(added.contains(&format!("{clear}=true")));
        for trial in crate::settings::Trial::ALL {
            let removed = crate::bridge::removed(trial);
            let played = played_set(&removed);
            assert!(added.contains(&played), "{trial:?}");
            assert!(added.contains(&format!("{removed}=true")), "{trial:?}");
        }
        let tower = crate::known::flag::HAVE_PLAYED_EVENT_DM_INSIDE_GANON_CASTLE_0090;
        assert!(added.contains(&format!("{tower}=true")));
        assert_eq!(added.len(), 15, "{added:?}");
        assert_eq!(game.trials, Trials::Done);
        assert!(game.give == unshuffled_abilities() && game.progress.is_empty());
        let quest = crate::known::flow::DEFEAT_GANON;
        assert!(!game.defaults.iter().any(|d| steps(d, quest)));
        let bridge = crate::known::flow::GANON_CASTLE_ADULT_FIELD_RAINBOW;
        assert!(!game.defaults.iter().any(|d| d.contains(bridge.get())));
    }
}
