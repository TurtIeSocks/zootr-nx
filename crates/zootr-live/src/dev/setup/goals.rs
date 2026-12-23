//! A test setup's goal lines, as the game holds them: a compare on one
//! value, or a goal (`zootr_logic::goals`).

use anyhow::{Context, Result, anyhow, ensure};
use serde::Serialize;

use crate::live;
use zootr_game::gamedata::GameData;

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
    /// Each of `lines` as the game holds it, as [`Goal::check`] reads one.
    /// Fails once a read says the game is gone or out of time: a goal it
    /// didn't answer for is neither met nor unmet.
    pub(super) fn all(
        lines: &[String],
        gd: &GameData,
        read: impl Fn(u32) -> Result<String>,
    ) -> Result<Vec<Self>> {
        let mut goals = Vec::new();
        for line in lines {
            let mut lost = None;
            let goal = Self::check(line, gd, |hash| {
                read(hash).map_err(|e| {
                    let said = anyhow!("{e:#}");
                    if live::is_final(&e) {
                        lost = Some(e);
                    }
                    said
                })
            });
            if let Some(e) = lost {
                return Err(e.context(format!("reading the goal {}", goal.name)));
            }
            goals.push(goal);
        }
        Ok(goals)
    }

    /// `text`, a [`GoalLine`], as the game holds it, each value read with
    /// `read(hash)`.
    pub(crate) fn check(
        text: &str,
        gd: &GameData,
        read: impl FnMut(u32) -> Result<String>,
    ) -> Self {
        let failed = |e: anyhow::Error| Goal {
            name: text.trim().into(),
            want: String::new(),
            now: None,
            met: false,
            error: Some(format!("{e:#}")),
        };
        match goal_line(text) {
            Err(e) => failed(e),
            Ok(GoalLine::Raw(name, cmp, want)) => {
                let now = live::hash(name).and_then(read);
                let shown = |e: anyhow::Error| format!("{e:#}");
                let met = (now.as_ref().map_err(|e| format!("{e:#}")))
                    .and_then(|now| cmp.holds(gd, name, now, want).map_err(shown));
                Goal {
                    name: name.into(),
                    want: format!("{}{want}", cmp.prefix()),
                    met: met == Ok(true),
                    error: met.err(),
                    now: now.ok(),
                }
            }
            Ok(GoalLine::Goal(goal)) => {
                let progress = goal.eval(gd, read);
                let shown = (progress.parts.iter()).map(|m| match (&m.now, &m.want) {
                    (Some(now), Some(want)) => format!("{}: {now}/{want}", m.label),
                    _ => format!("{}: {}", m.label, if m.met { "met" } else { "unmet" }),
                });
                let errors = progress.parts.iter().filter_map(|m| m.error.as_deref());
                let errors: Vec<&str> = errors.collect();
                Goal {
                    name: goal.text().into(),
                    want: String::new(),
                    now: Some(shown.collect::<Vec<_>>().join(", ")),
                    met: progress.met,
                    error: (!errors.is_empty()).then(|| errors.join("; ")),
                }
            }
        }
    }
}

/// A goal line: a compare on one value the game holds, `NAME=VALUE` or
/// `>`, `<`, `>=`, `<=` (on an Int, or an Enum's order), or else a goal
/// (`3 of medallions`, `zootr_logic::goals`).
#[derive(Debug)]
pub enum GoalLine<'a> {
    Raw(&'a str, Cmp, &'a str),
    Goal(zootr_logic::goals::Goal),
}

/// How a raw [`GoalLine`] compares the value it reads with its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmp {
    Is,
    Above,
    Below,
    AtLeast,
    AtMost,
}

impl Cmp {
    /// What the line writes before its value, none for `=`.
    fn prefix(self) -> &'static str {
        match self {
            Cmp::Is => "",
            Cmp::Above => "> ",
            Cmp::Below => "< ",
            Cmp::AtLeast => ">= ",
            Cmp::AtMost => "<= ",
        }
    }

    /// Whether `now`, value `name`'s, compares so with `want`: an Int by
    /// number, an Enum by its values' order.
    fn holds(self, gd: &GameData, name: &str, now: &str, want: &str) -> Result<bool> {
        if self == Cmp::Is {
            return Ok(now == want);
        }
        let order = rank(gd, name, now)?.cmp(&rank(gd, name, want)?);
        Ok(match self {
            Cmp::Above => order.is_gt(),
            Cmp::Below => order.is_lt(),
            Cmp::AtLeast => order.is_ge(),
            Cmp::AtMost | Cmp::Is => order.is_le(),
        })
    }
}

/// Where `v` stands among value `name`'s: an Int's number, an Enum value's
/// place in its order.
fn rank(gd: &GameData, name: &str, v: &str) -> Result<i64> {
    let at = || gd.enum_values(name)?.iter().position(|e| e == v);
    v.parse()
        .ok()
        .or_else(|| at().map(|i| i as i64))
        .with_context(|| format!("`{v}` isn't a number nor one of {name}'s values"))
}

impl GoalLine<'_> {
    /// Why the game's data `gd` can't read the line, if it can't.
    pub(super) fn check(&self, gd: &GameData) -> Result<()> {
        match self {
            GoalLine::Raw(name, Cmp::Is, value) => gd.info(name)?.check(name, value),
            GoalLine::Raw(name, _, value) => {
                gd.info(name)?;
                rank(gd, name, value).map(drop)
            }
            GoalLine::Goal(goal) => goal.program(gd).map(drop),
        }
    }
}

