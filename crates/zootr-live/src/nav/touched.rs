//! `use` in one call: a pickup is collected, anything else used, and what
//! it opened is closed before the flags are read, as they move only then.

use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::Result;
use ounce_romfs::Romfs;
use serde::Serialize;

use super::act::{self, Touch, Used};
use super::{door, drive, here, sink};
use crate::dev::Dev;
use crate::dev::checked::Checked;
use crate::dev::collect::{self, Collected, Dismissed};
use crate::dev::evidence::{self, Watch, Which};
use crate::live::Memory;
use crate::play::Input;
use crate::target::Target;
use zootr_derive::nav::kinds::{self, Act};
use zootr_game::gamedata::GameData;

/// How long a use may take: the walk to it, then closing what it opened.
pub const BUDGET: Duration = drive::BUDGET.saturating_add(collect::CLOSE);

/// What a use did, in the words a player says it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    Opened,
    Talked,
    Entered,
    Took,
    Broke,
}

said!(Outcome {
    Opened => "opened",
    Talked => "talked",
    Entered => "entered",
    Took => "took",
    Broke => "broke",
});

/// The way a use took, with that way's own report.
#[derive(Debug, Serialize)]
#[serde(tag = "way", content = "report", rename_all = "snake_case")]
pub enum Way {
    Use(Used),
    Collect(Collected),
}

impl Way {
    fn word(&self) -> &'static str {
        match self {
            Way::Use(_) => "use",
            Way::Collect(_) => "collect",
        }
    }
}

/// What a use came to: the way taken, its word (none when nothing came of
/// it), what closing took, and the flags and values that moved.
#[derive(Debug, Serialize)]
pub struct Touched {
    pub name: String,
    /// Its placement's, `None` for a drop no placement made.
    pub hash: Option<u64>,
    #[serde(flatten)]
    pub way: Way,
    pub outcome: Option<Outcome>,
    /// The presses that closed what the use opened, when it opened one.
    /// Not quiet: the event was still playing when the close gave up, or
    /// a map was loading.
    pub closed: Option<Dismissed>,
    /// Whether a map was loading once the use and its close were done:
    /// what the use started took Link elsewhere.
    pub loading: bool,
    pub flags: Vec<String>,
    pub changed: Vec<String>,
}

impl fmt::Display for Touched {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let word = self.outcome.map_or("nothing".into(), |o| o.to_string());
        let open = match &self.closed {
            _ if self.loading => " (a map loading)",
            Some(closed) if !closed.quiet => " (an event left playing)",
            _ => "",
        };
        let name = evidence::called(&self.name, self.hash);
        write!(f, "{name}: {word}{open}, by {}", self.way.word())?;
        match &self.way {
            Way::Use(used) => write!(f, "\n{used}")?,
            Way::Collect(collected) => write!(f, "\n{collected}")?,
        }
        if let Some(closed) = &self.closed {
            write!(f, "\nclosed: {closed}")?;
        }
        if let Way::Collect(_) = self.way {
            // A collect's report lists the flags itself.
            return Ok(());
        }
        for line in &self.flags {
            write!(f, "\nflag {line}")?;
        }
        for line in &self.changed {
            write!(f, "\nchanged {line}")?;
        }
        Ok(())
    }
}

/// The word for a use of `name` that came to `touch`, Link having got
/// close enough to act (`reached`) or not, from what was seen after:
/// whether a flag moved, and whether its live actor went. Only what the
/// use itself came to earns a word, whatever moved elsewhere.
fn outcome(name: &str, touch: Touch, reached: bool, flags: bool, gone: bool) -> Option<Outcome> {
    let said = |seen: bool, word| seen.then_some(word);
    match kinds::kind_of(name)?.act? {
        Act::Through { .. } => said(touch == Touch::Entered, Outcome::Entered),
        Act::Break { .. } => said(reached && gone, Outcome::Broke),
        Act::Face { .. } if kinds::is_chest(name) || kinds::is_lock(name) => said(
            (touch == Touch::Event && flags) || (reached && gone),
            Outcome::Opened,
        ),
        Act::Face { .. } if kinds::is_pedestal(name) => said(touch == Touch::Event, Outcome::Took),
        Act::Face { .. } => said(touch == Touch::Event, Outcome::Talked),
        // A pickup goes the collect way, but under water.
        Act::Over => said(reached && gone, Outcome::Took),
    }
}

