//! One seed's settings as the export resolves them, and the exposed
//! options' settings.

use std::collections::{BTreeSet, HashMap, HashSet};

use anyhow::{Context, Result};
use ounce_formats::Romfs;
use serde_json::Value;

use super::ids::Ids;
use super::when::{Domain, Variant};
use super::{JOINT, SPLIT, exposed, names, offered, rolls, split_at, world_reads};
use crate::checks::{self, ItemCheck};
use crate::entrances::{Entrances, Shuffle, SpawnPins, SpawnPool, Table};
use crate::fill;
use crate::ice_traps;
use crate::logic::{Data, Got, Play, World};
use crate::progressive::Lines;
use crate::rules::{Book, Ctx, Have};
use crate::settings::{
    BossEntrances, DungeonEntrances, IceTraps, Id, Kind, NewGame, Scrubs, Setting, Settings, Sizes,
    choice_id, schema, value_word,
};
use crate::shuffle::{self, Fixed};

/// Every item the world names, by its AP ids.
pub(super) fn named_by_id(ids: &Ids) -> HashMap<u64, &'static str> {
    ids.actors(names::named().map(names::same))
}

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
    /// The items of the deal's pool, before and after its trade, a trap
    /// may take (`ice_traps::junk`).
    pub trappable: BTreeSet<String>,
}

/// One seed's deal as the export sees it: the checks AP places, and the
/// items it places there.
pub(super) struct Dealt {
    pub new_game: NewGame,
    pub checks: Vec<ItemCheck>,
    /// The checks the deal shuffles.
    pub free: BTreeSet<u64>,
    /// The item each other check keeps.
    pub kept: HashMap<u64, String>,
    pub pool: Vec<String>,
    /// The pool before settings' added items took their rupees: `pool`
    /// with each traded one turned back. What the world sums before it
    /// trades them in, as `starter_bags::swap_in` does.
    pub before: Vec<String>,
    /// What settings add to the pool, in `starter_bags::added`'s order, at
    /// the level the pool holds each.
    pub added: Vec<String>,
}

impl Dealt {
    /// The actors AP ids can name for this slot: the pool's, and the trap
    /// the room may send when the seed has traps.
    pub fn actors(&self) -> Vec<&str> {
        let pool = self.pool.iter().map(|a| names::same(a));
        let trap = (self.new_game.ice_traps != IceTraps::Off).then_some(ice_traps::POOLED);
        pool.chain(trap).collect()
    }

    /// The actor Link gets for each AP id this slot's items go by: the
    /// pool's and the trap's. With progressive items on, a line goes by
    /// its key level's id (`names::line`) and gives this seed's first level
    /// of it, which the hook climbs from: the Nut Bag (20) with its shuffle
    /// on, the (30) without, Double Magic alone with magic from the first
    /// magic item.
    pub fn by_id(&self, ids: &Ids) -> Result<HashMap<u64, &str>> {
        let mut out = ids.actors(self.actors());
        if !self.new_game.progressive {
            return Ok(out);
        }
        for actor in self.actors() {
            if let Some((_, key)) = names::line(actor)?
                && let Some(id) = ids.item_id(key)
            {
                out.insert(id, actor);
            }
        }
        Ok(out)
    }

    /// [`Dealt::by_id`] over every item the world names: the room can
    /// send one this slot never deals (a host's `/send`, AP's start
    /// inventory), and Link gets it as itself.
    pub fn any_by_id(&self, ids: &Ids) -> Result<HashMap<u64, &str>> {
        let mut out: HashMap<u64, &str> = named_by_id(ids);
        out.extend(self.by_id(ids)?);
        Ok(out)
    }

    pub fn new(romfs: &Romfs, settings: &Settings) -> Result<Self> {
        Self::of(romfs, checks::all(romfs)?, settings)
    }

