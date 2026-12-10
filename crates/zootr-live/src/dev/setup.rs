//! Saved starts: applying a test setup to the game, planning the jobs it
//! makes, the goals it checks and the values and grants it reads.

use std::fmt;
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use ounce_formats::Romfs;
use serde::Serialize;

use super::{Dev, Place, Request};
use crate::config::TestSetup;
use crate::gamedata::{GameData, Info};
use crate::live::{self, Game, Memory};
use crate::{inventory, keys, nearest, starting, steps, warp};

/// How long an [`Dev::apply`] takes at most: each grant's and quest
/// step's settle, the teleport's land, and the warp beside `near`.
pub const APPLY: Duration = Duration::from_secs(120);

impl<M: Memory> Dev<M> {
    /// [`Dev::apply`] `setup` near its `near` actor, as `dev apply` does.
    pub fn apply_in(&self, romfs: &Romfs, setup: &TestSetup) -> Result<Applied> {
        let near = near(romfs, setup, || Ok(self.state()?.map))?;
        self.apply(&crate::recorder::gamedata(romfs)?, setup, near)
    }

    /// Apply a saved test setup: its values, its items, its quest steps
    /// and its hour, then one teleport, so the new map reads the rest.
    /// After landing, it warps to `near`, the spot beside the setup's
    /// `near` actor. Says what it did, and which goals already held before
    /// it changed anything. A line that can't be run refuses the whole
    /// setup first.
    pub fn apply(
        &self,
        gd: &GameData,
        setup: &TestSetup,
        near: Option<[f32; 3]>,
    ) -> Result<Applied> {
        let jobs = plan(
            setup,
            near,
            |challenge, step| steps::check(gd, challenge, step),
            |word| gift(gd, word, 1),
        )?;
        let held = (self.goals(gd, setup).into_iter())
            .filter(|g| g.met)
            .map(|g| g.name)
            .collect();
        let lines: Vec<String> = jobs.iter().map(Job::to_string).collect();
        let mut done = Vec::new();
        for (n, job) in jobs.into_iter().enumerate() {
            match self.run(job) {
                Ok(line) => done.push(line),
                Err(e) => {
                    return Err(e.context(Halted {
                        failed: lines[n].clone(),
                        unreached: lines[n + 1..].to_vec(),
                        done,
                    }));
                }
            }
        }
        Ok(Applied {
            done,
            met_before: held,
        })
    }

    /// One of Apply's jobs, and the line that says what it did.
    fn run(&self, job: Job) -> Result<String> {
        match job {
            Job::Set { hash, value, line } => {
                live::set(&self.game, self.global, hash, &value)?;
                Ok(format!("set {line}"))
            }
            Job::Give(actor, gift) => {
                self.grant(gift.grants, gift.level)?;
                Ok(format!("gave {actor}"))
            }
            Job::Step(challenge, step) => {
                self.step(&challenge, &step)?;
                Ok(format!("ran quest step {challenge}={step}"))
            }
            Job::Hour(hour) => {
                self.ask(&Request::Time(hour))?;
                Ok(format!("set the hour to {hour}"))
            }
            Job::Go {
                place,
                child,
                arrive,
            } => {
                let went = self.arrive(&place, child, arrive.as_deref())?;
                self.land(&place.map)?;
                Ok(format!("{went} to {place}"))
            }
            Job::Near(actor, at) => {
                let warped = self.warp(at)?;
                Ok(format!("{warped} beside {actor}"))
            }
        }
    }

    /// A test setup's goals as the game holds them now.
    pub fn goals(&self, gd: &GameData, setup: &TestSetup) -> Vec<Goal> {
        let read = |hash| live::read(&self.game, gd, self.global, hash);
        setup.goals.iter().map(|g| Goal::check(g, read)).collect()
    }
}

/// One thing giving an item does.
#[derive(Debug, PartialEq)]
pub(super) enum Grant {
    /// The game's grant of an actor, equipped or not.
    Game(String, bool),
    /// The stock written over the count the grant left, for more than one.
    Stock(u32, i32),
}

/// What giving one item does: its grants, and whether each gives the
/// level Link needs next, as a chest's progressive item does.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Gift {
    pub grants: Vec<Grant>,
    pub level: bool,
}

