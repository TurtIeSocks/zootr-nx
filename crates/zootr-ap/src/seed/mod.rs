//! One seed's settings as the export resolves them, and the exposed
//! options' settings.

use std::collections::{BTreeSet, HashSet};

use anyhow::Result;
use ounce_romfs::Romfs;
use serde_json::Value;

use super::deal::{Dealt, base, parts};
use super::{app_reads_off, changes_no_row, exposed, offered, rolls};
use zootr_content::ice_traps;
use zootr_game::checks::ItemCheck;
use zootr_game::known::ItemName;
use zootr_game::worded::Worded;
use zootr_ids::progressive::Lines;
use zootr_ids::settings::{
    At, Bombchus, BossEntrances, Bridge, Brings, DoorOfTime, DungeonEntrances, DungeonKeys,
    FILLERS, Fillers, GanonsBossKey, KeyMode, KeyRings, Kind, NewGame, PACKS, Setting, Settings,
    Sizes, TrickItem, WinCondition, Words, def, tricks, value_word, words_on,
};
use zootr_ids::{foes, npcs};
use zootr_logic::entrances::{Entrances, Shuffle, SpawnPins, SpawnPool, Table, WarpPins, Warps};
use zootr_logic::goals::Goal;
use zootr_logic::holders::gifts;
use zootr_logic::logic::{Data, Got, Location, Play, RoomPlaces, World, held};
use zootr_logic::rules::{Book, Ctx, Have, Need};

mod implied;
pub(crate) mod layouts;
mod variants;

use layouts::{Lay, Unlaid};

pub(super) use variants::{domains, paired, values, variants};

/// What Link reaches holding everything. The rest never happens, so the
/// export leaves it out.
#[derive(Default, PartialEq)]
pub(super) struct Everything {
    pub checks: HashSet<u64>,
    /// By name: the variants' worlds hold different sources.
    pub sources: BTreeSet<String>,
    /// By index into the world's places.
    pub places: BTreeSet<usize>,
}

impl Everything {
    /// What Link reaches holding everything in any of the seeds `each` came
    /// from, each built with its settings set: what an option lets Link
    /// into, like the dead tree under Adult Deku Tree, or Bombchu Bowling's
    /// prizes with NPC Gifts on and Bombchus free. The rest never happens.
    pub fn union(each: impl IntoIterator<Item = Everything>) -> Self {
        let mut reach = Everything::default();
        for other in each {
            reach.checks.extend(other.checks);
            reach.sources.extend(other.sources);
            reach.places.extend(other.places);
        }
        reach
    }
}

/// One seed's settings as the export sees them: what's dealt, what Link
/// starts with, and the graph.
pub(super) struct Seed {
    /// Each dungeon whose small keys it lays, and which of its pool's
    /// layouts by.
    pub laid: Vec<(zootr_ids::dungeon::Dungeon, usize)>,
    pub dealt: Dealt,
    pub start: Have,
    pub world: World,
    /// Where the gifts these settings don't deal would be.
    pub undealt: Vec<Location>,
    /// The items of the deal's pool, before and after its trade, a trap
    /// may take (`ice_traps::junk`).
    pub trappable: BTreeSet<ItemName>,
}

/// `new_game`'s upgrade lines, each a setting in `open` can lengthen at
/// its longest, so every value reads the rules the same way. A longer line
/// only lets a higher level stand in for a lower one.
fn lines(new_game: &NewGame, open: &Words) -> Lines {
    let mut lines = Lines::of(new_game);
    lines.nut_bag |= open.has(Setting::ShuffleNutBag);
    lines.stick_bag |= open.has(Setting::ShuffleStickBag);
    lines.kokiri_wallet |= open.has(Setting::ShuffleKokiriWallet);
    lines.power_bracelet |= open.has(Setting::ShuffleLift);
    lines.bronze_scale |= open.has(Setting::ShuffleSwim);
    lines.feather |= open.has(Setting::ShuffleJump);
    if open.has(Bombchus::Bag) {
        lines.bombchus = zootr_ids::settings::Bombchus::Bag;
    }
    lines.magic_meter |= open.has(Setting::ShuffleMagicMeter);
    lines.magic_apart &= !open.has(Setting::ShuffleMagicMeter);
    lines
}

