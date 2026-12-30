//! `slay` as Link walks: one fight that lasts until it's stopped, joined by
//! each enemy that comes in reach. A sweep in a loop would wait up to
//! [`DYING`](super::DYING) on one enemy while the next room went untouched.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use ounce_formats::vec3::dist;
use ounce_romfs::Romfs;
use zootr_edits::enemies::of_kind;
use zootr_game::actors::ENEMY;
use zootr_game::known::{MapName, actor};
use zootr_game::saved::LOADING;

use super::{Fate, Mark, Rooms, STIRRED, Slain, TICK, key, reached, spent};
use crate::dev::Dev;
use crate::live::Memory;
use crate::live::actors::{self, Actor, is_link};

/// How long an enemy that never woke is left alone, unless it moves first.
const REST: Duration = Duration::from_secs(30);
/// How long the game may go unread before the fight ends: a read can fail
/// as a map unloads.
const UNREAD: Duration = Duration::from_secs(5);

/// What [`Dev::follow`] tells as it goes.
#[derive(Debug)]
pub enum Followed {
    Died(Slain),
    /// A dungeon boss in reach, left alone. A 0 never ends one, and its
    /// death event would play again at each visit: beaten, it still shows
    /// full Life.
    Boss(String),
}

impl fmt::Display for Followed {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Died(slain) => slain.fmt(f),
            Self::Boss(name) => write!(f, "{name}: left alone. A plain slay ends a boss"),
        }
    }
}

impl<M: Memory> Dev<M> {
    /// Beat every enemy that comes within `within` of Link, in a dungeon
    /// only in his room, until `stop` says to. Whatever is still at 0 then
    /// gets its Life back.
    pub fn follow(
        &self,
        romfs: &Romfs,
        within: f32,
        mut stop: impl FnMut() -> bool,
        mut say: impl FnMut(Followed),
    ) -> Result<()> {
        let mut hunt = Hunt::on(MapName::of(""), within, Instant::now());
        let mut read = Instant::now();
        let ended = loop {
            if stop() {
                break Ok(());
            }
            let rooms = |map: &MapName| Rooms::read(romfs, map);
            match hunt.look(self, rooms, Instant::now(), &mut say) {
                Ok(()) => read = Instant::now(),
                Err(e) if read.elapsed() >= UNREAD => {
                    break Err(e).context("the game can't be read any more");
                }
                Err(_) => {}
            }
            std::thread::sleep(TICK);
        };
        let slain = self.reckon(hunt.marks, ended)?;
        for s in slain.into_iter().filter(|s| s.fate.beaten()) {
            say(Followed::Died(s));
        }
        Ok(())
    }
}

/// Whether this enemy is a dungeon boss, or a part of one.
fn boss(name: &str) -> bool {
    (name.strip_prefix(ENEMY)).is_some_and(|kind| kind.starts_with("DungeonBoss"))
}

/// Whether the fight leaves this enemy alone. A Business Scrub is a shop.
fn spared(name: &str) -> bool {
    boss(name) || of_kind(name, actor::ENEMY_SCRUB_BUSINESS)
}

/// The fight on one map.
struct Hunt {
    map: MapName,
    within: f32,
    marks: Vec<Mark>,
    /// Where each actor in the table stood when first seen.
    known: HashMap<(u64, String), [f32; 3]>,
    /// Those that never woke: where each lay as it was given up on, and when.
    resting: HashMap<(u64, String), ([f32; 3], Instant)>,
    /// The map's rooms, once read, in a dungeon.
    rooms: Option<Rooms>,
    /// The bosses already told of.
    met: HashSet<String>,
    /// The last look.
    last: Instant,
}

impl Hunt {
    fn on(map: MapName, within: f32, now: Instant) -> Self {
        Self {
            map,
            within,
            marks: Vec::new(),
            known: HashMap::new(),
            resting: HashMap::new(),
            rooms: None,
            met: HashSet::new(),
            last: now,
        }
    }

