//! Beating enemies for real. A Life written to 0 on an awake enemy runs its
//! own death: its drop, token, key or defeat event. A dormant one (out of
//! its room, a Gold Skulltula by day) resets its Life as it wakes, or sits
//! at 0 and never dies, so the write repeats on a reset and gives up after
//! a while, putting the Life back (`research/enemy-life.md`).
//!
//! A boss reads its Life only as a hit lands, so a 0 written there never
//! ends it (Bongo Bongo and Twinrova, 2026-11-30). One whose pack names a
//! death event gets that event played instead: what its own death starts.
//!
//! Every enemy of one call is fought at once, within a budget: one by one,
//! a room of sleepers took minutes (2026-12-01).

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use anyhow::{Result, ensure};
use ounce_formats::vec3::dist;
use ounce_formats::{BymlMap, paths};
use ounce_romfs::{ActorPack, Romfs};

use super::{Dev, body};
use crate::live::Memory;
use crate::live::actors::{self, Actor, Life};
use crate::target::Refused::Unplaced;
use zootr_content::marks::foes::plain;
use zootr_edits::enemies::shuffle::EnemyMap;
use zootr_game::actors::ENEMY;
use zootr_game::checks::copies;
use zootr_game::known::{MapName, Name, field};
use zootr_game::placed;

mod follow;
mod said;

pub use follow::Followed;
pub use said::{Fate, Foe, Lines, Quarry, Refused, Slain, enemies, hunted};

/// How long an enemy gets to die, and how often it's looked at. One that
/// moves after the write is awake and dying, and gets [`DYING`]: a ReDead
/// collapses at once but stays in the table 20 to 27 s.
const PATIENCE: Duration = Duration::from_secs(10);
const DYING: Duration = Duration::from_secs(40);
const TICK: Duration = Duration::from_millis(250);
/// How far an enemy goes from where it stood at the write to count as moving.
const STIRRED: f32 = 0.1;
/// How long a boss gets to start its own death event before `slay` plays
/// it: one that does (a mini-boss) mustn't get it twice.
const GRACE: Duration = Duration::from_secs(2);
/// How long a whole `slay` call gets, unless told otherwise.
pub const BUDGET: Duration = Duration::from_secs(30);
/// How far from Link a `slay` looks for enemies, in m, unless told
/// otherwise.
pub const WITHIN: f32 = 30.0;
/// How far from a dying enemy what it spawns or lets out may be: a Floormaster's
/// hands jump out round it.
const BROOD: f32 = 10.0;

/// The installed seed's enemy draw: empty with none installed, or one
/// that keeps every enemy where the game puts it.
fn installed_draw(romfs: &Romfs) -> Result<EnemyMap> {
    let history = zootr_services::history::History::load()?;
    let Ok(entry) = history.installed_entry() else {
        return Ok(EnemyMap::new());
    };
    let new_game = zootr_ids::settings::NewGame {
        seed: entry.brief.seed,
        ..zootr_edits::start_edits::new_game(&entry.settings)?
    };
    zootr_edits::enemies::shuffle::draw(romfs, &new_game)
}

/// What one look at an enemy after the write says.
#[derive(Debug, PartialEq)]
enum Look {
    Gone,
    /// It woke and its Life reset: write it again.
    Reset(Life),
    Waiting,
}

/// `alive` is whether it's still in the actor table. An event playing says
/// nothing of a plain enemy's death (a mini-boss's defeat event is the boss
/// path's): a get window mid-fight once read as every foe dead while the
/// game put their Lives back (Shadow Temple, 2026-12-01).
fn look(alive: bool, life: Option<Life>) -> Look {
    match life {
        _ if !alive => Look::Gone,
        Some(l) if l.left > 0 => Look::Reset(l),
        Some(_) => Look::Waiting,
        None => Look::Gone,
    }
}

/// How long an enemy gets, by whether it moved since the write. A dormant one
/// stands still, so it isn't kept waiting on.
fn patience(moved: bool) -> Duration {
    if moved { DYING } else { PATIENCE }
}

/// Whether the actor named `name` is an enemy, or one's marked copy.
pub(crate) fn enemy(name: &str) -> bool {
    plain(name).starts_with(ENEMY)
}

impl<M: Memory> Dev<M> {
    /// The enemies within `within` of Link that have a Life, nearest first.
    pub fn foes(&self, within: f32) -> Result<Lines<Foe>> {
        let link = self.link()?;
        let mut found = Vec::new();
        for a in actors::actors(&self.game, self.main)? {
            let d = dist(link, a.pos);
            if !enemy(&a.name) || d > within {
                continue;
            }
            if let Some(Life { left, most, .. }) = a.life(&self.game, self.main)? {
                found.push(Foe {
                    name: a.name,
                    distance: d,
                    at: a.pos,
                    left,
                    most,
                });
            }
        }
        found.sort_by(|a, b| a.distance.total_cmp(&b.distance));
        Ok(Lines(found))
    }