    /// [`Dealt::new`] from every check, as [`checks::all`] gives them.
    fn of(romfs: &Romfs, all: Vec<ItemCheck>, settings: &Settings) -> Result<Self> {
        // Every world has Saria's and Zelda's ocarinas as locations,
        // whatever NPC Gifts says.
        let new_game = NewGame {
            keep_gifts: false,
            ..NewGame::from_settings(settings, &[])?
        };
        let checks = checks::dealt_of(romfs, all, &new_game)?;
        let fixed = Fixed::new();
        let deal = shuffle::deal(&checks, &fixed, &new_game)?;
        let pool: Vec<String> = deal.items.iter().map(|i| i.to_string()).collect();
        let mut before = pool.clone();
        for (item, rupee) in &deal.traded {
            let at = before.iter().position(|i| i == item);
            let at = at.with_context(|| format!("{item} was traded in but isn't dealt"))?;
            before[at] = rupee.to_string();
        }
        let added = deal.added.iter().map(|i| i.to_string()).collect();
        let free: BTreeSet<u64> = deal.free.iter().map(|c| c.hash).collect();
        let mut kept: HashMap<u64, String> = (deal.placed.iter())
            .map(|p| (p.check.hash, p.item.to_owned()))
            .collect();
        for c in checks.iter().filter(|c| !free.contains(&c.hash)) {
            kept.entry(c.hash)
                .or_insert_with(|| crate::keys::held(c).to_owned());
        }
        Ok(Self {
            new_game,
            checks,
            free,
            kept,
            pool,
            before,
            added,
        })
    }
}

/// `new_game`'s upgrade lines, each a setting in `open` can lengthen at
/// its longest, so every value reads the rules the same way. A longer line
/// only lets a higher level stand in for a lower one.
fn lines(new_game: &NewGame, open: &BTreeSet<String>) -> Lines {
    let mut lines = Lines::of(new_game);
    lines.nut_bag |= open.contains(Setting::ShuffleNutBag.word());
    lines.stick_bag |= open.contains(Setting::ShuffleStickBag.word());
    lines.kokiri_wallet |= open.contains(Setting::ShuffleKokiriWallet.word());
    lines.power_bracelet |= open.contains(Setting::ShuffleLift.word());
    lines.bronze_scale |= open.contains(Setting::ShuffleSwim.word());
    if open.contains(&value_word(Setting::Bombchus, "bag")) {
        lines.bombchus = crate::settings::Bombchus::Bag;
    }
    lines.magic_meter |= open.contains(Setting::ShuffleMagicMeter.word());
    lines.magic_apart &= !open.contains(Setting::ShuffleMagicMeter.word());
    lines
}

/// What a golden case's seed rolled, which the world takes instead of
/// rolling its own: each moved door as `EXIT=TARGET`, and the starts.
#[derive(Default)]
pub struct Rolled {
    pub doors: Vec<String>,
    pub spawns: Option<SpawnPins>,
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
        let _held = crate::per_seed::hold(romfs);
        let book = Book::load()?;
        Ok(Self {
            romfs,
            all: checks::all(romfs)?,
            data: Data::every(romfs)?,
            spawns: SpawnPool::read(romfs, &Table::read(romfs)?, &book)?,
            book,
        })
    }
}

impl<'a> Dump<'a> {
    #[cfg(test)]
    pub fn romfs(&self) -> &'a Romfs {
        self.romfs
    }

    /// The deal `settings` make, with no logic built.
    pub(super) fn deal(&self, settings: &Settings) -> Result<Dealt> {
        Dealt::of(self.romfs, self.all.clone(), settings)
    }
}

impl Seed {
    /// `settings` resolved as a normal seed would, with `open` left open.
    #[cfg(test)]
    pub fn build(romfs: &Romfs, settings: &Settings, open: &BTreeSet<String>) -> Result<Self> {
        Self::build_in(&Dump::new(romfs)?, settings, open)
    }

    /// [`Seed::build`] from game data read once.
    pub fn build_in(dump: &Dump, settings: &Settings, open: &BTreeSet<String>) -> Result<Self> {
        // Archipelago rolls the doors, so each shuffled one might lead to
        // any target its pool has.
        Self::build_with(dump, settings, open, Entrances::opened)
    }

    /// [`Seed::build_in`] with its shuffled doors and starts rolled from
    /// `seed`, and where each door leads as `EXIT=TARGET`, and each start.
    pub fn rolled_in(dump: &Dump, settings: &Settings, seed: u64) -> Result<(Self, Rolled)> {
        let mut rolled = Rolled::default();
        let built = Self::build_with(dump, settings, &BTreeSet::new(), |table, shuffle| {
            let rng = &mut crate::rng::Rng::new(seed);
            let mut doors = Entrances::roll(table, shuffle, &[], rng)?;
            rolled.doors = doors.pins(table, shuffle)?;
            if shuffle.spawns {
                doors.spawns = dump.spawns.roll(rng, &|_| true);
                rolled.spawns = Some(doors.spawns.pins());
            }
            Ok(doors)
        })?;
        Ok((built, rolled))
    }