/// Whether the use came to its placement's end: its live actor went, or
/// its own check went from unmarked to marked by it. A silver boulder
/// lifted and thrown marked its key, yet with no live actor of it gone
/// the use said nothing (2026-12-07).
fn ended(gone: bool, was: Option<Checked>, now: Option<Checked>) -> bool {
    gone || (was == Some(Checked::Is(false)) && now == Some(Checked::Is(true)))
}

/// Whether a collect took its pickup, which is `gone`. A placed one only
/// goes when taken. One lying `loose` also goes by itself in a while, so
/// it was taken only if a get opened or something `moved`.
fn took(gone: bool, loose: bool, got: bool, moved: bool) -> bool {
    gone && (!loose || got || moved)
}

/// `use` `target`: a pickup is collected, anything else walked to and used,
/// saving a frame as `shot` when given: a pickup's while its get plays,
/// else once it is taken. While what it opened is open, `opened` has its
/// turn (to save its frame; a chest's once its get window is up), then it
/// is closed and the flags are read.
pub fn touched<M: Memory, I: Input>(
    dev: &Dev<M>,
    gd: &GameData,
    input: &mut I,
    files: (&Romfs, &Path),
    target: &Target,
    shot: Option<PathBuf>,
    opened: impl FnMut(&mut I) -> Result<()>,
) -> Result<Touched> {
    touched_in(dev, gd, input, files, target, shot, false, opened)
}

/// [`touched`], with Link `under` water or not. Under water, even a pickup
/// is used the way [`sink::touch_under`] takes a thing down there, its
/// picture saved as `shot` (else as [`act::frame`] names it).
#[allow(clippy::too_many_arguments)]
pub fn touched_in<M: Memory, I: Input>(
    dev: &Dev<M>,
    gd: &GameData,
    input: &mut I,
    (romfs, game): (&Romfs, &Path),
    target: &Target,
    shot: Option<PathBuf>,
    under: bool,
    mut opened: impl FnMut(&mut I) -> Result<()>,
) -> Result<Touched> {
    let picked = target.picked(dev, romfs)?;
    let which = picked.which().ok_or_else(|| target.refused_point())?;
    let live = which.live(dev)?;
    if !under && live.as_ref().is_some_and(|a| kinds::is_pickup(&a.name)) {
        return collected(dev, gd, input, &which, shot, opened);
    }
    let level = here::level(dev, romfs, game)?;
    let placement = &picked.placement(&level)?;
    let name = placement.name.clone();
    // Gone or not loaded: collect says which.
    if !under && kinds::is_pickup(&name) {
        return collected(dev, gd, input, &which, shot, opened);
    }
    let shown = dev.shown()?;
    let window = match kinds::kind_of(&name).and_then(|k| k.act) {
        _ if kinds::is_chest(&name) => Some(collect::WINDOW),
        // What it held is taken by the same use.
        Some(Act::Break { .. } | Act::Over) => Some(collect::GET),
        _ => None,
    };
    let window = window.map(|wait| (shown.as_str(), wait));
    // Its own check, where the seed gives it one: unread is unknown.
    let hash = which.hash();
    let own = || Some(dev.checks(romfs, gd, &[hash?]).ok()?.remove(0));
    let was = own();
    let from = dev.link()?;
    let mut watch = Watch::start(dev, gd)?;
    let mut used = match under {
        false => act::used_in(dev, input, &level, placement, shot)?,
        true => {
            let shot = shot.map_or_else(|| act::frame(&which), Ok)?;
            let mut drive = drive::Drive::new(dev, input);
            sink::touch_under(&mut drive, gd, &level.graph(), placement, shot)?
        }
    };
    // An entry to another map is never closed: what follows it is play
    // beyond it. A room's own scene is, as anything the use started.
    let closed = match used.result {
        Touch::Entered if dev.state()?.map != level.map => None,
        _ => collect::close(dev, input, &mut opened, window)?,
    };
    // A room's scene can start with Link still in the doorway, and take him
    // in as it plays.
    let through = kinds::kind_of(&name).and_then(|k| k.act);
    if matches!(through, Some(Act::Through { .. }))
        && used.result == Touch::Event
        && door::is_past(placement.pose.at, from, dev.link()?)
    {
        used.result = Touch::Entered;
    }
    let loading = dev.state()?.loading;
    let changes = watch.changes()?;
    let (flags, changed) = evidence::split(&changes);
    let gone = live.is_some() && which.live(dev)?.is_none();
    let gone = ended(gone, was, own());
    Ok(Touched {
        outcome: outcome(&name, used.result, used.reached, !flags.is_empty(), gone),
        name,
        hash,
        way: Way::Use(used),
        closed,
        loading,
        flags,
        changed,
    })
}

