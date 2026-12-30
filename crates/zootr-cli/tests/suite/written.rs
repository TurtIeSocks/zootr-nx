//! The mods the suite's tests share. Each is written the first time a test
//! asks for it and read by every other, so a new question about one costs
//! no new seed.

use std::collections::BTreeMap;
use std::panic::catch_unwind;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use oot_api::Check;
use ounce_formats::{Byml, BymlDoc, Fields, Flowchart};
use ounce_romfs::{ActorPack, Romfs, pack_file};
use zootr_content::ageless::toggles::TOGGLES;
use zootr_content::map_copies;
use zootr_cosmetics::season::Season;
use zootr_cosmetics::{audio, colors};
use zootr_edits::start_edits;
use zootr_game::game::{Release, dev_dump_of};
use zootr_game::gamedata::{self, GameData};
use zootr_game::known::{FlowName, field, item, ours};
use zootr_game::progress::{Run, Step, StepEvent};
use zootr_game::{checks, flows};
use zootr_hook::Spot;
use zootr_ids::living;
use zootr_ids::settings::{
    AdultJabu, Bombchus, BossEntrances, BossKeys, Bridge, Dogs, DropPick, DungeonEntrances,
    DungeonKeys, Enemies, GanonsBossKey, GerudoFortress, HintClarity, HintDistribution, IceTraps,
    KeyRings, MapsCompasses, NewGame, OpenForest, Setting, Settings, Sizes, StoneHints,
    WinCondition, every_shuffle, favorites,
};
use zootr_ids::starting::Start;
use zootr_ids::vocab::Item;
use zootr_logic::check_names;
use zootr_logic::holders::{fish, gifts, pickups};
use zootr_seed::generate::{Extras, Report, SPOILER, generate};
use zootr_seed::shuffle::Fixed;

/// A written mod: its files, held as written, and its seed's report.
pub struct Mod {
    pub romfs: Romfs,
    files: BTreeMap<String, Vec<u8>>,
    pub settings: Settings,
    pub extras: Extras,
    pub new_game: NewGame,
    pub report: Report,
    pub spoiler: String,
    /// The steps the run went through.
    pub steps: Vec<Step>,
    /// What those steps said they were doing, in order.
    pub details: Vec<String>,
}

impl Mod {
    /// Seed 7 with `settings` and `extras`, made as the command line and the
    /// app make one.
    pub fn write(name: &str, settings: Settings, extras: Extras) -> Option<Self> {
        Some(Self::of(
            zootr_game::game::dev_dump()?,
            7,
            name,
            settings,
            extras,
        ))
    }

    /// [`Mod::write`] on the build `romfs`, for `seed`.
    fn of(romfs: Romfs, seed: u64, name: &str, settings: Settings, extras: Extras) -> Self {
        let dir = scratch::dir(name);
        let told = Arc::new(Mutex::new((Vec::new(), Vec::new())));
        let heard = told.clone();
        let run = Run::silent().with(move |e| match e {
            StepEvent::Began { step } => heard.lock().unwrap().0.push(*step),
            StepEvent::Detail { text } => heard.lock().unwrap().1.push(text.clone()),
            StepEvent::Ended { .. } | StepEvent::End { .. } => {}
        });
        let report = generate(&romfs, &dir, seed, &settings, &extras, &run).unwrap();
        let (steps, details) = told.lock().unwrap().clone();
        // Logic rolls prices and key modes from it.
        let mut new_game = start_edits::new_game(&settings).unwrap();
        new_game.seed = seed;
        let mut files = BTreeMap::new();
        gather(&dir.join("romfs"), "", &mut files);
        Self {
            romfs,
            files,
            new_game,
            settings,
            extras,
            report,
            steps,
            details,
            spoiler: std::fs::read_to_string(dir.join(SPOILER)).unwrap(),
        }
    }

    /// Whether the mod carries a file of its own at `rel`.
    pub fn wrote(&self, rel: &str) -> bool {
        self.files.contains_key(rel)
    }

    /// The file at `rel` as this mod plays it: its own, else the game's.
    pub fn read(&self, rel: &str) -> Vec<u8> {
        match self.files.get(rel) {
            Some(raw) => self.romfs.dicts().decompress(rel, raw).unwrap(),
            None => self.romfs.read(rel).unwrap(),
        }
    }

    /// The mod's own file at `rel`, as written.
    pub fn raw(&self, rel: &str) -> &[u8] {
        &self.files[rel]
    }

