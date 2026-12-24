//! `dev trace`: control lines played back to back while Link's position is
//! read every frame, with frames saved where the script asks. How far a
//! jump, a hover or a hookshot pull carries him, measured.

use std::fmt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::vec3::flat;
use serde::Serialize;

use super::drive::Sense;
use crate::dev::Unpicked;
use crate::play::{Input, Line, PRESS, check_buttons};

/// Link has left his start height once he's this far below it, in m.
pub const OFF: f32 = 0.3;
/// How long to keep reading after the last step by default, in s: long
/// enough for a fall to land.
pub const SETTLE: f32 = 1.5;
/// The longest a trace's steps and settle may last together, for a caller
/// that keeps a deadline.
pub const BUDGET: Duration = Duration::from_secs(60);
/// How long the steps wait between looks at the clock once nothing is read.
const IDLE: Duration = Duration::from_millis(20);
/// What a trace or a leap is saved as in its folder.
const FILE: &str = "trace.json";

/// One step of the script, each starting as the one before it ends.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Buttons joined with `+`, held this long.
    Hold(String, f32),
    /// Nothing held this long.
    Wait(f32),
    /// A frame of the game, saved in the trace's folder.
    Shot,
}

impl Step {
    /// `BUTTONS[~SECS]`, `wait~SECS` or `shot`.
    pub fn parse(text: &str) -> Result<Self> {
        let (head, secs) = match text.split_once('~') {
            Some((head, n)) => {
                let secs: f32 = n.parse().with_context(|| format!("{n} isn't seconds"))?;
                ensure!(
                    secs.is_finite() && secs > 0.0,
                    "{text}: a step lasts more than 0 s and ends"
                );
                (head, Some(secs))
            }
            None => (text, None),
        };
        match head {
            "shot" if secs.is_none() => Ok(Step::Shot),
            "shot" => bail!("{text}: a shot takes no time"),
            "wait" => Ok(Step::Wait(secs.context("wait takes ~SECS")?)),
            buttons => {
                check_buttons(buttons)?;
                let secs = secs.unwrap_or(PRESS as f32 / 1000.0);
                Ok(Step::Hold(buttons.into(), secs))
            }
        }
    }

    fn secs(&self) -> f32 {
        match self {
            Step::Hold(_, s) | Step::Wait(s) => *s,
            Step::Shot => 0.0,
        }
    }
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Step::Hold(b, s) => write!(f, "{b}~{s}"),
            Step::Wait(s) => write!(f, "wait~{s}"),
            Step::Shot => write!(f, "shot"),
        }
    }
}

/// Where Link stood, `t` s after the first step.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Sample {
    pub t: f32,
    pub at: [f32; 3],
}

/// What a script did to Link, from where he stood each frame.
#[derive(Debug, PartialEq, Serialize)]
pub struct Traced {
    pub steps: Vec<String>,
    pub start: [f32; 3],
    pub end: [f32; 3],
    /// Start to end, flat, in m.
    pub flat: f32,
    /// The farthest he got from the start, flat.
    pub farthest: f32,
    /// His highest above the start, and his lowest below it.
    pub rise: f32,
    pub fall: f32,
    /// The last sample before he first fell `OFF` below his start height,
    /// and how far out, flat, he crossed that height: between that sample
    /// and the next, as the reads are a tenth of a second apart. `None`
    /// when he never fell.
    pub level: Option<Sample>,
    pub level_flat: Option<f32>,
    /// The frames saved, by when they were asked for.
    pub shots: Vec<(f32, PathBuf)>,
    pub samples: Vec<Sample>,
}

impl Traced {
    /// What `samples` say `steps`, as they're written, did to Link.
    pub(super) fn of(
        steps: Vec<String>,
        samples: Vec<Sample>,
        shots: Vec<(f32, PathBuf)>,
    ) -> Result<Self> {
        let (first, last) = match (samples.first(), samples.last()) {
            (Some(f), Some(l)) => (*f, *l),
            _ => bail!("Link's position was never read"),
        };
        let y0 = first.at[1];
        let heights = samples.iter().map(|s| s.at[1] - y0);
        let off = samples.iter().position(|s| s.at[1] < y0 - OFF);
        let level = off.map(|i| samples[i.saturating_sub(1)]);
        let crossed = off.map(|i| {
            // `i` is the first sample below the line, so the one before it
            // is above: `a` is higher than `b`.
            let (a, b) = (samples[i.saturating_sub(1)].at, samples[i].at);
            let f = ((a[1] - (y0 - OFF)) / (a[1] - b[1])).clamp(0.0, 1.0);
            [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * f)
        });
        Ok(Traced {
            steps,
            start: first.at,
            end: last.at,
            flat: flat(first.at, last.at),
            farthest: (samples.iter().map(|s| flat(first.at, s.at))).fold(0.0, f32::max),
            rise: heights.clone().fold(0.0, f32::max),
            fall: -heights.fold(0.0, f32::min),
            level_flat: crossed.map(|at| flat(first.at, at)),
            level,
            shots,
            samples,
        })
    }
}