/// What a golden case's seed rolled, which the world takes instead of
/// rolling its own: each moved door as `EXIT=TARGET`, the starts, and where
/// the warps land.
#[derive(Default)]
pub struct Rolled {
    pub doors: Vec<String>,
    pub spawns: Option<SpawnPins>,
    pub warps: Option<WarpPins>,
}

impl Rolled {
    /// Whether it rolled what can leave Link short of the seed: a start he
    /// can't get far from, or a warp song or owl that lands him at one.
    pub fn may_dead_end(&self) -> bool {
        self.spawns.is_some() || self.warps.is_some()
    }
}

/// What every seed reads from the game, read once for the export's many.
pub struct Dump<'a> {
    romfs: &'a Romfs,
    /// Every check, before a seed's settings pick from them.
    all: Vec<ItemCheck>,
    data: Data<'a>,
    book: Book,
    /// Every start a spawn can roll, which the world rolls itself.
    pub(super) spawns: SpawnPool,
}

impl<'a> Dump<'a> {
    pub fn new(romfs: &'a Romfs) -> Result<Self> {
        // These walk every map a dozen times between them: held, the maps
        // are parsed once for them all, and let go once they're read.
        let _held = zootr_game::per_seed::hold(romfs);
        let book = Book::load()?;
        Ok(Self {
            romfs,
            all: zootr_logic::holders::roster::all(romfs)?,
            data: Data::every(romfs)?,
            spawns: SpawnPool::read(romfs, &Table::read(romfs)?, &book)?,
            book,
        })
    }
}

impl<'a> Dump<'a> {
    pub fn romfs(&self) -> &'a Romfs {
        self.romfs
    }

    /// Each room's places, as the rules have them.
    pub(super) fn rooms(&self) -> Result<RoomPlaces> {
        self.data.rooms(&self.book)
    }

    /// What a seed's rules resolve against, with `open` left open. It has
    /// the seed's enemies: `defeat` asks nothing without them.
    fn ctx(&self, new_game: &NewGame, open: &Words, doors: &Entrances) -> Result<Ctx> {
        let ctx = Ctx {
            open: open.clone(),
            lines: lines(new_game, open),
            // Read for the world's rules, with words left open: each
            // player's world rolls the prices.
            carried_prices: !open.is_empty(),
            landing: self.spawns.starts().to_vec(),
            ..Ctx::new(new_game, doors)
        };
        Ok(ctx.with_defeats(self.romfs)?.unwrap_or(ctx))
    }

    /// What `goal` asks of Link in a seed of `new_game` with `open` left
    /// open.
    pub(super) fn goal(&self, goal: &Goal, new_game: &NewGame, open: &Words) -> Result<Need> {
        let ctx = self.ctx(new_game, open, &Entrances::default())?;
        goal.need(&self.book, &ctx)
    }

    /// The deal `settings` make, with no logic built.
    pub(super) fn deal(&self, settings: &Settings) -> Result<Dealt> {
        Dealt::of(self.romfs, self.all.clone(), settings)
    }
}

impl Seed {
    /// `settings` resolved as a normal seed would, with `open` left open.
    pub fn build_in(dump: &Dump, settings: &Settings, open: &Words) -> Result<Self> {
        // Archipelago rolls the doors, so each shuffled one might lead to
        // any target its pool has.
        Self::build_with(dump, settings, open, None, Entrances::opened)
    }