    /// The seed with `doors` (when any shuffle) leading where they do.
    fn build_with(
        dump: &Dump,
        settings: &Settings,
        open: &BTreeSet<String>,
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
        let spawns = (rolled.as_ref())
            .map_or_else(|| new_game.entrances.spawns.clone(), |e| e.spawns.clone());
        let ctx = Ctx {
            open: open.clone(),
            lines: lines(new_game, open),
            entrances: rolled.filter(|_| shuffle.any()),
            spawns,
            // Read for the world's rules, with words left open: each
            // player's world rolls the prices.
            carried_prices: !open.is_empty(),
            landing: dump.spawns.landing(),
            ..Ctx::new(new_game)
        };
        let mut data = dump.data.only(checks);
        let world = World::from_data(&mut data, &dump.book, &ctx, checks)?;
        let start = fill::start(new_game);
        let needed = world.items();
        // Before the trade too: the export labels the untraded pool, and a
        // kind the added items took whole is still junk a trap may take.
        let pool = (dealt.before.iter()).chain(&dealt.pool).map(String::as_str);
        let trappable = ice_traps::junk(romfs, pool, &needed)?;
        let trappable = trappable.into_iter().map(str::to_owned).collect();
        Ok(Self {
            dealt,
            start,
            world,
            trappable,
        })
    }

    /// How many traps the app's seed puts in the pool, as its own swap
    /// counts them.
    #[cfg(test)]
    pub fn traps(&self, romfs: &Romfs) -> usize {
        let mut items: Vec<&str> = self.dealt.pool.iter().map(String::as_str).collect();
        let (needed, how) = (self.world.items(), self.dealt.new_game.ice_traps);
        ice_traps::swap(romfs, &mut items, &needed, how, 0).unwrap();
        items.iter().filter(|i| ice_traps::is_trap(i)).count()
    }

    /// What Link reaches holding `have`, kept checks giving theirs.
    pub fn play(&self, have: &Have) -> Play {
        let kept = self
            .dealt
            .kept
            .iter()
            .map(|(h, i)| (*h, i.as_str()))
            .collect();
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

    /// What every edge, check, source and the goal need.
    #[cfg(test)]
    pub fn needs(&self) -> String {
        let w = &self.world;
        let edges = w.edges.iter().map(|e| e.need.to_string());
        let locations = w.locations.iter().map(|l| l.need.to_string());
        let sources = w.sources.iter().map(|s| s.need.to_string());
        let goal = w.goal().iter().map(|(_, n)| n.to_string());
        let all: Vec<String> = edges.chain(locations).chain(sources).chain(goal).collect();
        all.join("\n")
    }
}

/// Settings the base holds at their own value, whatever the app's default,
/// so a seed from an older world still opens: chests, Business Scrubs and the running
/// man's race are locations those worlds always held, and Link starts with
/// nothing.
pub(super) fn pinned() -> Settings {
    Settings::from([
        (Setting::Chests, Value::Bool(true)),
        (Setting::Scrubs, choice_id(Scrubs::All).into()),
        (Setting::RunningRace, Value::Bool(true)),
        (Setting::PackSizes, choice_id(Sizes::Vanilla).into()),
        (Setting::StartInventory, Value::Object(Default::default())),
    ])
}

/// The base with `dungeons` picked for the dungeon doors, `bosses` for the
/// boss doors, and each of `pools`' entrance toggles on.
fn doors_at(dungeons: DungeonEntrances, bosses: BossEntrances, pools: &[Setting]) -> Settings {
    let mut s = base();
    s.set(Setting::ShuffleDungeonEntrances, choice_id(dungeons));
    s.set(Setting::ShuffleBossEntrances, choice_id(bosses));
    s.extend(pools.iter().map(|&id| (id, Value::Bool(true))));
    s
}

/// Every door any entrance option moves leading to every target any pool
/// gives it: the seed the export reads the doors from.
pub(super) fn every_door() -> Settings {
    doors_at(
        DungeonEntrances::OnGanon,
        BossEntrances::On,
        &[
            Setting::ShuffleOverworldEntrances,
            Setting::MixedEntrancePools,
        ],
    )
}

/// The golden's cases for the door pools and the starts, which only the
/// world rolls, so no option's seed varies them: each pool, coupled and
/// not, and the starts alone and with every door moved.
pub(super) fn door_cases() -> Vec<Settings> {
    use DungeonEntrances::{Off, On, OnGanon};
    let (home, bosses) = (BossEntrances::Off, BossEntrances::On);
    let (over, mixed, decoupled) = (
        Setting::ShuffleOverworldEntrances,
        Setting::MixedEntrancePools,
        Setting::DecoupledEntrances,
    );
    vec![
        doors_at(Off, home, &[over]),
        doors_at(Off, home, &[over, decoupled]),
        doors_at(On, home, &[decoupled]),
        doors_at(On, home, &[over, mixed]),
        doors_at(Off, bosses, &[]),
        doors_at(Off, bosses, &[decoupled]),
        doors_at(OnGanon, bosses, &[over, mixed, decoupled]),
        doors_at(Off, home, &[Setting::ShuffleSpawns]),
        doors_at(
            OnGanon,
            bosses,
            &[over, mixed, decoupled, Setting::ShuffleSpawns],
        ),
    ]
}

/// The base settings: the pinned ones, then every other exposed toggle off
/// and every split's parts at their first value, so a seed at the split's
/// option deals the same each build.
pub(super) fn base() -> Settings {
    let defs = schema();
    let mut s = pinned();
    for id in exposed() {
        if let Some(d) = defs.iter().find(|d| d.id == id)
            && let Kind::Toggle { .. } = d.kind
        {
            s.or_set(id, false);
        }
    }
    for (id, among) in parts() {
        s.set(id, among[0]);
    }
    s
}

/// Each [`SPLIT`]'s parts, with what each takes.
pub(super) fn parts() -> impl Iterator<Item = (Id, &'static [&'static str])> {
    (SPLIT.iter())
        .flat_map(|&(id, _, parts, among)| (1..=parts).map(move |n| (Id::Part(id, n), among)))
}

