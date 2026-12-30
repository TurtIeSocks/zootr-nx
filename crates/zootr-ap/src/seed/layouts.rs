//! The layouts the export deals a world to lay small keys by. A world
//! with keys kept in their own dungeon lays the dungeons the app would
//! (`zootr_seed::layouts`), and can't run the worst player to draw a
//! layout of its own: it picks one of these, drawn as a seed's are.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result};
use ounce_formats::par_map;
use zootr_game::checks::ItemCheck;
use zootr_game::progress::Run;
use zootr_game::world::Era;
use zootr_ids::dungeon::Dungeon;
use zootr_ids::keys::KeyModes;
use zootr_ids::settings::{
    At, DungeonKeys, Id, KeyMode, KeyRings, NewGame, Setting, Settings, Words,
};
use zootr_logic::entrances::{Entrances, Shuffle};
use zootr_logic::logic::regions::map_of;
use zootr_logic::logic::scope::Scope;
use zootr_logic::logic::{
    Data, Place, RoomPlaces, World, boss_door_keys, held, past_boss_door, worst,
};
use zootr_logic::rules::{Book, Ctx, Need};
use zootr_seed::key_counts::Asks;
use zootr_seed::shuffle::{self, Fixed};
use zootr_seed::{fill, key_counts, layouts};

use super::{Dump, implied};

/// One layout of a dungeon's small keys, as a seed of the pool's settings
/// draws it.
pub(crate) struct Layout {
    pub dungeon: Dungeon,
    /// The checks its keys lie at, in order.
    pub checks: Vec<u64>,
    /// Its rules, as a keys file's text: what a seed laid by it plays by
    /// ([`Book::lay`]), whatever its own settings.
    pub rules: String,
    /// Each place before the boss door, and what its part's rule asks
    /// under the layout, where it asks anything.
    pub parts: Vec<(Place, Option<Need>)>,
    /// What the boss door asks at each age.
    pub door: Vec<(Era, Need)>,
}

/// How many seeds each pool is drawn from.
const DRAWS: u64 = 32;

/// Where a dungeon's pools hold, past the base's options: the toggle a
/// world must have as `on` to lay the dungeon by them. A world outside
/// them is refused ([`Refused`]).
struct Bound {
    dungeon: Dungeon,
    toggle: Setting,
    on: bool,
}

/// Each dungeon's bounds. One that asks a toggle on has its pools drawn
/// with it on, the dungeon laying its keys only there. One that asks a
/// toggle off is where the export's own check found a pool's rules asking
/// less than a seed's ([`Lay::book`]).
const BOUNDS: &[Bound] = &[
    // Its keys take a layout once the shortcuts open its ways.
    Bound {
        dungeon: Dungeon::ShadowTemple,
        toggle: Setting::DungeonShortcuts,
        on: true,
    },
    // A child with the Hookshot spends keys in there, and a pool's rules
    // count none of his.
    Bound {
        dungeon: Dungeon::WaterTemple,
        toggle: Setting::BothAgesHookshot,
        on: false,
    },
];

impl Bound {
    /// What it asks, as a rule names it.
    fn at(&self) -> At {
        match self.on {
            true => At::On(self.toggle),
            false => At::Off(self.toggle),
        }
    }
}

/// What `dungeon`'s pools ask of a world's options past the base's.
pub(crate) fn needs(dungeon: Dungeon) -> impl Iterator<Item = At> {
    let own = BOUNDS.iter().filter(move |b| b.dungeon == dungeon);
    own.map(Bound::at)
}

/// The toggle `dungeon`'s pools are drawn with on, where they are.
fn drawn_with(dungeon: Dungeon) -> Option<Setting> {
    let own = BOUNDS.iter().find(|b| b.on && b.dungeon == dungeon);
    own.map(|b| b.toggle)
}

/// `base` as each pool's seeds have it: its keys each way they come, kept
/// inside, at the base's toggles and with each one a dungeon's pools are
/// drawn with.
pub(crate) fn drawn(base: &Settings) -> Vec<(KeyMode, Option<Setting>, Settings)> {
    let mut with = vec![None];
    with.extend(BOUNDS.iter().filter(|b| b.on).map(|b| Some(b.toggle)));
    with.dedup();
    let mut out = Vec::new();
    for mode in [KeyMode::Singles, KeyMode::Rings] {
        for &with in &with {
            let mut s = settings(base, mode);
            with.iter().for_each(|&toggle| s.set(toggle, true));
            out.push((mode, with, s));
        }
    }
    out
}