/// How giving `count` of `word` runs, by any name `find` of kind item lists.
pub(super) fn gift(gd: &GameData, word: &str, count: i32) -> Result<Gift> {
    let actor = match starting::given(word) {
        starting::Given::Line(line) => {
            ensure!(count >= 1, "a count is 1 or more");
            let grants = (0..count).flat_map(|_| grants(line.top())).collect();
            return Ok(Gift {
                grants,
                level: true,
            });
        }
        starting::Given::Instead(miss) => {
            let (item, instead) = (word.into(), Some(miss.instead));
            let closest = Vec::new();
            return Err(Ungiven {
                item,
                closest,
                instead,
            }
            .into());
        }
        starting::Given::Pouch(actor) => starting::chest_item(actor).get(),
        starting::Given::Actor(actor) => actor,
    };
    Ok(Gift {
        grants: plan_give(gd, actor, count)?,
        level: false,
    })
}

/// A give of what isn't an item Link can be given, with the names
/// nearest it, or what to pass instead.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Ungiven {
    pub item: String,
    pub closest: Vec<String>,
    pub instead: Option<&'static str>,
}

impl fmt::Display for Ungiven {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let item = &self.item;
        if let Some(instead) = self.instead {
            return write!(
                f,
                "{}",
                starting::NotAnItem {
                    word: item,
                    instead
                }
            );
        }
        write!(
            f,
            "{item} isn't an item Link can be given. `zootr items` lists them"
        )?;
        match self.closest.as_slice() {
            [] => Ok(()),
            closest => write!(f, ". Nearest: {}", closest.join(", ")),
        }
    }
}

impl std::error::Error for Ungiven {}

/// What giving `count` of `actor` does, in order: the game's grant of it and
/// of what comes with it, then its stock if there's more than one. A grant
/// adds one, so the stock is set after it.
pub(super) fn plan_give(gd: &GameData, actor: &str, count: i32) -> Result<Vec<Grant>> {
    ensure!(count >= 1, "a count is 1 or more");
    let stock = inventory::stock(gd, actor)?;
    // Swords and shields have neither, and the starting inventory's items
    // are known to grant.
    let item = stock.is_some()
        || inventory::has_flag(gd, actor)
        || starting::WORDS
            .iter()
            .any(|(_, a)| starting::chest_item(a).get() == actor);
    if !item {
        let items = crate::find::listed(gd);
        let closest = crate::find::ranked(actor, items.iter().map(String::as_str));
        let closest = closest.into_iter().filter(|&n| n != actor);
        return Err(Ungiven {
            item: actor.into(),
            closest: closest.take(CLOSEST).map(str::to_owned).collect(),
            instead: None,
        }
        .into());
    }
    let mut jobs = grants(actor);
    if count > 1 {
        let stock =
            stock.with_context(|| format!("{actor} has no count, only one can be given"))?;
        jobs.push(Grant::Stock(stock, count));
    }
    Ok(jobs)
}

/// The save's record of a dungeon key: a boss key's Bool or the small key
/// counter, by its GameData name.
#[derive(Debug, PartialEq)]
pub(super) enum KeyCounter {
    Boss(String),
    Small(String),
}

/// What a given `actor` should add to in `map`: a dungeon key, given in
/// the dungeon it opens. The dev branch's grant puts the key in the pouch
/// but credits no dungeon, so Ganon's Castle's boss door stayed shut after
/// a `give` (2026-11-30). A key given outside a dungeon has nothing to add
/// to, like one from a chest there.
pub(super) fn key_counter(map: &str, actor: &str) -> Option<KeyCounter> {
    let n = keys::dungeon_in(map)?;
    let name = keys::dungeon(n).name;
    if actor == keys::BOSS.get() && keys::has_boss(n) {
        Some(KeyCounter::Boss(keys::boss_flag(name)))
    } else if actor == keys::SMALL.get() {
        Some(KeyCounter::Small(keys::small_flag(name)))
    } else {
        None
    }
}

/// The game's grants of `actor` and of what comes with it.
pub(super) fn grants(actor: &str) -> Vec<Grant> {
    (starting::granted(actor, 1).into_iter())
        .map(|g| Grant::Game(g.actor, g.equip))
        .collect()
}

/// How many of the names nearest a bad item a refusal offers.
const CLOSEST: usize = 5;

/// One thing Apply does.
#[derive(Debug, PartialEq)]
pub(super) enum Job {
    Set {
        hash: u32,
        value: String,
        /// The `NAME=VALUE` line, for the report.
        line: String,
    },
    /// An item, as the setup names it, and what giving one of it does.
    Give(String, Gift),
    Step(String, String),
    Hour(u32),
    /// The teleport, at the age a childhood line asks for, else the map's,
    /// playing the setup's arrival event.
    Go {
        place: Place,
        child: Option<bool>,
        arrive: Option<String>,
    },
    Near(String, [f32; 3]),
}