    /// [`Seed::build_in`] with its shuffled doors, starts and warps rolled
    /// from `seed`, and where each door leads as `EXIT=TARGET`, each start,
    /// and where each warp lands.
    pub fn rolled_in(
        dump: &Dump,
        settings: &Settings,
        seed: u64,
        lay: Lay,
    ) -> Result<(Self, Rolled)> {
        let mut rolled = Rolled::default();
        let closed = Words::default();
        let built = Self::build_with(dump, settings, &closed, Some(lay), |table, shuffle| {
            let rng = &mut zootr_game::rng::Rng::new(seed);
            let mut doors = Entrances::roll(table, shuffle, &[], rng)?;
            rolled.doors = doors.pins(table, shuffle)?;
            if shuffle.spawns {
                doors.spawns = dump.spawns.roll(rng, &|_| true);
                rolled.spawns = Some(doors.spawns.pins());
            }
            if shuffle.warps() {
                let spawns = shuffle.spawns.then_some(&doors.spawns);
                doors.warps = Warps::roll(&dump.spawns, rng, &shuffle, spawns);
                rolled.warps = Some(doors.warps.pins());
            }
            Ok(doors)
        })?;
        // The app's draw lays a key only at a check its seed reaches. A
        // pool's layout comes as it is: its keys are in reach by the
        // options alone, or the dungeon needs a bound (`layouts::BOUNDS`).
        // Only a roll may leave one out, of doors or of starts, and that
        // rolls again.
        let rolls = !rolled.doors.is_empty() || rolled.may_dead_end();
        if let (Some((dungeon, check)), false) = (built.stranded(), rolls) {
            let check = Book::named(check);
            anyhow::bail!("{dungeon}: these options leave no way to its small key at {check}");
        }
        Ok((built, rolled))
    }

    /// The seed with `doors` (when any shuffle) leading where they do, and
    /// its small keys laid as `lay` picks, where it lays any: each lies at
    /// its check, kept there and out of the pool.
    fn build_with(
        dump: &Dump,
        settings: &Settings,
        open: &Words,
        lay: Option<Lay>,
        doors: impl FnOnce(&Table, Shuffle) -> Result<Entrances>,
    ) -> Result<Self> {
        let romfs = dump.romfs;
        let mut dealt = dump.deal(settings)?;
        let (new_game, checks) = (&dealt.new_game, &dealt.checks);
        let shuffle = Shuffle::of(new_game);
        let rolled = match shuffle.rolls() {
            true => Some(doors(&Table::read(romfs)?, shuffle)?),
            false => None,
        };
        let doors = rolled.unwrap_or_default();
        let ctx = dump.ctx(new_game, open, &doors)?;
        let here: BTreeSet<u64> = checks.iter().map(|c| c.hash).collect();
        let gifts = (dump.all.iter()).filter(|c| gifts::of(c).is_some());
        let undealt: Vec<ItemCheck> = (gifts.filter(|c| !here.contains(&c.hash)))
            .cloned()
            .collect();
        let mut data = dump.data.only(checks);
        let mut built = World::and_undealt(&mut data, &dump.book, &ctx, checks, &undealt)?;
        let unlaid = Unlaid {
            book: &dump.book,
            ctx: &ctx,
            world: &built.0,
            checks,
            new_game,
        };
        let laid = match lay.map(|lay| lay.book(&unlaid, &data)).transpose()? {
            Some(Some((book, laid))) => {
                built = World::and_undealt(&mut data, &book, &ctx, checks, &undealt)?;
                laid
            }
            _ => Vec::new(),
        };
        let (world, undealt) = built;
        let start = held::start(new_game);
        let needed = world.items();
        // Before the trade too: the export labels the untraded pool, and a
        // kind the added items took whole is still junk a trap may take.
        let pool = (dealt.before.iter()).chain(&dealt.pool);
        let trappable = ice_traps::junk(romfs, pool, &needed)?;
        let trappable = trappable.into_iter().copied().collect();
        for (dungeon, _, lying) in &laid {
            let key = zootr_ids::keys::ring(*dungeon);
            dealt.pool.retain(|item| *item != key);
            dealt.kept.extend(lying.iter().map(|&hash| (hash, key)));
        }
        Ok(Self {
            laid: laid.into_iter().map(|(d, n, _)| (d, n)).collect(),
            dealt,
            start,
            world,
            undealt,
            trappable,
        })
    }