/// A seed lays `dungeon` under options its pools don't hold for: `needs`
/// isn't so. The world refuses those options by the dungeon's name.
#[derive(Debug)]
pub(crate) struct Refused {
    pub dungeon: Dungeon,
    pub needs: At,
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let Self { dungeon, needs } = self;
        write!(
            f,
            "{dungeon}: its small keys take a layout only with {needs}"
        )
    }
}

impl std::error::Error for Refused {}

/// The rules worked out so far, by what they were worked out from. Most
/// settings change nothing a dungeon's keys ask, so its layouts come out
/// alike in seed after seed. The seeds share one book and one dump, so its
/// rooms go by the same names in each.
#[derive(Default)]
struct Written(Mutex<HashMap<Asks, Arc<str>>>);

impl Written {
    fn rules(&self, asks: Asks, rooms: &RoomPlaces) -> Result<Arc<str>> {
        if let Some(rules) = self.0.lock().unwrap().get(&asks) {
            return Ok(Arc::clone(rules));
        }
        // Worked out with the lock free: other seeds have others to find.
        let rules: Arc<str> = asks.layout(rooms)?.into();
        self.0.lock().unwrap().insert(asks, Arc::clone(&rules));
        Ok(rules)
    }
}

/// The layouts the export deals: a pool for each way keys come.
pub(crate) struct Pools {
    singles: Vec<Layout>,
    rings: Vec<Layout>,
    written: Written,
}

/// One seed's pick of the pools: its `n`th case takes each laid dungeon's
/// `n`th layout, wrapped. Its rules are held to the seed's own, and with
/// `every`, those of each layout its pool has: a world may draw any.
#[derive(Clone, Copy)]
pub(crate) struct Lay<'a> {
    pub pools: &'a Pools,
    pub n: usize,
    pub every: bool,
}

impl Pools {
    /// Both pools, drawn from `base` with `open` left open: each dungeon's
    /// layouts from the seeds that have the toggle its pools are drawn
    /// with ([`drawn`]).
    pub fn draw(dump: &Dump, base: &Settings, open: &Words) -> Result<Self> {
        let (mut singles, mut rings) = (Vec::new(), Vec::new());
        let drawn = drawn(base);
        let pools = par_map(&drawn, |(.., s)| pool(dump, s, open, DRAWS));
        for (&(mode, with, _), layouts) in drawn.iter().zip(pools) {
            let own = layouts?
                .into_iter()
                .filter(|l| drawn_with(l.dungeon) == with);
            match mode {
                KeyMode::Singles => singles.extend(own),
                KeyMode::Rings => rings.extend(own),
            }
        }
        Ok(Self {
            singles,
            rings,
            written: Written::default(),
        })
    }

    /// Each pool, by the word the world reads how a dungeon's keys come by.
    pub fn each(&self) -> [(&'static str, &[Layout]); 2] {
        [("singles", &self.singles), ("rings", &self.rings)]
    }

    /// `dungeon`'s layouts with its keys as `mode` has them.
    fn of(&self, dungeon: Dungeon, mode: KeyMode) -> Vec<&Layout> {
        let pool = match mode {
            KeyMode::Singles => &self.singles,
            KeyMode::Rings => &self.rings,
        };
        pool.iter().filter(|l| l.dungeon == dungeon).collect()
    }
}

/// A dungeon a seed lays: which of its pool's layouts it takes, and the
/// checks its keys lie at.
pub(crate) type Picked = (Dungeon, usize, Vec<u64>);

/// What reads a seed's world before it lays keys.
pub(crate) struct Unlaid<'s> {
    pub book: &'s Book,
    pub ctx: &'s Ctx,
    pub world: &'s World,
    pub checks: &'s [ItemCheck],
    pub new_game: &'s NewGame,
}