impl fmt::Display for Job {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Job::Set { line, .. } => write!(f, "set {line}"),
            Job::Give(actor, _) => write!(f, "give {actor}"),
            Job::Step(challenge, step) => write!(f, "run quest step {challenge}={step}"),
            Job::Hour(hour) => write!(f, "set the hour to {hour}"),
            Job::Go { place, .. } => write!(f, "go to {place}"),
            Job::Near(actor, _) => write!(f, "warp beside {actor}"),
        }
    }
}

/// An apply that failed part way: what it did, the job that failed, and
/// the jobs it never reached. The failure's cause is the error it marks.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Halted {
    pub done: Vec<String>,
    pub failed: String,
    pub unreached: Vec<String>,
}

impl fmt::Display for Halted {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let all = self.done.len() + 1 + self.unreached.len();
        write!(
            f,
            "did {} of {all}, then {} failed",
            self.done.len(),
            self.failed
        )
    }
}

/// Everything Apply does for `setup`, in order: values, items, quest steps,
/// the hour, the teleport, then the warp. Each line is read here, each quest
/// step asked of `known` and each item planned by `give`, so a bad one
/// refuses the setup before anything runs, with every other bad one.
pub(super) fn plan(
    setup: &TestSetup,
    near: Option<[f32; 3]>,
    known: impl Fn(&str, &str) -> Result<()>,
    give: impl Fn(&str) -> Result<Gift>,
) -> Result<Vec<Job>> {
    let (jobs, bad) = jobs(setup, near, known, give);
    ensure!(bad.is_empty(), "{}", lines(&bad).join("\n"));
    Ok(jobs)
}

/// Whether Link is a child by `line` when it's the childhood flag's
/// (`NAME=true` or `false`), else `None`.
fn childhood(line: &str) -> Option<Result<bool>> {
    let (name, value) = name_value(line).ok()?;
    (*name == **super::IS_CHILD).then(|| {
        (value.parse()).with_context(|| format!("{line}: the childhood flag is true or false"))
    })
}

/// Each of `errors` as a line.
fn lines(errors: &[anyhow::Error]) -> Vec<String> {
    errors.iter().map(|e| format!("{e:#}")).collect()
}

/// [`plan`]'s jobs, and a refusal for each line that makes none.
fn jobs(
    setup: &TestSetup,
    near: Option<[f32; 3]>,
    known: impl Fn(&str, &str) -> Result<()>,
    give: impl Fn(&str) -> Result<Gift>,
) -> (Vec<Job>, Vec<anyhow::Error>) {
    let (mut jobs, mut bad) = (Vec::new(), Vec::new());
    let mut take = |job: Result<Job>| match job {
        Ok(job) => jobs.push(job),
        Err(e) => bad.push(e),
    };
    // With a teleport, a childhood line is its age: written alone, the flag
    // turns Link adult in name only, a child's body under it.
    let mut child = None;
    for line in &setup.defaults {
        if let Some(adult) = setup.spawn.as_ref().and(childhood(line)) {
            match adult {
                Ok(is) => child = Some(is),
                Err(e) => take(Err(e)),
            }
            continue;
        }
        take(name_value(line).and_then(|(name, value)| {
            Ok(Job::Set {
                hash: live::hash(name)?,
                value: value.into(),
                line: line.clone(),
            })
        }));
    }
    for actor in &setup.give {
        take(give(actor).map(|gift| Job::Give(actor.clone(), gift)));
    }
    for line in &setup.progress {
        take(steps::parse(line).and_then(|(challenge, step)| {
            known(&challenge, &step).with_context(|| format!("quest step {line}"))?;
            Ok(Job::Step(challenge, step))
        }));
    }
    if let Some(hour) = setup.hour {
        take(
            (hour < 24)
                .then_some(Job::Hour(hour))
                .context("an hour is 0 to 23"),
        );
    }
    if let Some(spawn) = &setup.spawn {
        take(Place::parse(spawn).map(|place| Job::Go {
            place,
            child,
            arrive: setup.arrive.clone(),
        }));
    }
    if let Some(actor) = &setup.near {
        let at = near.with_context(|| format!("no spot beside {actor} to warp to"));
        take(at.map(|at| Job::Near(actor.clone(), at)));
    }
    (jobs, bad)
}

/// A refusal for each line of `setup` Apply couldn't run or that names
/// what the dump `romfs` doesn't have, with the real names nearest it:
/// its values, items, quest steps, spawn, the actor it lands near, and
/// its goals, each bad name once. The spawn is a live teleport when
/// `teleport`, else a new game's. `map` is where Link stands, for a setup
/// with no spawn.
pub fn refusals(
    romfs: &Romfs,
    gd: &GameData,
    setup: &TestSetup,
    teleport: bool,
    map: impl FnOnce() -> Result<String>,
) -> Vec<String> {
    let spawn = |spawn: &str| arrives(romfs, spawn, teleport);
    lines(&refused(gd, setup, spawn, |looked| {
        near(romfs, looked, map)
    }))
}