    /// Every file the mod carries, by its path.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.files.keys().map(String::as_str)
    }

    /// The pack of the actor named `name` as this mod plays it.
    pub fn pack(&self, name: &str) -> ActorPack {
        ActorPack::from_bytes(name, self.read(&pack_file(name))).unwrap()
    }

    /// The BYML file at `rel`.
    pub fn byml(&self, rel: &str) -> BymlDoc {
        BymlDoc::parse(&self.read(rel)).unwrap()
    }

    pub fn flow(&self, name: &FlowName) -> Flowchart {
        Flowchart::parse(&self.read(&flows::rel(name)))
            .unwrap()
            .unwrap()
    }

    pub fn wrote_flow(&self, name: &FlowName) -> bool {
        self.wrote(&flows::rel(name))
    }

    pub fn game_data(&self) -> GameData {
        GameData::parse(&self.read(gamedata::PATH)).unwrap()
    }

    /// The spots the hook reads from this mod's GameData, until the first
    /// one it doesn't find.
    pub fn spots(&self) -> Vec<Spot> {
        let gd = self.game_data();
        let word = |spot, word| {
            let entry = gd.entry(Spot::key(spot, word).id())?;
            entry.look(field::DEFAULT_VALUE)?.as_u64().ok()
        };
        let spot = |i| {
            let mut words = [0; Spot::WORDS as usize];
            for (at, into) in (0..).zip(&mut words) {
                *into = word(i, at)?;
            }
            Some(Spot::from_words(words))
        };
        (0..).map_while(spot).collect()
    }
}

/// The actor of `doc` placed as the check `hash`.
pub fn placed(doc: &BymlDoc, hash: u64) -> &Byml {
    let mut actors = checks::actors(&doc.root).unwrap().iter();
    actors.find(|a| checks::hash_of(a) == Some(hash)).unwrap()
}

/// Every file under `dir`, by its path from there.
fn gather(dir: &Path, at: &str, files: &mut BTreeMap<String, Vec<u8>>) {
    for entry in std::fs::read_dir(dir.join(at)).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().into_string().unwrap();
        let rel = match at {
            "" => name,
            at => format!("{at}/{name}"),
        };
        match entry.file_type().unwrap().is_dir() {
            true => gather(dir, &rel, files),
            false => {
                files.insert(rel, std::fs::read(entry.path()).unwrap());
            }
        }
    }
}

pub const TOKEN_AT: Check = Check::KakWindmillFreestandingPoH;
/// The pot [`every`] puts a compass in.
pub const COMPASS_AT: Check = Check::KFNearHouseOfTwinsChildPot1;
/// The rock [`every`] puts a Hookshot in, which shows a step at a time. Both
/// ages have a copy of it.
pub const STEPS_AT: Check = Check::KFRockCircleChildRock1;
/// What [`every`] keeps off the way.
pub const EXCLUDED: [Check; 3] = [
    Check::KFMidosTopLeftChest,
    Check::KFMidosTopRightChest,
    Check::KFMidosBottomLeftChest,
];

/// The checks [`every`] puts an item of its own at, with the item: a token
/// lying in the open, a compass in a pot, an item of Link's in a pot, on a
/// Skulltula and with each merchant, and two bosses' souls in fish. Their
/// models have the most vertices, over twice and nearly twice what a fish can
/// draw, and a seed dealing one to a fish was refused.
fn chosen(romfs: &Romfs) -> Fixed {
    let pickups = [
        (&pickups::POTS, item::HAMMER),
        (&pickups::SKULLTULAS, item::ARMOR_ADULT_HOVER_BOOT),
    ];
    let first = |kind: &pickups::Kind| kind.checks(romfs).unwrap()[0].hash;
    let mut copies = map_copies::sets().into_iter().map(|(copy, _)| copy);
    let compass = copies.find(|c| c.contains("Compass")).unwrap();
    let sales = gifts::GIFTS.iter().filter(|g| g.is_sale());
    let fish = fish::find(romfs).unwrap().into_iter().map(|f| f.hash);
    let souls = [ours::name::SOUL_BARINADE, ours::name::SOUL_GANON];
    pickups
        .map(|(kind, item)| (first(kind), item))
        .into_iter()
        .chain([
            (TOKEN_AT.hash(), item::TOKEN_GOLD),
            (COMPASS_AT.hash(), &compass),
            (STEPS_AT.hash(), item::HOOKSHOT),
        ])
        .chain(sales.map(|g| (g.hash(), item::HOOKSHOT)))
        .chain(fish.zip(souls))
        .map(|(hash, item)| (hash, item.to_string()))
        .collect()
}