    /// Beat `target` within `within` of Link: a placement's actor (the
    /// nearest of its name to its spot), the one nearest a point, or every
    /// actor of a name. Gives up on what's left alive after `budget`.
    pub fn slay(
        &self,
        romfs: &Romfs,
        target: &Quarry,
        within: f32,
        budget: Duration,
    ) -> Result<Lines<Slain>> {
        let until = Instant::now() + budget;
        let sought = self.sought(romfs, target)?;
        let link = self.link()?;
        let all = actors::actors(&self.game, self.main)?;
        let picked = sought.among(&all, link, within);
        // None had a Life, so none was written.
        let mut slain = self.beat_all(romfs, link, &all, picked, until)?;
        if sought.hash.is_some() {
            slain = one(slain);
        }
        ensure!(
            !slain.is_empty(),
            Refused::Unreached {
                quarry: target.to_string(),
                within,
                room: false,
            }
        );
        Ok(Lines(slain))
    }

    /// What `target` names, as the actor table tells it: refused when it's
    /// no enemy.
    pub fn sought(&self, romfs: &Romfs, target: &Quarry) -> Result<Sought> {
        let (name, at) = match target {
            Quarry::Name(name) => (name.clone(), None),
            Quarry::At(name, at) => (name.clone(), Some(*at)),
            Quarry::Placement(hash) => {
                let map = self.map()?;
                let placed = (placed::Map::open(romfs, &map)?.placements().into_iter())
                    .find(|p| p.hash == Some(*hash));
                let (target, nearest) = (hash.to_string(), Vec::new());
                let placed = placed.ok_or(Unplaced {
                    target,
                    map: map.to_string(),
                    nearest,
                })?;
                // The kind the installed seed drew there, if it drew anew.
                let name = (installed_draw(romfs)?.remove(hash)).unwrap_or(placed.name);
                (name, Some(placed.pose.at))
            }
        };
        // NPCs have a Life too, and a write leaves them at 0 until it's put back.
        if !enemy(&name) {
            let closest = Vec::new();
            return Err(Refused::Unnamed { name, closest }.into());
        }
        let hash = match target {
            Quarry::Placement(hash) => Some(*hash),
            _ => None,
        };
        Ok(Sought { name, at, hash })
    }

    /// The live actor of `sought` within `within` of Link, the first when
    /// it names several.
    pub fn quarry(&self, sought: &Sought, within: f32) -> Result<Option<Actor>> {
        Ok(self.quarries(sought, within)?.into_iter().next())
    }

    /// Every live actor of `sought` within `within` of Link: one that holds
    /// an item given in steps is a copy a step.
    pub fn quarries(&self, sought: &Sought, within: f32) -> Result<Vec<Actor>> {
        let all = actors::actors(&self.game, self.main)?;
        let picked = sought.among(&all, self.link()?, within);
        Ok(picked.into_iter().cloned().collect())
    }

    /// Bring `foe` down to its last hit, so any blow beats it, and say what
    /// Life it has left: 0 once it's beaten, `None` for one with no Life.
    pub fn weaken(&self, foe: &Actor) -> Result<Option<i32>> {
        let Some(life) = foe.life(&self.game, self.main)? else {
            return Ok(None);
        };
        if life.left > 1 {
            (self.game).write(life.left_at(), &1_i32.to_le_bytes())?;
        }
        Ok(Some(life.left.clamp(0, 1)))
    }

    /// Beat every enemy within `within` of Link, all at once. In a dungeon,
    /// only those in Link's room: 30 m reaches through walls into the next.
    pub fn slay_all(&self, romfs: &Romfs, within: f32, budget: Duration) -> Result<Lines<Slain>> {
        let until = Instant::now() + budget;
        let link = self.link()?;
        let all = actors::actors(&self.game, self.main)?;
        let map = self.map()?;
        let room = match self.room(&map)? {
            Some(room) => Some((room, Rooms::read(romfs, &map)?)),
            None => None,
        };
        let near = room.as_ref().map(|(room, rooms)| (*room, rooms));
        let picked = (all.iter()).filter(|a| reached(a, link, within, near));
        let slain = self.beat_all(romfs, link, &all, picked.collect(), until)?;
        ensure!(
            !slain.is_empty(),
            Refused::Unreached {
                quarry: "enemy".into(),
                within,
                room: room.is_some(),
            }
        );
        Ok(Lines(slain))
    }

