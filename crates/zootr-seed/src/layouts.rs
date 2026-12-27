//! Small keys a seed lays inside their own dungeon by layout. Where a
//! dungeon's counting rules leave its keys fewer spots, of those the
//! seed's settings open, than it deals of them ([`Pick::laid`]), the fill can't
//! land them one at a time: the seed draws the checks they lie at before
//! its fill, and plays by that layout's rules ([`key_counts::layout`]) in
//! its own copy of the book. Nothing new is saved: every later build of
//! the seed's world reads the layout back off what its checks hold
//! ([`book`]).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use anyhow::{Result, bail, ensure};
use ounce_romfs::Romfs;
use zootr_logic::engine::worst::{Graph, State, Words};

use crate::checks::ItemCheck;
use crate::dungeon::Dungeon;
use crate::holders::roster;
use crate::key_counts;
use crate::keys::{self, DUNGEONS};
use crate::known::ItemName;
use crate::logic::scope::{Inside, Scope};
use crate::logic::spend::Sim;
use crate::logic::{Data, Location, RoomPlaces, World, held, past_boss_door, worst};
use crate::narrowing::{self, Let};
use crate::progress::Run;
use crate::rng::Rng;
use crate::rules::{Book, Ctx, Have};
use crate::settings::{DungeonKeys, NewGame, Setting, Settings};
use crate::shuffle::{self, Deal, Fixed, Started};
use crate::spots::Spot;

/// How many layouts a dungeon's draw tries before the seed gives up,
/// where it has more than [`EVERY`] to pick from.
const DRAWS: u32 = 500;

/// The most layouts a dungeon's draw tries each of, so a seed fails only
/// where none is sound. With the shortcuts open and chests alone, 3 of
/// the Shadow Temple's 792 are, and [`DRAWS`] picks miss all three in
/// about one seed of seven.
const EVERY: usize = 5_000;

/// Every way to pick `k` of `from`, in order, or nothing where there are
/// more than `most`.
fn picks(from: &[usize], k: usize, most: usize) -> Option<Vec<Vec<usize>>> {
    let mut ways = 1usize;
    for i in 0..k.min(from.len()) {
        ways = ways.checked_mul(from.len() - i)? / (i + 1);
        if ways > most {
            return None;
        }
    }
    let mut out = vec![vec![]];
    for (n, &spot) in from.iter().enumerate() {
        // Each pick so far, with and without this spot, where the spots
        // left can still fill it.
        let left = from.len() - n - 1;
        let with = out.iter().filter(|p: &&Vec<usize>| p.len() < k).cloned();
        let with: Vec<Vec<usize>> = with.map(|mut p| (p.push(spot), p).1).collect();
        out.extend(with);
        out.retain(|p| p.len() + left >= k);
    }
    Some(out)
}

/// A dungeon and the checks its small keys lie at, in order.
pub type Layout = (Dungeon, Vec<u64>);

/// Whether `new_game` may lay small keys ([`Pick::laid`]): its fill reads logic
/// and keeps them inside.
fn lays(new_game: &NewGame) -> bool {
    new_game.fills() && new_game.keys_inside()
}

/// What the pick of a seed's laid dungeons reads ([`Pick::laid`]).
pub struct Pick<'s> {
    pub book: &'s Book,
    pub ctx: &'s Ctx,
    /// The world `book` builds, for where each check stands: how its
    /// doors lead changes nothing.
    pub world: &'s World,
    pub checks: &'s [ItemCheck],
    pub new_game: &'s NewGame,
}