/// [`refusals`] as typed errors, the spawn checked by `spawn` and the near found by `near`.
pub fn refused(
    gd: &GameData,
    setup: &TestSetup,
    spawn: impl FnOnce(&str) -> Result<()>,
    near: impl FnOnce(&TestSetup) -> Result<Option<[f32; 3]>>,
) -> Vec<anyhow::Error> {
    let mut bad = Vec::new();
    let spawn = setup.spawn.as_deref().map(spawn);
    let spawn_ok = !matches!(spawn, Some(Err(_)));
    bad.extend(spawn.and_then(Result::err));
    // Beside a spawn that isn't one, no spot can be looked for.
    let looked = TestSetup {
        near: setup.near.clone().filter(|_| spawn_ok),
        ..setup.clone()
    };
    let near = near(&looked).unwrap_or_else(|e| {
        bad.push(e);
        None
    });
    let checked = TestSetup {
        spawn: None,
        near: near.and(setup.near.clone()),
        ..setup.clone()
    };
    let steps = |challenge: &str, step: &str| steps::check(gd, challenge, step);
    bad.extend(jobs(&checked, near, steps, |word| gift(gd, word, 1)).1);
    let named = |line: &String| -> Result<()> {
        let (name, value) = name_value(line)?;
        gd.info(name)?.check(name, value)
    };
    let goals = setup.goals.iter().filter_map(|g| named(g).err());
    // A value's line that doesn't read is refused above already.
    let values = (setup.defaults.iter())
        .filter(|line| name_value(line).is_ok())
        .filter_map(|line| named(line).err());
    bad.extend(values.chain(goals));
    bad
}

/// Where a test setup's `near` and `side` put Link: in its spawn's map,
/// else the map `now` reads. `None` without a `near`. One the map doesn't
/// place is offered the map's actors nearest it.
pub fn near(
    romfs: &Romfs,
    setup: &TestSetup,
    now: impl FnOnce() -> Result<String>,
) -> Result<Option<[f32; 3]>> {
    let Some(actor) = &setup.near else {
        return Ok(None);
    };
    let map = match &setup.spawn {
        Some(spawn) => Place::parse(spawn)?.map,
        None => now()?,
    };
    warp::spot(romfs, &map, actor, setup.side.unwrap_or_default())
        .map(Some)
        .map_err(|e| {
            let placed = warp::placements_in(romfs, &map).unwrap_or_default();
            let near = nearest::offer(actor, placed.iter().map(|p| p.name.as_str()));
            NoSpot(format!("{e}{near}")).into()
        })
}

/// A `near` its map gives no spot beside, with the names nearest it.
#[derive(Debug)]
pub struct NoSpot(pub String);

impl fmt::Display for NoSpot {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for NoSpot {}

/// Fails unless `spawn` is a place Link can be sent: by `dev teleport`'s
/// list when `teleport`, else by a new game's.
fn arrives(romfs: &Romfs, spawn: &str, teleport: bool) -> Result<()> {
    let place = Place::parse(spawn)?;
    match teleport {
        true => super::known(&place, &super::places(romfs)?),
        false => crate::spawn::check(romfs, spawn),
    }
}

/// What applying a test setup did.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Applied {
    pub done: Vec<String>,
    /// Goals that held before Apply, which prove nothing.
    #[serde(rename = "held")]
    pub met_before: Vec<String>,
}

impl fmt::Display for Applied {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let met = (self.met_before.iter()).map(|g| format!("{g} held before Apply"));
        let lines: Vec<String> = self.done.iter().cloned().chain(met).collect();
        f.write_str(&lines.join("\n"))
    }
}

/// A GameData value as the dev panel's Set shows it.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename = "DevValue")]
pub struct Value {
    pub info: Info,
    /// The game is up and its memory could be read.
    pub game: bool,
    /// What it holds now, as the Live tab shows it. `None` without the
    /// game, or for a value it doesn't keep.
    pub live: Option<String>,
    /// What a BoolExp works out, as infix: the game keeps no value for it,
    /// so it's set through the values it reads.
    pub expr: Option<String>,
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let Info {
            kind,
            choices,
            default,
            ..
        } = &self.info;
        let mut lines = vec![format!("a {kind}")];
        if !choices.is_empty() {
            lines.push(format!("takes one of: {}", choices.join(", ")));
        }
        lines.extend(default.iter().map(|d| format!("default: {d}")));
        lines.push(match (&self.live, self.game) {
            (Some(live), _) => format!("holds: {live}"),
            (None, false) => "no game to read".into(),
            (None, true) => "the game keeps no value".into(),
        });
        lines.extend(self.expr.iter().map(|e| format!("works out: {e}")));
        f.write_str(&lines.join("\n"))
    }
}