    /// The first small key a layout has at a check Link doesn't reach
    /// holding everything, by its dungeon. The app rolls new doors where
    /// a dungeon's keys have too few checks in reach, as a world does.
    pub fn stranded(&self) -> Option<(zootr_ids::dungeon::Dungeon, u64)> {
        if self.laid.is_empty() {
            return None;
        }
        let reached = self.everything().checks;
        let lost = self.laid.iter().filter_map(|&(dungeon, _)| {
            let key = zootr_ids::keys::ring(dungeon);
            let lain = self.dealt.kept.iter().filter(|(_, item)| **item == key);
            let lost = lain.filter(|(hash, _)| !reached.contains(*hash));
            lost.map(|(&hash, _)| (dungeon, hash)).min()
        });
        lost.min()
    }

    /// How many traps the app's seed puts in the pool, as its own swap
    /// counts them.
    pub fn traps(&self, romfs: &Romfs) -> Result<usize> {
        let mut items = self.dealt.pool.clone();
        let (needed, how) = (self.world.items(), self.dealt.new_game.ice_traps);
        ice_traps::swap(romfs, &mut items, &needed, how, 0)?;
        Ok(items.iter().filter(|i| ice_traps::is_trap(i)).count())
    }

    /// What Link reaches holding `have`, kept checks giving theirs.
    pub fn play(&self, have: &Have) -> Play {
        let kept = self.dealt.kept.iter().map(|(h, i)| (*h, i.get())).collect();
        self.world.play(have, &kept)
    }

    /// What Link reaches holding everything.
    pub fn everything(&self) -> Everything {
        let mut all = self.start.clone();
        self.dealt.pool.iter().for_each(|i| all.add(i));
        let play = self.play(&all);
        let sources = (play.rounds.iter().flatten())
            .filter_map(|g| match g {
                Got::Source(i) => Some(self.world.sources[*i].name.clone()),
                Got::Check(_) => None,
            })
            .collect();
        let seen = self.world.seen(&play.have).into_iter().enumerate();
        Everything {
            checks: play.reached,
            sources,
            places: seen.filter(|(_, s)| *s).map(|(i, _)| i).collect(),
        }
    }
}

/// The base with `dungeons` picked for the dungeon doors, `bosses` for the
/// boss doors, and each of `pools`' entrance toggles on.
fn doors_at(dungeons: DungeonEntrances, bosses: BossEntrances, pools: &[Setting]) -> Settings {
    let mut s = base();
    s.set(Setting::ShuffleDungeonEntrances, dungeons);
    s.set(Setting::ShuffleBossEntrances, bosses);
    s.extend(pools.iter().map(|&id| (id, Value::Bool(true))));
    s
}

/// Every door any entrance option moves leading to every target any pool
/// gives it, and the warps shuffled: the seed the export reads the doors
/// and the warps from.
pub(super) fn every_door() -> Settings {
    doors_at(
        DungeonEntrances::OnGanon,
        BossEntrances::On,
        &[
            Setting::ShuffleOverworldEntrances,
            Setting::ShuffleInteriorEntrances,
            Setting::ShuffleGrottoEntrances,
            Setting::MixedEntrancePools,
            Setting::ShuffleWarpSongs,
            Setting::ShuffleOwlDrops,
        ],
    )
}

