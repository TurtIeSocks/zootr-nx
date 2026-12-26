//! One seed's settings as the export resolves them, and the exposed
//! options' settings.

use std::collections::{BTreeSet, HashSet};

use anyhow::{Context, Result};
use ounce_romfs::Romfs;
use serde_json::Value;

use super::deal::{Dealt, base, parts};
use super::when::{Domain, Variant};
use super::{JOINT, OVER, SHUT, app_reads_off, changes_no_row, exposed, offered, rolls, split_at};
use zootr_content::ice_traps;
use zootr_game::checks::ItemCheck;
use zootr_game::known::ItemName;
use zootr_game::worded::Worded;
use zootr_ids::progressive::Lines;
use zootr_ids::settings::{
    At, Bombchus, BossEntrances, Bridge, Brings, DungeonEntrances, DungeonKeys, FILLERS, Fillers,
    GanonsBossKey, Id, Kind, NewGame, PACKS, Setting, Settings, Sizes, TrickItem, WinCondition,
    Words, def, tricks, value_word,
};
use zootr_logic::entrances::{Entrances, Shuffle, SpawnPins, SpawnPool, Table, WarpPins, Warps};
use zootr_logic::goals::Goal;
use zootr_logic::holders::gifts;
use zootr_logic::logic::{Data, Got, Location, Play, World, held};
use zootr_logic::rules::{Book, Ctx, Have, Need};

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

    /// What a seed's rules resolve against, with `open` left open.
    fn ctx(&self, new_game: &NewGame, open: &Words, doors: &Entrances) -> Ctx {
        Ctx {
            open: open.clone(),
            lines: lines(new_game, open),
            // Read for the world's rules, with words left open: each
            // player's world rolls the prices.
            carried_prices: !open.is_empty(),
            landing: self.spawns.starts().to_vec(),
            ..Ctx::new(new_game, doors)
        }
    }

    /// What `goal` asks of Link in a seed of `new_game` with `open` left
    /// open.
    pub(super) fn goal(&self, goal: &Goal, new_game: &NewGame, open: &Words) -> Result<Need> {
        goal.need(&self.book, &self.ctx(new_game, open, &Entrances::default()))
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
        Self::build_with(dump, settings, open, Entrances::opened)
    }

    /// [`Seed::build_in`] with its shuffled doors, starts and warps rolled
    /// from `seed`, and where each door leads as `EXIT=TARGET`, each start,
    /// and where each warp lands.
    pub fn rolled_in(dump: &Dump, settings: &Settings, seed: u64) -> Result<(Self, Rolled)> {
        let mut rolled = Rolled::default();
        let built = Self::build_with(dump, settings, &Words::default(), |table, shuffle| {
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
        Ok((built, rolled))
    }

    /// The seed with `doors` (when any shuffle) leading where they do.
    fn build_with(
        dump: &Dump,
        settings: &Settings,
        open: &Words,
        doors: impl FnOnce(&Table, Shuffle) -> Result<Entrances>,
    ) -> Result<Self> {
        let romfs = dump.romfs;
        let dealt = dump.deal(settings)?;
        let (new_game, checks) = (&dealt.new_game, &dealt.checks);
        let shuffle = Shuffle::of(new_game);
        let rolled = match shuffle.rolls() {
            true => Some(doors(&Table::read(romfs)?, shuffle)?),
            false => None,
        };
        let doors = rolled.unwrap_or_default();
        let ctx = dump.ctx(new_game, open, &doors);
        let here: BTreeSet<u64> = checks.iter().map(|c| c.hash).collect();
        let gifts = (dump.all.iter()).filter(|c| gifts::of(c).is_some());
        let undealt: Vec<ItemCheck> = (gifts.filter(|c| !here.contains(&c.hash)))
            .cloned()
            .collect();
        let mut data = dump.data.only(checks);
        let (world, undealt) = World::and_undealt(&mut data, &dump.book, &ctx, checks, &undealt)?;
        let start = held::start(new_game);
        let needed = world.items();
        // Before the trade too: the export labels the untraded pool, and a
        // kind the added items took whole is still junk a trap may take.
        let pool = (dealt.before.iter()).chain(&dealt.pool);
        let trappable = ice_traps::junk(romfs, pool, &needed)?;
        let trappable = trappable.into_iter().copied().collect();
        Ok(Self {
            dealt,
            start,
            world,
            undealt,
            trappable,
        })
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

/// The value `id` needs of a setting: a split's part its option.
fn needed(id: Id) -> Option<(Setting, Value)> {
    match id {
        Id::Part(p, n) => Some((p, split_at(p, n)?.into())),
        Id::Setting(id) => def(id).needed(),
    }
}

impl Variant {
    /// The base with this variant's settings over it.
    pub fn settings(&self) -> Settings {
        let mut s = base();
        s.lay(self.overlay.clone());
        s
    }
}

/// Each exposed option at each value besides the base's, alone over the
/// base: what a setting `requires` comes along, and what that requires in
/// turn. The settings a start flag or item is read from.
pub(super) fn values() -> Result<Vec<Settings>> {
    let domains = domains()?;
    let base = base();
    let mut out = Vec::new();
    for d in &domains {
        for value in d.values.iter().skip(1) {
            let mut overlay = Settings::from([(d.id, value.clone())]);
            let mut at = d.id;
            while let Some((p, v)) = parent(at, &domains, &base) {
                overlay.set(p, v);
                at = p.into();
            }
            out.push(overlay);
        }
    }
    Ok(out)
}

/// The value `id` needs of a setting, when the base doesn't hold it
/// already (Scrubs, pinned on; a price mode at its default).
fn parent(id: Id, domains: &[Domain], base: &Settings) -> Option<(Setting, Value)> {
    let (p, v) = needed(id)?;
    let first = domains
        .iter()
        .find(|d| d.id == p.into())
        .map(|d| &d.values[0]);
    (first.or(base.get(p)) != Some(&v)).then_some((p, v))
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
/// alone.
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
    filled.set(Setting::Keys, DungeonKeys::Rings);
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
    sizes.into_iter().chain([custom, picked, ammo]).collect()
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

/// Every exposed option and the values the world offers, the base's first.
pub(super) fn domains() -> Result<Vec<Domain>> {
    let base = base();
    let mut out = Vec::new();
    for id in exposed().into_iter().filter(|id| !changes_no_row(*id)) {
        let kind = &def(id).kind;
        let values: Vec<Value> = match kind {
            Kind::Toggle { .. } => {
                let first = base.get(id).and_then(Value::as_bool).unwrap_or(false);
                vec![first.into(), (!first).into()]
            }
            Kind::Choice { default, .. } => {
                let first = base.get(id).and_then(Value::as_str).unwrap_or(default);
                let mut v = vec![Value::String(first.to_owned())];
                let others =
                    offered(id, kind).filter(|o| o.id != first && rolls(id, &o.id).is_none());
                v.extend(others.map(|o| Value::String(o.id.clone())));
                v
            }
            Kind::Number {
                default, min, max, ..
            } => {
                let first = base.get(id).cloned().unwrap_or((*default).into());
                let ends = [*min, *max].map(Value::from).into_iter();
                let mut v = vec![first.clone()];
                v.extend(ends.filter(|e| *e != first));
                v
            }
            Kind::Inventory { .. } | Kind::Goal { .. } => continue,
        };
        out.push(Domain {
            id: id.into(),
            values,
        });
    }
    // Each part after its choice, which its seeds are varied from.
    out.extend(parts().map(|(id, among)| Domain {
        id,
        values: among.iter().map(|v| Value::from(*v)).collect(),
    }));
    Ok(out)
}

/// The seeds the export is built from, beside the base: each option's
/// other values alone, and each [`JOINT`] group's combinations whole. A
/// setting that `requires` another is varied with that one on, from the
/// seed with it on, and so is each setting of [`OVER`] with each option it
/// changes, and then with what [`SHUT`] takes back.
pub(super) fn variants() -> Result<Vec<Variant>> {
    let domains = domains()?;
    let base = base();
    let domain = |id: Setting| domains.iter().find(|d| d.id == id.into());
    let mut out: Vec<Variant> = Vec::new();
    for group in JOINT {
        // The combination of every base value is the base.
        for overlay in combos(group, &domains)?.into_iter().skip(1) {
            out.push(Variant {
                key: overlay.clone(),
                overlay,
                from: None,
                beside: None,
            });
        }
    }
    let joint = |id: Setting| JOINT.iter().any(|g| g.contains(&id));
    let alone = |d: &&Domain| !matches!(d.id, Id::Setting(id) if joint(id));
    for d in domains.iter().filter(alone) {
        let needed = needed(d.id);
        for value in d.values.iter().skip(1) {
            let mut overlay = Settings::from([(d.id, value.clone())]);
            let mut key = overlay.clone();
            let from = match (needed.clone(), parent(d.id, &domains, &base)) {
                (None, _) => None,
                // The base holds it already. A pick of an option that varies
                // still picks this one out: a fixed price only under Fixed.
                (Some((p, v)), None) => {
                    if domain(p).is_some() {
                        key.set(p, v);
                    }
                    None
                }
                (_, Some((p, v))) if joint(p) => {
                    key.set(p, v.clone());
                    let mut with_parent = Settings::from([(p, v)]);
                    // A parent in a group comes with its group's base values.
                    if let Some(g) = JOINT.iter().find(|g| g.contains(&p)) {
                        for &id in g.iter().filter(|id| **id != p) {
                            let first = domain(id).map(|x| x.values[0].clone());
                            with_parent.set(id, first.unwrap_or_default());
                        }
                    }
                    overlay.lay(with_parent.clone());
                    let at = out.iter().position(|v| v.overlay == with_parent);
                    Some(at.with_context(|| format!("no seed with {p} on for {}", d.id))?)
                }
                // Varied from the seed with its parent's value, and only
                // where that seed holds. The parent's own seed is the first
                // to hold it: options come in order, a parent first.
                (_, Some((p, v))) => {
                    let at = (out.iter().position(|o| o.key.get(p) == Some(&v)))
                        .with_context(|| format!("no seed with {p} at {v} for {}", d.id))?;
                    overlay.lay(out[at].overlay.clone());
                    key.lay(out[at].key.clone());
                    Some(at)
                }
            };
            out.push(Variant {
                overlay,
                key,
                from,
                beside: None,
            });
        }
    }
    for (over, kind) in (OVER.iter()).flat_map(|(over, on)| on.iter().map(move |&k| (*over, k))) {
        let alone = Settings::from([(Id::from(kind), Value::Bool(true))]);
        let from = (out.iter().position(|v| v.overlay == alone))
            .with_context(|| format!("no seed with {kind} alone"))?;
        let overlay = alone.with(over, true);
        out.push(Variant {
            key: overlay.clone(),
            overlay,
            from: Some(from),
            beside: None,
        });
    }
    let (over, shut, kinds) = SHUT;
    let first = |id: Id| domains.iter().find(|d| d.id == id).map(|d| &d.values[0]);
    // The one seed of its group with nothing else off the base.
    let shuts = |v: &Variant| {
        let mut set = v.overlay.known();
        v.overlay.get(Setting::GerudoFortress) == Some(&shut.into())
            && set
                .all(|(id, value)| id == Setting::GerudoFortress.into() || first(id) == Some(value))
    };
    let beside = (out.iter().position(shuts)).with_context(|| format!("no seed with {shut:?}"))?;
    for &kind in kinds {
        let both = Settings::from([(Id::from(kind), Value::Bool(true))]).with(over, true);
        let from = (out.iter().position(|v| v.overlay == both))
            .with_context(|| format!("no seed with {over} and {kind}"))?;
        let mut overlay = both.clone();
        overlay.lay(out[beside].overlay.clone());
        out.push(Variant {
            overlay,
            key: both.with(Setting::GerudoFortress, shut),
            from: Some(from),
            beside: Some(beside),
        });
    }
    Ok(out)
}

/// Every combination of `group`'s values, the base's first.
fn combos(group: &[Setting], domains: &[Domain]) -> Result<Vec<Settings>> {
    let mut combos: Vec<Settings> = vec![Settings::new()];
    for &id in group {
        let d = (domains.iter().find(|d| d.id == id.into()))
            .with_context(|| format!("{id} in JOINT isn't offered"))?;
        combos = (combos.into_iter())
            .flat_map(|c| {
                d.values
                    .iter()
                    .map(move |v| c.clone().with(d.id, v.clone()))
            })
            .collect();
    }
    Ok(combos)
}

/// The [`JOINT`] variants golden's cases take: each group's combinations
/// cut to a greedy all-pairs cover, so every value of each member meets
/// every value of each other member in some case. The export still builds
/// every combination; only what the tests check thins out.
pub(super) fn paired() -> Result<Vec<Settings>> {
    let domains = domains()?;
    let mut out = Vec::new();
    for group in JOINT {
        let combos = combos(group, &domains)?;
        let pairs = |c: &Settings| -> BTreeSet<String> {
            let one: Vec<String> = c.iter().map(|(k, v)| format!("{k}={v}")).collect();
            let mut out = BTreeSet::new();
            for (i, a) in one.iter().enumerate() {
                out.extend(one[i + 1..].iter().map(|b| format!("{a} {b}")));
            }
            out
        };
        let (base, rest) = combos.split_first().context("a group has no combination")?;
        let mut left: BTreeSet<String> = rest.iter().flat_map(pairs).collect();
        // The base is a case of its own.
        left.retain(|p| !pairs(base).contains(p));
        let mut picked = BTreeSet::new();
        while !left.is_empty() {
            let gain = |c: &Settings| pairs(c).intersection(&left).count();
            // The first of the most gained, so the cover is the same each run.
            let (at, best) = (rest.iter().enumerate())
                .rev()
                .max_by_key(|(_, c)| gain(c))
                .context("pairs no combination covers")?;
            left.retain(|p| !pairs(best).contains(p));
            picked.insert(at);
        }
        out.extend(picked.into_iter().map(|at| rest[at].clone()));
    }
    Ok(out)
}

/// Mixes of every option at once, in which each value of each meets each
/// value of every other: what no option's own seed shows is two of them
/// changing one row. Greedy, so about as many as the two longest options
/// have pairs.
pub(super) fn mixes() -> Result<Vec<Settings>> {
    let domains = domains()?;
    let sizes: Vec<usize> = domains.iter().map(|d| d.values.len()).collect();
    let mixes = cover(&sizes).into_iter().map(|row| {
        let mut mix = base();
        for (d, v) in domains.iter().zip(row) {
            mix.set(d.id, d.values[v].clone());
        }
        mix
    });
    Ok(mixes.collect())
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
    use crate::OPTIONS;
    use zootr_ids::settings::GerudoFortress;
    use zootr_ids::settings::{Scrubs, TrickAt, words_on};

    /// Every value of each joint member meets every value of each other
    /// member in a paired case or the base, from far fewer cases than
    /// every combination.
    #[test]
    fn paired_meets_every_pair_of_values() {
        let domains = domains().unwrap();
        let paired = paired().unwrap();
        for group in JOINT {
            let combos = combos(group, &domains).unwrap();
            let cases: Vec<&Settings> = std::iter::once(&combos[0])
                .chain(paired.iter().filter(|c| {
                    c.known()
                        .all(|(id, _)| group.iter().any(|&g| id == g.into()))
                }))
                .collect();
            for (i, a) in group.iter().enumerate() {
                for b in &group[i + 1..] {
                    let values = |id: Setting| {
                        let id = Id::from(id);
                        &domains.iter().find(|d| d.id == id).unwrap().values
                    };
                    for va in values(*a) {
                        for vb in values(*b) {
                            let met = cases
                                .iter()
                                .any(|c| c.get(*a) == Some(va) && c.get(*b) == Some(vb));
                            assert!(met, "{a}={va} never meets {b}={vb}");
                        }
                    }
                }
            }
            // A pair's pairs are its every combination.
            assert!(
                group.len() == 2 || cases.len() * 4 < combos.len(),
                "{group:?}: {} cases",
                cases.len()
            );
        }
    }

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

    /// Dream World Breakables waits on any of three, so each has its seed
    /// with it on: with the pots' alone, the world would lack the rest.
    #[test]
    fn dream_world_breakables_is_varied_with_each_kind() {
        let all = variants().unwrap();
        for kind in [Setting::Pots, Setting::Crates, Setting::Grass] {
            let both = Settings::from([(Id::from(kind), Value::Bool(true))])
                .with(Setting::DreamBreakables, true);
            let v = all.iter().find(|v| v.overlay == both);
            let from = &all[v.unwrap().from.unwrap()];
            assert_eq!(from.overlay.known().count(), 1, "{kind}");
        }
    }

    /// With every carpenter freed the Gerudo Thief's rematch never opens,
    /// so its pots and crates are varied with that too.
    #[test]
    fn the_thiefs_shut_room_is_varied_with_what_breaks_in_it() {
        let all = variants().unwrap();
        for kind in [Setting::Pots, Setting::Crates] {
            let key = Settings::from([(Id::from(kind), Value::Bool(true))])
                .with(Setting::DreamBreakables, true)
                .with(Setting::GerudoFortress, GerudoFortress::Freed);
            let v = all.iter().find(|v| v.key == key).unwrap();
            let beside = &all[v.beside.unwrap()];
            assert_eq!(beside.overlay.get(kind), None, "{kind}");
            assert_eq!(v.overlay.get(Setting::DreamBreakables), Some(&true.into()));
        }
    }

    /// Each player's world rolls the prices, and only the app reads the
    /// drops, so the export builds no seed for either.
    #[test]
    fn a_setting_that_changes_no_row_builds_no_seed() {
        assert!(OPTIONS.iter().any(|&id| changes_no_row(id)));
        let idle = |(id, _): (Id, &Value)| matches!(id, Id::Setting(id) if changes_no_row(id));
        for v in variants().unwrap() {
            assert!(!v.overlay.known().any(idle), "{:?}", v.overlay);
        }
    }

    /// A file from a world before these options opens with what that
    /// world always held: chests, Business Scrubs and the race.
    #[test]
    fn an_older_file_keeps_chests_scrubs_and_the_race() {
        let base = base();
        for id in [Setting::Chests, Setting::RunningRace] {
            assert_eq!(base.get(id), Some(&Value::Bool(true)), "{id}");
        }
        let all = Value::from(Scrubs::All);
        assert_eq!(base.get(Setting::Scrubs), Some(&all));
        let scrubs = domains()
            .unwrap()
            .into_iter()
            .find(|d| d.id == Setting::Scrubs.into());
        assert_eq!(scrubs.unwrap().values[0], all);
    }
}