impl fmt::Display for Traced {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let span = self.samples.last().map_or(0.0, |s| s.t);
        writeln!(f, "{} samples over {span:.2} s", self.samples.len())?;
        writeln!(f, "start {:.2?} end {:.2?}", self.start, self.end)?;
        write!(
            f,
            "flat {:.2} m, farthest {:.2} m, rise {:.2} m, fall {:.2} m",
            self.flat, self.farthest, self.rise, self.fall
        )?;
        if let (Some(s), Some(d)) = (self.level, self.level_flat) {
            write!(f, "\nat level until {:.2} s, {d:.2} m out", s.t)?;
        }
        for (t, p) in &self.shots {
            write!(f, "\nshot {t:.2} s: {}", p.display())?;
        }
        Ok(())
    }
}

/// Each step as it's written.
fn written(steps: &[Step]) -> Vec<String> {
    steps.iter().map(Step::to_string).collect()
}

/// When each step starts, in s from the first.
fn starts(steps: &[Step]) -> Vec<f32> {
    let mut t = 0.0;
    steps
        .iter()
        .map(|s| {
            let at = t;
            t += s.secs();
            at
        })
        .collect()
}

/// What the trace sends at a time.
#[derive(Clone, Debug, PartialEq)]
enum Cue {
    /// A control line: buttons pressed together and let go together.
    Line(Line),
    Shot,
}

/// The steps as control lines by start time: each button one press for as
/// long as steps in a row name it, so it isn't let go between them. A shot
/// between takes no time and keeps it down. Buttons that start and end
/// together share a line.
fn cues(steps: &[Step]) -> Result<Vec<(f32, Cue)>> {
    let starts = starts(steps);
    let names = |i: usize, b: &str| matches!(&steps[i], Step::Hold(held, _) if held.split('+').any(|h| h == b));
    let before = |i: usize| (0..i).rev().find(|&j| steps[j] != Step::Shot);
    let after = |i: usize| (i + 1..steps.len()).find(|&j| steps[j] != Step::Shot);
    let mut cues = vec![];
    for (i, step) in steps.iter().enumerate() {
        let buttons = match step {
            Step::Hold(buttons, _) => buttons,
            Step::Wait(_) => continue,
            Step::Shot => {
                cues.push((starts[i], Cue::Shot));
                continue;
            }
        };
        // Each run's buttons by the step it ends on.
        let mut runs: Vec<(usize, Vec<&str>)> = vec![];
        for b in buttons.split('+') {
            if before(i).is_some_and(|j| names(j, b)) {
                continue;
            }
            let mut last = i;
            while let Some(j) = after(last).filter(|&j| names(j, b)) {
                last = j;
            }
            match runs.iter_mut().find(|(l, _)| *l == last) {
                Some((_, run)) => run.push(b),
                None => runs.push((last, vec![b])),
            }
        }
        for (last, run) in runs {
            let secs: f32 = steps[i..=last].iter().map(Step::secs).sum();
            cues.push((starts[i], Cue::Line(Line::press(&run.join("+"), secs)?)));
        }
    }
    Ok(cues)
}

/// Save `what` in `dir`, whole or not at all.
pub(super) fn save_trace(dir: &Path, what: &impl Serialize) -> Result<()> {
    std::fs::create_dir_all(dir).with_context(|| format!("making {}", dir.display()))?;
    let (file, next) = (dir.join(FILE), dir.join("trace.next.json"));
    std::fs::write(&next, serde_json::to_string_pretty(what)?)
        .and_then(|()| std::fs::rename(&next, &file))
        .with_context(|| format!("writing {}", file.display()))
}