/// The golden's cases for the door pools, the starts and the warps, which
/// only the world rolls, so no option's seed varies them: each pool, coupled
/// and not, the starts and each kind of warp alone, and them all with every
/// door moved and with none.
pub(super) fn door_cases() -> Vec<Settings> {
    use DungeonEntrances::{Off, On, OnGanon};
    let (home, bosses) = (BossEntrances::Off, BossEntrances::On);
    let (over, mixed, decoupled) = (
        Setting::ShuffleOverworldEntrances,
        Setting::MixedEntrancePools,
        Setting::DecoupledEntrances,
    );
    let (rooms, grottos) = (
        Setting::ShuffleInteriorEntrances,
        Setting::ShuffleGrottoEntrances,
    );
    let (spawns, songs, owls) = (
        Setting::ShuffleSpawns,
        Setting::ShuffleWarpSongs,
        Setting::ShuffleOwlDrops,
    );
    vec![
        doors_at(Off, home, &[over]),
        doors_at(Off, home, &[over, decoupled]),
        doors_at(On, home, &[decoupled]),
        doors_at(On, home, &[over, mixed]),
        doors_at(Off, bosses, &[]),
        doors_at(Off, bosses, &[decoupled]),
        doors_at(OnGanon, bosses, &[over, mixed, decoupled]),
        doors_at(Off, home, &[rooms]),
        doors_at(Off, home, &[rooms, decoupled]),
        doors_at(Off, home, &[grottos]),
        doors_at(Off, home, &[grottos, decoupled]),
        doors_at(Off, home, &[over, rooms, grottos, mixed]),
        doors_at(OnGanon, bosses, &[over, rooms, grottos, mixed, decoupled]),
        doors_at(Off, home, &[spawns]),
        doors_at(Off, home, &[songs]),
        doors_at(Off, home, &[owls]),
        doors_at(Off, home, &[spawns, songs, owls]),
        doors_at(OnGanon, bosses, &[over, mixed, decoupled, spawns]),
        doors_at(
            OnGanon,
            bosses,
            &[over, rooms, grottos, mixed, decoupled, spawns, songs, owls],
        ),
    ]
}

/// The golden's cases for an item spared in every place it's asked, with
/// its own toggle off: the places alone.
pub(super) fn trick_cases() -> Vec<Settings> {
    let full = |item: &'static TrickItem| {
        let mut s = base();
        s.extend(item.places().map(|at| (at.setting(), Value::Bool(true))));
        s
    };
    tricks::ITEMS.iter().map(full).collect()
}

/// The golden's case for the settings only the app reads, each off its
/// default: no option's seed varies them.
pub(super) fn app_reads_case() -> Settings {
    let mut s = base();
    s.extend(app_reads_off());
    s
}

/// The golden's cases for what the world turns the pool into, which no
/// option's seed varies: the packs at each size, and with every kind of
/// check that holds filler shuffled, each source's pick and then ammo
/// alone. Last, more souls than there's room for, so Link starts with some.
pub(super) fn pool_cases() -> Vec<Settings> {
    let sized = |sizes: Sizes| base().with(Setting::PackSizes, sizes);
    let mut custom = sized(Sizes::Custom);
    custom.extend(PACKS.map(|id| (id, 20.into())));
    let mut filled = base();
    let kinds = [
        Setting::Fishsanity,
        Setting::Signs,
        Setting::Bushes,
        Setting::Rocks,
        Setting::Pots,
        Setting::Grass,
        Setting::Beggar,
        Setting::Shopsanity,
        Setting::NpcGifts,
        Setting::MetZelda,
    ];
    filled.extend(kinds.map(|id| (id, true.into())));
    filled.set(Setting::Keys, DungeonKeys::Anywhere);
    filled.set(Setting::KeyRings, KeyRings::On);
    // Each source's pick is the next in the list from its usual one, past
    // ammo, whose kinds are each side's own roll.
    let mut picked = filled.clone();
    let fixed: Vec<Brings> = (Brings::ALL.iter().copied())
        .filter(|b| *b != Brings::Ammo)
        .collect();
    for (id, usual) in FILLERS.into_iter().zip(Fillers::USUAL) {
        let at = fixed.iter().position(|b| *b == usual).unwrap_or_default();
        picked.set(id, fixed[(at + 1) % fixed.len()]);
    }
    let mut ammo = filled.with(Setting::PackSizes, Sizes::Normal);
    ammo.extend(FILLERS.map(|id| (id, Brings::Ammo.into())));
    ammo.set(Setting::RupeesForAmmo, 50);
    let sizes = [Sizes::Sparse, Sizes::Normal, Sizes::Plentiful].map(sized);
    sizes
        .into_iter()
        .chain([custom, picked, ammo, short_case()])
        .collect()
}

/// The golden's case with more souls than there's room for. Link starts with
/// some of them, but not all he could, so the world has to pick the same ones.
pub fn short_case() -> Settings {
    let mut short = base();
    let npcs = (npcs::SETTINGS.iter()).filter(|&&id| id != Setting::NpcSoulsOthers);
    short.extend((foes::SETTINGS.iter().chain(npcs)).map(|&id| (id, true.into())));
    short
}

