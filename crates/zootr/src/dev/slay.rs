//! Beating enemies for real. A Life written to 0 on an awake enemy runs its
//! own death: its drop, token, key or defeat event. A dormant one (out of
//! its room, a Gold Skulltula by day) resets its Life as it wakes, or sits
//! at 0 and never dies, so the write repeats on a reset and gives up after
//! a while, putting the Life back (`research/enemy-life.md`).
//!
//! A boss reads its Life only as a hit lands, so a 0 written there never
//! ends it (Bongo Bongo and Twinrova, 2026-11-30). One whose pack names a
//! death event gets that event played instead: what its own death starts.

use std::fmt;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use ounce_formats::{ActorPack, BymlMap, Romfs};
use serde::Serialize;

use super::Dev;
use crate::enemies::ENEMY;
use crate::known::{Name, field, flow};
use crate::live::Memory;
use crate::live::actors::{self, Actor, Life};
use crate::warp;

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

/// What to beat: the live actor of a placement, or every actor of a name.
#[derive(Debug, PartialEq)]
pub enum Target {
    Placement(u64),
    Name(String),
    /// The actor of a name nearest a point: one seen there just now.
    At(String, [f32; 3]),
}

impl Target {
    pub fn parse(s: &str) -> Self {
        s.parse()
            .map_or_else(|_| Self::Name(s.into()), Self::Placement)
    }
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Placement(h) => write!(f, "placement {h}"),
            Self::Name(n) => f.write_str(n),
            Self::At(n, [x, y, z]) => write!(f, "{n} at {x:.1},{y:.1},{z:.1}"),
        }
    }
}

/// An enemy near Link, with the Life it has left.
#[derive(Debug, Serialize)]
pub struct Foe {
    pub name: String,
    pub distance: f32,
    /// Where it is now.
    pub at: [f32; 3],
    pub left: i32,
    pub most: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Fate {
    /// Its own death ran: it left the actor table, or its defeat event
    /// started.
    Died,
    /// Its Life stayed at 0 and it never died, so it's back at full.
    NeverWoke,
    /// A boss: its death event, named in its pack, was played.
    Felled,
}

impl Fate {
    /// Whether the enemy is down, by its own death or its death event.
    pub fn beaten(self) -> bool {
        self != Self::NeverWoke
    }
}

#[derive(Debug, Serialize)]
pub struct Slain {
    pub name: String,
    pub distance: f32,
    pub fate: Fate,
}

/// A list that prints one line an entry.
#[derive(Debug, Serialize)]
#[serde(transparent)]
pub struct Lines<T>(pub Vec<T>);

impl<T: fmt::Display> fmt::Display for Lines<T> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let lines: Vec<String> = self.0.iter().map(T::to_string).collect();
        f.write_str(&lines.join("\n"))
    }
}

impl fmt::Display for Foe {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let Foe {
            name,
            distance,
            at: [x, y, z],
            left,
            most,
        } = self;
        write!(
            f,
            "{name} {distance:.1} m at {x:.1},{y:.1},{z:.1}, life {left}/{most}"
        )
    }
}

impl fmt::Display for Slain {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let fate = match self.fate {
            Fate::Died => "died",
            Fate::NeverWoke => "never woke, life put back",
            Fate::Felled => "its death event played",
        };
        write!(f, "{} {:.1} m: {fate}", self.name, self.distance)
    }
}

/// What one look at an enemy after the write says.
#[derive(Debug, PartialEq)]
enum Look {
    Gone,
    /// It woke and its Life reset: write it again.
    Reset(Life),
    Waiting,
}