impl Lay<'_> {
    /// The book `seed` plays by with its keys laid, and each dungeon it
    /// lays ([`Picked`]): nothing where it lays none, and [`Refused`]
    /// where it lays a dungeon outside its pools' bounds.
    pub fn book(self, seed: &Unlaid, data: &Data) -> Result<Option<(Book, Vec<Picked>)>> {
        let Unlaid {
            book,
            ctx,
            world,
            checks,
            new_game,
        } = *seed;
        // The laid copies of the book below differ in their keys files alone.
        let ctx = &ctx.remembering();
        let seed = &Unlaid { ctx, ..*seed };
        let pick = layouts::Pick {
            book,
            ctx,
            world,
            checks,
            new_game,
        };
        let dungeons = pick.laid(data)?;
        if dungeons.is_empty() {
            return Ok(None);
        }
        let (rooms, modes) = (data.rooms(book)?, KeyModes::of(new_game));
        // A roll can shut Link out of a dungeon, and its own rules then ask
        // more than any pool's. The app and a world roll again where a key
        // lies out of reach, so no seed has such a layout to hold.
        let reached = match Shuffle::of(new_game).rolls() {
            true => {
                let deal = shuffle::deal(checks, &Fixed::new(), new_game)?;
                let start = held::start(new_game);
                Some(fill::provable(world, checks, &deal, &start))
            }
            false => None,
        };
        let kept = |layout: &Layout| {
            let all = |r: &HashSet<u64>| layout.checks.iter().all(|c| r.contains(c));
            reached.as_ref().is_none_or(all)
        };
        let (mut laid, mut picks) = (book.clone(), Vec::new());
        // One copy for every dungeon: what one asks reads its own file alone.
        let mut played = book.clone();
        for d in dungeons {
            let unmet = |at: &At| match *at {
                At::On(toggle) => !new_game.on.has(toggle),
                At::Off(toggle) => new_game.on.has(toggle),
                At::Pick(_) => !new_game.on.has(*at),
            };
            if let Some(needs) = needs(d).find(unmet) {
                return Err(Refused { dungeon: d, needs }.into());
            }
            let pool = self.pools.of(d, modes.mode(d));
            anyhow::ensure!(!pool.is_empty(), "{d}: a seed lays it, and no pool has it");
            let i = self.n % pool.len();
            let scope = Scope::of(world, book, ctx, d.word())?;
            for (at, layout) in pool.iter().enumerate() {
                if (self.every || at == i) && kept(layout) {
                    let held =
                        seed.holds((&rooms, &self.pools.written), &scope, &mut played, layout);
                    held.with_context(|| format!("{d}: layout {at}"))?;
                }
            }
            let (node, lying) = (d.name().get(), pool[i].checks.clone());
            laid.lay(node, &pool[i].rules, lying.clone())?;
            picks.push((d, i, lying));
        }
        Ok(Some((laid, picks)))
    }
}

impl Unlaid<'_> {
    /// Refuses `layout` where its rules ask less than the seed's own for
    /// it. The app reads a seed's layout off where its keys lie and works
    /// its rules out again, by the seed's own settings and doors. A world
    /// plays by the pool's, which mustn't ask less: where one does, the
    /// dungeon needs a bound ([`BOUNDS`]). `written` is what other seeds
    /// worked out, `scope` the dungeon's, and `played` a copy of the book
    /// to lay it in.
    fn holds(
        &self,
        (rooms, written): (&RoomPlaces, &Written),
        scope: &Scope,
        played: &mut Book,
        layout: &Layout,
    ) -> Result<()> {
        let Self {
            book, ctx, world, ..
        } = *self;
        let (d, lying) = (layout.dungeon, &layout.checks);
        let (node, places) = (d.name().get(), layout.parts.iter().map(|(p, _)| p));
        let own = written.rules(Asks::of(world, book, ctx, scope, d, lying)?, rooms)?;
        // The same rules ask the same.
        if *own == layout.rules {
            return Ok(());
        }
        let mut read = |rules: &str| -> Result<Asked> {
            played.lay(node, rules, lying.clone())?;
            asked(played, rooms, node, places.clone(), ctx)
        };
        let (ours, pooled) = (read(&own)?, read(&layout.rules)?);
        for ((place, a), (_, b)) in ours.0.iter().zip(&pooled.0) {
            anyhow::ensure!(
                implied::asks(b.as_ref(), a.as_ref(), place.1)?,
                "it asks less at {place:?} than a seed's own rules for it"
            );
        }
        for (era, a) in &ours.1 {
            let b = pooled.1.iter().find(|(e, _)| e == era).map(|(_, n)| n);
            anyhow::ensure!(
                implied::asks(b, Some(a), *era)?,
                "it asks less at the {era} boss door than a seed's own rules for it"
            );
        }
        Ok(())
    }
}

/// What a book's rules ask at each of some places, and at a boss door at
/// each age it asks anything.
type Asked = (Vec<(Place, Option<Need>)>, Vec<(Era, Need)>);