/// The golden's cases for small keys kept in their own dungeon, which
/// takes the row, chests as checks and keys that come as copies together:
/// singles and rings with chests alone, where a seed lays the most
/// dungeons, singles with pots too, where it lays fewer, and singles at
/// each toggle a dungeon's pools are bound by (`layouts::BOUNDS`): the
/// shortcuts open, which lay the Shadow Temple, and the Hookshot at both
/// ages, which the world refuses.
pub(super) fn key_cases() -> Vec<Settings> {
    let inside = |mode: KeyMode| layouts::settings(&base(), mode);
    let singles = inside(KeyMode::Singles);
    let with = |toggle: Setting| singles.clone().with(toggle, true);
    vec![
        singles.clone(),
        inside(KeyMode::Rings),
        with(Setting::Pots),
        with(Setting::DungeonShortcuts),
        with(Setting::BothAgesHookshot),
    ]
}

/// The golden's cases for a hunt's numbers, which no option's seed varies:
/// more pieces than usual, and every one of a few needed.
pub(super) fn hunt_cases() -> Vec<Settings> {
    let hunt = |total: i32, needed: i32| {
        base()
            .with(Setting::WinCondition, WinCondition::TriforceHunt)
            .with(Setting::TriforcePieces, total)
            .with(Setting::TriforcePiecesNeeded, needed)
    };
    vec![hunt(45, 25), hunt(5, 5)]
}

/// The golden's cases for the player's own goals, which no option's seed
/// varies: each kind of word and each way to join them, at either gate.
pub(super) fn goal_cases() -> Vec<Settings> {
    let goals = |bridge: &str, key: &str| {
        base()
            .with(Setting::RainbowBridge, Bridge::Custom)
            .with(Setting::BridgeGoal, bridge)
            .with(Setting::GanonsBossKey, GanonsBossKey::Custom)
            .with(Setting::GanonsBossKeyGoal, key)
    };
    vec![
        goals(
            "2 of stones and item:zora-sapphire",
            "item:hearts*6 or (beat:gohma and item:lens-of-truth)",
        ),
        goals(
            "item:gold-skulltula-token*30",
            "3 of (item:bottle-2, item:longshot, beat:morpha, 2 of songs)",
        ),
        goals(
            "5 of dungeons and 1 of bottles",
            "item:heart-pieces*6 and item:silver-scale and (item:hookshot or item:bow)",
        ),
    ]
}

/// Mixes of every option at once, in which each value of each meets each
/// value of every other: what no option's own seed shows is two of them
/// changing one row. Greedy, so about as many as the two longest options
/// have pairs. One that adds more than its pool has room for, which the
/// world refuses, shuffles Pots too for their rupees. One no roll of the
/// doors beats has the Door of Time open ([`shut_out`]).
pub(super) fn mixes(dump: &Dump) -> Result<Vec<Settings>> {
    let domains = domains()?;
    let sizes: Vec<usize> = domains.iter().map(|d| d.values.len()).collect();
    let mixes = cover(&sizes).into_iter().map(|row| {
        let mut mix = base();
        for (d, v) in domains.iter().zip(row) {
            mix.set(d.id, d.values[v].clone());
        }
        if dump.deal(&mix).is_err() {
            mix.set(Setting::Pots, true);
        }
        if shut_out(&mix) {
            mix.set(Setting::DoorOfTime, DoorOfTime::Open);
        }
        mix
    });
    Ok(mixes.collect())
}

/// Whether hardly a roll of `mix`'s doors lets Link grow up, so an adult's
/// key kept in its dungeon is out of reach: all three stones have to be in
/// a child's reach, past any dungeon's door and any boss's. None of 2,000
/// rolls did.
fn shut_out(mix: &Settings) -> bool {
    let on = words_on(mix);
    let rare = [
        DoorOfTime::Closed.at(),
        DungeonKeys::OwnDungeon.at(),
        BossEntrances::On.at(),
    ];
    let dungeons = [DungeonEntrances::On, DungeonEntrances::OnGanon];
    rare.iter().all(|&at| on.has(at)) && dungeons.iter().any(|d| on.has(d.at()))
}