/// Refuses a `--settle` that a run would never get past, or a negative
/// one, which is no time to wait.
pub(super) fn check_settle(settle: f32) -> Result<()> {
    ensure!(
        settle.is_finite() && settle >= 0.0,
        "--settle {settle} isn't a time of 0 s or more"
    );
    Ok(())
}

/// When the trace stops: `settle` s past the end of the last step.
fn end(steps: &[Step], settle: f32) -> Result<f32> {
    check_settle(settle)?;
    let starts = starts(steps);
    let last = starts.last().zip(steps.last());
    Ok(last.map_or(0.0, |(t, s)| t + s.secs()) + settle)
}

/// When `steps` and `settle` end, in s from the first step: refused past
/// [`BUDGET`].
pub fn timed(steps: &[Step], settle: f32) -> Result<f32> {
    let end = end(steps, settle)?;
    let most = BUDGET.as_secs_f32();
    ensure!(
        end <= most,
        "the steps and their settle last {end:.1} s, longer than {most} s"
    );
    Ok(end)
}

/// What a play of the steps read.
struct Played {
    samples: Vec<Sample>,
    shots: Vec<(f32, PathBuf)>,
    /// Link's position stopped being read: his read wasn't picked up.
    cut: bool,
}

/// Play `steps` and read Link's position every frame until `settle` s past
/// the last, saving frames and the trace in `out` when given.
pub fn trace<I: Input>(
    dev: &impl Sense,
    input: &mut I,
    steps: &[Step],
    settle: f32,
    out: Option<&Path>,
) -> Result<Traced> {
    let played = play(dev, input, steps, settle, out, false)?;
    let traced = Traced::of(written(steps), played.samples, played.shots)?;
    if let Some(dir) = out {
        save_trace(dir, &traced)?;
    }
    Ok(traced)
}

/// What a press call did: the part of it Link's position was read for,
/// when any was.
#[derive(Debug, PartialEq, Serialize)]
pub struct Pressed {
    pub steps: Vec<String>,
    #[serde(flatten)]
    pub traced: Option<Traced>,
    /// Whether the read gave out before the call ended.
    pub cut: bool,
}

/// [`trace`] for a game that may be paused or in a menu: a read Link
/// doesn't pick up ends the reading, not the steps.
pub fn pressed<I: Input>(
    dev: &impl Sense,
    input: &mut I,
    steps: &[Step],
    settle: f32,
) -> Result<Pressed> {
    let played = play(dev, input, steps, settle, None, true)?;
    let traced = match played.samples.is_empty() {
        true => None,
        false => Some(Traced::of(written(steps), played.samples, played.shots)?),
    };
    Ok(Pressed {
        steps: written(steps),
        traced,
        cut: played.cut,
    })
}

