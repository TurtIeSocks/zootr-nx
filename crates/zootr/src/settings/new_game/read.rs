//! Reading a seed's settings into a [`NewGame`].

use super::*;

impl NewGame {
    /// `settings`, then `edits` (`NAME=VALUE`) on top.
    pub fn from_settings(settings: &Settings, edits: &[String]) -> Result<Self> {
        let schema = schema();
        let settings = &super::with_picks(&schema, settings);
        let dungeon_entrances = chosen::<DungeonEntrances>(settings, DUNGEON_ENTRANCES);
        let boss_entrances = chosen::<BossEntrances>(settings, BOSS_ENTRANCES);
        let on = |id: &str| is_on(&schema, settings, id);
        let randomized = super::randomized_in(&schema, settings);
        // What the Resource Pool section asks waits on a pool.
        let pool = &match randomized {
            true => settings.clone(),
            false => Settings::default(),
        };
        let picked: Vec<String> = PRESETS
            .iter()
            .filter(|p| on(p.name))
            .map(|p| p.name.to_owned())
            .collect();
        // With chests kept, each map and compass stays in the chest that
        // held it.
        let maps = match on(CHESTS) {
            true => chosen::<MapsCompasses>(settings, MAPS_COMPASSES),
            false => MapsCompasses::Vanilla,
        };
        let hint_distribution = chosen::<HintDistribution>(settings, HINT_DISTRIBUTION);
        let keys = chosen::<DungeonKeys>(settings, KEYS);
        let boss_keys = chosen::<BossKeys>(settings, BOSS_KEYS);
        let gerudo_fortress = chosen::<GerudoFortress>(settings, GERUDO_FORTRESS);
        // Gerudo Fortress Freed jails no cell, so no thief carries a key.
        let fortress_keys = match gerudo_fortress {
            GerudoFortress::Freed => FortressKeys::Vanilla,
            _ => chosen::<FortressKeys>(settings, FORTRESS_KEYS),
        };
        let hunt = match chosen::<WinCondition>(settings, WIN_CONDITION) {
            WinCondition::DefeatGanon => None,
            WinCondition::TriforceHunt => Some(crate::hunt::Hunt::new(
                number_of(&schema, settings, TRIFORCE_PIECES),
                number_of(&schema, settings, TRIFORCE_PIECES_NEEDED),
            )?),
        };
        let forest = chosen::<OpenForest>(settings, OPEN_FOREST);
        let bridge = chosen::<Bridge>(settings, BRIDGE);
        let ganons_boss_key = chosen::<GanonsBossKey>(settings, GANONS_BOSS_KEY);
        // A Custom goal that doesn't parse fails the seed here, naming why.
        let text = |id: &str, custom: bool| -> Result<String> {
            let value = settings.get(id).cloned().unwrap_or_else(|| {
                let def = schema.iter().find(|d| d.id == id);
                def.map(|d| d.kind.default_value()).unwrap_or_default()
            });
            let text = value.as_str().unwrap_or_default().to_owned();
            if !custom {
                return Ok(String::new());
            }
            anyhow::Context::with_context(crate::goals::Goal::parse(&text), || {
                format!("{id}: `{text}`")
            })?;
            Ok(text)
        };
        let bridge_custom = text(BRIDGE_GOAL, bridge == Bridge::Custom)?;
        let key_custom = text(
            GANONS_BOSS_KEY_GOAL,
            ganons_boss_key == GanonsBossKey::Custom,
        )?;
        let trials = chosen::<Trials>(settings, TRIALS);
        let beans = chosen::<Beans>(settings, BEANS);
        let mut start = starting::Start::from_settings(settings)?;
        for item in super::forced(&schema, settings).1 {
            if !start.holds(item) {
                start.add(item, 1)?;
            }
        }
        presets::give(&picked, &mut start)?;
        crate::gifts::egg::start_hatched(&mut start, on(super::NPC_GIFTS))?;
        if on(super::FULL_WALLETS) {
            crate::full_wallets::fill(&mut start, on(SHUFFLE_KOKIRI_WALLET));
        }
        crate::bottles::check_start(start.bottles(), on(presets::KING_ZORA_MOVED))?;
        // With nothing to plant from, Plant Beans does nothing.
        let plant_beans =
            on(PLANT_BEANS) && (beans == Beans::Shuffled || start.holds(Item::MagicBeans));
        // Link may start, or reach the Deku Tree, some other way than the
        // game's: an adult (Random not rolled yet counts), a moved start or
        // a moved door.
        let elsewhere = chosen::<StartingAge>(settings, STARTING_AGE) != StartingAge::Child
            || dungeon_entrances != DungeonEntrances::Off
            || on(OVERWORLD_ENTRANCES)
            || boss_entrances != BossEntrances::Off
            || on(INTERIOR_ENTRANCES)
            || on(GROTTO_ENTRANCES)
            || on(SPAWNS)
            || on(SHUFFLE_WARP_SONGS)
            || on(SHUFFLE_OWL_DROPS);
        let defaults = [
            presets::navi(forest != OpenForest::Closed || elsewhere),
            keys::defaults(
                keys,
                boss_keys,
                match fortress_keys {
                    FortressKeys::Start => crate::carpenters::jailed_count(gerudo_fortress),
                    _ => 0,
                },
                ganons_boss_key.preset().is_some(),
            ),
            crate::map_copies::defaults(maps),
            choice_edits(&start, forest, bridge, trials, on(MET_ZELDA)),
            crate::beans::defaults(beans, plant_beans, &start),
            edits.to_vec(),
        ]
        .concat();
        let progress = [
            presets::forest_progress(forest),
            presets::progress(&picked)?,
            start.progress(),
            crate::carpenters::start::progress(&toggles_on(settings)),
            crate::time_savers::progress(&toggles_on(settings)),
        ]
        .concat();
        let skips = Skips {
            intro: on(SKIP_INTRO),
            saria: on(SKIP_SARIA),
            owl: on(SKIP_OWL),
            great_deku: on(SKIP_GREAT_DEKU),
            arrivals: on(SKIP_ARRIVALS),
            areas: AREAS
                .iter()
                .map(|a| a.0)
                .filter(|a| on(&skip_id(a)))
                .collect(),
        };
        let fields = [presets::fields(&picked)?, crate::cutscenes::fields(&skips)].concat();
        Ok(Self {
            defaults: presets::expand(&picked, &defaults)?,
            skips,
            chest_size: chosen(settings, CHEST_SIZE),
            chest_looks: on(CHEST_LOOKS),
            ice_traps: chosen(settings, ICE_TRAPS),
            ice_trap_names: chosen(settings, ICE_TRAP_NAMES),
            vanilla: false,
            randomized,
            packs: match randomized {
                true => Packs {
                    sizes: chosen(settings, PACK_SIZES),
                    custom: PACKS.map(|id| number_of(&schema, settings, id)),
                },
                false => Packs::default(),
            },
            unusable_ammo: chosen(pool, UNUSABLE_AMMO),
            stand_in_rupee: chosen(pool, STAND_IN_RUPEE),
            fillers: Fillers {
                picks: std::array::from_fn(|at| {
                    chosen_or(pool, FILLERS[at], crate::filler::USUAL[at])
                }),
                traded: number_of(&schema, pool, RUPEES_FOR_AMMO) as usize,
            },
            keep_chests: !on(CHESTS),
            keep_gifts: !on(NPC_GIFTS),
            start,
            progressive: on(PROGRESSIVE),
            door: chosen(settings, DOOR_OF_TIME),
            scrubs: chosen(settings, SCRUBS),
            beans,
            plant_beans,
            prices: crate::prices::Pricing::read(&schema, settings),
            freestanding: on(FREESTANDING),
            loose_items: on(LOOSE_ITEMS),
            skulltulas: on(SKULLTULAS),
            boss_hearts: on(BOSS_HEARTS),
            pots: on(POTS),
            crates: on(CRATES),
            rocks: on(ROCKS),
            grass: on(GRASS),
            bushes: on(BUSHES),
            trees: on(TREES),
            hives: on(HIVES),
            butterfly_fairies: on(BUTTERFLY_FAIRIES),
            fairies: on(FAIRIES),
            cows: on(COWS),
            signs: on(SIGNS),
            fishsanity: on(FISHSANITY),
            maps,
            keys,
            boss_keys,
            fortress_keys,
            silver_rupees: chosen::<SilverRupees>(settings, SILVER_RUPEES),
            gerudo_fortress,
            dungeon_entrances,
            overworld_entrances: on(OVERWORLD_ENTRANCES),
            boss_entrances,
            interior_entrances: on(INTERIOR_ENTRANCES),
            grotto_entrances: on(GROTTO_ENTRANCES),
            shuffle_spawns: on(SPAWNS),
            shuffle_warp_songs: on(SHUFFLE_WARP_SONGS),
            shuffle_owl_drops: on(SHUFFLE_OWL_DROPS),
            mixed_entrances: on(MIXED_ENTRANCES),
            decoupled_entrances: on(DECOUPLED_ENTRANCES),
            adult_jabu: chosen::<AdultJabu>(settings, ADULT_JABU),
            door_pins: vec![],
            spawn_pins: None,
            warp_pins: None,
            excluded: BTreeSet::new(),
            entrances: Entrances::default(),
            shop_slots: on(SHOPS).then(|| chosen::<ShopSlots>(settings, SHOP_SLOTS)),
            slot_parts: carried(settings, SHOP_SLOTS),
            key_parts: carried(settings, KEYS),
            seed: 0,
            carried_prices: Default::default(),
            age: match chosen::<StartingAge>(settings, STARTING_AGE) {
                StartingAge::Adult => Era::Adult,
                StartingAge::Child | StartingAge::Random => Era::Child,
            },
            random_age: false,
            bombchus: chosen(settings, BOMBCHUS),
            shuffle_nut_bag: on(SHUFFLE_NUT_BAG),
            shuffle_stick_bag: on(SHUFFLE_STICK_BAG),
            shuffle_kokiri_wallet: on(SHUFFLE_KOKIRI_WALLET),
            shuffle_lift: on(SHUFFLE_LIFT),
            shuffle_swim: on(SHUFFLE_SWIM),
            shuffle_jump: on(SHUFFLE_JUMP),
            shuffle_magic_meter: on(SHUFFLE_MAGIC_METER),
            quiet_navi: on(QUIET_NAVI),
            enemies: chosen(settings, ENEMIES),
            enemy_odds: chosen(settings, ENEMY_ODDS),
            difficulty: Difficulty::of(&schema, settings),
            enemy_kinds: (crate::enemies::shuffle::FAMILIES.iter())
                .filter(|f| on(&f.toggle()))
                .map(|f| f.id)
                .collect(),
            anju_cuccos: number_moved(&schema, settings, ANJU_CUCCOS),
            big_poes: number_moved(&schema, settings, BIG_POES),
            fast_fishing: on(FAST_FISHING),
            bunny_hood: Percent(number_of(&schema, settings, BUNNY_HOOD_SPEED)),
            day_skulltulas: on(DAY_SKULLTULAS),
            breakables_respawn: on(BREAKABLES_RESPAWN),
            hunt,
            bridge,
            bridge_custom,
            ganons_boss_key,
            key_custom,
            trials,
            stone_hints: chosen::<StoneHints>(settings, HINTS),
            hint_distribution,
            hint_clarity: chosen(settings, HINT_CLARITY),
            barren_hints: match hint_distribution {
                HintDistribution::TheWay => 0,
                _ => number_of(&schema, settings, BARREN_HINTS) as usize,
            },
            entrance_hints: match hint_distribution {
                HintDistribution::TheWay => 0,
                _ => number_of(&schema, settings, ENTRANCE_HINTS) as usize,
            },
            logic: chosen(settings, LOGIC),
            on: toggles_on(settings),
            give: (super::unshuffled(&toggles_on(settings)).iter())
                .filter(|_| randomized)
                .map(|a| a.to_string())
                .collect(),
            progress,
            spawn: None,
            course: None,
            fields,
            ints: vec![],
            major: BTreeSet::new(),
            foreign: vec![],
            players: Default::default(),
            given_hints: None,
            given_dedicated: None,
            colors: Default::default(),
            overlays: vec![],
            music: Default::default(),
            no_randomizer_tab: false,
            audio: Default::default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::unshuffled_abilities;
    use super::*;
    use crate::known::flag;
    use crate::presets::ADULT_DEKU_TREE;

    /// `edits`: what a new game takes with every setting off.
    fn with_defaults(edits: &[&str]) -> Vec<String> {
        let edits: Vec<String> = edits.iter().map(|&e| e.into()).collect();
        presets::expand(&[], &edits).unwrap()
    }

    /// `with_defaults`, with `keys` and then `edits` after the presets.
    fn with_defaults_of(keys: &[String], edits: &[&str]) -> Vec<String> {
        let mut out = with_defaults(&[]);
        out.extend(keys.iter().cloned());
        out.extend(edits.iter().map(|&e| e.to_owned()));
        out
    }

    /// Navi's guide flag, which the D-pad HUD and calling Navi wait on, is
    /// the game's to set in the Deku Tree, unless Link may never go there.
    #[test]
    fn navi_comes_early_only_when_link_may_skip_the_deku_tree() {
        let navi = crate::starting::navi_guide();
        let early = |settings: Settings| {
            let game = NewGame::from_settings(&settings, &[]).unwrap();
            game.defaults.contains(&navi)
        };
        assert!(!early(Settings::new()));
        for pick in ["exit-only", "open"] {
            let forest = Settings::from([(OPEN_FOREST.into(), pick.into())]);
            assert!(early(forest), "{pick}");
        }
        assert!(early(Settings::from([(SPAWNS.into(), true.into())])));
        assert!(early(Settings::from([(
            "no-tutorials".into(),
            true.into()
        )])));
    }

    #[test]
    fn unset_settings_take_their_defaults() {
        let game = NewGame::from_settings(&Settings::new(), &[]).unwrap();
        assert_eq!(
            game,
            NewGame {
                defaults: with_defaults(&[]),
                skips: Skips::default(),
                chest_size: ChestSize::Vanilla,
                chest_looks: false,
                vanilla: false,
                randomized: false,
                packs: Packs::default(),
                unusable_ammo: UnusableAmmo::AsNeeded,
                stand_in_rupee: StandInRupee::Red,
                fillers: Fillers::default(),
                keep_chests: true,
                maps: MapsCompasses::Vanilla,
                boss_keys: BossKeys::Vanilla,
                keep_gifts: true,
                start: starting::Start::of(&starting::DEFAULT),
                progressive: false,
                door: DoorOfTime::Closed,
                scrubs: Scrubs::Off,
                beans: Beans::default(),
                plant_beans: false,
                prices: crate::prices::Pricing::default(),
                shop_slots: None,
                slot_parts: Default::default(),
                key_parts: Default::default(),
                freestanding: false,
                loose_items: false,
                skulltulas: false,
                boss_hearts: false,
                pots: false,
                crates: false,
                rocks: false,
                grass: false,
                bushes: false,
                trees: false,
                hives: false,
                butterfly_fairies: false,
                fairies: false,
                cows: false,
                signs: false,
                fishsanity: false,
                keys: DungeonKeys::Vanilla,
                fortress_keys: FortressKeys::Vanilla,
                silver_rupees: SilverRupees::Vanilla,
                gerudo_fortress: GerudoFortress::Normal,
                ice_traps: IceTraps::Off,
                ice_trap_names: IceTrapNames::Similar,
                dungeon_entrances: DungeonEntrances::Off,
                overworld_entrances: false,
                boss_entrances: BossEntrances::Off,
                interior_entrances: false,
                grotto_entrances: false,
                shuffle_spawns: false,
                shuffle_warp_songs: false,
                shuffle_owl_drops: false,
                mixed_entrances: false,
                decoupled_entrances: false,
                adult_jabu: AdultJabu::Off,
                door_pins: vec![],
                spawn_pins: None,
                warp_pins: None,
                excluded: BTreeSet::new(),
                entrances: Entrances::default(),
                seed: 0,
                carried_prices: Default::default(),
                age: Era::Child,
                random_age: false,
                bombchus: Bombchus::BombBag,
                shuffle_nut_bag: false,
                shuffle_stick_bag: false,
                shuffle_kokiri_wallet: false,
                shuffle_lift: false,
                shuffle_swim: false,
                shuffle_jump: false,
                shuffle_magic_meter: false,
                quiet_navi: false,
                enemies: Enemies::Vanilla,
                enemy_odds: EnemyOdds::Weighted,
                difficulty: Difficulty::default(),
                enemy_kinds: crate::enemies::shuffle::FAMILIES
                    .iter()
                    .map(|f| f.id)
                    .collect(),
                anju_cuccos: None,
                big_poes: None,
                fast_fishing: false,
                bunny_hood: Percent::VANILLA,
                day_skulltulas: false,
                breakables_respawn: false,
                hunt: None,
                bridge: Bridge::Vanilla,
                bridge_custom: String::new(),
                ganons_boss_key: GanonsBossKey::Keys,
                key_custom: String::new(),
                trials: Trials::AllSix,
                stone_hints: StoneHints::Off,
                hint_distribution: HintDistribution::default(),
                hint_clarity: HintClarity::default(),
                barren_hints: 0,
                entrance_hints: 0,
                spawn: None,
                course: None,
                fields: vec![],
                give: vec![],
                progress: vec![],
                ints: vec![],
                major: BTreeSet::new(),
                foreign: vec![],
                players: Default::default(),
                given_hints: None,
                given_dedicated: None,
                colors: Default::default(),
                overlays: vec![],
                music: Default::default(),
                no_randomizer_tab: false,
                audio: Default::default(),
                logic: Logic::Glitchless,
                on: toggles_on(&Settings::new()),
            }
        );
    }

    /// #531: Chests alone shuffled nothing, as a hidden Shuffle items
    /// defaulted off and kept every item in place.
    #[test]
    fn chests_alone_shuffle_the_chests() {
        let chests = Settings::from([(CHESTS.into(), true.into())]);
        let game = NewGame::from_settings(&chests, &[]).unwrap();
        assert!(!game.vanilla && !game.keep_chests && game.fills());
    }

    #[test]
    fn toggles_map_to_preset_edits() {
        let settings = Settings::from([
            ("kakariko-gate".into(), true.into()),
            (SKIP_INTRO.into(), false.into()),
            (SKIP_ARRIVALS.into(), false.into()),
            ("unknown".into(), true.into()),
            (
                starting::SETTING.into(),
                serde_json::json!({ "bomb-bag": 1, "kokiri-sword": 1, "rupees": 50 }),
            ),
            (PROGRESSIVE.into(), false.into()),
        ]);
        let game = NewGame::from_settings(&settings, &["A=1".into()]).unwrap();
        let rupees = format!("#{:08x}=50", crate::save_editor::RUPEES);
        let mut defaults = with_defaults(&[&rupees, "A=1"]);
        defaults.insert(0, format!("{}=true", flag::NPC_HYLIA_SOLDIER_003_GATE_OPEN));
        assert_eq!(game.defaults, defaults);
        assert!(game.skips.is_empty());
        assert_eq!(game.start.0.len(), 3);
        assert!(!game.vanilla && !game.progressive);
    }

    #[test]
    fn a_choice_reads_its_id_and_falls_back_to_its_default() {
        let size = |v: &str| {
            let settings = Settings::from([(CHEST_SIZE.into(), v.into())]);
            NewGame::from_settings(&settings, &[]).unwrap().chest_size
        };
        assert_eq!(size("small"), ChestSize::Small);
        assert_eq!(size("matches"), ChestSize::Matches);
        assert_eq!(size("huge"), ChestSize::Vanilla);
        let def = schema().into_iter().find(|d| d.id == CHEST_SIZE).unwrap();
        let Kind::Choice {
            default, options, ..
        } = def.kind
        else {
            panic!()
        };
        assert_eq!(default, "vanilla");
        let ids: Vec<_> = options.iter().map(|o| o.id.as_str()).collect();
        assert_eq!(ids, ["vanilla", "small", "matches"]);
    }

    #[test]
    fn keys_start_fills_the_counters_before_any_edit() {
        let settings = Settings::from([(KEYS.into(), "start".into())]);
        let game = NewGame::from_settings(&settings, &["A=1".into()]).unwrap();
        assert_eq!(game.keys, DungeonKeys::Start);
        assert_eq!(
            game.defaults,
            with_defaults_of(
                &keys::defaults(DungeonKeys::Start, BossKeys::Vanilla, 0, false),
                &["A=1"]
            )
        );
        let settings = Settings::from([(BOSS_KEYS.into(), "start".into())]);
        let game = NewGame::from_settings(&settings, &[]).unwrap();
        assert_eq!(game.boss_keys, BossKeys::Start);
        assert_eq!(
            game.defaults,
            with_defaults_of(
                &keys::defaults(DungeonKeys::Vanilla, BossKeys::Start, 0, false),
                &[]
            )
        );
        let settings = Settings::from([(FORTRESS_KEYS.into(), "start".into())]);
        let game = NewGame::from_settings(&settings, &[]).unwrap();
        assert!(game.keys == DungeonKeys::Vanilla && game.fortress_keys == FortressKeys::Start);
        assert_eq!(
            game.defaults,
            with_defaults_of(
                &keys::defaults(DungeonKeys::Vanilla, BossKeys::Vanilla, 4, false),
                &[]
            )
        );
        let game = NewGame::from_settings(&Settings::new(), &[]).unwrap();
        assert_eq!(game.keys, DungeonKeys::Vanilla);
        assert!(!game.defaults.iter().any(|d| d.contains("DungeonInfo")));
        let rings = Settings::from([(KEYS.into(), "rings".into())]);
        let settings = crate::settings::favorites::randomizer_and(rings);
        let game = NewGame::from_settings(&settings, &[]).unwrap();
        assert_eq!(game.keys, DungeonKeys::Rings);
        assert!(!game.defaults.iter().any(|d| d.contains("DungeonInfo")));
        let singles = Settings::from([(KEYS.into(), "singles".into())]);
        let game = NewGame::from_settings(&singles, &[]).unwrap();
        assert_eq!(game.keys, DungeonKeys::Singles);
        // A mixed seed deals copies too, so its key chests are checks.
        let mixed = Settings::from([(KEYS.into(), "mixed".into())]);
        let game = NewGame::from_settings(&mixed, &[]).unwrap();
        assert_eq!(game.keys, DungeonKeys::Mixed);
        assert!(game.keys.copies() && game.keys.moved());
        let def = schema().into_iter().find(|d| d.id == KEYS).unwrap();
        let Kind::Choice {
            default, options, ..
        } = def.kind
        else {
            panic!()
        };
        assert_eq!(default, "vanilla");
        let ids: Vec<_> = options.iter().map(|o| o.id.as_str()).collect();
        assert_eq!(ids, ["vanilla", "start", "rings", "singles", "mixed"]);
    }

    #[test]
    fn adult_opens_the_door_and_the_forest_and_leaves_the_sword_to_the_pedestal() {
        let adult = Settings::from([
            (STARTING_AGE.into(), "adult".into()),
            (starting::SETTING.into(), serde_json::json!({})),
        ]);
        let new_game = NewGame::from_settings(&adult, &[]).unwrap();
        assert_eq!(new_game.age, Era::Adult);
        assert_eq!(new_game.door, DoorOfTime::Open);
        let opened = [DOOR_OPEN, FOREST_OPEN];
        assert!(opened.iter().all(|id| new_game.on.contains(*id)));
        // Adult Mido's gate stays the player's own setting.
        assert!(!new_game.on.contains(presets::OPEN_FOREST_ADULT));
        // Only the start inventory gives it: the pedestal waits for a pull.
        assert!(!new_game.start.holds(Item::MasterSword));
        let closed = Settings::from([
            (STARTING_AGE.into(), "adult".into()),
            (DOOR_OF_TIME.into(), "closed".into()),
        ]);
        let closed = NewGame::from_settings(&closed, &[]).unwrap();
        assert!(closed.door == DoorOfTime::Open && closed.on.contains(DOOR_OPEN));
        let child = NewGame::from_settings(&Settings::new(), &[]).unwrap();
        assert_eq!(child.age, Era::Child);
        assert!(!child.on.contains(FOREST_OPEN));
    }

    #[test]
    fn a_random_age_rolls_the_same_for_a_seed_and_both_turn_up() {
        let random = Settings::from([(STARTING_AGE.into(), "random".into())]);
        let age = |seed| {
            let (settings, rolled) = super::super::roll_age(&random, seed);
            assert!(rolled);
            NewGame::from_settings(&settings, &[]).unwrap().age
        };
        let ages: BTreeSet<_> = (0..64).map(age).collect();
        assert_eq!(ages, [Era::Child, Era::Adult].into());
        // An adult roll opens the door and the forest, and a child roll
        // leaves both as the game has them.
        let opened = [DOOR_OPEN, FOREST_OPEN];
        for seed in 0..16 {
            let (settings, _) = super::super::roll_age(&random, seed);
            let new_game = NewGame::from_settings(&settings, &[]).unwrap();
            let adult = new_game.age == Era::Adult;
            assert_eq!(new_game.door == DoorOfTime::Open, adult, "seed {seed}");
            assert!(
                opened.iter().all(|id| new_game.on.contains(*id) == adult),
                "seed {seed}"
            );
        }
        assert!((0..16).all(|seed| age(seed) == age(seed)));
        let (_, rolled) = super::super::roll_age(&Settings::new(), 3);
        assert!(!rolled);
    }

    #[test]
    fn shuffled_doors_clear_the_adult_deku_trees_debris() {
        needs_names!();
        let preset = presets::fields(&[ADULT_DEKU_TREE.into()]).unwrap();
        let off = NewGame::from_settings(&Settings::new(), &[]).unwrap();
        assert!(!off.on.contains(ADULT_DEKU_TREE));
        assert!(!preset.iter().all(|f| off.fields.contains(f)));
        for (id, mode) in [
            (DUNGEON_ENTRANCES, "on"),
            (DUNGEON_ENTRANCES, "on-ganon"),
            (BOSS_ENTRANCES, "on"),
        ] {
            let settings = Settings::from([(id.into(), mode.into())]);
            let on = NewGame::from_settings(&settings, &[]).unwrap();
            assert!(on.on.contains(ADULT_DEKU_TREE), "{id} {mode}");
            assert!(preset.iter().all(|f| on.fields.contains(f)), "{id} {mode}");
        }
    }

    #[test]
    fn fortress_keys_go_with_every_gerudo_fortress() {
        let fortress = |keys: &str, carpenters: &str| {
            let settings = Settings::from([
                (FORTRESS_KEYS.into(), keys.into()),
                (GERUDO_FORTRESS.into(), carpenters.into()),
            ]);
            NewGame::from_settings(&settings, &[])
        };
        for keys in ["vanilla", "start", "singles"] {
            for carpenters in ["normal", "fast", "freed"] {
                assert!(fortress(keys, carpenters).is_ok(), "{keys} {carpenters}");
            }
        }
    }

    #[test]
    fn the_gerudo_fortress_choice_moves_the_quest_only_when_freed() {
        needs_names!();
        let with = |carpenters: &str, gifts: bool| {
            let settings = Settings::from([
                (GERUDO_FORTRESS.into(), carpenters.into()),
                (NPC_GIFTS.into(), gifts.into()),
            ]);
            NewGame::from_settings(&settings, &[]).unwrap()
        };
        let game = |carpenters: &str| with(carpenters, false);
        let normal = game("normal");
        assert_eq!(normal.gerudo_fortress, GerudoFortress::Normal);
        assert!(normal.progress.is_empty() && normal.give.is_empty());
        let fast = game("fast");
        assert!(fast.progress.is_empty() && fast.give == unshuffled_abilities());
        assert!(fast.on.contains(FORTRESS_FAST));
        let freed = game("freed");
        assert_eq!(
            freed.progress,
            crate::carpenters::start::progress(&freed.on)
        );
        assert!(!freed.progress.is_empty());
        assert!(with("freed", true).progress.is_empty());
        assert!(freed.on.contains(FORTRESS_FREED) && !freed.on.contains(FORTRESS_FAST));
    }

    #[test]
    fn fortress_keysanity_deals_copies_and_starts_with_no_keys() {
        let settings = Settings::from([(FORTRESS_KEYS.into(), "singles".into())]);
        let game = NewGame::from_settings(&settings, &[]).unwrap();
        assert_eq!(game.fortress_keys, FortressKeys::Singles);
        assert!(game.fortress_keys.moved() && game.fortress_keys.copies());
        assert_eq!(
            game.defaults,
            with_defaults_of(
                &keys::defaults(DungeonKeys::Vanilla, BossKeys::Vanilla, 0, false),
                &[]
            )
        );
    }

    #[test]
    fn skip_all_turns_on_every_cutscene_setting() {
        let settings = Settings::from([
            (SKIP_ALL.into(), true.into()),
            (SKIP_INTRO.into(), false.into()),
        ]);
        let skips = NewGame::from_settings(&settings, &[]).unwrap().skips;
        assert!(skips.intro && skips.saria && skips.owl && skips.great_deku);
        assert_eq!(skips.areas.len(), AREAS.len());
        let one = Settings::from([(skip_id("kokiri"), true.into())]);
        let skips = NewGame::from_settings(&one, &[]).unwrap().skips;
        assert_eq!(skips.areas, ["kokiri"].into());
        assert!(!skips.owl);
    }
}