    /// One look at the game: what died, whose patience is up, and who joins.
    fn look<M: Memory>(
        &mut self,
        dev: &Dev<M>,
        rooms: impl Fn(&MapName) -> Result<Rooms>,
        now: Instant,
        say: &mut impl FnMut(Followed),
    ) -> Result<()> {
        let map = dev.map()?;
        // A load frees every address, and makes its enemies anew.
        if dev.read(LOADING)? || map != self.map {
            *self = Self::on(map, self.within, now);
            return Ok(());
        }
        let last = std::mem::replace(&mut self.last, now);
        // Enemies stand still through an event, Link's death too: its time
        // isn't counted against them.
        if dev.event()? {
            for m in &mut self.marks {
                m.since += now.duration_since(last);
            }
            return Ok(());
        }
        let room = dev.room(&map)?;
        if room.is_some() && self.rooms.is_none() {
            self.rooms = Some(rooms(&map)?);
        }
        let all = actors::actors(&dev.game, dev.main)?;
        // From the table: the hook doesn't answer in a menu, and holds the
        // panel's own requests meanwhile.
        let Some(link) = all.iter().find(|a| is_link(&a.name)).map(|a| a.pos) else {
            return Ok(());
        };
        self.resting.retain(|k, &mut (at, since)| {
            let still = |a: &Actor| key(a) == *k && dist(a.pos, at) <= STIRRED;
            now.duration_since(since) < REST && all.iter().any(still)
        });
        let table: Vec<Actor> = (all.iter())
            .filter(|a| !spared(&a.name) && !self.resting.contains_key(&key(a)))
            .cloned()
            .collect();
        dev.round(link, &self.known, &mut self.marks, &table, now)?;
        self.settle(dev, now, say)?;

        let taken: HashSet<_> = self.marks.iter().map(|m| key(&m.actor)).collect();
        let near = room.zip(self.rooms.as_ref());
        let near = |a: &&Actor| reached(a, link, self.within, near);
        for a in table.iter().filter(near) {
            if taken.contains(&key(a)) || self.resting.contains_key(&key(a)) {
                continue;
            }
            // One at 0 already is dying by another hand: giving up on it
            // would bring it back.
            let Some(life) = a.life(&dev.game, dev.main)?.filter(|l| l.left > 0) else {
                continue;
            };
            // One no placement made waits until it moves, as in a sweep.
            let armed = a.hash.is_some();
            let mark = Mark::new(a.clone(), life, dist(link, a.pos), armed, now);
            self.marks.push(mark);
            if armed {
                dev.floor(&life)?;
            }
        }
        for a in all.iter().filter(near).filter(|a| boss(&a.name)) {
            if !self.met.contains(&a.name) && a.life(&dev.game, dev.main)?.is_some() {
                self.met.insert(a.name.clone());
                say(Followed::Boss(a.name.clone()));
            }
        }
        let first = |a: &Actor| {
            let k = key(a);
            let at = self.known.get(&k).copied().unwrap_or(a.pos);
            (k, at)
        };
        self.known = all.iter().map(first).collect();
        Ok(())
    }