/// Queue the steps' cues on time and read Link's position between them. A
/// read nobody picks up ends the call when `through` is off, else the
/// reading alone.
fn play<I: Input>(
    dev: &impl Sense,
    input: &mut I,
    steps: &[Step],
    settle: f32,
    out: Option<&Path>,
    through: bool,
) -> Result<Played> {
    let shoots = steps.contains(&Step::Shot);
    ensure!(!shoots || out.is_some(), "a shot needs --out to save it in");
    let end = end(steps, settle)?;
    let cues = cues(steps)?;
    if let Some(dir) = out {
        std::fs::create_dir_all(dir).with_context(|| format!("making {}", dir.display()))?;
    }
    let (mut samples, mut shots, mut next, mut cut) = (Vec::new(), Vec::new(), 0, false);
    let mut begun = Instant::now();
    loop {
        let mut t = begun.elapsed().as_secs_f32();
        while let Some((at, cue)) = cues.get(next).filter(|(at, _)| *at <= t) {
            match cue {
                Cue::Line(line) => input.queue(line)?,
                Cue::Shot => {
                    let dir = out.context("a shot needs --out")?;
                    let to = std::path::absolute(dir.join(format!("{at:05.2}s.png")))?;
                    input.queue(&Line::Shot(to.clone()))?;
                    shots.push((*at, to));
                }
            }
            // A cue that went out late moves the steps' clock with it, so the
            // next one waits its gap from this one however slow the machine.
            begun += Instant::now().saturating_duration_since(begun + Duration::from_secs_f32(*at));
            t = *at;
            next += 1;
        }
        if !cut {
            let read = Instant::now();
            match dev.link() {
                Ok(at) => samples.push(Sample { t, at }),
                Err(e) if through && e.is::<Unpicked>() => {
                    // The wait isn't the steps' time: later cues keep their gaps, and the
                    // call's end moves with the start.
                    begun += read.elapsed();
                    cut = true;
                }
                Err(e) => return Err(e),
            }
        }
        if t >= end && next == cues.len() {
            break;
        }
        if cut {
            std::thread::sleep(IDLE);
        }
    }
    Ok(Played {
        samples,
        shots,
        cut,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::sim;

    #[test]
    fn steps_read_as_control_lines() {
        assert_eq!(
            Step::parse("LUp+A~0.5").unwrap(),
            Step::Hold("LUp+A".into(), 0.5)
        );
        assert_eq!(Step::parse("A").unwrap(), Step::Hold("A".into(), 0.15));
        assert_eq!(Step::parse("wait~1").unwrap(), Step::Wait(1.0));
        assert_eq!(Step::parse("shot").unwrap(), Step::Shot);
        for bad in [
            "Jump~1", "wait", "shot~1", "A~0", "A~x", "A~inf", "wait~inf",
        ] {
            assert!(Step::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn steps_start_back_to_back() {
        let steps = ["LUp~1", "shot", "A~0.2", "wait~0.5"].map(|s| Step::parse(s).unwrap());
        assert_eq!(starts(&steps), [0.0, 1.0, 1.0, 1.2]);
    }

    #[test]
    fn the_trace_ends_settle_past_the_last_step() {
        let steps = ["LUp~1", "wait~0.5"].map(|s| Step::parse(s).unwrap());
        assert_eq!(end(&steps, 1.5).unwrap(), 3.0);
        for bad in [f32::INFINITY, f32::NAN, -1.0] {
            assert!(end(&steps, bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_refused_settle_leaves_no_out_folder() {
        let (_, mut hands) = sim::start([0.0; 3], 0.0);
        let out = scratch::dir("zootr-settle");
        let steps = [Step::parse("A").unwrap()];
        let err = trace(&sim::dev(), &mut hands, &steps, f32::NAN, Some(&out)).unwrap_err();
        assert!(err.to_string().starts_with("--settle"), "{err}");
        assert!(!out.exists());
    }

    /// The cue of a control line written `BUTTONS~SECS`.
    fn line(text: &str) -> Cue {
        let (buttons, secs) = text.split_once('~').unwrap();
        Cue::Line(Line::press(buttons, secs.parse().unwrap()).unwrap())
    }

    #[test]
    fn a_button_steps_in_a_row_name_stays_down() {
        let steps = ["ZR~1", "ZR+X~0.2", "ZR~1"].map(|s| Step::parse(s).unwrap());
        assert_eq!(
            cues(&steps).unwrap(),
            [(0.0, line("ZR~2.2")), (1.0, line("X~0.2"))]
        );
    }

    #[test]
    fn a_wait_lets_go_and_a_shot_does_not() {
        let steps = ["A~0.5", "shot", "A~0.5", "wait~0.5", "A~0.2", "LUp+A~0.2"]
            .map(|s| Step::parse(s).unwrap());
        assert_eq!(
            cues(&steps).unwrap(),
            [
                (0.0, line("A~1")),
                (0.5, Cue::Shot),
                (1.5, line("A~0.4")),
                (starts(&steps)[5], line("LUp~0.2")),
            ]
        );
    }

    #[test]
    fn buttons_that_start_and_end_together_share_a_line() {
        let steps =
            ["ZL~0.3", "ZL+LUp+X~0.12", "ZL+Y~0.2", "ZL~0.6"].map(|s| Step::parse(s).unwrap());
        let lines: Vec<_> = (cues(&steps).unwrap().into_iter())
            .map(|(_, c)| c)
            .collect();
        assert_eq!(lines, [line("ZL~1.22"), line("LUp+X~0.12"), line("Y~0.2")]);
        let once = [Step::parse("LUp+A~0.5").unwrap()];
        assert_eq!(cues(&once).unwrap(), [(0.0, line("LUp+A~0.5"))]);
    }

    #[test]
    fn a_script_with_no_repeat_sends_each_step_as_typed() {
        let secs = [0.1, 0.0125, 0.0375, 0.3, 1.7, 0.0005, 2.4445, 0.33, 0.0105];
        let buttons = ["A", "B", "LUp", "ZL", "X"];
        let steps: Vec<_> = (secs.iter().enumerate())
            .map(|(i, &s)| Step::Hold(buttons[i % buttons.len()].into(), s))
            .collect();
        let sent: Vec<_> = (cues(&steps).unwrap().into_iter())
            .map(|(_, c)| c)
            .collect();
        let typed: Vec<_> = (steps.iter())
            .map(|s| match s {
                Step::Hold(b, s) => Cue::Line(Line::press(b, *s).unwrap()),
                _ => unreachable!(),
            })
            .collect();
        assert_eq!(sent, typed);
    }

    #[test]
    fn the_trace_sends_each_held_button_once_in_order() {
        let (eyes, mut hands) = sim::start([0.0; 3], 0.0);
        let steps = ["ZR~0.3", "ZR+X~0.1", "ZR~0.3"].map(|s| Step::parse(s).unwrap());
        trace(&eyes, &mut hands, &steps, 0.0, None).unwrap();
        assert_eq!(hands.0.borrow().queued, ["ZR~0.7", "X~0.1"]);
    }

    #[test]
    fn a_hover_off_a_ledge_reads_its_reach_at_level() {
        let at = |t: f32, x: f32, y: f32| Sample { t, at: [x, y, 0.0] };
        let samples = vec![
            at(0.0, 0.0, 10.0),
            at(0.5, 2.0, 10.1),
            at(1.0, 4.0, 9.9),
            at(1.5, 5.0, 9.5),
            at(2.0, 5.5, 8.0),
        ];
        let t = Traced::of(vec![], samples, vec![]).unwrap();
        assert_eq!(t.level, Some(at(1.0, 4.0, 9.9)));
        assert_eq!(t.level_flat, Some(4.5));
        assert!((t.rise - 0.1).abs() < 1e-4 && (t.fall - 2.0).abs() < 1e-4);
        assert_eq!((t.flat, t.farthest), (5.5, 5.5));
    }

    #[test]
    fn steps_that_outlast_the_budget_are_refused() {
        let steps = |secs| vec![Step::Hold("A".into(), secs), Step::Wait(1.0)];
        assert_eq!(timed(&steps(2.0), SETTLE).unwrap(), 4.5);
        let most = BUDGET.as_secs_f32();
        let err = timed(&steps(most), SETTLE).unwrap_err();
        assert!(err.to_string().contains("longer than"), "{err}");
        assert!(timed(&steps(1.0), -1.0).is_err(), "no settle below 0");
    }

    /// A game whose position is answered `answers` times, then fails as
    /// `error` says.
    struct Menu {
        answers: u32,
        reads: std::cell::Cell<u32>,
        error: fn() -> anyhow::Error,
        /// How long a read that fails takes to.
        slow: Duration,
    }

    impl Menu {
        fn after(answers: u32) -> Self {
            Self {
                answers,
                reads: Default::default(),
                error: || Unpicked.into(),
                slow: Duration::ZERO,
            }
        }
    }

    impl Sense for Menu {
        fn link(&self) -> Result<[f32; 3]> {
            self.reads.set(self.reads.get() + 1);
            match self.reads.get() <= self.answers {
                true => Ok([self.reads.get() as f32, 0.0, 0.0]),
                false => {
                    std::thread::sleep(self.slow);
                    Err((self.error)())
                }
            }
        }

        fn yaw(&self) -> Result<f32> {
            unreachable!()
        }

        fn state(&self) -> Result<crate::dev::State> {
            unreachable!()
        }

        fn hearts(&self) -> Result<i32> {
            unreachable!()
        }

        fn busy(&self) -> Result<bool> {
            unreachable!()
        }

        fn shown(&self) -> Result<String> {
            unreachable!()
        }
    }

    fn menu_steps() -> Vec<Step> {
        ["A~0.1", "wait~0.1", "B~0.1"]
            .map(|s| Step::parse(s).unwrap())
            .to_vec()
    }

    #[test]
    fn a_menu_from_the_start_still_gets_every_step_and_says_nothing_was_read() {
        let (_, mut hands) = sim::start([0.0; 3], 0.0);
        let menu = Menu::after(0);
        let steps = menu_steps();
        let said = pressed(&menu, &mut hands, &steps, 0.0).unwrap();
        assert_eq!(hands.0.borrow().queued, ["A~0.1", "B~0.1"]);
        assert_eq!(said.steps, ["A~0.1", "wait~0.1", "B~0.1"]);
        assert_eq!((said.traced, said.cut), (None, true));
        assert_eq!(menu.reads.get(), 1, "no read after one wasn't picked up");
    }

    #[test]
    fn a_menu_the_first_step_opens_keeps_the_later_steps_and_what_was_read() {
        let (_, mut hands) = sim::start([0.0; 3], 0.0);
        let menu = Menu::after(3);
        let said = pressed(&menu, &mut hands, &menu_steps(), 0.0).unwrap();
        assert_eq!(hands.0.borrow().queued, ["A~0.1", "B~0.1"]);
        let read = said.traced.unwrap();
        assert_eq!(read.samples.len(), 3);
        assert_eq!(read.end, [3.0, 0.0, 0.0]);
        assert!(said.cut);
    }

    #[test]
    fn a_call_read_to_its_end_isnt_cut() {
        let (eyes, mut hands) = sim::start([0.0; 3], 0.0);
        let said = pressed(&eyes, &mut hands, &menu_steps(), 0.0).unwrap();
        assert!(!said.cut);
        assert!(said.traced.is_some());
    }

    #[test]
    fn another_failed_read_still_fails_the_call() {
        let (_, mut hands) = sim::start([0.0; 3], 0.0);
        let menu = Menu {
            error: || anyhow::anyhow!("the connection dropped"),
            ..Menu::after(2)
        };
        let err = pressed(&menu, &mut hands, &menu_steps(), 0.0).unwrap_err();
        assert!(err.to_string().contains("the connection dropped"), "{err}");
        assert!(!err.is::<Unpicked>());
    }

    #[test]
    fn a_trace_still_fails_on_a_read_nobody_picked_up() {
        let (_, mut hands) = sim::start([0.0; 3], 0.0);
        let err = trace(&Menu::after(0), &mut hands, &menu_steps(), 0.0, None).unwrap_err();
        assert!(err.is::<Unpicked>(), "{err}");
    }

    /// An input that notes when each control line went out. Its second line
    /// takes the stall to go out, as on a loaded machine.
    struct Stamped(Vec<Instant>, Duration);

    impl Input for Stamped {
        fn running(&self) -> bool {
            true
        }

        fn launch(&mut self, _: Option<&Path>) -> Result<()> {
            Ok(())
        }

        fn keys(&self) -> Result<()> {
            Ok(())
        }

        fn hold(&mut self, _: &str, _: u64) -> Result<()> {
            unreachable!()
        }

        fn stick(&mut self, _: &str, _: u64) -> Result<()> {
            unreachable!()
        }

        fn shot(&mut self, _: &Path) -> Result<()> {
            unreachable!()
        }

        fn queue(&mut self, _: &Line) -> Result<()> {
            if self.0.len() == 1 {
                std::thread::sleep(self.1);
            }
            self.0.push(Instant::now());
            Ok(())
        }
    }

    #[test]
    fn a_read_that_fails_slowly_doesnt_bunch_the_later_steps() {
        let steps = ["A~0.05", "wait~0.05", "A~0.05", "wait~0.05", "A~0.05"]
            .map(|s| Step::parse(s).unwrap());
        let menu = Menu {
            slow: Duration::from_millis(300),
            ..Menu::after(0)
        };
        let mut input = Stamped(vec![], Duration::ZERO);
        pressed(&menu, &mut input, &steps, 0.0).unwrap();
        assert_spaced(&input.0);
    }

    #[test]
    fn a_line_that_goes_out_late_doesnt_bunch_the_next() {
        let steps = ["A~0.05", "wait~0.05", "A~0.05", "wait~0.05", "A~0.05"]
            .map(|s| Step::parse(s).unwrap());
        let (eyes, _) = sim::start([0.0; 3], 0.0);
        let mut input = Stamped(vec![], Duration::from_millis(150));
        pressed(&eyes, &mut input, &steps, 0.0).unwrap();
        assert_spaced(&input.0);
    }

    /// Each gap between the lines is at least the 0.1 s the steps ask, less
    /// a millisecond for the clock's rounding to f32 seconds.
    fn assert_spaced(stamps: &[Instant]) {
        let gaps: Vec<_> = stamps
            .windows(2)
            .map(|w| (w[1] - w[0]).as_secs_f32())
            .collect();
        assert_eq!(gaps.len(), 2);
        for gap in gaps {
            assert!(gap >= 0.099, "the steps ask 0.1 s between cues: {gap}");
        }
    }
}