/// `alive` is whether it's still in the actor table, `event` whether an
/// event plays (a mini-boss's defeat starts one).
fn look(alive: bool, event: bool, life: Option<Life>) -> Look {
    match life {
        _ if !alive || event => Look::Gone,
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

pub(crate) fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

impl<M: Memory> Dev<M> {
    /// The enemies within `within` of Link that have a Life, nearest first.
    pub fn foes(&self, within: f32) -> Result<Lines<Foe>> {
        let link = self.link()?;
        let mut found = Vec::new();
        for a in actors::actors(&self.game, self.main)? {
            let d = distance(link, a.pos);
            if !a.name.starts_with(ENEMY) || d > within {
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
    /// actor of a name.
    pub fn slay(&self, romfs: &Romfs, target: &Target, within: f32) -> Result<Lines<Slain>> {
        let link = self.link()?;
        let all = actors::actors(&self.game, self.main)?;
        let (name, spot) = match target {
            Target::Name(name) => (name.clone(), None),
            Target::At(name, at) => (name.clone(), Some(*at)),
            Target::Placement(hash) => {
                let map = self.state()?.map;
                let placed = (warp::placements_in(romfs, &map)?.into_iter())
                    .find(|p| p.hash == Some(*hash))
                    .with_context(|| format!("{map} has no placement {hash}"))?;
                (placed.name, Some(placed.pose.at))
            }
        };
        // NPCs have a Life too, and a write leaves them at 0 until it's put back.
        ensure!(name.starts_with(ENEMY), "{name} isn't an enemy");
        let near = (all.iter()).filter(|a| a.name == name && distance(link, a.pos) <= within);
        let picked: Vec<&Actor> = match spot {
            None => near.collect(),
            Some(at) => (near.min_by(|a, b| distance(a.pos, at).total_cmp(&distance(b.pos, at))))
                .into_iter()
                .collect(),
        };
        let death = death_event(romfs, &name)?;
        let mut lives = Vec::new();
        for a in picked {
            if let Some(life) = a.life(&self.game, self.main)? {
                lives.push((a, life));
            }
        }
        ensure!(
            !lives.is_empty(),
            "no {target} with a Life within {within} m of Link"
        );
        let slain = lives.into_iter().map(|(a, life)| {
            Ok(Slain {
                name: a.name.clone(),
                distance: distance(link, a.pos),
                fate: self.beat(a, life, death.as_deref())?,
            })
        });
        Ok(Lines(slain.collect::<Result<_>>()?))
    }

    /// Beat every enemy within `within` of Link, one name at a time.
    pub fn slay_all(&self, romfs: &Romfs, within: f32) -> Result<Lines<Slain>> {
        let mut names: Vec<String> = self.foes(within)?.0.into_iter().map(|f| f.name).collect();
        names.sort();
        names.dedup();
        ensure!(
            !names.is_empty(),
            "no enemy with a Life within {within} m of Link"
        );
        let mut slain = Vec::new();
        for name in names {
            slain.extend(self.slay(romfs, &Target::Name(name), within)?.0);
        }
        Ok(Lines(slain))
    }

    /// Write 0 to `a`'s Life until it dies, again on each reset, or for a
    /// boss with a `death` event, play it. One that never dies gets its
    /// Life back, so it isn't left alive at 0, and so does one whose fight
    /// ends on an error while it's still in the table.
    fn beat(&self, a: &Actor, mut life: Life, death: Option<&str>) -> Result<Fate> {
        let fight = match death {
            Some(event) => self.fell(a, &life, event),
            None => self.fight(a, &mut life),
        };
        kept(
            fight,
            || Ok(self.whereabouts(a)?.is_some()),
            || (self.game).write(life.left_at(), &life.most.to_le_bytes()),
        )
    }

    /// Where `a` is now, if it's still in the actor table at the same address.
    fn whereabouts(&self, a: &Actor) -> Result<Option<[f32; 3]>> {
        let table = actors::actors(&self.game, self.main)?;
        let now = table.iter().find(|b| b.at == a.at && b.name == a.name);
        Ok(now.map(|b| b.pos))
    }

    /// A boss's Life at 0, then its `event` unless its own death starts it
    /// within [`GRACE`]. An event the game won't start leaves it
    /// [`Fate::NeverWoke`], its Life put back.
    fn fell(&self, a: &Actor, life: &Life, event: &str) -> Result<Fate> {
        self.game.write(life.left_at(), &0_i32.to_le_bytes())?;
        let start = Instant::now();
        while start.elapsed() < GRACE {
            std::thread::sleep(TICK);
            if self.whereabouts(a)?.is_none() || self.event()? {
                return Ok(Fate::Died);
            }
        }
        match self.play(event)? {
            true => Ok(Fate::Felled),
            false => Ok(Fate::NeverWoke),
        }
    }

    /// `beat` without the Life put back: `life` follows each reset.
    fn fight(&self, a: &Actor, life: &mut Life) -> Result<Fate> {
        let zero = 0_i32.to_le_bytes();
        self.game.write(life.left_at(), &zero)?;
        let start = Instant::now();
        let mut moved = false;
        while start.elapsed() < patience(moved) {
            std::thread::sleep(TICK);
            let at = self.whereabouts(a)?;
            moved |= at.is_some_and(|p| distance(p, a.pos) > STIRRED);
            let now = match at {
                Some(_) => a.life(&self.game, self.main)?,
                None => None,
            };
            match look(at.is_some(), self.event()?, now) {
                Look::Gone => return Ok(Fate::Died),
                Look::Reset(reset) => {
                    *life = reset;
                    self.game.write(life.left_at(), &zero)?;
                }
                Look::Waiting => {}
            }
        }
        Ok(Fate::NeverWoke)
    }
}

/// A fight's fate, with the Life put back unless the enemy died: on giving
/// up, and on an error once `there` shows the enemy is still in the table,
/// since its address may be freed otherwise. The error stays the one
/// reported.
fn kept(
    fight: Result<Fate>,
    there: impl FnOnce() -> Result<bool>,
    put_back: impl FnOnce() -> Result<()>,
) -> Result<Fate> {
    match fight {
        Ok(fate @ (Fate::Died | Fate::Felled)) => Ok(fate),
        Ok(Fate::NeverWoke) => put_back().map(|()| Fate::NeverWoke),
        Err(e) => match there().and_then(|there| if there { put_back() } else { Ok(()) }) {
            Ok(()) => Err(e),
            Err(p) => Err(e.context(format!("and the Life wasn't put back: {p:#}"))),
        },
    }
}

/// The event `actor`'s death starts, by the pack's boss parameters
/// (`EventStartParameters.Die`), if it names one: every dungeon boss's.
pub(crate) fn death_event(romfs: &Romfs, actor: &str) -> Result<Option<String>> {
    let pack = ActorPack::load(romfs, actor)?;
    let folder = format!("Game/{}/{actor}.", field::DUNGEON_BOSS_COMMON_PARAM.get());
    let Some(file) = pack.files().into_iter().find(|f| f.starts_with(&folder)) else {
        return Ok(None);
    };
    Ok(pack.resolve(&file)?.as_ref().and_then(died))
}

/// `map`'s entry for `key`, matched by hash: the dump's name tables don't
/// spell every key out (`Die` reads back as its hash).
fn entry<'a>(map: &'a BymlMap, key: &Name) -> Option<&'a ounce_formats::Byml> {
    map.iter()
        .find(|(k, _)| crate::known::hash(k) == key.0)
        .map(|(_, v)| v)
}

/// The event a boss parameter file's `Die` entry names, by its file's stem:
/// `Work/Event/EventSetting/NAME.engine__….gyml` is `NAME`.
fn died(param: &BymlMap) -> Option<String> {
    let at = |map: &BymlMap, key: &Name| entry(map, key)?.as_map().ok().cloned();
    let die = at(&at(param, field::EVENT_START_PARAMETERS)?, field::DIE)?;
    let path = entry(&die, flow::EVENT_NAME)?.as_string().ok()?;
    let file = path.rsplit('/').next()?;
    Some(file.split('.').next()?.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::actor;

    #[test]
    fn lines_end_without_a_blank_one() {
        let slain = |fate| Slain {
            name: "Enemy_FakeBat".into(),
            distance: 2.0,
            fate,
        };
        let both = Lines(vec![slain(Fate::Died), slain(Fate::NeverWoke)]);
        let want = "Enemy_FakeBat 2.0 m: died\nEnemy_FakeBat 2.0 m: never woke, life put back";
        assert_eq!(both.to_string(), want);
    }

    #[test]
    fn a_boss_dies_by_the_event_its_pack_names_and_a_plain_enemy_by_none() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let bongo = death_event(&romfs, actor::ENEMY_DUNGEON_BOSS_BONGO_BONGO.get()).unwrap();
        // Bongo Bongo's death plays the Shadow Temple's boss win.
        let win = crate::known::hash(&bongo.unwrap());
        assert_eq!(win, 0x6889_67dc_90ee_725a);
        assert_eq!(
            death_event(&romfs, actor::ENEMY_DEKUBABA.get()).unwrap(),
            None
        );
    }

    #[test]
    fn a_target_is_a_hash_or_a_name() {
        assert_eq!(
            Target::parse("9866222048459639395"),
            Target::Placement(9866222048459639395)
        );
        assert_eq!(
            Target::parse("Enemy_FakeBat"),
            Target::Name("Enemy_FakeBat".into())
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
        let gone = || Ok(false);
        assert_eq!(
            kept(Ok(Fate::NeverWoke), gone, put).unwrap(),
            Fate::NeverWoke
        );
        assert_eq!(back.get(), 1, "giving up puts it back unchecked");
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

    #[test]
    fn a_look_tells_dead_from_reset_from_waiting() {
        let life = |left| {
            Some(Life {
                at: 0x10,
                left,
                most: 18,
            })
        };
        assert_eq!(look(false, false, life(0)), Look::Gone);
        assert_eq!(look(true, true, life(0)), Look::Gone);
        assert_eq!(look(true, false, None), Look::Gone);
        assert_eq!(look(true, false, life(18)), Look::Reset(life(18).unwrap()));
        assert_eq!(look(true, false, life(0)), Look::Waiting);
    }
}