/// What `name` is and what it holds in `game`, read from memory without
/// the hook. A read that fails fails it: only a value the game says it
/// doesn't hold is none.
pub fn value(gd: &GameData, name: &str, game: Option<&Game>) -> Result<Value> {
    valued(gd, name, game, true)
}

/// [`value`] as the app's dev panel shows it: what the value is, whatever
/// became of the read, which shows as none when it failed.
pub fn value_shown(gd: &GameData, name: &str, game: Option<&Game>) -> Result<Value> {
    valued(gd, name, game, false)
}

/// What a `read` of a value gives: none for a value the game doesn't hold
/// ([`live::Unheld`]); any other failure fails it when `strict`, else is
/// none too.
fn held(read: Option<Result<String>>, strict: bool) -> Result<Option<String>> {
    match read.transpose() {
        Err(e) if e.is::<live::Unheld>() || !strict => Ok(None),
        read => read,
    }
}

fn valued(gd: &GameData, name: &str, game: Option<&Game>, strict: bool) -> Result<Value> {
    let info = gd.info(name)?;
    let hash = live::hash(name)?;
    let live = held(game.map(|g| g.get(gd, hash)), strict)?;
    Ok(Value {
        info,
        game: game.is_some(),
        live,
        expr: gd.expr_of(hash)?,
    })
}

/// One of a test setup's goals, read from the game.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Goal {
    pub name: String,
    pub want: String,
    /// The value it holds, as the Live tab shows it.
    pub now: Option<String>,
    pub met: bool,
    /// Why it couldn't be read. The other goals still are.
    pub error: Option<String>,
}

impl Goal {
    pub(crate) fn check(line: &str, read: impl FnOnce(u32) -> Result<String>) -> Self {
        let parsed = name_value(line);
        let (name, want) = parsed.as_ref().map_or((line.trim(), ""), |p| *p);
        let now = parsed.and_then(|(name, _)| read(live::hash(name)?));
        Goal {
            name: name.into(),
            want: want.into(),
            met: now.as_deref().is_ok_and(|now| now == want),
            error: now.as_ref().err().map(|e| format!("{e:#}")),
            now: now.ok(),
        }
    }
}

/// A `NAME=VALUE` line, as `defaults` and `goals` write them.
fn name_value(line: &str) -> Result<(&str, &str)> {
    let (name, value) =
        (line.split_once('=')).with_context(|| format!("{line} isn't NAME=VALUE"))?;
    Ok((name.trim(), value.trim()))
}

#[cfg(test)]
mod tests {
    use anyhow::anyhow;

    use super::*;
    use crate::config::TestSetup;
    use crate::known::{flag, flow, item, map};

    #[test]
    fn a_value_the_game_doesnt_hold_is_none_and_another_failure_fails_but_in_the_app() {
        let unheld = || Some(Err(live::Unheld(0xdead).into()));
        let lost = || Some(Err(anyhow!("FakeConnection lost")));
        assert_eq!(held(unheld(), true).unwrap(), None);
        assert!(held(lost(), true).is_err());
        assert_eq!(held(lost(), false).unwrap(), None, "the app shows none");
        assert_eq!(held(Some(Ok("3".into())), true).unwrap(), Some("3".into()));
        assert_eq!(held(None, true).unwrap(), None, "no game");
    }

    #[test]
    fn an_apply_says_what_it_did_then_the_goals_met_before() {
        let applied = Applied {
            done: vec![
                "gave Obj_FakeItem".into(),
                "sent to FakeHill_Child/A".into(),
            ],
            met_before: vec!["FakeFlag".into()],
        };
        assert_eq!(
            applied.to_string(),
            "gave Obj_FakeItem\nsent to FakeHill_Child/A\nFakeFlag held before Apply"
        );
        let json = serde_json::to_value(&applied).unwrap();
        assert_eq!(json["held"][0], "FakeFlag", "the app reads it as before");
    }

    #[test]
    fn a_value_says_its_kind_choices_default_and_what_it_holds() {
        let info = Info {
            kind: "Bool".into(),
            input: crate::value::Input::Choice,
            choices: vec!["true".into(), "false".into()],
            default: Some("false".into()),
        };
        let value = |game, live: Option<&str>, expr: Option<&str>| {
            Value {
                info: info.clone(),
                game,
                live: live.map(String::from),
                expr: expr.map(String::from),
            }
            .to_string()
        };
        assert_eq!(
            value(true, Some("true"), None),
            "a Bool\ntakes one of: true, false\ndefault: false\nholds: true"
        );
        assert!(value(false, None, None).ends_with("\nno game to read"));
        assert!(
            value(true, None, Some("a && b"))
                .ends_with("\nthe game keeps no value\nworks out: a && b")
        );
    }