    /// Beat each of `picked` that has a Life: the bosses by their death
    /// events, one at a time, the rest together. `all` is the actor table
    /// before any write, to tell what a death spawns.
    fn beat_all(
        &self,
        romfs: &Romfs,
        link: [f32; 3],
        all: &[Actor],
        picked: Vec<&Actor>,
        until: Instant,
    ) -> Result<Vec<Slain>> {
        let mut deaths: HashMap<&str, Option<String>> = HashMap::new();
        let (mut marks, mut bosses) = (Vec::new(), Vec::new());
        for a in picked {
            let Some(life) = a.life(&self.game, self.main)? else {
                continue;
            };
            let death = match deaths.get(a.name.as_str()) {
                Some(death) => death.clone(),
                None => death_event(romfs, &a.name)?,
            };
            deaths.insert(&a.name, death.clone());
            match death {
                Some(event) => bosses.push((a, event)),
                // One no placement made (a Floormaster's hand) may be
                // asleep at its maker's spot, and a 0 there keeps it from
                // ever getting up: it gets its 0 once it moves.
                None => {
                    let armed = a.hash.is_some();
                    let since = Instant::now();
                    marks.push(Mark::new(a.clone(), life, dist(link, a.pos), armed, since));
                }
            }
        }
        let fought = match marks.is_empty() {
            true => Ok(()),
            false => self.brawl(
                link,
                &all.iter().map(|a| (key(a), a.pos)).collect(),
                &mut marks,
                until,
            ),
        };
        let mut slain = self.reckon(marks, fought)?;
        for (a, event) in bosses {
            let fate = self.beat(a, &event, until)?;
            slain.push(Slain {
                name: a.name.clone(),
                distance: dist(link, a.pos),
                at: a.pos,
                fate,
            });
        }
        Ok(slain)
    }

    /// A boss's death event played, its Life put back if that fails, or
    /// on an error while it's still in the table. An event of the fight
    /// before it (a drop's get window) is waited out first, since [`Dev::fell`]
    /// takes one for the boss's own death.
    fn beat(&self, a: &Actor, event: &str, until: Instant) -> Result<Fate> {
        loop {
            if Instant::now() >= until {
                return Ok(Fate::OutOfTime);
            }
            if !self.event()? {
                break;
            }
            std::thread::sleep(TICK);
        }
        // Gone since the table was read, it left its address to others.
        let life = match self.whereabouts(a)? {
            Some(_) => a.life(&self.game, self.main)?,
            None => None,
        };
        let Some(life) = life else {
            return Ok(Fate::Died);
        };
        kept(
            self.fell(a, &life, event),
            || Ok(self.whereabouts(a)?.is_some()),
            || (self.game).write(life.left_at(), &life.most.to_le_bytes()),
        )
    }

    /// Where `a` is now, if it's still in the actor table at the same address.
    fn whereabouts(&self, a: &Actor) -> Result<Option<[f32; 3]>> {
        let table = actors::actors(&self.game, self.main)?;
        let now = table.iter().find(|b| same(a, b));
        Ok(now.map(|b| b.pos))
    }

    /// A boss's Life at 0, then its `event` unless its own death starts it
    /// within [`GRACE`]. An event the game won't start leaves it
    /// [`Fate::Unstarted`], its Life put back.
    fn fell(&self, a: &Actor, life: &Life, event: &str) -> Result<Fate> {
        self.floor(life)?;
        let start = Instant::now();
        while start.elapsed() < GRACE {
            std::thread::sleep(TICK);
            if self.whereabouts(a)?.is_none() || self.event()? {
                return Ok(Fate::Died);
            }
        }
        match self.start(event)? {
            true => Ok(Fate::Felled),
            false => Ok(Fate::Unstarted),
        }
    }

    /// Write 0 to each mark's Life, again when one asleep at the write
    /// wakes with it reset, until each dies,
    /// its patience runs out or `until` comes. What their deaths spawn or
    /// wake near them joins the fight: a Floormaster at 0 lets out its
    /// three hands, waiting at its spot from the start, and dies only once
    /// they do, while hands left alive fuse back into it at full Life
    /// (Shadow Temple, 2026-12-01). `known` is where every actor stood
    /// before the writes.
    fn brawl(
        &self,
        link: [f32; 3],
        known: &HashMap<(u64, String), [f32; 3]>,
        marks: &mut Vec<Mark>,
        until: Instant,
    ) -> Result<()> {
        for m in marks.iter().filter(|m| m.armed) {
            self.floor(&m.life)?;
        }
        loop {
            let now = Instant::now();
            for m in marks.iter_mut().filter(|m| m.fate.is_none()) {
                m.fate = due(m.since, m.moved, until, now);
            }
            if marks.iter().all(|m| m.fate.is_some()) {
                return Ok(());
            }
            std::thread::sleep(TICK);
            // Enemies stand still through an event: judge them after it,
            // its time not counted against them.
            if self.event()? {
                for m in marks.iter_mut() {
                    m.since += now.elapsed();
                }
                continue;
            }
            let table = actors::actors(&self.game, self.main)?;
            self.round(link, known, marks, &table, Instant::now())?;
        }
    }