impl Pick<'_> {
    /// The dungeons whose small keys the seed lays by layout: those whose
    /// copies (each key, or its ring) the deal keeps inside, where the
    /// counting rules leave them fewer spots than copies
    /// ([`key_counts::room_in`]). A spot is a check before the boss door
    /// that the settings alone leave free, that may hold the copy and
    /// isn't excluded. It asks the fewest copies that meet its part's rule
    /// in the dungeon's keys file, Link holding every other item. Past the
    /// boss door a check's own rule asks no key, the door does, and a
    /// shuffle may lead another dungeon's door there: none is a spot.
    /// Plando and the seed's doors have no say, so every build of the
    /// seed's world lays the same dungeons.
    pub fn laid(&self, data: &Data) -> Result<Vec<Dungeon>> {
        Ok(self.counted(data)?.into_iter().map(|(d, _)| d).collect())
    }

    /// Whether the settings alone leave `c` a spot for `key`
    /// ([`Self::laid`]): it may hold the copy, isn't excluded, and stands
    /// somewhere before the boss door.
    fn spot(&self, rooms: &RoomPlaces, c: &ItemCheck, key: &ItemName, inside: &Inside) -> bool {
        let before = |l: &&Location| !past_boss_door(rooms, &self.world.places[l.place].0);
        let here = self.world.locations.iter().filter(|l| l.hash == c.hash);
        !self.new_game.excluded.contains(&c.hash)
            && narrowing::holds(c, key, Let::of(self.new_game), inside)
            && here.into_iter().any(|l| before(&l))
    }

    /// Each dungeon [`Self::laid`] lays, with how many copies of its keys
    /// the seed deals: the most that lie inside it.
    fn counted(&self, data: &Data) -> Result<Vec<(Dungeon, usize)>> {
        if !lays(self.new_game) {
            return Ok(vec![]);
        }
        let short = |s: &Spots| s.room() < s.copies;
        let laid = self.spots(data, 0)?.into_iter().filter(short);
        Ok(laid.map(|s| (s.dungeon, s.copies)).collect())
    }

    /// What each dungeon's spots ([`Self::laid`]) ask of its own small
    /// keys, the seed dealing `spare` more copies of each than it does.
    pub fn spots(&self, data: &Data, spare: usize) -> Result<Vec<Spots>> {
        let (world, checks, new_game) = (self.world, self.checks, self.new_game);
        let rooms = data.rooms(self.book)?;
        let deal = shuffle::deal(checks, &Fixed::new(), new_game)?;
        let inside = Inside::of(world, checks);
        let mut out = Vec::new();
        for d in DUNGEONS {
            let key = keys::ring(d);
            let copies = deal.items.iter().filter(|i| **i == key).count() + spare;
            // What Link holds with each count of its copies short of all.
            let rest = deal.items.iter().filter(|i| **i != key);
            let mut have = held::everything(&held::start(new_game), rest.map(|i| i.get()));
            let mut holding = Vec::new();
            for _ in 0..copies {
                holding.push(have.clone());
                have.add(key.get());
            }
            let spot = |c: &&&ItemCheck| self.spot(&rooms, c, &key, &inside);
            let (mut asking, mut shut) = (vec![0; copies], Vec::new());
            for c in deal.free.iter().filter(spot) {
                let (mut fewest, mut before) = (None, false);
                for l in world.locations.iter().filter(|l| l.hash == c.hash) {
                    let place = &world.places[l.place];
                    if past_boss_door(&rooms, &place.0) {
                        continue;
                    }
                    before = true;
                    let need = worst::keys_at(self.book, &rooms, place, self.ctx)?;
                    let met = |have: &Have| need.as_ref().is_none_or(|n| n.met(have, place.1));
                    fewest = fewest.into_iter().chain(holding.iter().position(met)).min();
                }
                match fewest {
                    Some(k) => asking[k] += 1,
                    None if before => shut.push(c.hash),
                    None => {}
                }
            }
            out.push(Spots {
                dungeon: d,
                copies,
                asking,
                shut,
            });
        }
        Ok(out)
    }
}

/// Each dungeon's spots in the bare world ([`crate::bare::settings`])
/// with every shuffle on, its small keys dealt one at a time and kept
/// inside it, and `spare` more of each.
pub fn spots(romfs: &Romfs, book: &Book, spare: usize) -> Result<Vec<Spots>> {
    let mut settings = crate::bare::settings();
    settings.lay(crate::settings::every_shuffle());
    settings.extend([
        (Setting::Keys, DungeonKeys::Singles.into()),
        (Setting::KeysOwnDungeon, true.into()),
    ]);
    let new_game = NewGame::from_settings(&settings)?;
    let checks = roster::dealt(romfs, &new_game)?;
    let ctx = Ctx::unrolled(&new_game);
    let mut data = Data::read(romfs, &checks)?;
    let world = World::from_data(&mut data, book, &ctx, &checks)?;
    let pick = Pick {
        book,
        ctx: &ctx,
        world: &world,
        checks: &checks,
        new_game: &new_game,
    };
    pick.spots(&data, spare)
}