/// `text` as a [`GoalLine`].
pub fn goal_line(text: &str) -> Result<GoalLine<'_>> {
    let Some(at) = text.find(['=', '<', '>']) else {
        return Ok(GoalLine::Goal(zootr_logic::goals::Goal::parse(text)?));
    };
    let (name, rest) = text.split_at(at);
    let (cmp, value) = match (&rest[..1], rest[1..].strip_prefix('=')) {
        (">", Some(v)) => (Cmp::AtLeast, v),
        ("<", Some(v)) => (Cmp::AtMost, v),
        (">", None) => (Cmp::Above, &rest[1..]),
        ("<", None) => (Cmp::Below, &rest[1..]),
        _ => (Cmp::Is, &rest[1..]),
    };
    let name = name.trim();
    ensure!(!name.is_empty(), "`{text}` names no value");
    Ok(GoalLine::Raw(name, cmp, value.trim()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_game::known::{flag, item};

    #[test]
    fn a_goal_holds_when_the_game_shows_its_value() {
        needs_names!();
        let shows = |text: &'static str| move |_| Ok(text.to_string());
        let gd = GameData::default();
        let met = Goal::check(
            &format!(" IsGet.{} = true", item::HOOKSHOT),
            &gd,
            shows("true"),
        );
        assert_eq!(met.name, flag::IS_GET_ITEM_HOOKSHOT);
        assert_eq!(met.want, "true");
        assert!(met.met && met.error.is_none());
        assert!(!Goal::check("Step=Step05", &gd, shows("Step03")).met);
        let missing = Goal::check("Nope=1", &gd, |_| Err(anyhow!("no entry")));
        assert_eq!(
            (missing.now, missing.error),
            (None, Some("no entry".into()))
        );
        let bad = Goal::check("Nope", &gd, shows("true"));
        assert!(!bad.met && bad.error.unwrap().contains("`Nope` isn't a goal word"));
    }

    #[test]
    fn goals_a_gone_game_cant_answer_fail_and_another_failure_is_its_goals_own() {
        let lines = ["FakeCount>=3".to_owned(), "FakeOther=1".to_owned()];
        let gd = GameData::default();
        let gone = |_| Err(anyhow::Error::from(live::OutOfTime).context("a fake read"));
        let e = Goal::all(&lines, &gd, gone).unwrap_err();
        assert!(live::is_final(&e), "{e:#}");
        assert!(format!("{e:#}").contains("FakeCount"), "{e:#}");
        let other = live::hash("FakeOther").unwrap();
        let read = |hash| match hash == other {
            true => Err(anyhow!("no entry")),
            false => Ok("3".to_owned()),
        };
        let goals = Goal::all(&lines, &gd, read).unwrap();
        assert!(goals[0].met);
        assert_eq!(goals[1].error.as_deref(), Some("no entry"));
    }

    #[test]
    fn a_raw_line_compares_an_int_by_number() {
        let shows = |text: &'static str| move |_| Ok(text.to_string());
        let gd = GameData::default();
        assert!(Goal::check("FakeCount>=3", &gd, shows("3")).met);
        assert!(!Goal::check("FakeCount>3", &gd, shows("3")).met);
        assert!(Goal::check("FakeCount<= 10", &gd, shows("9")).met);
        assert!(Goal::check("FakeCount < 10", &gd, shows("9")).met);
        assert_eq!(Goal::check("FakeCount>=3", &gd, shows("3")).want, ">= 3");
        let odd = Goal::check("FakeCount>3", &gd, shows("many"));
        assert!(!odd.met && odd.error.unwrap().contains("`many` isn't a number"));
    }

    #[test]
    fn a_raw_line_compares_an_enum_by_its_values_order() {
        needs_names!();
        let shows = |text: &'static str| move |_| Ok(text.to_string());
        let gd = GameData::default().with_enum("FakeStep", &["Step00", "Step01", "Step02"]);
        assert!(Goal::check("FakeStep>Step00", &gd, shows("Step02")).met);
        assert!(!Goal::check("FakeStep>Step02", &gd, shows("Step01")).met);
        let check = |line| goal_line(line).unwrap().check(&gd);
        assert!(check("FakeStep>Step00").is_ok());
        let odd = check("FakeStep>Step09").unwrap_err().to_string();
        assert!(odd.contains("`Step09` isn't a number"), "{odd}");
    }

    #[test]
    fn a_goal_line_reads_each_part() {
        let gd = GameData::default();
        let goal = Goal::check(
            "beat:gohma and 1 of (beat:morpha, beat:twinrova)",
            &gd,
            |_| Ok("1".into()),
        );
        assert_eq!(
            goal.name,
            "beat:gohma and 1 of (beat:morpha, beat:twinrova)"
        );
        assert!(!goal.met, "no game data reads a boss");
        assert!(goal.error.unwrap().contains("beat:gohma"));
        assert!(matches!(
            goal_line("3 of medallions").unwrap(),
            GoalLine::Goal(_)
        ));
        assert!(matches!(
            goal_line("A>=B").unwrap(),
            GoalLine::Raw("A", Cmp::AtLeast, "B")
        ));
        assert!(goal_line("=1").is_err());
    }
}