/// What `book` asks of the small keys of the dungeon `node`, read by
/// `ctx`: at each of `places`, and at its boss door.
fn asked<'p>(
    book: &Book,
    rooms: &RoomPlaces,
    node: &str,
    places: impl Iterator<Item = &'p Place>,
    ctx: &Ctx,
) -> Result<Asked> {
    let parts = places
        .map(|p| Ok((p.clone(), worst::keys_at(book, rooms, p, ctx)?)))
        .collect::<Result<_>>()?;
    let mut door = Vec::new();
    for era in [Era::Child, Era::Adult] {
        if let Some(need) = boss_door_keys(book, rooms, node, era, ctx)? {
            door.push((era, need));
        }
    }
    Ok((parts, door))
}

/// `open` without Keys' or Key Rings' words: a pool's rules are read with its keys as
/// they come, so none asks which way that is.
fn keyed(open: &Words) -> Words {
    let keys = [Setting::Keys, Setting::KeyRings].map(|id| Id::from(id).to_string());
    let names = |word: &&String| {
        let rest = |id: &String| word.strip_prefix(id.as_str());
        (keys.iter().filter_map(rest)).any(|r| r.is_empty() || r.starts_with(['=', '@']))
    };
    open.iter().filter(|w| !names(w)).cloned().collect()
}

/// `base` with chests as checks and its keys dealt as `mode`, kept in
/// their own dungeon: the seed a pool is drawn from, and the golden's
/// cases of one. Chests alone hold its keys, and the rows need those, so
/// every world has a layout's checks.
pub(super) fn settings(base: &Settings, mode: KeyMode) -> Settings {
    let mut s = base.clone();
    s.set(Setting::Chests, true);
    s.set(Setting::Keys, DungeonKeys::OwnDungeon);
    let rings = match mode {
        KeyMode::Singles => KeyRings::Off,
        KeyMode::Rings => KeyRings::On,
    };
    s.set(Setting::KeyRings, rings);
    s
}

/// The layouts `draws` seeds of `settings` lay, each once, with their
/// rules read with `open` left open as the world's are.
fn pool(dump: &Dump, settings: &Settings, open: &Words, draws: u64) -> Result<Vec<Layout>> {
    let dealt = dump.deal(settings)?;
    let (new_game, checks) = (&dealt.new_game, &dealt.checks);
    let doors = Entrances::default();
    let ctx = (dump.ctx(new_game, &Words::default(), &doors)?).remembering();
    let read = (dump.ctx(new_game, &keyed(open), &doors)?).remembering();
    let mut data = dump.data.only(checks);
    let world = World::from_data(&mut data, &dump.book, &ctx, checks)?;
    let rooms = data.rooms(&dump.book)?;
    let (start, fixed, run) = (held::start(new_game), Fixed::new(), Run::silent());
    let deal = shuffle::deal(checks, &fixed, new_game)?;
    let gone = fill::impossible(&world, checks, &deal, &start);
    let deal = shuffle::deal_keeping(checks, &fixed, new_game, &gone)?;
    let draw = |&seed: &u64| -> Result<Vec<(Dungeon, Vec<u64>)>> {
        let mut fill = layouts::Fill {
            data: &mut data.clone(),
            book: &dump.book,
            ctx: &ctx,
            checks,
            world: &world,
            sim: None,
            fixed: &fixed,
            gone: &gone,
            new_game,
            run: &run,
        };
        let laid = fill.draw(&deal, seed)?;
        Ok(laid.map(|l| l.layouts).unwrap_or_default())
    };
    let seeds: Vec<u64> = (0..draws).collect();
    let drawn = par_map(&seeds, draw)
        .into_iter()
        .collect::<Result<Vec<_>>>()?;
    let mut seen = HashSet::new();
    let each: Vec<_> = (drawn.into_iter().flatten())
        .filter(|laid| seen.insert(laid.clone()))
        .collect();
    par_map(&each, |(dungeon, lying)| {
        let (dungeon, node) = (*dungeon, dungeon.name().get());
        let scope = Scope::of(&world, &dump.book, &ctx, dungeon.word())?;
        let rules = key_counts::layout(&world, &rooms, &dump.book, &ctx, &scope, dungeon, lying)?;
        let mut book = dump.book.clone();
        book.lay(node, &rules, lying.clone())?;
        let inside = |p: &&Place| map_of(&p.0) == node && !past_boss_door(&rooms, &p.0);
        let places = world.places.iter().filter(inside);
        let (parts, door) = asked(&book, &rooms, node, places, &read)?;
        Ok(Layout {
            dungeon,
            checks: lying.clone(),
            rules,
            parts,
            door,
        })
    })
    .into_iter()
    .collect()
}