/// How a dungeon's small keys fare lying where the vanilla game has
/// them ([`vanilla`]).
pub struct Vanilla {
    pub dungeon: Dungeon,
    /// The checks its small keys lie at in the vanilla game.
    pub lying: Vec<u64>,
    /// Those no rule credits a key at: each take asks more than its rule.
    pub gated: Vec<u64>,
    /// How many of its checks Link reaches with every door open.
    pub checks: usize,
    /// The checks the worst player's key spends can keep Link from.
    pub lost: Vec<u64>,
}

/// Each dungeon's vanilla small keys as a layout, tried against the
/// worst player ([`Trial`]) in the bare world ([`crate::bare::settings`])
/// with `more` laid over it. Its keys are kept inside one at a time, the
/// settings that give a laid dungeon its doors.
pub fn vanilla(romfs: &Romfs, book: &Book, more: Settings) -> Result<Vec<Vanilla>> {
    let mut settings = crate::bare::settings();
    settings.lay(more);
    settings.extend([
        (Setting::Keys, DungeonKeys::Singles.into()),
        (Setting::KeysOwnDungeon, true.into()),
    ]);
    let new_game = NewGame::from_settings(&settings)?;
    let checks = roster::dealt(romfs, &new_game)?;
    let ctx = Ctx::unrolled(&new_game);
    let mut data = Data::read(romfs, &checks)?;
    let world = World::from_data(&mut data, book, &ctx, &checks)?;
    let tried = |dungeon: Dungeon| {
        let own =
            |c: &&ItemCheck| c.item == *keys::SMALL && keys::dungeon_of(&c.file) == Some(dungeon);
        let mut lying: Vec<u64> = checks.iter().filter(own).map(|c| c.hash).collect();
        lying.sort_unstable();
        lying.dedup();
        let mut trial = Trial::new(&world, book, &ctx, dungeon, &lying)?;
        let all: Vec<usize> = (0..lying.len()).collect();
        let sure = trial.sure(&all);
        let lost = trial.checks.iter().filter(|c| !sure.contains(c));
        let gated = lying.iter().zip(&trial.gated).filter(|(_, g)| **g);
        Ok(Vanilla {
            dungeon,
            gated: gated.map(|(hash, _)| *hash).collect(),
            checks: trial.checks(),
            lost: lost.copied().collect(),
            lying,
        })
    };
    DUNGEONS.into_iter().map(tried).collect()
}

/// What a dungeon's spots ask of its own small keys ([`Pick::spots`]).
pub struct Spots {
    pub dungeon: Dungeon,
    /// The copies of its keys in the pool: each key, or its ring.
    pub copies: usize,
    /// How many spots ask each count of copies short of them all, from
    /// none: where a copy may lie with the rest in hand.
    pub asking: Vec<usize>,
    /// The spots before the boss's door that ask every copy: none of the
    /// dungeon's own may lie there.
    pub shut: Vec<u64>,
}

impl Spots {
    /// How many copies find a spot, each with only those before it in
    /// hand ([`key_counts::room_in`]).
    pub fn room(&self) -> usize {
        key_counts::room_in(&self.asking) as usize
    }

    /// The spots a copy may lie at.
    pub fn open(&self) -> usize {
        self.asking.iter().sum()
    }

    /// Every spot before the boss's door.
    pub fn all(&self) -> usize {
        self.open() + self.shut.len()
    }
}

/// Refuses more of `d`'s keys lying inside it than the `copies` its seed
/// deals. The worst player's states double with each lying key, and a
/// seed read from a file says where they lie.
fn bounded(d: Dungeon, lying: usize, copies: usize) -> Result<()> {
    ensure!(
        lying <= copies,
        "{d}: {lying} of its small keys lie inside it, and its seed deals {copies}"
    );
    Ok(())
}