    #[test]
    fn a_goal_holds_when_the_game_shows_its_value() {
        needs_names!();
        let shows = |text: &'static str| move |_| Ok(text.to_string());
        let met = Goal::check(&format!(" IsGet.{} = true", item::HOOKSHOT), shows("true"));
        assert_eq!(met.name, flag::IS_GET_ITEM_HOOKSHOT);
        assert_eq!(met.want, "true");
        assert!(met.met && met.error.is_none());
        assert!(!Goal::check("Step=Step05", shows("Step03")).met);
        let missing = Goal::check("Nope=1", |_| Err(anyhow!("no entry")));
        assert_eq!(
            (missing.now, missing.error),
            (None, Some("no entry".into()))
        );
        let bad = Goal::check("Nope", shows("true"));
        assert!(!bad.met && bad.error.unwrap().contains("NAME=VALUE"));
    }

    #[test]
    fn a_key_given_in_its_dungeon_is_counted_there() {
        needs_names!();
        let (boss, small) = (keys::BOSS.get(), keys::SMALL.get());
        let ganon = flag::INSIDE_GANON_CASTLE.get();
        assert_eq!(
            key_counter(ganon, boss),
            Some(KeyCounter::Boss(keys::boss_flag(flag::INSIDE_GANON_CASTLE)))
        );
        assert_eq!(
            key_counter(ganon, small),
            Some(KeyCounter::Small(keys::small_flag(
                flag::INSIDE_GANON_CASTLE
            )))
        );
        // Bottom of the Well has no boss door, the field no counter, and
        // anything else isn't a key.
        assert_eq!(key_counter(flow::BOTTOM_OF_THE_WELL.get(), boss), None);
        assert_eq!(key_counter("FakeField_Adult", small), None);
        assert_eq!(key_counter(ganon, item::HOOKSHOT.get()), None);
    }

    fn gd() -> Option<GameData> {
        let romfs = crate::game::dev_dump()?;
        Some(GameData::load(&romfs).unwrap())
    }

    fn game(actor: &str, equip: bool) -> Grant {
        Grant::Game(actor.into(), equip)
    }

    #[test]
    fn giving_one_is_the_games_grant_and_giving_more_tops_up_the_stock() {
        let Some(gd) = gd() else { return };
        let stock = inventory::stock(&gd, item::BOOMERANG).unwrap().unwrap();
        assert_eq!(
            plan_give(&gd, item::BOOMERANG, 1).unwrap(),
            [game(item::BOOMERANG, false)]
        );
        assert_eq!(
            plan_give(&gd, item::BOOMERANG, 5).unwrap(),
            [game(item::BOOMERANG, false), Grant::Stock(stock, 5)]
        );
        assert!(plan_give(&gd, item::BOOMERANG, 0).is_err());
    }

    #[test]
    fn a_song_is_granted_rather_than_refused() {
        let Some(gd) = gd() else { return };
        assert_eq!(
            plan_give(&gd, item::MELODY_SUN_SONG, 1).unwrap(),
            [game(item::MELODY_SUN_SONG, false)]
        );
        let err = plan_give(&gd, item::MELODY_SUN_SONG, 2).unwrap_err();
        assert!(err.to_string().contains("no count"), "{err}");
        let err = plan_give(&gd, "Item_A", 1).unwrap_err();
        assert!(err.to_string().contains("isn't an item"), "{err}");
    }

    #[test]
    fn a_start_word_gives_the_item_it_stands_for_and_a_line_its_next_level() {
        let gd = inventory::givable(GameData::default(), &[]);
        let (_, bombs) = starting::WORDS.iter().find(|(w, _)| *w == "bombs").unwrap();
        let given = gift(&gd, "bombs", 1).unwrap();
        assert!(!given.level && !given.grants.is_empty(), "{given:?}");
        assert_eq!(given.grants, grants(starting::chest_item(bombs).get()));
        let line = &crate::progressive::NAMED[0];
        for name in [line.word(), line.id()] {
            let given = gift(&gd, &name, 1).unwrap();
            assert_eq!((given.grants, given.level), (grants(line.top()), true));
        }
    }