    /// One look at a fight, by the actor `table` read just now: each mark
    /// that died, woke or reset, and what their deaths let out, which joins
    /// them. Whose time is up is the caller's to say.
    fn round(
        &self,
        link: [f32; 3],
        known: &HashMap<(u64, String), [f32; 3]>,
        marks: &mut Vec<Mark>,
        table: &[Actor],
        now: Instant,
    ) -> Result<()> {
        for m in marks.iter_mut().filter(|m| m.fate.is_none()) {
            let seen = table.iter().find(|b| same(&m.actor, b));
            let stirred = seen.is_some_and(|b| dist(b.pos, m.actor.pos) > STIRRED);
            let awake = m.moved;
            m.moved |= stirred;
            m.at = seen.map_or(m.at, |b| b.pos);
            if !m.armed {
                match (seen, stirred) {
                    (None, _) => m.fate = Some(Fate::Died),
                    (Some(_), true) => {
                        self.floor(&m.life)?;
                        (m.armed, m.since) = (true, now);
                    }
                    (Some(_), false) => {}
                }
                continue;
            }
            // Its Life stays where it was found while it's in the table.
            let life = match seen {
                Some(_) => Some(Life {
                    left: i32::from_le_bytes(self.game.read(m.life.left_at(), 4)?[..].try_into()?),
                    ..m.life
                }),
                None => None,
            };
            match look(seen.is_some(), life) {
                Look::Gone => m.fate = Some(Fate::Died),
                // One asleep at the write woke and its Life reset: again.
                // One awake reset it itself: a Floormaster refills as
                // it lets its hands out, and a 0 then stops them.
                Look::Reset(reset) if !awake => {
                    m.life = reset;
                    self.floor(&m.life)?;
                }
                Look::Reset(_) | Look::Waiting => {}
            }
        }
        let open: Vec<[f32; 3]> = (marks.iter())
            .filter(|m| m.fate.is_none())
            .map(|m| m.at)
            .collect();
        let taken: HashSet<_> = marks.iter().map(|m| key(&m.actor)).collect();
        for a in roused(table, known, &taken, &open) {
            // A new one's Life may come a frame after it does.
            let Some(life) = a.life(&self.game, self.main)? else {
                continue;
            };
            // Whatever let it out is awake and dying, though it stands still.
            for m in marks.iter_mut().filter(|m| m.fate.is_none()) {
                m.moved |= dist(m.at, a.pos) <= BROOD;
            }
            self.floor(&life)?;
            marks.push(Mark::new(a.clone(), life, dist(link, a.pos), true, now));
        }
        Ok(())
    }

    /// `life` at 0.
    fn floor(&self, life: &Life) -> Result<()> {
        self.game.write(life.left_at(), &0_i32.to_le_bytes())
    }

    /// `m`'s fate, its Life put back unless it died.
    fn close(&self, m: &Mark) -> Result<Fate> {
        let fate = m.fate.unwrap_or(Fate::OutOfTime);
        kept(Ok(fate), || self.there(m), || self.put_back(m))
    }

    fn there(&self, m: &Mark) -> Result<bool> {
        Ok(self.whereabouts(&m.actor)?.is_some())
    }

    /// `m`'s Life at full again, if it was written.
    fn put_back(&self, m: &Mark) -> Result<()> {
        match m.armed {
            true => (self.game).write(m.life.left_at(), &m.life.most.to_le_bytes()),
            false => Ok(()),
        }
    }

    /// Each mark's fate, its Life put back unless it died. After an error
    /// in the fight, each one not dead gets its Life back while it's still
    /// in the table, and the error stays the one reported.
    fn reckon(&self, marks: Vec<Mark>, fought: Result<()>) -> Result<Vec<Slain>> {
        if let Err(e) = fought {
            let open = (marks.iter()).filter(|m| !m.fate.is_some_and(Fate::beaten));
            return Err(open.fold(e, |e, m| restore(e, || self.there(m), || self.put_back(m))));
        }
        // Every one, so a failure leaves none of the others at 0.
        let slain = marks.into_iter().map(|m| {
            let fate = self.close(&m)?;
            Ok(Slain {
                name: m.actor.name,
                distance: m.distance,
                at: m.at,
                fate,
            })
        });
        slain.collect::<Vec<_>>().into_iter().collect()
    }
}