/// A dungeon's graph with a key lying at each of its spots, to try
/// layouts of them against the worst player.
pub struct Trial {
    graph: Graph,
    /// Each spot's keys, as the graph has them: one, or a ring's.
    keys: Vec<Vec<usize>>,
    /// The checks at each of the graph's nodes.
    at: Vec<Vec<u64>>,
    /// Its checks Link reaches with every door open.
    checks: Vec<u64>,
    /// The spots no rule credits a key at: each take of one asks more
    /// than its rule and the flags set inside ([`worst::Built::takes`]).
    gated: Vec<bool>,
}

impl Trial {
    /// `dungeon` in `world`, with a key to lie at each of `spots`.
    pub fn new(
        world: &World,
        book: &Book,
        ctx: &Ctx,
        dungeon: Dungeon,
        spots: &[u64],
    ) -> Result<Self> {
        let scope = Scope::of(world, book, ctx, dungeon.word())?;
        let mut built = worst::graph(world, book, ctx, &scope, dungeon, spots)?;
        let keys = std::mem::take(&mut built.graph.keys);
        let keys = keys.chunks(worst::worth(ctx, dungeon)).map(<[_]>::to_vec);
        let keys: Vec<Vec<usize>> = keys.collect();
        let gated = |flags: &Vec<usize>| {
            let mut takes = built.graph.sources.iter().enumerate();
            let asks = |i: usize| built.takes.iter().any(|t| t.0 == i);
            takes.all(|(i, s)| !flags.contains(&s.flag) || asks(i))
        };
        let at = |&p: &usize| {
            let here = world.locations.iter().filter(|l| l.place == p);
            here.map(|l| l.hash).collect()
        };
        let mut trial = Self {
            at: built.places.iter().map(at).collect(),
            gated: keys.iter().map(gated).collect(),
            graph: built.graph,
            keys,
            checks: vec![],
        };
        let all = State::of((1 << trial.graph.locks) - 1);
        let mut open = vec![false; trial.graph.nodes];
        for level in 0..built.levels.len().max(1) {
            let seen = trial.graph.reach(Words::MAX, State { level, ..all });
            open.iter_mut().zip(seen).for_each(|(o, s)| *o |= s);
        }
        trial.checks = trial.checks_at(&open);
        Ok(trial)
    }

    /// The checks at the nodes `seen`, in order.
    fn checks_at(&self, seen: &[bool]) -> Vec<u64> {
        let here = self.at.iter().zip(seen).filter(|(_, s)| **s);
        let mut checks: Vec<u64> = here.flat_map(|(at, _)| at).copied().collect();
        checks.sort_unstable();
        checks.dedup();
        checks
    }

    /// How many of its checks Link reaches with every door open.
    pub fn checks(&self) -> usize {
        self.checks.len()
    }

    /// The checks Link is sure of with its keys at each of `picks` (spots
    /// by their place in the list) and none brought in, holding every
    /// other item, however the worst player spends them.
    pub fn sure(&mut self, picks: &[usize]) -> Vec<u64> {
        let keys = picks.iter().flat_map(|&i| &self.keys[i]);
        self.graph.keys = keys.copied().collect();
        let ends = self.graph.ends(Words::MAX, 0, 0);
        self.checks_at(&self.graph.sure(Words::MAX, &ends))
    }

    /// Whether [`Self::sure`] leaves Link every check.
    pub fn sound(&mut self, picks: &[usize]) -> bool {
        self.sure(picks) == self.checks
    }
}

/// One dungeon's draw: its spots, tried in the order its own RNG deals.
struct Draw {
    dungeon: Dungeon,
    /// The checks a key may lie at: first those plando set one at.
    spots: Vec<u64>,
    given: usize,
    /// How many copies the draw lays.
    drawn: usize,
    trial: Trial,
    rng: Rng,
    tries: u32,
    /// The layouts it has yet to try, shuffled, where it tries each one
    /// ([`EVERY`]).
    left: Option<Vec<Vec<usize>>>,
    /// What the last layout the worst player couldn't break lost by its
    /// rules, for the error.
    lost: Option<String>,
}

