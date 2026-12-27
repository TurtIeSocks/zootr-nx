//! Reading a seed's settings into a [`NewGame`].

use super::*;

impl NewGame {
    /// What `settings` say, and nothing a feature adds for them: a seed's
    /// new game is `start_edits::new_game`.
    pub fn from_settings(settings: &Settings) -> Result<Self> {
        let schema = schema();
        let settings = &super::with_picks(schema, settings);
        let dungeon_entrances =
            chosen::<DungeonEntrances>(settings, Setting::ShuffleDungeonEntrances);
        let boss_entrances = chosen::<BossEntrances>(settings, Setting::ShuffleBossEntrances);
        let on = |id: Setting| is_on(schema, settings, id);
        let randomized = super::randomized_in(schema, settings);
        // What the Resource Pool section asks waits on a pool.
        let pool = &match randomized {
            true => settings.clone(),
            false => Settings::default(),
        };
        // With chests kept, each map and compass stays in the chest that
        // held it.
        let maps = match on(Setting::Chests) {
            true => chosen::<MapsCompasses>(settings, Setting::MapsCompasses),
            false => MapsCompasses::Vanilla,
        };
        let hint_distribution = chosen::<HintDistribution>(settings, Setting::HintDistribution);
        let keys = chosen::<DungeonKeys>(settings, Setting::Keys);
        let key_rings = chosen::<KeyRings>(settings, Setting::KeyRings);
        let boss_keys = chosen::<BossKeys>(settings, Setting::BossKeys);
        let gerudo_fortress = chosen::<GerudoFortress>(settings, Setting::GerudoFortress);
        // Gerudo Fortress Freed jails no cell, so no thief carries a key.
        let fortress_keys = match gerudo_fortress {
            GerudoFortress::Freed => FortressKeys::Vanilla,
            _ => chosen::<FortressKeys>(settings, Setting::FortressKeys),
        };
        let hunt = match chosen::<WinCondition>(settings, Setting::WinCondition) {
            WinCondition::DefeatGanon => None,
            WinCondition::TriforceHunt => Some(Hunt::new(
                number_of(settings, Setting::TriforcePieces),
                number_of(settings, Setting::TriforcePiecesNeeded),
            )?),
        };
        let bridge = chosen::<Bridge>(settings, Setting::RainbowBridge);
        let ganons_boss_key = chosen::<GanonsBossKey>(settings, Setting::GanonsBossKey);
        // As typed: `goals::check_custom` says whether it parses.
        let text = |id: Setting, custom: bool| {
            if !custom {
                return String::new();
            }
            let value = def(id).value(settings);
            value.as_str().unwrap_or_default().to_owned()
        };
        let bridge_custom = text(Setting::BridgeGoal, bridge == Bridge::Custom);
        let key_custom = text(
            Setting::GanonsBossKeyGoal,
            ganons_boss_key == GanonsBossKey::Custom,
        );
        let trials = chosen::<Trials>(settings, Setting::GanonsTrials);
        let beans = chosen::<Beans>(settings, Setting::Beans);
        let mut start = starting::Start::from_settings(settings)?;
        for item in super::forced(schema, settings).1 {
            if !start.holds(item) {
                start.add(item, 1)?;
            }
        }
        crate::bottles::check_start(start.bottles(), on(Setting::KingZoraMoved))?;
        // With nothing to plant from, Plant Beans does nothing.
        let plant_beans =
            on(Setting::PlantBeans) && (beans == Beans::Shuffled || start.holds(Item::MagicBeans));
        let skips = Skips {
            intro: on(Setting::Skip(Skip::Intro)),
            saria: on(Setting::Skip(Skip::Saria)),
            owl: on(Setting::Skip(Skip::Owl)),
            great_deku: on(Setting::Skip(Skip::GreatDeku)),
            arrivals: on(Setting::Skip(Skip::Arrivals)),
            areas: (AREAS.iter().map(|a| a.0))
                .filter(|&a| on(Setting::Skip(a)))
                .collect(),
        };
        let words = words_on(settings);
        Ok(Self {
            defaults: start.defaults(),
            skips,
            chest_size: chosen(settings, Setting::ChestSize),
            ice_traps: chosen(settings, Setting::IceTraps),
            ice_trap_names: chosen(settings, Setting::IceTrapNames),
            vanilla: false,
            randomized,
            packs: match randomized {
                true => Packs {
                    sizes: chosen(settings, Setting::PackSizes),
                    custom: PACKS.map(|id| number_of(settings, id)),
                },
                false => Packs::default(),
            },
            drops: Drops::read(settings),
            unusable_ammo: chosen(pool, Setting::UnusableAmmo),
            stand_in_rupee: chosen(pool, Setting::StandInRupee),
            fillers: Fillers {
                picks: std::array::from_fn(|at| chosen_or(pool, FILLERS[at], Fillers::USUAL[at])),
                traded: number_of(pool, Setting::RupeesForAmmo) as usize,
            },
            keep_chests: !on(Setting::Chests),
            keep_gifts: !on(Setting::NpcGifts),
            progress: start.progress(),
            start,
            door: chosen(settings, Setting::DoorOfTime),
            scrubs: chosen(settings, Setting::Scrubs),
            beans,
            plant_beans,
            prices: crate::prices::Pricing::read(schema, settings),
            maps,
            keys,
            boss_keys,
            fortress_keys,
            silver_rupees: chosen::<SilverRupees>(settings, Setting::SilverRupees),
            gerudo_fortress,
            dungeon_entrances,
            boss_entrances,
            adult_jabu: chosen::<AdultJabu>(settings, Setting::AdultJabuJabu),
            excluded: BTreeSet::new(),
            shop_slots: on(Setting::Shopsanity)
                .then(|| chosen::<ShopSlots>(settings, Setting::ShopSlots)),
            slot_parts: carried(settings, Setting::ShopSlots),
            key_rings,
            key_parts: carried(settings, Setting::KeyRings),
            silver_parts: carried(settings, Setting::SilverRupees),
            seed: 0,
            carried_prices: Default::default(),
            age: match chosen::<StartingAge>(settings, Setting::StartingAge) {
                StartingAge::Adult => Era::Adult,
                StartingAge::Child | StartingAge::Random => Era::Child,
            },
            random_age: false,
            bombchus: chosen(settings, Setting::Bombchus),
            enemies: chosen(settings, Setting::Enemies),
            enemy_odds: chosen(settings, Setting::EnemyOdds),
            difficulty: Difficulty::of(schema, settings),
            anju_cuccos: number_moved(settings, Setting::AnjuCuccoCount),
            big_poes: number_moved(settings, Setting::BigPoeCount),
            bunny_hood: Percent(number_of(settings, Setting::BunnyHoodSpeed)),
            hunt,
            bridge,
            bridge_custom,
            ganons_boss_key,
            key_custom,
            trials,
            stone_hints: chosen::<StoneHints>(settings, Setting::Hints),
            hint_distribution,
            hint_clarity: chosen(settings, Setting::HintClarity),
            barren_hints: match hint_distribution {
                HintDistribution::TheWay => 0,
                _ => number_of(settings, Setting::BarrenHints) as usize,
            },
            entrance_hints: match hint_distribution {
                HintDistribution::TheWay => 0,
                _ => number_of(settings, Setting::EntranceHints) as usize,
            },
            logic: chosen(settings, Setting::Logic),
            give: (super::unshuffled(&words).iter())
                .filter(|_| randomized)
                .map(|&&item| item)
                .collect(),
            on: words,
            spawn: None,
            fields: vec![],
            ints: vec![],
            major: BTreeSet::new(),
            no_randomizer_tab: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every stone names a step of the way then.
    #[test]
    fn way_of_the_hero_hints_leave_no_stone_for_a_door_or_a_barren_area() {
        let told = |from: HintDistribution| {
            let settings = Settings::from([
                (Setting::HintDistribution, from.into()),
                (Setting::BarrenHints, 10.into()),
                (Setting::EntranceHints, 6.into()),
            ]);
            let game = NewGame::from_settings(&settings).unwrap();
            (game.barren_hints, game.entrance_hints)
        };
        assert_eq!(told(HintDistribution::Everything), (10, 6));
        assert_eq!(told(HintDistribution::TheWay), (0, 0));
    }

    #[test]
    fn unset_settings_take_their_defaults() {
        let game = NewGame::from_settings(&Settings::new()).unwrap();
        assert_eq!(
            game,
            NewGame {
                defaults: vec![],
                skips: Skips::default(),
                chest_size: ChestSize::Vanilla,
                vanilla: false,
                randomized: false,
                packs: Packs::default(),
                drops: Drops {
                    breakables: Source {
                        weights: [25; 4],
                        ..Source::default()
                    },
                    enemies: Source {
                        weights: [25; 4],
                        ..Source::default()
                    },
                    ..Drops::default()
                },
                unusable_ammo: UnusableAmmo::AsNeeded,
                stand_in_rupee: StandInRupee::Red,
                fillers: Fillers::default(),
                keep_chests: true,
                maps: MapsCompasses::Vanilla,
                boss_keys: BossKeys::Vanilla,
                keep_gifts: true,
                start: starting::Start::default(),
                door: DoorOfTime::Closed,
                scrubs: Scrubs::Off,
                beans: Beans::default(),
                plant_beans: false,
                prices: crate::prices::Pricing::default(),
                shop_slots: None,
                slot_parts: Default::default(),
                key_parts: Default::default(),
                silver_parts: Default::default(),
                keys: DungeonKeys::Vanilla,
                key_rings: KeyRings::Off,
                fortress_keys: FortressKeys::Vanilla,
                silver_rupees: SilverRupees::Vanilla,
                gerudo_fortress: GerudoFortress::Normal,
                ice_traps: IceTraps::Off,
                ice_trap_names: IceTrapNames::Similar,
                dungeon_entrances: DungeonEntrances::Off,
                boss_entrances: BossEntrances::Off,
                adult_jabu: AdultJabu::Off,
                excluded: BTreeSet::new(),
                seed: 0,
                carried_prices: Default::default(),
                age: Era::Child,
                random_age: false,
                bombchus: Bombchus::BombBag,
                enemies: Enemies::Vanilla,
                enemy_odds: EnemyOdds::Weighted,
                difficulty: Difficulty::default(),
                anju_cuccos: None,
                big_poes: None,
                bunny_hood: Percent::VANILLA,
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
                fields: vec![],
                give: vec![],
                progress: vec![],
                ints: vec![],
                major: BTreeSet::new(),
                no_randomizer_tab: false,
                logic: Logic::Glitchless,
                on: words_on(&Settings::new()),
            }
        );
    }

    /// #531: Chests alone shuffled nothing, as a hidden Shuffle items
    /// defaulted off and kept every item in place.
    #[test]
    fn chests_alone_shuffle_the_chests() {
        let chests = Settings::from([(Setting::Chests, true.into())]);
        let game = NewGame::from_settings(&chests).unwrap();
        assert!(!game.vanilla && !game.keep_chests && game.fills());
    }

    #[test]
    fn a_choice_reads_its_id_and_falls_back_to_its_default() {
        let size = |v: &str| {
            let settings = Settings::from([(Setting::ChestSize, v.into())]);
            NewGame::from_settings(&settings).unwrap().chest_size
        };
        assert_eq!(size("small"), ChestSize::Small);
        assert_eq!(size("matches"), ChestSize::Matches);
        assert_eq!(size("huge"), ChestSize::Vanilla);
        let def = def(Setting::ChestSize);
        let Kind::Choice {
            default, options, ..
        } = &def.kind
        else {
            panic!()
        };
        assert_eq!(default, "vanilla");
        let ids: Vec<_> = options.iter().map(|o| o.id.as_str()).collect();
        assert_eq!(ids, ["vanilla", "small", "matches"]);
    }

    #[test]
    fn adult_opens_the_door_and_the_forest_and_leaves_the_sword_to_the_pedestal() {
        let adult = Settings::from([
            (Setting::StartingAge, StartingAge::Adult.into()),
            (Setting::StartInventory, serde_json::json!({})),
        ]);
        let new_game = NewGame::from_settings(&adult).unwrap();
        assert_eq!(new_game.age, Era::Adult);
        assert_eq!(new_game.door, DoorOfTime::Open);
        let opened = [DoorOfTime::Open.at(), OpenForest::Open.at()];
        assert!(opened.iter().all(|at| new_game.on.has(*at)));
        // Adult Mido's gate stays the player's own setting.
        assert!(!new_game.on.has(Setting::OpenForestAdult));
        // Only the start inventory gives it: the pedestal waits for a pull.
        assert!(!new_game.start.holds(Item::MasterSword));
        let closed = Settings::from([
            (Setting::StartingAge, StartingAge::Adult.into()),
            (Setting::DoorOfTime, DoorOfTime::Closed.into()),
        ]);
        let closed = NewGame::from_settings(&closed).unwrap();
        assert!(closed.door == DoorOfTime::Open && closed.on.has(DoorOfTime::Open));
        let child = NewGame::from_settings(&Settings::new()).unwrap();
        assert_eq!(child.age, Era::Child);
        assert!(!child.on.has(OpenForest::Open));
    }

    #[test]
    fn a_random_age_rolls_the_same_for_a_seed_and_both_turn_up() {
        let random = Settings::from([(Setting::StartingAge, StartingAge::Random.into())]);
        let age = |seed| {
            let (settings, rolled) = super::super::roll_age(&random, seed);
            assert!(rolled);
            NewGame::from_settings(&settings).unwrap().age
        };
        let ages: BTreeSet<_> = (0..64).map(age).collect();
        assert_eq!(ages, [Era::Child, Era::Adult].into());
        // An adult roll opens the door and the forest, and a child roll
        // leaves both as the game has them.
        let opened = [DoorOfTime::Open.at(), OpenForest::Open.at()];
        for seed in 0..16 {
            let (settings, _) = super::super::roll_age(&random, seed);
            let new_game = NewGame::from_settings(&settings).unwrap();
            let adult = new_game.age == Era::Adult;
            assert_eq!(new_game.door == DoorOfTime::Open, adult, "seed {seed}");
            assert!(
                opened.iter().all(|at| new_game.on.has(*at) == adult),
                "seed {seed}"
            );
        }
        assert!((0..16).all(|seed| age(seed) == age(seed)));
        let (_, rolled) = super::super::roll_age(&Settings::new(), 3);
        assert!(!rolled);
    }

    #[test]
    fn fortress_keys_go_with_every_gerudo_fortress() {
        let fortress = |keys: FortressKeys, carpenters: GerudoFortress| {
            let settings = Settings::new()
                .with(Setting::FortressKeys, keys)
                .with(Setting::GerudoFortress, carpenters);
            NewGame::from_settings(&settings)
        };
        for keys in [
            FortressKeys::Vanilla,
            FortressKeys::Start,
            FortressKeys::Singles,
        ] {
            for carpenters in [
                GerudoFortress::Normal,
                GerudoFortress::Fast,
                GerudoFortress::Freed,
            ] {
                let made = fortress(keys, carpenters);
                assert!(made.is_ok(), "{keys:?} {carpenters:?}");
            }
        }
    }

    #[test]
    fn skip_all_turns_on_every_cutscene_setting() {
        let settings = Settings::from([
            (Setting::Skip(Skip::All), true.into()),
            (Setting::Skip(Skip::Intro), false.into()),
        ]);
        let skips = NewGame::from_settings(&settings).unwrap().skips;
        assert!(skips.intro && skips.saria && skips.owl && skips.great_deku);
        assert_eq!(skips.areas.len(), AREAS.len());
        let one = Settings::from([(Setting::Skip(Skip::Kokiri), true.into())]);
        let skips = NewGame::from_settings(&one).unwrap().skips;
        assert_eq!(skips.areas, [Skip::Kokiri].into());
        assert!(!skips.owl);
    }
}