/// A [`Quarry`] as the actor table tells it.
#[derive(Debug)]
pub struct Sought {
    name: String,
    /// Where it was placed or seen, for one actor rather than all of a name.
    at: Option<[f32; 3]>,
    hash: Option<u64>,
}

impl Sought {
    /// The ones of `all` it names within `within` of `link`.
    fn among<'a>(&self, all: &'a [Actor], link: [f32; 3], within: f32) -> Vec<&'a Actor> {
        let named = |a: &&Actor| plain(&a.name) == plain(&self.name);
        let near = (all.iter()).filter(|a| named(a) && dist(link, a.pos) <= within);
        match (self.hash, self.at) {
            (_, None) => near.collect(),
            (Some(hash), Some(at)) => own(near.collect(), hash, at),
            (None, Some(at)) => nearest(near, at).into_iter().collect(),
        }
    }
}

/// The one of `near` nearest `at`.
fn nearest<'a>(near: impl Iterator<Item = &'a Actor>, at: [f32; 3]) -> Option<&'a Actor> {
    near.min_by(|a, b| dist(a.pos, at).total_cmp(&dist(b.pos, at)))
}

/// Placement `hash`'s own actors among `near`, else the one nearest its spot
/// `at` that no placement made. Another placement's is another enemy: this
/// one is dead already. A Gold Skulltula dealt ammo is a copy a step, all
/// live and only the step it gives awake.
fn own(near: Vec<&Actor>, hash: u64, at: [f32; 3]) -> Vec<&Actor> {
    let copies = copies(hash);
    let its = |a: &&Actor| a.hash.is_some_and(|h| copies.contains(&h));
    let found: Vec<_> = near.iter().copied().filter(its).collect();
    match found.is_empty() {
        true => {
            let loose = near.into_iter().filter(|a| a.hash.is_none());
            nearest(loose, at).into_iter().collect()
        }
        false => found,
    }
}

/// What became of one enemy, its sleeping step copies left out.
fn one(mut slain: Vec<Slain>) -> Vec<Slain> {
    match slain.iter().any(|s| s.fate.beaten()) {
        true => slain.retain(|s| s.fate.beaten()),
        false => slain.truncate(1),
    }
    slain
}

/// An actor as the table tells it apart: its address, and its name, since
/// a new actor may take a dead one's address.
fn key(a: &Actor) -> (u64, String) {
    (a.at, a.name.clone())
}

/// Whether `a` and `b` have one [`key`], with nothing cloned.
fn same(a: &Actor, b: &Actor) -> bool {
    (a.at, &a.name) == (b.at, &b.name)
}

/// One enemy in a fight, from its first write.
struct Mark {
    actor: Actor,
    life: Life,
    since: Instant,
    /// Where it is now.
    at: [f32; 3],
    /// Whether it moved since the write, or spawned something.
    moved: bool,
    /// Whether its 0 is written: one no placement made gets it once it
    /// moves, and the patience runs from then.
    armed: bool,
    /// From Link, at the write.
    distance: f32,
    fate: Option<Fate>,
}

impl Mark {
    fn new(actor: Actor, life: Life, distance: f32, armed: bool, since: Instant) -> Self {
        Self {
            at: actor.pos,
            actor,
            life,
            since,
            moved: false,
            armed,
            distance,
            fate: None,
        }
    }
}

/// Whether a mark written at `since` had its patience.
fn spent(since: Instant, moved: bool, now: Instant) -> bool {
    now.duration_since(since) >= patience(moved)
}

/// A mark's fate once its time is up: its patience since its write
/// (`since`), then the call's budget, ending at `until`.
fn due(since: Instant, moved: bool, until: Instant, now: Instant) -> Option<Fate> {
    if spent(since, moved, now) {
        Some(Fate::NeverWoke)
    } else if now >= until {
        Some(Fate::OutOfTime)
    } else {
        None
    }
}

/// The enemies in `table` within [`BROOD`] of one of `near` that are new
/// or moved from where `known` saw them, `taken` aside: what a death
/// spawned or let out. Those have no placement of their own: a placed
/// one moving near is another enemy awake, not part of this one.
fn roused<'a>(
    table: &'a [Actor],
    known: &HashMap<(u64, String), [f32; 3]>,
    taken: &HashSet<(u64, String)>,
    near: &[[f32; 3]],
) -> Vec<&'a Actor> {
    let stirred = |a: &Actor| known.get(&key(a)).is_none_or(|&p| dist(p, a.pos) > STIRRED);
    (table.iter())
        .filter(|a| enemy(&a.name) && a.hash.is_none())
        .filter(|a| !taken.contains(&key(a)) && stirred(a))
        .filter(|a| near.iter().any(|&p| dist(p, a.pos) <= BROOD))
        .collect()
}