/// Every shuffle on but the doors', both gates on a goal, every cut scene
/// skipped that no hint keeps, and every stone hinting, with [`chosen`]'s
/// items where it says.
fn everything(romfs: &Romfs) -> (Settings, Extras) {
    let mut settings = every_shuffle();
    for on in [
        Setting::SkipCutscenes,
        Setting::BreakablesRespawn,
        Setting::ProgressiveItems,
        Setting::ZorasDomainThawed,
    ] {
        settings.set(on, true);
    }
    settings.set(Setting::Hints, StoneHints::Always);
    // A key more than locks in two temples: every count of keys meets it,
    // and the stones name barren areas over a pool with copies to spare.
    settings.set(Setting::SpareSmallKeys, true);
    settings.set(Setting::BarrenHints, 10);
    settings.set(Setting::AdultJabuJabu, AdultJabu::AfterMorpha);
    settings.set(Setting::RainbowBridge, Bridge::Custom);
    settings.set(Setting::BridgeGoal, "1 of medallions");
    settings.set(Setting::GanonsBossKey, GanonsBossKey::SixMedallions);
    // They edit the pouch table too, and once wrote it over the stand-ins'
    // rows.
    settings.set(Setting::Bombchus, Bombchus::Free);
    settings.set(Setting::Dogs, Dogs::Anywhere);
    settings.set(Setting::DogsInDungeons, true);
    settings.set(Setting::WinCondition, WinCondition::DogHunt);
    let extras = Extras {
        place: chosen(romfs),
        exclude: EXCLUDED
            .map(|c| check_names::of(c.hash()).unwrap().to_owned())
            .into(),
        christmas_lights: true,
        ..Extras::default()
    };
    (settings, extras)
}

/// What the suite's tests share, made by the first that asks. One that can't
/// be made fails every test asking, but is tried only once: a `OnceLock`
/// alone would try again for each.
pub struct Shared<T>(OnceLock<Result<Option<T>, ()>>);

impl<T> Shared<T> {
    pub const fn new() -> Self {
        Self(OnceLock::new())
    }

    /// `None` without the dump.
    pub fn get(&self, make: fn() -> Option<T>) -> Option<&T> {
        match self.0.get_or_init(|| catch_unwind(make).map_err(drop)) {
            Ok(made) => made.as_ref(),
            Err(()) => panic!("the first test to ask says why this can't be made"),
        }
    }
}

/// [`everything`], in a folder named `name`.
pub fn every_anew(name: &str) -> Option<Mod> {
    let (settings, extras) = everything(&zootr_game::game::dev_dump()?);
    Mod::write(name, settings, extras)
}

pub fn every() -> Option<&'static Mod> {
    static MOD: Shared<Mod> = Shared::new();
    MOD.get(|| every_anew("suite-every"))
}

/// Every shuffle on, a spot both ages have a copy of being one check, and
/// the enemies shuffled.
pub fn merged() -> Option<&'static Mod> {
    static MOD: Shared<Mod> = Shared::new();
    MOD.get(|| {
        let mut settings = every_shuffle();
        settings.set(Setting::MergeAges, true);
        settings.set(Setting::ProgressiveItems, true);
        settings.set(Setting::Enemies, Enemies::Shuffled);
        Mod::write("suite-merged", settings, Extras::default())
    })
}

/// How many of [`ways`]' stones tell of a way, and how many barren areas
/// they are asked to tell of: a seed with fewer tells of them all.
pub const TOLD: (usize, usize) = (6, 10);

/// A seed whose dungeons, bosses, ways between areas and starts all move,
/// with a trap in many a check and one check in forty excluded. Its stones
/// tell of ways, barren areas and the very check. Its fights are twice as
/// hard and wait for their souls, as people do, and either Link uses every
/// item, in autumn.
pub fn ways() -> Option<&'static Mod> {
    static MOD: Shared<Mod> = Shared::new();
    MOD.get(|| {
        let mut settings = favorites::randomizer();
        for on in [
            Setting::ShuffleOverworldEntrances,
            Setting::ShuffleSpawns,
            Setting::ShuffleBossSouls,
            Setting::ShuffleGanonsSoul,
            Setting::KakarikoGate,
            // Room for the souls: the favorite's own checks haven't enough.
            Setting::LooseItems,
        ] {
            settings.set(on, true);
        }
        settings.set(Setting::ShuffleDungeonEntrances, DungeonEntrances::On);
        settings.set(Setting::ShuffleBossEntrances, BossEntrances::On);
        settings.set(Setting::OpenForest, OpenForest::Open);
        settings.set(Setting::Dogs, Dogs::Market);
        settings.extend(living::settings().map(|id| (id, true.into())));
        settings.set(Setting::IceTraps, IceTraps::Lots);
        settings.set(Setting::Hints, StoneHints::Always);
        settings.set(Setting::HintClarity, HintClarity::Place);
        settings.set(Setting::HintDistribution, HintDistribution::Everything);
        settings.set(Setting::EntranceHints, TOLD.0);
        settings.set(Setting::BarrenHints, TOLD.1);
        settings.set(Setting::DamageMultiplier, 200);
        settings.set(Setting::EnemyHealth, 200);
        settings.set(Setting::EnemySpeed, 200);
        settings.extend(TOGGLES.iter().map(|t| (t.id, true.into())));
        let extras = Extras {
            exclude: check_names::all().values().step_by(40).cloned().collect(),
            season: Season::Autumn,
            ..Extras::default()
        };
        let romfs = zootr_game::game::dev_dump()?;
        // 8's first doors are turned down before anything is placed.
        Some(Mod::of(romfs, 8, "suite-ways", settings, extras))
    })
}