impl Draw {
    /// The next layout the worst player can't break, in check order.
    fn next(&mut self) -> Result<Vec<u64>> {
        let d = self.dungeon;
        let spots = self.given..self.spots.len();
        let mut open: Vec<usize> = spots.filter(|&i| !self.trial.gated[i]).collect();
        if open.len() < self.drawn {
            bail!(
                "{d}: {} of its small key items stay inside it, and only {} of its checks can hold one",
                self.given + self.drawn,
                self.given + open.len()
            );
        }
        if self.tries == 0 {
            self.left = picks(&open, self.drawn, EVERY);
            self.left.iter_mut().for_each(|all| self.rng.shuffle(all));
        }
        loop {
            let drawn = match &mut self.left {
                Some(left) => left.pop(),
                None if self.tries < DRAWS => {
                    self.rng.shuffle(&mut open);
                    Some(open[..self.drawn].to_vec())
                }
                None => None,
            };
            let Some(drawn) = drawn else { break };
            self.tries += 1;
            let picks: Vec<usize> = (0..self.given).chain(drawn).collect();
            if self.trial.sound(&picks) {
                let mut lying: Vec<u64> = picks.iter().map(|&i| self.spots[i]).collect();
                lying.sort_unstable();
                return Ok(lying);
            }
        }
        let lost = self
            .lost
            .as_deref()
            .unwrap_or("the worst player breaks each");
        bail!(
            "{d}: no layout of its small keys inside it leaves every check in reach, in {} draws ({lost})",
            self.tries
        );
    }
}

/// `book` with each of `layouts` laid: `world` is the one `book` builds.
fn lay(
    data: &Data,
    book: &Book,
    ctx: &Ctx,
    world: &World,
    layouts: &[Layout],
) -> Result<Arc<Book>> {
    let rooms = data.rooms(book)?;
    let mut laid = book.clone();
    for (d, lying) in layouts {
        let rules = key_counts::layout(world, &rooms, book, ctx, *d, lying)?;
        laid.lay(d.name().get(), &rules, lying.clone())?;
    }
    Ok(Arc::new(laid))
}

/// `fixed` and each key `layouts` lay, for the deal to go around.
fn around(fixed: &Fixed, layouts: &[Layout]) -> Fixed {
    let mut fixed = fixed.clone();
    for (d, lying) in layouts {
        let key = keys::ring(*d).to_string();
        fixed.extend(lying.iter().map(|&hash| (hash, key.clone())));
    }
    fixed
}

/// What a seed's fill reads, before its keys are laid.
pub struct Fill<'s, 'a, 'r> {
    pub data: &'s mut Data<'r>,
    pub book: &'s Book,
    pub ctx: &'s Ctx,
    pub checks: &'a [ItemCheck],
    /// The world `book` builds, and its sim where one is built already.
    pub world: &'s World,
    pub sim: Option<&'s Sim>,
    pub fixed: &'s Fixed,
    /// The checks left out of the shuffle ([`crate::fill::impossible`]).
    pub gone: &'s HashSet<u64>,
    pub new_game: &'s NewGame,
    pub run: &'s Run,
}

/// A seed that lays keys: its layouts, the world they make, its copy of
/// the book and its deal around the keys.
pub struct Laid<'a> {
    pub layouts: Vec<Layout>,
    pub world: World,
    pub book: Arc<Book>,
    pub deal: Deal<'a>,
}

/// A seed filled, and what its deal started Link with and kept.
pub struct Filled<'a> {
    pub filled: crate::fill::Filled<'a>,
    pub started: Started,
    pub kept: Vec<u64>,
    /// Its own world and copy of the book, where it lays keys.
    pub laid: Option<(World, Arc<Book>)>,
}