/// [`touched`]'s collect way.
fn collected<M: Memory, I: Input>(
    dev: &Dev<M>,
    gd: &GameData,
    input: &mut I,
    which: &Which,
    mut shot: Option<PathBuf>,
    mut opened: impl FnMut(&mut I) -> Result<()>,
) -> Result<Touched> {
    let mut saved = None;
    let mut save = |input: &mut I, shot: &mut Option<PathBuf>| {
        if let Some(to) = shot.take() {
            saved = input.shot(&to).is_ok().then_some(to);
        }
    };
    let (mut collected, closed) = collect::collect_with(dev, gd, input, which, |input| {
        save(input, &mut shot);
        opened(input)
    })?;
    save(input, &mut shot);
    collected.shot = saved;
    let loading = dev.state()?.loading;
    let hash = which.hash();
    let moved = !collected.flags.is_empty() || !collected.changed.is_empty();
    let took = took(collected.gone, hash.is_none(), closed.is_some(), moved);
    Ok(Touched {
        name: collected.name.clone(),
        hash,
        outcome: took.then_some(Outcome::Took),
        closed,
        loading,
        flags: collected.flags.clone(),
        changed: collected.changed.clone(),
        way: Way::Collect(collected),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::went::Went;

    #[test]
    fn a_word_needs_the_use_to_have_come_to_something() {
        use Outcome::*;
        let said = |name, touch, reached, flags, gone| outcome(name, touch, reached, flags, gone);
        let (chest, lock, kid) = ("Obj_FakeTBox", "Obj_FakeLock", "Npc_FakeKid");
        let (door, pot) = ("Obj_FakeDoor", "Obj_FakePot");
        assert_eq!(said(chest, Touch::Event, true, true, false), Some(Opened));
        assert_eq!(
            said(chest, Touch::Event, true, false, false),
            None,
            "no flag"
        );
        assert_eq!(said(lock, Touch::Nothing, true, false, true), Some(Opened));
        assert_eq!(said(kid, Touch::Event, true, false, false), Some(Talked));
        assert_eq!(
            said(door, Touch::Entered, true, false, false),
            Some(Entered)
        );
        assert_eq!(said(pot, Touch::Nothing, true, false, true), Some(Broke));
        // Never reached, or nothing came of it: no word, whatever moved.
        for name in [chest, lock, kid, door, pot, "Obj_FakeTree"] {
            assert_eq!(
                said(name, Touch::Nothing, false, true, true),
                None,
                "{name}"
            );
        }
        assert_eq!(said(chest, Touch::Nothing, true, true, false), None);
        assert_eq!(said(kid, Touch::Nothing, true, true, false), None);
        assert_eq!(said(door, Touch::Event, true, true, false), None);
        assert_eq!(said(pot, Touch::Nothing, true, true, false), None);
    }

    /// A silver boulder lifted and thrown marked its own key, yet the use
    /// said nothing (2026-12-07).
    #[test]
    fn a_rock_whose_own_check_the_use_marked_broke_though_no_actor_went() {
        let (no, yes) = (Some(Checked::Is(false)), Some(Checked::Is(true)));
        assert!(ended(false, no, yes));
        assert!(!ended(false, yes, yes), "marked before the use");
        assert!(!ended(false, None, yes), "unread before the use");
        let none = Some(Checked::NoFlag);
        assert!(!ended(false, none, none));
        assert!(ended(true, None, None));
        let rock = "Obj_FakeLiftRock_B_01";
        let said = outcome(rock, Touch::Nothing, true, false, ended(false, no, yes));
        assert_eq!(said, Some(Outcome::Broke));
    }

    /// A drop from cut grass vanishes in a few seconds.
    #[test]
    fn a_loose_drop_that_went_with_nothing_to_show_wasnt_taken() {
        assert!(took(true, false, false, false), "a placed one");
        assert!(!took(true, true, false, false), "it vanished");
        assert!(took(true, true, true, false), "its get opened");
        assert!(took(true, true, false, true), "a count moved");
        assert!(!took(false, true, true, true), "still there");
    }

    #[test]
    fn a_use_says_its_way_its_word_and_the_flags() {
        let used = Used {
            name: "Obj_FakeTBox".into(),
            hash: Some(77),
            result: Touch::Event,
            went: Went::here(),
            hurt: None,
            side: None,
            shot: None,
            reached: true,
        };
        let touched = Touched {
            name: "Obj_FakeTBox".into(),
            hash: Some(77),
            way: Way::Use(used),
            outcome: Some(Outcome::Opened),
            closed: Some(Dismissed {
                presses: 3,
                quiet: true,
                backed: false,
            }),
            loading: false,
            flags: vec!["FakeChest_Open false -> true".into()],
            changed: vec![],
        };
        let json = serde_json::to_value(&touched).unwrap();
        assert_eq!(json["way"], "use");
        assert_eq!(json["outcome"], "opened");
        assert_eq!(json["report"]["result"], "event");
        assert_eq!(json["closed"]["presses"], 3);
        assert_eq!(json["flags"][0], "FakeChest_Open false -> true");
        let text = touched.to_string();
        assert!(text.starts_with("Obj_FakeTBox 77: opened, by use\nuse Obj_FakeTBox 77: event"));
        assert!(text.contains("\nclosed: quiet after 3 presses of A"));
        assert!(text.ends_with("\nflag FakeChest_Open false -> true"));
        let nothing = Touched {
            outcome: None,
            closed: None,
            flags: vec![],
            ..touched
        };
        assert!(
            nothing
                .to_string()
                .starts_with("Obj_FakeTBox 77: nothing, by use")
        );
        assert!(serde_json::to_value(&nothing).unwrap()["outcome"].is_null());
        let left = Touched {
            closed: Some(Dismissed {
                presses: 33,
                quiet: false,
                backed: false,
            }),
            ..nothing
        };
        let first = |t: &Touched| t.to_string().lines().next().unwrap().to_owned();
        assert_eq!(
            first(&left),
            "Obj_FakeTBox 77: nothing (an event left playing), by use"
        );
        let loaded = Touched {
            loading: true,
            ..left
        };
        assert_eq!(
            first(&loaded),
            "Obj_FakeTBox 77: nothing (a map loading), by use"
        );
    }

    #[test]
    fn a_collect_says_what_closing_took_and_its_frame() {
        let collected = Collected {
            hash: Some(78),
            name: "Item_FakeRupee".into(),
            at: [1.0, 2.0, 3.0],
            tries: vec![collect::Try::RunThrough],
            gone: true,
            reload: None,
            flags: vec!["FakeRupee_Got false -> true".into()],
            changed: vec![],
            shot: Some(PathBuf::from("fake/use-78.png")),
        };
        let touched = Touched {
            name: "Item_FakeRupee".into(),
            hash: Some(78),
            outcome: Some(Outcome::Took),
            closed: Some(Dismissed {
                presses: 1,
                quiet: true,
                backed: false,
            }),
            loading: false,
            flags: collected.flags.clone(),
            changed: vec![],
            way: Way::Collect(collected),
        };
        let json = serde_json::to_value(&touched).unwrap();
        assert_eq!(json["way"], "collect");
        assert_eq!(json["closed"]["presses"], 1);
        assert_eq!(json["report"]["shot"], "fake/use-78.png");
        let text = touched.to_string();
        assert!(text.contains("\nframe: fake/use-78.png\nclosed: quiet after 1 press"));
        assert_eq!(text.matches("flag FakeRupee_Got").count(), 1, "{text}");
    }
}