    /// Takes each mark that's done out of the fight: told of if it died, at
    /// rest with its Life back if its patience is up.
    fn settle<M: Memory>(
        &mut self,
        dev: &Dev<M>,
        now: Instant,
        say: &mut impl FnMut(Followed),
    ) -> Result<()> {
        for m in self.marks.iter_mut().filter(|m| m.fate.is_none()) {
            m.fate = spent(m.since, m.moved, now).then_some(Fate::NeverWoke);
        }
        // Out only once it's settled, so an error leaves it to the next look.
        while let Some(i) = self.marks.iter().position(|m| m.fate.is_some()) {
            let fate = dev.close(&self.marks[i])?;
            let m = self.marks.swap_remove(i);
            if fate.beaten() {
                say(Followed::Died(Slain {
                    name: m.actor.name,
                    distance: m.distance,
                    at: m.at,
                    fate,
                }));
            } else {
                self.resting.insert(key(&m.actor), (m.at, now));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use zootr_game::game::Release;
    use zootr_game::needs_names;
    use zootr_game::saved;
    use zootr_hook::layout::At;
    use zootr_hook::layout::actor::{
        Actor as Body, ActorSlot, ActorTable, Components, Life, Placement, Text,
    };
    use zootr_hook::layout::world::EventManager;

    use super::*;
    use crate::dev::tests::fake_main;
    use crate::live::tests::{Fake, entry, game};

    const TABLE: At<ActorTable> = At::new(0x2000_0000);
    const HEAP: usize = 0x3000_0000;
    const EVENTS: u64 = 0x5000_0000;
    /// How many actors the fake game has room for, Link the first, and how
    /// far apart they lie.
    const ROOM: usize = 6;
    const APART: usize = 0x1_0000;
    /// Where the fake game keeps the loading flag and the map's name.
    const LOADS: u64 = 0x1_0000 + 0x16;
    const NAMED: u64 = 0x2_0000 + 0x74;
    /// Every fake enemy's Life at full.
    const FULL: i32 = 18;

    /// A running game with Link at the origin of a map, and the fight in it.
    struct World {
        dev: Dev<Fake>,
        hunt: Hunt,
        said: Vec<String>,
        start: Instant,
    }

    impl World {
        /// The game, one look into the fight, so the map is known.
        fn new() -> Self {
            let main = fake_main(Release::V111);
            let word = |v: u64| v.to_le_bytes().to_vec();
            let tables = [
                (0, vec![entry(0, &[])]),
                (16, vec![entry(16, &[(0x74, b"FakeHill_Child")])]),
            ];
            let mut blocks = game(&tables, &[]).blocks();
            blocks.extend([
                (
                    main.at(main.build.bss.actors_capacity),
                    [word(ROOM as u64), word(TABLE.addr())].concat(),
                ),
                (TABLE.addr(), vec![0; 0x1000]),
                (HEAP as u64, vec![0; ROOM * APART]),
                (main.at(main.build.got.events.at()), word(EVENTS)),
                (EVENTS, word(EVENTS + 0x10)),
                (EVENTS + 0x10, vec![0; 0x100]),
            ]);
            let fake = Fake::new(blocks);
            // Each table's one entry, under the value's own id.
            for (at, id) in [(0x1_8000, LOADING.id()), (0x2_8000, saved::MAP.id())] {
                fake.write(at, &id.to_le_bytes()).unwrap();
            }
            let dev = Dev {
                global: 0x1000,
                ..Dev::unchecked(fake, main)
            };
            let start = Instant::now();
            let mut world = Self {
                dev,
                hunt: Hunt::on(MapName::of(""), 30.0, start),
                said: Vec::new(),
                start,
            };
            world.actor(0, actor::PLAYER_CHILD.get(), 0.0, None);
            world.look(0);
            world
        }

        fn body(n: usize) -> At<Body> {
            At::new(HEAP + n * APART)
        }

        fn life_of(n: usize) -> At<Life> {
            At::new(HEAP + n * APART + 0xa00)
        }

        fn slot(&self, n: usize, body: At<Body>) {
            let slot = TABLE.within(ActorTable::SLOTS).nth(n);
            self.dev.game.set(slot, ActorSlot::ACTOR, body).unwrap();
        }

        /// Actor `n`, `x` metres from Link, with a Life at full.
        fn actor(&self, n: usize, name: &str, x: f32, hash: Option<u64>) {
            let (mem, main) = (&self.dev.game, self.dev.main);
            let (body, life) = (Self::body(n), Self::life_of(n));
            let at = |off: usize| HEAP + n * APART + off;
            let (text, placed) = (At::<Text>::new(at(0x800)), At::<Placement>::new(at(0x900)));
            let parts = At::<Components>::new(at(0x1000));
            mem.write(text.addr(), &[0; 64]).unwrap();
            mem.write(text.addr(), name.as_bytes()).unwrap();
            let vtable = main.at(main.build.vtables.player) as usize;
            mem.set(body, Body::VTABLE, vtable).unwrap();
            mem.set(body, Body::NAME, text).unwrap();
            mem.set(body, Body::PLACEMENT, placed).unwrap();
            mem.set(body, Body::COMPONENTS, parts).unwrap();
            mem.set(placed, Placement::HASH, hash.unwrap_or(u64::MAX))
                .unwrap();
            let pair = [body.addr(), life.addr()].map(u64::to_le_bytes).concat();
            mem.write(parts.addr() + 0x10, &pair).unwrap();
            mem.set(life, Life::OWNER, body).unwrap();
            for entry in [Life::ENTRY, Life::MOST_ENTRY] {
                mem.set(life, entry, 0x40).unwrap();
            }
            mem.set(life, Life::MOST, FULL).unwrap();
            self.set_life(n, FULL);
            self.moves(n, x);
            self.slot(n, body);
        }

        fn bat(&self, n: usize, x: f32) {
            self.actor(n, "Enemy_FakeBat", x, Some(n as u64));
        }

        fn moves(&self, n: usize, x: f32) {
            let at = [x, 0.0, 0.0];
            (self.dev.game.set(Self::body(n), Body::POSITION, at)).unwrap();
        }

        fn dies(&self, n: usize) {
            self.slot(n, At::new(0));
        }

        fn life(&self, n: usize) -> i32 {
            self.dev.game.get(Self::life_of(n), Life::LEFT).unwrap()
        }

        fn set_life(&self, n: usize, left: i32) {
            (self.dev.game.set(Self::life_of(n), Life::LEFT, left)).unwrap();
        }

        fn loading(&self, on: bool) {
            self.dev.game.write(LOADS, &[on.into()]).unwrap();
        }

        fn event(&self, on: bool) {
            let events = At::<EventManager>::new(EVENTS as usize + 0x10);
            let playing = At::new(if on { 0x10 } else { 0 });
            (self.dev.game.set(events, EventManager::PLAYING, playing)).unwrap();
        }

        /// A look `secs` after the start.
        fn look(&mut self, secs: u64) {
            let said = &mut self.said;
            let now = self.start + Duration::from_secs(secs);
            let none = |_: &MapName| Ok(Rooms(Vec::new()));
            let mut say = |f: Followed| said.push(f.to_string());
            self.hunt.look(&self.dev, none, now, &mut say).unwrap();
        }
    }

    #[test]
    fn an_enemy_that_comes_in_reach_joins_while_another_is_dying() {
        let mut w = World::new();
        w.bat(1, 5.0);
        w.bat(2, 40.0);
        w.look(1);
        assert_eq!((w.life(1), w.life(2)), (0, FULL), "the far one waits");
        // The first writhes on as Link nears the second.
        w.moves(1, 6.0);
        w.moves(2, 20.0);
        w.look(2);
        assert_eq!((w.life(1), w.life(2)), (0, 0));
        assert!(w.said.is_empty());
        w.dies(1);
        w.look(3);
        w.dies(2);
        w.look(4);
        let died = ["Enemy_FakeBat 5.0 m: died", "Enemy_FakeBat 20.0 m: died"];
        assert_eq!(w.said, died);
    }

    #[test]
    fn a_sleeper_gets_its_life_back_and_is_tried_again_once_it_moves() {
        let mut w = World::new();
        w.bat(1, 5.0);
        w.look(0);
        w.look(9);
        assert_eq!(w.life(1), 0);
        w.look(10);
        assert_eq!(w.life(1), FULL, "its patience is up");
        w.look(20);
        assert_eq!(w.life(1), FULL, "it rests");
        w.moves(1, 6.0);
        w.look(21);
        assert_eq!(w.life(1), 0, "it's awake");
        assert!(w.said.is_empty());
    }

    #[test]
    fn a_sleeper_that_never_moves_is_tried_again_after_its_rest() {
        let mut w = World::new();
        w.bat(1, 5.0);
        w.look(0);
        w.look(10);
        w.look(39);
        assert_eq!(w.life(1), FULL);
        w.look(40);
        assert_eq!(w.life(1), 0);
    }

    #[test]
    fn a_load_forgets_every_enemy_and_writes_to_none() {
        let mut w = World::new();
        w.bat(1, 5.0);
        w.look(0);
        w.loading(true);
        // The same address now holds something else's 7.
        w.set_life(1, 7);
        w.look(60);
        assert!(w.hunt.marks.is_empty());
        assert_eq!(w.life(1), 7);
        // Another map without a load seen between is the same.
        w.loading(false);
        w.look(61);
        assert_eq!(w.life(1), 0);
        w.set_life(1, 7);
        w.dev.game.write(NAMED, b"FakeLake_Child").unwrap();
        w.look(120);
        assert!(w.hunt.marks.is_empty());
        assert_eq!(w.life(1), 7);
        assert!(w.said.is_empty(), "none of them died");
    }

    #[test]
    fn an_events_time_isnt_counted_against_a_sleeper() {
        let mut w = World::new();
        w.bat(1, 5.0);
        w.look(0);
        w.look(8);
        w.event(true);
        w.look(9);
        w.look(100);
        w.event(false);
        w.look(101);
        assert_eq!(w.life(1), 0, "9 s of its own patience");
        w.look(102);
        assert_eq!(w.life(1), FULL);
    }

    #[test]
    fn one_already_at_0_is_left_to_whoever_beat_it() {
        let mut w = World::new();
        w.bat(1, 5.0);
        w.set_life(1, 0);
        w.look(0);
        w.look(60);
        assert!(w.hunt.marks.is_empty());
        assert_eq!(w.life(1), 0, "it isn't brought back");
    }

    #[test]
    fn a_boss_is_told_of_once_and_never_written() {
        let mut w = World::new();
        w.actor(1, "Enemy_DungeonBoss_FakeLord", 5.0, Some(1));
        w.look(0);
        w.look(1);
        assert_eq!(w.life(1), FULL);
        let said = "Enemy_DungeonBoss_FakeLord: left alone. A plain slay ends a boss";
        assert_eq!(w.said, [said]);
    }

    #[test]
    fn a_business_scrub_is_never_written() {
        needs_names!();
        let mut w = World::new();
        w.actor(1, actor::ENEMY_SCRUB_BUSINESS.get(), 5.0, Some(1));
        w.bat(2, 5.0);
        w.look(0);
        assert_eq!((w.life(1), w.life(2)), (FULL, 0));
        assert!(w.said.is_empty());
    }

    #[test]
    fn an_unplaced_one_gets_its_0_once_it_moves() {
        let mut w = World::new();
        w.actor(1, "Enemy_FakeHand", 5.0, None);
        w.look(0);
        w.look(1);
        assert_eq!(w.life(1), FULL);
        w.moves(1, 6.0);
        w.look(2);
        assert_eq!(w.life(1), 0);
    }

    /// The whole of it on a real clock: a stop puts back what's still at 0.
    #[test]
    fn a_stop_puts_every_life_back() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let w = World::new();
        w.bat(1, 5.0);
        w.bat(2, 6.0);
        let mut looks = 0;
        let mut said = 0;
        let stop = || {
            looks += 1;
            if looks == 3 {
                assert_eq!((w.life(1), w.life(2)), (0, 0));
                w.dies(2);
            }
            looks == 3
        };
        w.dev.follow(&romfs, 30.0, stop, |_| said += 1).unwrap();
        assert_eq!(w.life(1), FULL);
        assert_eq!((w.life(2), said), (0, 1), "one gone by then died");
    }
}