/// Rows with a value below each of `sizes`, in which every two columns
/// hold every pair of their values. Each row starts from the first pair no
/// row holds yet, and each other column takes the value that adds the most
/// pairs, the lowest of a tie: the same rows each run.
fn cover(sizes: &[usize]) -> Vec<Vec<usize>> {
    // Each pair as its columns and their values, the lower column first.
    let pair = |(i, a): (usize, usize), (j, b): (usize, usize)| match i < j {
        true => (i, j, a, b),
        false => (j, i, b, a),
    };
    let mut left = BTreeSet::new();
    for (j, &many) in sizes.iter().enumerate() {
        for (i, &few) in sizes[..j].iter().enumerate() {
            left.extend((0..few).flat_map(|a| (0..many).map(move |b| (i, j, a, b))));
        }
    }
    let mut rows = Vec::new();
    while let Some(&(i, j, a, b)) = left.first() {
        let mut row = vec![(i, a), (j, b)];
        for at in (0..sizes.len()).filter(|&at| at != i && at != j) {
            let new = |v: usize, held: &(usize, usize)| left.contains(&pair(*held, (at, v)));
            let gain = |&v: &usize| row.iter().filter(|held| new(v, held)).count();
            let best = (0..sizes[at]).rev().max_by_key(gain);
            row.extend(best.map(|v| (at, v)));
        }
        for (n, &one) in row.iter().enumerate() {
            for &other in &row[n + 1..] {
                left.remove(&pair(one, other));
            }
        }
        row.sort_unstable();
        rows.push(row.into_iter().map(|(_, v)| v).collect());
    }
    rows
}

/// The setting words of the exposed options, which rules can read: each
/// toggle's id and its `on` and `off`, each choice's offered options, and
/// the on words of each preset that follows one.
pub(super) fn open() -> Words {
    let mut out = Words::default();
    for id in exposed().into_iter().filter(|id| !changes_no_row(*id)) {
        let kind = &def(id).kind;
        match kind {
            Kind::Toggle { .. } => {
                out.insert(id);
                out.insert(At::Off(id));
            }
            Kind::Choice { .. } => {
                let dealt = offered(id, kind).filter(|o| rolls(id, &o.id).is_none());
                out.extend(dealt.map(|o| value_word(id, &o.id)));
            }
            Kind::Inventory { .. } | Kind::Number { .. } | Kind::Goal { .. } => {}
        }
    }
    out.extend(parts().flat_map(|(id, among)| among.iter().map(move |v| value_word(id, v))));
    for &(preset, ..) in super::FOLLOWS {
        out.insert(preset);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_ids::settings::TrickAt;

    #[test]
    fn a_cover_holds_every_pair_of_values_in_few_rows() {
        let sizes = [2, 5, 3, 2, 4];
        let rows = cover(&sizes);
        for (j, &many) in sizes.iter().enumerate() {
            for (i, &few) in sizes[..j].iter().enumerate() {
                let held: BTreeSet<_> = rows.iter().map(|r| (r[i], r[j])).collect();
                assert_eq!(held.len(), few * many, "columns {i} and {j}");
            }
        }
        assert!(
            rows.iter()
                .flatten()
                .zip(sizes.iter().cycle())
                .all(|(v, n)| v < n)
        );
        assert!(rows.len() < 30, "{} rows", rows.len());
    }

    #[test]
    fn a_trick_case_holds_one_items_places_with_its_own_toggle_off() {
        let cases = trick_cases();
        assert_eq!(cases.len(), tricks::ITEMS.len());
        for (case, item) in cases.iter().zip(tricks::ITEMS) {
            let on = words_on(case);
            assert!(!on.has(item.everywhere), "{}", item.word);
            for at in TrickAt::ALL {
                assert_eq!(on.has(at.setting()), at.item() == item, "{at:?}");
            }
        }
    }
}