/// Whether `a` is an enemy within `within` of Link at `link`, and in his
/// `room` in a dungeon.
fn reached(a: &Actor, link: [f32; 3], within: f32, room: Option<(i32, &Rooms)>) -> bool {
    enemy(&a.name)
        && dist(link, a.pos) <= within
        && room.is_none_or(|(room, rooms)| rooms.holds(room, a))
}

/// Which dungeon room each live actor is in, from the map's placements:
/// its own placement's, or for one no placement made (a Floormaster's
/// hand) the nearest placement's.
struct Rooms(Vec<(u64, [f32; 3], u32)>);

impl Rooms {
    fn read(romfs: &Romfs, map: &MapName) -> Result<Self> {
        let map = placed::Map::open(romfs, map)?;
        let (rooms, placed) = (map.rooms(), map.placements().into_iter());
        let roomed = placed.filter_map(|p| Some((p.hash?, p.pose.at, *rooms.get(&p.hash?)?)));
        Ok(Self(roomed.collect()))
    }

    fn of(&self, a: &Actor) -> Option<u32> {
        let own = (self.0.iter()).find(|(hash, ..)| Some(*hash) == a.hash);
        let nearest =
            || (self.0.iter()).min_by(|x, y| dist(x.1, a.pos).total_cmp(&dist(y.1, a.pos)));
        own.or_else(nearest).map(|&(.., room)| room)
    }

    /// Whether `a` is in `room`. One whose room no placement tells is.
    fn holds(&self, room: i32, a: &Actor) -> bool {
        self.of(a).is_none_or(|r| i64::from(r) == i64::from(room))
    }
}

/// A fight's fate, with the Life put back unless the enemy died, on giving
/// up or on an error, once `there` shows the enemy is still in the table:
/// its address may be freed otherwise. One gone by then died after all
/// (a Floormaster ended by its last hand). The error stays the one
/// reported.
fn kept(
    fight: Result<Fate>,
    there: impl FnOnce() -> Result<bool>,
    put_back: impl FnOnce() -> Result<()>,
) -> Result<Fate> {
    match fight {
        Ok(fate) if fate.beaten() => Ok(fate),
        Ok(fate) => match there()? {
            true => put_back().map(|()| fate),
            false => Ok(Fate::Died),
        },
        Err(e) => Err(restore(e, there, put_back)),
    }
}

/// `e`, after putting the Life back if `there` shows the enemy is still in
/// the table, with a failed put-back added as context.
fn restore(
    e: anyhow::Error,
    there: impl FnOnce() -> Result<bool>,
    put_back: impl FnOnce() -> Result<()>,
) -> anyhow::Error {
    match there().and_then(|there| if there { put_back() } else { Ok(()) }) {
        Ok(()) => e,
        Err(p) => e.context(format!("and the Life wasn't put back: {p:#}")),
    }
}

/// The event `actor`'s death starts, by the pack's boss parameters
/// (`EventStartParameters.Die`), if it names one: every dungeon boss's.
pub(crate) fn death_event(romfs: &Romfs, actor: &str) -> Result<Option<String>> {
    let actor = &*plain(actor);
    let pack = ActorPack::load(romfs, actor)?;
    let folder = format!("Game/{}/{actor}.", field::DUNGEON_BOSS_COMMON_PARAM.get());
    let Some(file) = pack.files().into_iter().find(|f| f.starts_with(&folder)) else {
        return Ok(None);
    };
    Ok(pack.resolve(&file)?.as_ref().and_then(died))
}