/// A new game with nothing turned on.
pub fn off() -> Option<&'static Mod> {
    static MOD: Shared<Mod> = Shared::new();
    MOD.get(|| Mod::write("suite-off", Settings::new(), Extras::default()))
}

/// A seed of the game's first build, 1.0.0, with what [`every`] can't have
/// beside its own picks: every cut scene played, each level of a line its own
/// item, a ring for each dungeon's keys with its boss key on it, the maps and compasses held, the
/// fortress freed, the bags in the pool and a Hookshot in hand. The lights and
/// Jabu's wall ask for an actor only 1.1.1 has.
pub fn first_build() -> Option<&'static Mod> {
    static MOD: Shared<Mod> = Shared::new();
    MOD.get(|| {
        let mut settings = favorites::randomizer();
        for on in [
            Setting::NpcGifts,
            Setting::Songs,
            Setting::Merchants,
            Setting::ShuffleNutBag,
            Setting::ShuffleStickBag,
        ] {
            settings.set(on, true);
        }
        for off in [Setting::SkipCutscenes, Setting::ProgressiveItems] {
            settings.set(off, false);
        }
        settings.set(Setting::Bombchus, Bombchus::Bag);
        settings.set(Setting::Keys, DungeonKeys::Anywhere);
        settings.set(Setting::KeyRings, KeyRings::On);
        settings.set(Setting::BossKeys, BossKeys::Rings);
        settings.set(Setting::MapsCompasses, MapsCompasses::Start);
        settings.set(Setting::GerudoFortress, GerudoFortress::Freed);
        settings.set(Setting::StartInventory, &Start::of(&[Item::Hookshot]));
        settings.set(Setting::AdultJabuJabu, AdultJabu::AfterMorpha);
        let romfs = dev_dump_of(Release::V100)?;
        let extras = Extras {
            christmas_lights: true,
            ..Extras::default()
        };
        Some(Mod::of(romfs, 7, "suite-first-build", settings, extras))
    })
}

/// Every palette a pink no part of the game is, every pool of music and
/// voices shuffled, and lights in the towns under a snowstorm.
fn dressed() -> Extras {
    let pink = colors::Picked::of([230, 80, 170]);
    let palettes = colors::PALETTES.iter();
    let pools = audio::TRACKS.iter().map(|t| t.pool);
    let draft = audio::Draft {
        pools: (pools.filter(|p| *p != audio::Pool::Fixed))
            .map(|pool| (pool, audio::PoolMode::Shuffle))
            .collect(),
        ..audio::Draft::default()
    };
    Extras {
        colors: palettes.map(|p| (p.id.to_owned(), pink.clone())).collect(),
        audio: audio::resolve(&draft, 7, &[]).unwrap(),
        season: Season::Snowstorm,
        christmas_lights: true,
        ..Extras::default()
    }
}

/// Nothing shuffled, with every comfort on, Bombchus among the drops, each
/// line's chests holding its next level, and every drop changed, all of it
/// [`dressed`]. The fights aren't changed: an enemy's pack would get its
/// drops whether or not they list it.
pub fn comforts() -> Option<&'static Mod> {
    static MOD: Shared<Mod> = Shared::new();
    MOD.get(|| {
        let more = [Setting::BombchuDrops, Setting::ProgressiveItems];
        let on = favorites::COMFORTS.into_iter().chain(more);
        let mut settings: Settings = on.map(|id| (id, true.into())).collect();
        settings.set(Setting::BreakableDrops, DropPick::AsNeeded);
        settings.set(Setting::EnemyDrops, DropPick::AsNeeded);
        settings.set(Setting::DropSizes, Sizes::Plentiful);
        Mod::write("suite-comforts", settings, dressed())
    })
}