impl<'a> Fill<'_, 'a, '_> {
    /// Draw seed `seed`'s layouts, each dungeon's from an RNG of its own:
    /// for each that takes one ([`Pick::laid`]), as many of its open spots as
    /// `deal` holds copies of its keys. A layout is kept where the worst player
    /// can't break it, and where Link, holding every other item, still
    /// reaches by its rules every check he reached with the keys in hand.
    /// An open spot is one of the pick's ([`Pick::laid`]) that is in
    /// reach and asks no more to take than its rule and a flag set
    /// inside: the calculator credits a key by those, never by its
    /// price, its kind's word or a puzzle's silver rupees
    /// ([`Trial::gated`]). A key plando set inside is part
    /// of the layout, and one set outside is refused before any is tried.
    /// `None` where no dungeon takes one.
    pub fn draw(&mut self, deal: &Deal<'a>, seed: u64) -> Result<Option<Laid<'a>>> {
        let (book, ctx, checks, new_game) = (self.book, self.ctx, self.checks, self.new_game);
        let pick = Pick {
            book,
            ctx,
            world: self.world,
            checks,
            new_game,
        };
        let dungeons = pick.counted(self.data)?;
        if dungeons.is_empty() {
            return Ok(None);
        }
        let start = held::start(new_game);
        let reached = crate::fill::provable(self.world, checks, deal, &start);
        let inside = Inside::of(self.world, checks);
        shuffle::kept_inside(&deal.placed, Let::of(new_game), &inside)?;
        let rooms = self.data.rooms(book)?;
        let mut draws = Vec::new();
        for (d, copies) in dungeons {
            let key = keys::ring(d);
            let set = deal.placed.iter().filter(|p| p.item == key);
            let mut spots: Vec<u64> = set.map(|p| p.check.hash).collect();
            let given = spots.len();
            let drawn = deal.items.iter().filter(|i| **i == key).count();
            bounded(d, given + drawn, copies)?;
            let holds =
                |c: &&&ItemCheck| reached.contains(&c.hash) && pick.spot(&rooms, c, &key, &inside);
            spots.extend(deal.free.iter().filter(holds).map(|c| c.hash));
            draws.push(Draw {
                dungeon: d,
                drawn,
                trial: Trial::new(self.world, book, ctx, d, &spots)?,
                rng: Rng::named(seed, d.word()),
                spots,
                given,
                tries: 0,
                left: None,
                lost: None,
            });
        }
        let mut layouts: Vec<Layout> = Vec::new();
        for draw in &mut draws {
            layouts.push((draw.dungeon, draw.next()?));
        }
        loop {
            self.run.check()?;
            let laid = lay(self.data, book, ctx, self.world, &layouts)?;
            let world = World::from_data(self.data, &laid, ctx, checks)?;
            let fixed = around(self.fixed, &layouts);
            let deal = shuffle::deal_keeping(checks, &fixed, new_game, self.gone)?;
            // The keys aren't held here: Link takes each where it lies.
            // A way only the other age opens is no rule's to ask, so a
            // layout may read short of what the worst player leaves.
            let all = held::everything(&start, deal.items.iter().map(|i| i.get()));
            let still = world.play(&all, &crate::fill::fixed(checks, &deal)).reached;
            let mut gone: Vec<u64> = reached.difference(&still).copied().collect();
            gone.sort_unstable();
            let lost: HashSet<Dungeon> = gone.iter().filter_map(|&h| inside.dungeon(h)).collect();
            if gone.is_empty() {
                return Ok(Some(Laid {
                    layouts,
                    world,
                    book: laid,
                    deal,
                }));
            }
            // What's lost outside a laid dungeon waits on one of them.
            let named = draws.iter().any(|d| lost.contains(&d.dungeon));
            for (draw, layout) in draws.iter_mut().zip(&mut layouts) {
                if !named || lost.contains(&draw.dungeon) {
                    let keys: Vec<String> = layout.1.iter().map(|&h| Book::named(h)).collect();
                    let names: Vec<String> = gone.iter().map(|&h| Book::named(h)).collect();
                    draw.lost = Some(format!(
                        "with keys at {}, its rules lose {}",
                        keys.join(", "),
                        names.join(", ")
                    ));
                    layout.1 = draw.next()?;
                }
            }
        }
    }

    /// Fill seed `seed` from `deal`: its keys laid first where a dungeon
    /// takes a layout ([`Self::draw`]), set before the fill as plando's
    /// are, with the deal made again around them and the seed played by
    /// the layout's rules. `ready` readies the deal for the world it fills.
    pub fn fill(
        mut self,
        deal: Deal<'a>,
        seed: u64,
        ready: impl FnOnce(&World, &mut Deal<'a>) -> Result<()>,
    ) -> Result<Filled<'a>> {
        let (mut deal, laid) = match self.draw(&deal, seed)? {
            Some(drawn) => (drawn.deal, Some((drawn.world, drawn.book))),
            None => (deal, None),
        };
        let (world, book) = match &laid {
            Some((world, book)) => (world, &**book),
            None => (self.world, self.book),
        };
        ready(world, &mut deal)?;
        let (started, kept) = (deal.started.clone(), deal.kept.clone());
        let own;
        let sim = match (self.sim, &laid) {
            (Some(sim), None) => sim,
            _ => {
                own = Sim::new(world, book, self.ctx)?;
                &own
            }
        };
        let (checks, new_game) = (self.checks, self.new_game);
        let filled = crate::fill::fill(world, Some(sim), checks, deal, seed, new_game, self.run)?;
        Ok(Filled {
            filled,
            started,
            kept,
            laid,
        })
    }
}

/// What each of a seed's `spots` holds, for [`book`] to read its layouts
/// off.
pub fn held(spots: &[Spot]) -> HashMap<u64, &str> {
    (spots.iter().map(|s| (s.hash, s.item.as_str()))).collect()
}

/// The book a seed whose checks hold `held` plays by, where it isn't
/// `book`: its own copy, for a seed that lays keys. The layout is the
/// checks that hold a laid dungeon's keys.
pub fn book(
    data: &mut Data,
    book: &Book,
    ctx: &Ctx,
    checks: &[ItemCheck],
    new_game: &NewGame,
    held: &HashMap<u64, &str>,
) -> Result<Option<Arc<Book>>> {
    let layout = |(d, copies): (Dungeon, usize)| {
        let key = keys::ring(d);
        let mut lying: Vec<u64> = (held.iter())
            .filter(|(_, item)| **item == key.get())
            .map(|(&hash, _)| hash)
            .collect();
        lying.sort_unstable();
        bounded(d, lying.len(), copies).map(|()| (d, lying))
    };
    if !lays(new_game) {
        return Ok(None);
    }
    let world = World::from_data(data, book, ctx, checks)?;
    let pick = Pick {
        book,
        ctx,
        world: &world,
        checks,
        new_game,
    };
    let layouts = (pick.counted(data)?.into_iter().map(layout)).collect::<Result<Vec<Layout>>>()?;
    let layouts: Vec<Layout> = (layouts.into_iter())
        .filter(|(_, lying)| !lying.is_empty())
        .collect();
    if layouts.is_empty() {
        return Ok(None);
    }
    lay(data, book, ctx, &world, &layouts).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_draw_has_each_pick_once() {
        let all = picks(&[4, 5, 6, 7], 2, 6).unwrap();
        let mut sorted = all.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!((all.len(), sorted.len()), (6, 6));
        assert!(all.iter().all(|p| p.len() == 2 && p[0] < p[1]));
        assert_eq!(picks(&[4, 5, 6, 7], 0, 6), Some(vec![vec![]]));
        assert_eq!(picks(&[4, 5], 3, 6), Some(vec![]));
    }

    #[test]
    fn no_more_keys_lie_inside_than_a_seed_deals() {
        assert!(bounded(Dungeon::WaterTemple, 4, 4).is_ok());
        let over = bounded(Dungeon::WaterTemple, 40, 4)
            .unwrap_err()
            .to_string();
        assert!(over.contains("water-temple: 40"), "{over}");
    }

    #[test]
    fn a_large_draw_has_none_listed() {
        assert_eq!(picks(&[4, 5, 6, 7], 2, 5), None);
        let spots: Vec<usize> = (0..200).collect();
        assert_eq!(picks(&spots, 100, EVERY), None);
    }
}