/// The value `id` needs of a setting: a split's part its option.
fn needed(id: Id) -> Option<(Setting, Value)> {
    match id {
        Id::Part(p, n) => Some((p, split_at(p, n)?.into())),
        Id::Setting(id) => schema().iter().find(|x| x.id == id)?.needed(),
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
    let mut out = Vec::new();
    for d in &domains {
        for value in d.values.iter().skip(1) {
            let mut overlay = Settings::from([(d.id, value.clone())]);
            let mut at = d.id;
            while let Some((p, v)) = parent(at, &domains) {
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
fn parent(id: Id, domains: &[Domain]) -> Option<(Setting, Value)> {
    let (p, v) = needed(id)?;
    let first = domains
        .iter()
        .find(|d| d.id == p.into())
        .map(|d| &d.values[0]);
    (first.or(base().get(p)) != Some(&v)).then_some((p, v))
}

/// Every exposed option and the values the world offers, the base's first.
pub(super) fn domains() -> Result<Vec<Domain>> {
    let defs = schema();
    let base = base();
    let mut out = Vec::new();
    for id in exposed().into_iter().filter(|id| !world_reads(*id)) {
        let def = defs.iter().find(|d| d.id == id);
        let kind = def
            .map(|d| &d.kind)
            .with_context(|| format!("no setting {id}"))?;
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
/// seed with it on.
pub(super) fn variants() -> Result<Vec<Variant>> {
    let domains = domains()?;
    let domain = |id: Setting| domains.iter().find(|d| d.id == id.into());
    let mut out: Vec<Variant> = Vec::new();
    for group in JOINT {
        // The combination of every base value is the base.
        for overlay in combos(group, &domains)?.into_iter().skip(1) {
            out.push(Variant {
                key: overlay.clone(),
                overlay,
                from: None,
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
            let from = match (needed.clone(), parent(d.id, &domains)) {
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
            out.push(Variant { overlay, key, from });
        }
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

/// The setting words of the exposed options, which rules can read: each
/// toggle's id and its `on` and `off`, each choice's offered options, and
/// the on words of each preset that follows one.
pub(super) fn open() -> BTreeSet<String> {
    let defs = schema();
    let mut out = BTreeSet::new();
    for def in exposed()
        .into_iter()
        .filter(|id| !world_reads(*id))
        .filter_map(|id| defs.iter().find(|d| d.id == id))
    {
        let id = def.id;
        match &def.kind {
            Kind::Toggle { .. } => {
                out.insert(id.word().to_owned());
                out.extend(["on", "off"].map(|v| value_word(id, v)));
            }
            Kind::Choice { .. } => {
                let dealt = offered(id, &def.kind).filter(|o| rolls(id, &o.id).is_none());
                out.extend(dealt.map(|o| value_word(id, &o.id)));
            }
            Kind::Inventory { .. } | Kind::Number { .. } | Kind::Goal { .. } => {}
        }
    }
    out.extend(parts().flat_map(|(id, among)| among.iter().map(move |v| value_word(id, v))));
    for &(preset, ..) in super::FOLLOWS {
        out.insert(preset.word().to_owned());
        out.insert(value_word(preset, "on"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ap::OPTIONS;
    use crate::rules::settings_read;

    /// With every option at its base, the world still shuffles chests.
    #[test]
    fn every_archipelago_seed_is_a_randomizer() {
        assert!(crate::settings::randomized(&base()));
    }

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

    /// The world reads each option's own value, so none may be on through a
    /// parent the world offers.
    #[test]
    fn an_exposed_rule_setting_has_no_exposed_parent() {
        let defs = schema();
        for id in OPTIONS
            .iter()
            .filter(|id| settings_read().contains(id.word()))
        {
            let def = defs.iter().find(|d| d.id == *id).unwrap();
            assert!(!def.parent.is_some_and(|p| OPTIONS.contains(&p)), "{id}");
        }
    }

    /// Each player's world rolls the prices, so no price setting changes
    /// a row: the export builds no seed for one.
    #[test]
    fn a_price_setting_builds_no_seed() {
        assert!(OPTIONS.iter().any(|&id| super::world_reads(id)));
        let price = |(id, _): (Id, &serde_json::Value)| matches!(id, Id::Setting(id) if super::world_reads(id));
        for v in variants().unwrap() {
            let priced = v.overlay.known().any(price);
            assert!(!priced, "{:?}", v.overlay);
        }
    }

    /// With progressive items on, a received line gives the seed's own
    /// first level of it, which the hook climbs from.
    #[test]
    fn a_line_s_id_gives_the_seed_s_first_level() {
        use crate::known::{Name, item};

        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let ids = Ids::load().unwrap();
        let gives = |on: &[Setting], key: &Name| {
            let mut settings = base();
            for &id in [Setting::ProgressiveItems, Setting::NpcGifts]
                .iter()
                .chain(on)
            {
                settings.set(id, true);
            }
            let dealt = Dealt::new(&romfs, &settings).unwrap();
            let id = ids.item_id(key.get()).unwrap();
            dealt.by_id(&ids).unwrap()[&id].to_owned()
        };
        let (nuts, meter) = (item::NUT_BAG_MEDIUM, crate::magic::meter::METER);
        assert_eq!(gives(&[], nuts), nuts.get());
        assert_eq!(
            gives(&[Setting::ShuffleNutBag], nuts),
            item::NUT_BAG_SMALL.get()
        );
        assert_eq!(gives(&[], meter), meter.get());
        // Progressive items keep the meter in the line even with the
        // setting on, so the line's first level is the meter.
        assert_eq!(gives(&[Setting::ShuffleMagicMeter], meter), meter.get());
    }

    /// A file from a world before these options opens with what that
    /// world always held: chests, Business Scrubs and the race.
    #[test]
    fn an_older_file_keeps_chests_scrubs_and_the_race() {
        let base = base();
        for id in [Setting::Chests, Setting::RunningRace] {
            assert_eq!(base.get(id), Some(&Value::Bool(true)), "{id}");
        }
        let all = Value::from(choice_id(Scrubs::All));
        assert_eq!(base.get(Setting::Scrubs), Some(&all));
        let scrubs = domains()
            .unwrap()
            .into_iter()
            .find(|d| d.id == Setting::Scrubs.into());
        assert_eq!(scrubs.unwrap().values[0], all);
    }

    #[test]
    fn a_normal_seed_leaves_no_setting_open() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let seed = Seed::build(&romfs, &base(), &BTreeSet::new()).unwrap();
        assert!(!seed.needs().contains("setting:"));
    }
}