    #[test]
    fn a_listed_word_no_give_grants_says_what_to_pass_and_is_never_its_own_closest() {
        let gd = inventory::givable(GameData::default(), &[]);
        let listed = crate::find::listed(&gd);
        for word in ["rupees", "heart-containers", "none", "arsenal"] {
            assert!(listed.iter().any(|l| l == word), "find lists {word}");
            let err = gift(&gd, word, 1).unwrap_err();
            let ungiven = err.downcast_ref::<Ungiven>().unwrap();
            assert!(
                ungiven.instead.is_some() && ungiven.closest.is_empty(),
                "{err}"
            );
            assert!(!err.to_string().contains("isn't an item"), "{err}");
        }
        let err = plan_give(&gd, "bomb-bag", 1).unwrap_err();
        let ungiven = err.downcast_ref::<Ungiven>().unwrap();
        assert!(!ungiven.closest.contains(&"bomb-bag".to_owned()), "{err}");
        assert!(!ungiven.closest.is_empty(), "{err}");
    }

    #[test]
    fn gear_is_equipped_and_a_companion_comes_with_its_item() {
        let Some(gd) = gd() else { return };
        assert_eq!(
            plan_give(&gd, item::SWORD_KOKIRI, 1).unwrap(),
            [game(item::SWORD_KOKIRI, true)]
        );
        assert_eq!(
            plan_give(&gd, item::RANGE_SLING_SHOT, 1).unwrap(),
            [
                game(item::RANGE_SLING_SHOT, false),
                game(item::BULLET_BAG_SMALL, false)
            ]
        );
    }

    fn full() -> TestSetup {
        TestSetup {
            spawn: Some(format!("{}/Outside", map::GERUDO_FORTRESS_ADULT)),
            give: vec![item::TOKEN_GERUDO.to_string()],
            defaults: vec!["A=1".into(), "B=true".into()],
            progress: vec![
                format!("{}=Step02", flow::SAGE_OF_SPIRIT),
                format!("{}=Step02", flow::GOTO_HYRULE_CASTLE),
            ],
            hour: Some(21),
            near: Some("Npc_G".into()),
            ..Default::default()
        }
    }

    const SPOT: [f32; 3] = [1.0, 2.0, 3.0];

    /// A `give` for [`plan`] that takes every item and grants nothing.
    fn any(_: &str) -> Result<Gift> {
        Ok(Gift::default())
    }