/// The event a boss parameter file's `Die` entry names, by its file's stem:
/// `Work/Event/EventSetting/NAME.engine__….gyml` is `NAME`.
fn died(param: &BymlMap) -> Option<String> {
    let at = |map: &BymlMap, key: &Name| body::key(map, key)?.as_map().ok().cloned();
    let die = at(&at(param, field::EVENT_START_PARAMETERS)?, field::DIE)?;
    let path = body::key(&die, field::EVENT_NAME)?.as_string().ok()?;
    Some(paths::stem(path).to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_game::known::actor;

    #[test]
    fn a_boss_dies_by_the_event_its_pack_names_and_a_plain_enemy_by_none() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let bongo = death_event(&romfs, actor::ENEMY_DUNGEON_BOSS_BONGO_BONGO.get()).unwrap();
        // Bongo Bongo's death plays the Shadow Temple's boss win.
        let win = zootr_game::known::hash(&bongo.unwrap());
        assert_eq!(win, 0x6889_67dc_90ee_725a);
        assert_eq!(
            death_event(&romfs, actor::ENEMY_DEKUBABA.get()).unwrap(),
            None
        );
    }

    #[test]
    fn the_life_goes_back_unless_the_enemy_died() {
        let back = std::cell::Cell::new(0);
        let put = || {
            back.set(back.get() + 1);
            Ok(())
        };
        let there = || Ok(true);
        assert_eq!(kept(Ok(Fate::Died), there, put).unwrap(), Fate::Died);
        assert_eq!(back.get(), 0);
        assert_eq!(
            kept(Ok(Fate::NeverWoke), there, put).unwrap(),
            Fate::NeverWoke
        );
        assert_eq!(back.get(), 1);
        let gone = || Ok(false);
        assert_eq!(kept(Ok(Fate::OutOfTime), gone, put).unwrap(), Fate::Died);
        assert_eq!(
            back.get(),
            1,
            "one gone by the end died, and its address is never written"
        );
        let failed = kept(Err(anyhow::anyhow!("read failed")), there, put).unwrap_err();
        assert_eq!(back.get(), 2);
        assert_eq!(failed.to_string(), "read failed");
    }

    #[test]
    fn an_error_puts_the_life_back_only_while_the_enemy_is_in_the_table() {
        let back = std::cell::Cell::new(0);
        let put = || {
            back.set(back.get() + 1);
            Ok(())
        };
        let failed = kept(Err(anyhow::anyhow!("read failed")), || Ok(false), put).unwrap_err();
        assert_eq!(back.get(), 0, "a freed address is never written");
        assert_eq!(failed.to_string(), "read failed");
        let unsure = || Err(anyhow::anyhow!("table unreadable"));
        let failed = kept(Err(anyhow::anyhow!("read failed")), unsure, put).unwrap_err();
        assert_eq!(back.get(), 0, "an unread table is no proof it's there");
        assert!(format!("{failed:#}").contains("table unreadable"));
    }

    #[test]
    fn a_failed_put_back_keeps_the_first_error() {
        let failed = kept(
            Err(anyhow::anyhow!("read failed")),
            || Ok(true),
            || Err(anyhow::anyhow!("write failed")),
        )
        .unwrap_err();
        assert_eq!(failed.root_cause().to_string(), "read failed");
        assert!(format!("{failed:#}").contains("write failed"));
    }

    #[test]
    fn an_enemy_that_moved_gets_long_enough_for_a_redeads_corpse() {
        assert_eq!(patience(false), PATIENCE);
        assert!(patience(true) > Duration::from_secs(27));
    }

    fn actor(at: u64, name: &str, pos: [f32; 3], hash: Option<u64>) -> Actor {
        Actor {
            at,
            name: name.into(),
            pos,
            hash,
            model: None,
            hidden: Default::default(),
        }
    }

    #[test]
    fn a_bare_slay_keeps_to_links_room() {
        // Two rooms 22 m apart, as the Shadow Temple's 21 and 18 are.
        let rooms = Rooms(vec![(1, [0.0; 3], 21), (2, [0.0, 0.0, 22.0], 18)]);
        let big = actor(0x10, "Enemy_FakeMaster", [0.0, 0.0, 1.0], Some(1));
        let next_door = actor(0x20, "Enemy_FakeMaster", [0.0, 0.0, 21.0], Some(2));
        // A hand no placement made is in the room of the placement nearest it.
        let hand = actor(0x30, "Enemy_FakeMaster_Little", [1.0, 0.0, 3.0], None);
        let far_hand = actor(0x40, "Enemy_FakeMaster_Little", [0.0, 0.0, 19.0], None);
        assert!(rooms.holds(21, &big));
        assert!(!rooms.holds(21, &next_door), "30 m reached the next room");
        assert!(rooms.holds(21, &hand));
        assert!(!rooms.holds(21, &far_hand));
        // Its own placement wins over a nearer one.
        let wandered = actor(0x50, "Enemy_FakeMaster", [0.0, 0.0, 20.0], Some(1));
        assert!(rooms.holds(21, &wandered));
        assert!(Rooms(vec![]).holds(21, &big), "no placement tells: kept");
    }

    #[test]
    fn a_placements_foe_is_its_own_and_never_another_placements() {
        let own = |near: &[&Actor]| -> Vec<u64> {
            let own = own(near.to_vec(), 1, [0.0; 3]);
            own.into_iter().map(|a| a.at).collect()
        };
        let its = actor(0x10, "Enemy_FakeBat", [9.0, 0.0, 0.0], Some(1));
        let other = actor(0x20, "Enemy_FakeBat", [1.0, 0.0, 0.0], Some(2));
        let unplaced = actor(0x30, "Enemy_FakeBat", [3.0, 0.0, 0.0], None);
        assert_eq!(own(&[&other, &unplaced, &its]), [0x10]);
        assert_eq!(own(&[&other, &unplaced]), [0x30]);
        assert!(own(&[&other]).is_empty(), "its own is dead already");
        let step = actor(0x40, "Enemy_FakeBat", [9.0, 0.0, 0.0], Some(copies(1)[9]));
        assert_eq!(own(&[&other, &unplaced, &its, &step]), [0x10, 0x40]);
    }

    #[test]
    fn a_foe_of_many_step_copies_fell_once_one_did() {
        let slain = |fates: &[Fate]| {
            let slain = fates.iter().map(|&fate| Slain {
                name: "Enemy_FakeSpider".into(),
                distance: 1.0,
                at: [0.0; 3],
                fate,
            });
            one(slain.collect())
                .iter()
                .map(|s| s.fate)
                .collect::<Vec<_>>()
        };
        let slept = Fate::NeverWoke;
        assert_eq!(slain(&[slept, Fate::Died, slept]), [Fate::Died]);
        assert_eq!(slain(&[slept, slept]), [slept]);
        assert!(slain(&[]).is_empty());
    }

    #[test]
    fn the_budget_ends_a_wait_its_patience_would_not() {
        let since = Instant::now();
        let until = since + Duration::from_secs(5);
        let at = |s| since + Duration::from_secs(s);
        assert_eq!(due(since, true, until, at(1)), None);
        assert_eq!(due(since, true, until, at(5)), Some(Fate::OutOfTime));
        // A still one's patience runs out before a long budget does.
        let long = since + Duration::from_secs(60);
        assert_eq!(due(since, false, long, at(10)), Some(Fate::NeverWoke));
        assert_eq!(due(since, true, long, at(10)), None);
        assert!(!Fate::OutOfTime.beaten());
    }

    #[test]
    fn running_out_of_time_puts_the_life_back() {
        let back = std::cell::Cell::new(0);
        let put = || {
            back.set(back.get() + 1);
            Ok(())
        };
        let fate = kept(Ok(Fate::OutOfTime), || Ok(true), put).unwrap();
        assert_eq!(fate, Fate::OutOfTime);
        assert_eq!(back.get(), 1);
    }

    #[test]
    fn what_a_death_spawns_or_lets_out_beside_a_foe_joins_the_fight() {
        let big = actor(0x10, "Enemy_FakeMaster", [0.0; 3], Some(1));
        let npc = actor(0x20, "Npc_FakeKid", [1.0, 0.0, 0.0], None);
        // Hands wait at their Floormaster's spot from the start.
        let still = actor(0x60, "Enemy_FakeMaster_Little", [0.5, 0.0, 0.0], None);
        let out = actor(0x70, "Enemy_FakeMaster_Little", [0.5, 0.0, 0.0], None);
        let known: HashMap<_, _> = [&big, &npc, &still, &out].map(|a| (key(a), a.pos)).into();
        let out = actor(0x70, "Enemy_FakeMaster_Little", [3.0, 0.0, 0.0], None);
        let new = actor(0x30, "Enemy_FakeMaster_Little", [2.0, 0.0, 0.0], None);
        let afar = actor(0x40, "Enemy_FakeBat", [40.0, 0.0, 0.0], None);
        let awake = actor(0x80, "Enemy_FakeMaster", [2.0, 0.0, 0.0], Some(2));
        // A new actor at a dead one's address is new all the same.
        let reused = actor(0x20, "Enemy_FakeMaster_Little", [0.0, 0.0, 2.0], None);
        let effect = actor(0x50, "Fx_FakeSmoke", [0.0, 0.0, 1.0], None);
        let mut big_moved = big.clone();
        big_moved.pos = [1.0, 0.0, 0.0];
        let table = [big_moved, still, out, new, afar, awake, reused, effect];
        let taken: HashSet<_> = [key(&big)].into();
        let got = |near: &[[f32; 3]]| -> Vec<u64> {
            (roused(&table, &known, &taken, near).iter())
                .map(|a| a.at)
                .collect()
        };
        assert_eq!(got(&[[0.0; 3]]), [0x70, 0x30, 0x20]);
        assert!(got(&[]).is_empty());
    }

    #[test]
    fn a_look_tells_dead_from_reset_from_waiting() {
        let life = |left| {
            Some(Life {
                at: 0x10,
                left,
                most: 18,
            })
        };
        assert_eq!(look(false, life(0)), Look::Gone);
        assert_eq!(look(true, None), Look::Gone);
        assert_eq!(look(true, life(18)), Look::Reset(life(18).unwrap()));
        assert_eq!(look(true, life(0)), Look::Waiting);
    }
}