    #[test]
    fn apply_runs_values_items_steps_the_hour_then_the_teleport() {
        let jobs = plan(&full(), Some(SPOT), |_, _| Ok(()), any).unwrap();
        let kinds: Vec<_> = jobs
            .iter()
            .map(|j| match j {
                Job::Set { .. } => "set",
                Job::Give(..) => "give",
                Job::Step(..) => "step",
                Job::Hour(_) => "hour",
                Job::Go { .. } => "go",
                Job::Near(..) => "near",
            })
            .collect();
        assert_eq!(
            kinds,
            ["set", "set", "give", "step", "step", "hour", "go", "near"]
        );
        assert_eq!(
            jobs[3..5],
            [
                Job::Step(flow::SAGE_OF_SPIRIT.to_string(), "Step02".into()),
                Job::Step(flow::GOTO_HYRULE_CASTLE.to_string(), "Step02".into())
            ]
        );
        assert_eq!(jobs[7], Job::Near("Npc_G".into(), SPOT));
        assert!(
            plan(&TestSetup::default(), None, |_, _| Ok(()), any)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn a_childhood_line_is_the_teleports_age_and_its_arrival_rides_along() {
        let childhood = |v: &str| format!("{}={v}", flag::SEQUENCE_IS_CHILDHOOD);
        let go = |setup: &TestSetup| {
            let jobs = plan(setup, None, |_, _| Ok(()), any).unwrap();
            let sets = (jobs.iter())
                .filter(|j| matches!(j, Job::Set { .. }))
                .count();
            let go = jobs.into_iter().find_map(|j| match j {
                Job::Go { child, arrive, .. } => Some((child, arrive)),
                _ => None,
            });
            (sets, go)
        };
        let adult = TestSetup {
            defaults: vec![childhood("false"), "A=1".into()],
            arrive: Some("FakeArrive".into()),
            near: None,
            ..full()
        };
        assert_eq!(
            go(&adult),
            (1, Some((Some(false), Some("FakeArrive".into()))))
        );
        // With no teleport to turn him, the flag is written as it stands.
        let stay = TestSetup {
            spawn: None,
            ..adult.clone()
        };
        assert_eq!(go(&stay), (2, None));
        let bad = TestSetup {
            defaults: vec![childhood("adult")],
            ..adult
        };
        let err = plan(&bad, None, |_, _| Ok(()), any).unwrap_err();
        assert!(err.to_string().contains("true or false"), "{err:#}");
    }

    #[test]
    fn every_bad_line_is_refused_at_once() {
        let setup = TestSetup {
            defaults: vec!["no equals".into()],
            hour: Some(24),
            ..full()
        };
        let err = plan(&setup, None, |_, _| Ok(()), any).unwrap_err();
        let lines: Vec<_> = err.to_string().lines().map(str::to_owned).collect();
        assert_eq!(lines.len(), 3, "{lines:?}");
        assert!(lines[0].contains("NAME=VALUE") && lines[1].contains("0 to 23"));
        assert!(lines[2].contains("no spot beside Npc_G"), "{lines:?}");
    }

    #[test]
    fn a_bad_line_refuses_the_setup_before_anything_runs() {
        needs_names!();
        let bad = |setup: TestSetup| {
            let err = plan(&setup, Some(SPOT), |_, _| Ok(()), any).unwrap_err();
            err.to_string()
        };
        let progress = |line: &str| TestSetup {
            progress: vec![line.into()],
            ..full()
        };
        assert!(bad(progress(flow::SAGE_OF_SPIRIT)).contains("CHALLENGE=STEP"));
        let unknown = plan(
            &full(),
            Some(SPOT),
            |c, _| {
                ensure!(c != flow::GOTO_HYRULE_CASTLE, "no such quest");
                Ok(())
            },
            any,
        );
        let err = format!("{:#}", unknown.unwrap_err());
        assert!(
            err.contains(&format!("{}=Step02", flow::GOTO_HYRULE_CASTLE))
                && err.contains("no such quest"),
            "{err}"
        );
        let late = TestSetup {
            defaults: vec!["no equals".into()],
            ..full()
        };
        assert!(bad(late).contains("NAME=VALUE"));
        let hour = TestSetup {
            hour: Some(24),
            ..full()
        };
        assert!(bad(hour).contains("0 to 23"));
        let lost = (plan(&full(), None, |_, _| Ok(()), any))
            .unwrap_err()
            .to_string();
        assert!(lost.contains("no spot beside Npc_G"), "{lost}");
        let ungiven = plan(
            &full(),
            Some(SPOT),
            |_, _| Ok(()),
            |actor| {
                ensure!(actor != item::TOKEN_GERUDO, "{actor} isn't an item");
                Ok(Gift::default())
            },
        );
        let err = ungiven.unwrap_err().to_string();
        assert!(err.contains("isn't an item"), "{err}");
    }

    #[test]
    fn only_a_near_the_map_doesnt_place_is_no_spot_and_a_lost_read_stays_itself() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let looked = |spawn: Option<String>| TestSetup {
            spawn,
            near: Some("FakeSignpost".into()),
            ..Default::default()
        };
        let spawn = Some(format!("{}/Outside", map::GERUDO_FORTRESS_ADULT));
        let unplaced = near(&romfs, &looked(spawn), || unreachable!()).unwrap_err();
        assert!(unplaced.downcast_ref::<NoSpot>().is_some(), "{unplaced:#}");
        let lost = || Err(anyhow!("FakeConnection lost"));
        let lost = near(&romfs, &looked(None), lost).unwrap_err();
        assert!(lost.downcast_ref::<NoSpot>().is_none(), "{lost:#}");
    }

    #[test]
    fn a_setup_is_checked_by_the_spawn_and_near_it_is_given() {
        let gd = GameData::default().with_bool("FakeFlag_Done");
        let setup = TestSetup {
            spawn: Some("FakeHill_Child/FakeSpot".into()),
            near: Some("FakeSign".into()),
            defaults: vec!["FakeFlag_Done=true".into()],
            goals: vec!["FakeFlag_Done=true".into()],
            hour: Some(21),
            ..Default::default()
        };
        let spawned = |spawn: &str| {
            ensure!(spawn == "FakeHill_Child/FakeSpot", "{spawn} isn't a spot");
            Ok(())
        };
        let beside = |looked: &TestSetup| Ok(looked.near.as_ref().map(|_| SPOT));
        assert!(refused(&gd, &setup, spawned, beside).is_empty());
        let bad = TestSetup {
            spawn: Some("FakeHill_Child/FakeNowhere".into()),
            defaults: vec!["FakeFlag_Done=7".into(), "FakeFlag_Gone=true".into()],
            hour: Some(24),
            ..setup
        };
        let unlooked = |looked: &TestSetup| {
            assert!(
                looked.near.is_none(),
                "no spot beside a spawn that isn't one"
            );
            Ok(None)
        };
        let lines = lines(&refused(&gd, &bad, spawned, unlooked));
        assert_eq!(lines.len(), 4, "{lines:?}");
        assert!(lines[0].contains("FakeNowhere isn't a spot"), "{lines:?}");
    }
}
