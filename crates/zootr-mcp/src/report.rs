//! `report.md`: what a run did, written by every end of it, in seven
//! parts: the head, the answers, the give-ups, the writes, the counts,
//! the surprises and the close.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result};
use serde::Serialize;

use crate::build::Build;
use crate::check::Checked;
use crate::end::{End, Finished};
use crate::lock;
use crate::log::Called;
use crate::questions::Answered;
use crate::run::Runner;
use crate::said::{Kind, Said};
use crate::start::Question;

/// The report's file, in the run's evidence folder.
const FILE: &str = "report.md";

/// The report as written, or why it wasn't.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Reported {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mirror: Option<PathBuf>,
    pub summary: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unwritten: Option<String>,
}

/// What the report is made from.
struct Ran {
    start: String,
    session: String,
    slot: String,
    build: Build,
    seed: Option<u64>,
    minutes: u32,
    questions: Vec<Question>,
    answers: Vec<Answered>,
    called: Vec<Called>,
    surprises: Vec<String>,
    /// The open question's minutes so far.
    open: Option<u32>,
}

impl Runner {
    /// Write the report of a run that `why` ended as `finished`, once it
    /// had a slot: with none, there's no folder and no report, and it
    /// says so. Nothing in it, a panic included, reaches the end.
    pub(crate) fn report(&self, why: &End, finished: &Finished) -> Reported {
        let begun = self.begun().filter(|_| self.shots.claimed());
        let Some((checked, slot, seed)) = begun else {
            let none = "the run never had a slot, so it has no report";
            return Reported {
                path: None,
                mirror: None,
                summary: none.into(),
                unwritten: Some(none.into()),
            };
        };
        let written = catch_unwind(AssertUnwindSafe(|| {
            let now = self.world.now();
            let (answers, minutes) = self.boxes.answers(now).unwrap_or_default();
            let run = Ran {
                start: checked.name.clone(),
                session: self.shots.files().session.clone(),
                slot,
                build: self.shots.files().build.clone(),
                seed,
                minutes,
                questions: checked.questions.clone(),
                answers,
                called: self.log.called(),
                surprises: self.log.surprises(),
                open: (self.boxes.open())
                    .and(self.boxes.clock(now))
                    .map(|c| c.question),
            };
            let summary = run.summary();
            let written = self.written(&run.markdown(why, finished));
            (summary, written)
        }));
        let (summary, written) = match written {
            Ok(done) => done,
            Err(_) => (String::new(), Err(anyhow::anyhow!("the report crashed"))),
        };
        match written {
            Ok(path) => Reported {
                mirror: self.shots.mirrored(FILE),
                path: Some(path),
                summary,
                unwritten: None,
            },
            Err(e) => {
                eprintln!("zootr-mcp: the report wasn't written: {e:#}");
                Reported {
                    path: None,
                    mirror: None,
                    summary,
                    unwritten: Some(format!("{e:#}")),
                }
            }
        }
    }

    /// The start, the slot it was granted first and the seed's number,
    /// once the start is read.
    fn begun(&self) -> Option<(Arc<Checked>, String, Option<u64>)> {
        let record = self.record();
        let (checked, game) = (record.checked.clone()?, record.named.clone());
        Some((
            checked,
            game.unwrap_or_default(),
            record.seed.as_ref().map(|s| s.number),
        ))
    }

    fn written(&self, report: &str) -> Result<PathBuf> {
        let path = self.shots.made()?.join(FILE);
        std::fs::write(&path, report)?;
        Ok(path)
    }

    /// `finish` of the start `start` that came after the run's end, refused
    /// as `said`: those of `surprises` the report has no word of are added
    /// to it, and the refusal says where it is. An end under way is waited
    /// for: it writes the report last.
    pub(crate) fn finished_late(&self, start: &str, surprises: &[String], said: Said) -> Said {
        drop(lock(&self.ended));
        let running = self.record().checked.as_ref().map(|c| c.name.clone());
        if running.is_none_or(|running| running != start) {
            return said;
        }
        let after = match self.add_late(surprises) {
            Ok(path) => format!("its report, with your surprises, is {}", path.display()),
            Err(_) if surprises.is_empty() => return said,
            Err(e) => format!("your surprises weren't kept: {e:#}"),
        };
        Said {
            why: format!("{}; {after}", said.why),
            ..said
        }
    }

    /// Add those of `surprises` the report lacks at its end: where it is.
    fn add_late(&self, surprises: &[String]) -> Result<PathBuf> {
        let path = self.shots.made()?.join(FILE);
        let report = std::fs::read_to_string(&path).context("reading the report")?;
        let line = |surprise: &String| format!("- {surprise}\n");
        let new: String = (surprises.iter().map(line))
            .filter(|line| !report.contains(line))
            .collect();
        if !new.is_empty() {
            let added = format!("{report}\n## Surprises said after the end\n\n{new}");
            std::fs::write(&path, added).context("adding to the report")?;
        }
        Ok(self.shots.mirrored(FILE).unwrap_or(path))
    }
}

impl Ran {
    fn summary(&self) -> String {
        let verdicts: Vec<_> = self.answers.iter().map(|a| a.verdict.to_string()).collect();
        let gave = self
            .called
            .iter()
            .filter(|c| c.kind == Kind::GaveUp)
            .count();
        format!(
            "{} of {} questions answered{}; {} calls, {gave} gave up; {} minutes used",
            self.answers.len(),
            self.questions.len(),
            match verdicts.is_empty() {
                true => String::new(),
                false => format!(" ({})", verdicts.join(", ")),
            },
            self.called.len(),
            self.minutes,
        )
    }

    /// The calls made while each question was open, by its number from
    /// 1: a question is open until an answer to it is done.
    fn steps(&self) -> BTreeMap<usize, Vec<&Called>> {
        let mut steps: BTreeMap<usize, Vec<&Called>> = BTreeMap::new();
        let mut open = 1;
        for called in &self.called {
            steps.entry(open).or_default().push(called);
            if called.tool == "answer" && called.kind == Kind::Done {
                open += 1;
            }
        }
        steps
    }

    fn markdown(&self, why: &End, finished: &Finished) -> String {
        let mut md = String::new();
        let seed = self.seed.map_or("none".into(), |s| s.to_string());
        let _ = write!(
            md,
            "# Run report: {}\n\n\
             - Start: {}\n- Session: {}\n- Slot: {}\n- Seed: {seed}\n\
             - Build: {}\n- Minutes used: {}\n\n",
            self.start,
            self.start,
            self.session,
            or_none(&self.slot),
            self.build,
            self.minutes,
        );
        md.push_str("## Answers\n\n");
        let steps = self.steps();
        for (at, question) in self.questions.iter().enumerate() {
            let n = at + 1;
            let _ = writeln!(md, "### Question {n}: {}\n", question.ask);
            match self.answers.get(at) {
                Some(answer) => answer_lines(&mut md, answer),
                None => md.push_str("Not answered.\n"),
            }
            let kinds = by_kind(steps.get(&n).map(Vec::as_slice).unwrap_or_default());
            let _ = writeln!(md, "\nSteps by kind: {kinds}\n");
        }
        md.push_str("## Gave up\n\n");
        let mut gave: BTreeMap<(&str, &str, &str), usize> = BTreeMap::new();
        for c in self.called.iter().filter(|c| c.kind == Kind::GaveUp) {
            *gave
                .entry((c.tool.as_str(), c.outcome.as_str(), c.why.as_str()))
                .or_default() += 1;
        }
        for ((tool, outcome, why), n) in &gave {
            let _ = writeln!(md, "- {tool}: {outcome}, {why} (calls: {n})");
        }
        list_end(&mut md, gave.is_empty());
        md.push_str("## Writes\n\n");
        let writes: Vec<_> = (self.called.iter())
            .filter(|c| crate::server::can_write(&c.tool, &c.args))
            .collect();
        for c in &writes {
            let _ = writeln!(
                md,
                "- {} {} {}: {}, {}",
                c.time, c.tool, c.args, c.kind, c.why
            );
        }
        list_end(&mut md, writes.is_empty());
        md.push_str("## Counts\n\n| Tool | Done | Gave up | Refused |\n|---|---|---|---|\n");
        let mut counts: BTreeMap<&str, [usize; 3]> = BTreeMap::new();
        for c in &self.called {
            let at = match c.kind {
                Kind::Done => 0,
                Kind::GaveUp => 1,
                Kind::Refused => 2,
            };
            counts.entry(c.tool.as_str()).or_default()[at] += 1;
        }
        for (tool, [done, gave, refused]) in &counts {
            let _ = writeln!(md, "| {tool} | {done} | {gave} | {refused} |");
        }
        md.push_str("\n| Question | Minutes |\n|---|---|\n");
        for (at, _) in self.questions.iter().enumerate() {
            let minutes = match (self.answers.get(at), at == self.answers.len()) {
                (Some(answer), _) => answer.minutes.to_string(),
                (None, true) => self.open.map_or("-".into(), |m| format!("{m} (open)")),
                (None, false) => "-".into(),
            };
            let _ = writeln!(md, "| {} | {minutes} |", at + 1);
        }
        md.push_str("\n## Surprises\n\n");
        for surprise in &self.surprises {
            let _ = writeln!(md, "- {surprise}");
        }
        list_end(&mut md, self.surprises.is_empty());
        let _ = writeln!(md, "## Close\n\n{}\n\n{finished}", why.over().why);
        md
    }
}

/// An answer's verdict, note, frames and goals.
fn answer_lines(md: &mut String, answer: &Answered) {
    let _ = writeln!(md, "- Verdict: {}", answer.verdict);
    let _ = writeln!(md, "- Note: {}", or_none(&answer.note));
    let frames: Vec<_> = answer.frames.iter().map(ToString::to_string).collect();
    let _ = writeln!(md, "- Frames: {}", frames.join(", "));
    let _ = writeln!(md, "- Minutes: {}", answer.minutes);
    for goal in &answer.goals {
        let now = goal
            .now
            .as_deref()
            .or(goal.error.as_deref())
            .unwrap_or("unread");
        let met = if goal.met { "met" } else { "not met" };
        let _ = writeln!(md, "- Goal {}={}: reads {now}, {met}", goal.name, goal.want);
    }
}

/// How many of `steps` were done, gave up and were refused.
fn by_kind(steps: &[&Called]) -> String {
    let count = |kind| steps.iter().filter(|c| c.kind == kind).count();
    format!(
        "{} done, {} gave up, {} refused",
        count(Kind::Done),
        count(Kind::GaveUp),
        count(Kind::Refused)
    )
}

fn or_none(text: &str) -> &str {
    if text.is_empty() { "none" } else { text }
}

/// A list's end: "None." when it had nothing, and the blank line after.
fn list_end(md: &mut String, empty: bool) {
    md.push_str(if empty { "None.\n\n" } else { "\n" });
}

#[cfg(test)]
mod tests {
    use std::future::pending;
    use std::time::Duration;

    use serde_json::json;

    use crate::fake::Act;
    use crate::fake_world::{Client, FakeWorld, QUICK, call, client, served, served_as};
    use crate::frame::SENSE;
    use crate::world::Times;

    /// What a wait for another thread's write may take: only "not forever".
    const LONG: Duration = Duration::from_secs(30);

    #[tokio::test]
    async fn finish_writes_the_reports_seven_parts_from_a_scripted_run() {
        let (server, world) = served(SENSE, QUICK);
        world.grant();
        let (client, ..) = client(server, pending()).await;
        call(&client, "start", json!({ "name": "fake-run" })).await;
        world.fakes.opening(true);
        world.fakes.sticking();
        let stuck = call(&client, "dismiss", json!({})).await;
        assert_eq!(stuck["kind"], "gave up", "{stuck}");
        let frame = stuck["frame"].as_str().unwrap().to_owned();
        let refused = call(&client, "see", json!({ "frame": "f099" })).await;
        assert_eq!(refused["kind"], "refused", "{refused}");
        world.pass(QUICK.minute * 3);
        let args = json!({ "question": 1, "verdict": "no", "frames": [frame], "note": "the fake door stayed shut" });
        call(&client, "answer", args).await;
        let surprises =
            json!({ "start": "fake-run", "surprises": ["the fake door has no handle"] });
        let said = call(&client, "finish", surprises).await;
        let report = &said["evidence"]["report"];
        assert!(
            report["summary"]
                .as_str()
                .unwrap()
                .starts_with("1 of 2 questions answered (no)"),
            "{said}"
        );
        let path = report["path"].as_str().unwrap();
        assert_eq!(path, world.evidence().join("report.md").to_str().unwrap());
        let md = std::fs::read_to_string(path).unwrap();
        for part in [
            "# Run report: fake-run",
            "## Answers",
            "## Gave up",
            "## Writes",
            "## Counts",
            "## Surprises",
            "## Close",
        ] {
            assert!(md.contains(part), "no {part}:\n{md}");
        }
        for line in [
            "- Slot: FakeSlot\n",
            "- Build: main\n",
            "- Seed: 7\n",
            "### Question 1: Does the fake door open?\n",
            "- Verdict: no\n",
            "- Goal FakeDoor_Open=true: reads true, met\n",
            "Steps by kind: 2 done, 1 gave up, 1 refused\n",
            "### Question 2: Does the fake door close?\n\nNot answered.\n",
            "- dismiss: still busy, still busy after 24 presses of A (calls: 1)\n",
            "## Writes\n\nNone.\n",
            "| dismiss | 0 | 1 | 0 |\n",
            "| see | 0 | 0 | 1 |\n",
            "| 1 | 3 |\n",
            "| 2 | 0 (open) |\n",
            "- the fake door has no handle\n",
            "the run is finished",
            "the game quit when asked; the turn is free",
        ] {
            assert!(md.contains(line), "no {line:?}:\n{md}");
        }
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn the_report_names_the_build_with_its_commit_text() {
        let text = Some("abc1234, 3 files changed since".into());
        let build = crate::Build::new(Some("fake-branch".into()), text);
        let (server, world) = served_as(SENSE, QUICK, build);
        world.grant();
        let (client, ..) = client(server, pending()).await;
        let started = call(&client, "start", json!({ "name": "fake-other" })).await;
        assert_eq!(started["kind"], "done", "{started}");
        let said = call(
            &client,
            "finish",
            json!({ "start": "fake-other", "surprises": [] }),
        )
        .await;
        let path = said["evidence"]["report"]["path"].as_str().unwrap();
        let md = std::fs::read_to_string(path).unwrap();
        let line = "- Build: fake-branch at abc1234, 3 files changed since\n";
        assert!(md.contains(line), "{md}");
        assert!(!md.contains("Binary"), "{md}");
        client.cancel().await.unwrap();
    }

    /// Wait for the report at `path` to be whole, as an end writes it
    /// after the game's quit and the turn's free.
    async fn reported(path: &std::path::Path) -> String {
        let start = std::time::Instant::now();
        loop {
            match std::fs::read_to_string(path) {
                Ok(md) if md.contains("## Close") => return md,
                _ => assert!(start.elapsed() < LONG, "no report at {}", path.display()),
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    /// A run on a fake world, in play, and its server.
    async fn playing() -> (crate::Server, Client, FakeWorld) {
        let (server, world) = served(SENSE, QUICK);
        world.grant();
        let (client, ..) = client(server.clone(), pending()).await;
        let said = call(&client, "start", json!({ "name": "fake-run" })).await;
        assert_eq!(said["kind"], "done", "{said}");
        (server, client, world)
    }

    fn written(world: &FakeWorld) -> String {
        std::fs::read_to_string(world.evidence().join("report.md")).unwrap()
    }

    /// An act that had written when the stop came was in no part of it.
    #[tokio::test]
    async fn a_call_the_end_cut_short_is_in_the_report_and_one_it_refused_isnt() {
        let (server, client, world) = playing().await;
        world.fakes.acting([Act::Hangs]);
        let cut = tokio::spawn({
            let client = client.clone();
            async move { call(&client, "state", json!({})).await }
        });
        world.fakes.entered().await;
        let behind = tokio::spawn({
            let client = client.clone();
            async move { call(&client, "dismiss", json!({})).await }
        });
        tokio::time::sleep(Duration::from_millis(100)).await;
        server.end(crate::Ended::Closed).await.unwrap();
        assert_eq!(cut.await.unwrap()["kind"], "gave up");
        assert_eq!(behind.await.unwrap()["outcome"], "stopped");
        let md = written(&world);
        assert!(md.contains("| state | 0 | 1 | 0 |\n"), "{md}");
        assert!(!md.contains("| dismiss |"), "{md}");
        client.cancel().await.unwrap();
    }

    /// A frame called `opened.jpg` was listed as `f001`, and one that was
    /// never saved like the rest.
    #[tokio::test]
    async fn a_cited_frame_says_its_file_or_why_it_has_none() {
        let (_, client, world) = playing().await;
        call(&client, "frame", json!({ "name": "opened" })).await;
        call(&client, "see", json!({})).await;
        let files = world.files();
        let frames = files.plays.join(&files.run).join("frames");
        std::fs::remove_file(frames.join("f002.png")).unwrap();
        let args = json!({ "question": 1, "verdict": "yes", "frames": ["opened", "f002"] });
        let said = call(&client, "answer", args).await;
        assert_eq!(said["kind"], "done", "{said}");
        call(&client, "finish", json!({ "start": "fake-run" })).await;
        let md = written(&world);
        assert!(
            md.contains("- Frames: f001 (opened.jpg), f002 (not saved: "),
            "{md}"
        );
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn every_call_that_can_write_to_the_game_is_among_the_writes() {
        let (_, client, world) = playing().await;
        call(&client, "go", json!({ "target": "FakeSign", "warp": true })).await;
        call(&client, "go", json!({ "target": "FakePost" })).await;
        call(&client, "slay", json!({})).await;
        call(&client, "apply", json!({ "goals": ["FakeFlag_Done=true"] })).await;
        call(&client, "finish", json!({ "start": "fake-run" })).await;
        let md = written(&world);
        let writes = md.split("## Writes").nth(1).unwrap();
        let writes = writes.split("## Counts").next().unwrap();
        assert!(writes.contains("FakeSign"), "{md}");
        assert!(writes.contains(" slay "), "{md}");
        assert!(!writes.contains("FakePost"), "{md}");
        assert!(
            !writes.contains(" apply "),
            "goals alone write nothing: {md}"
        );
        client.cancel().await.unwrap();
    }

    /// A run ended by its box kept nothing of what its player then said.
    #[tokio::test]
    async fn the_surprises_of_a_finish_after_the_end_join_the_report() {
        let (server, client, world) = playing().await;
        server.end(crate::Ended::Closed).await.unwrap();
        let late = |start: &str| json!({ "start": start, "surprises": ["the fake door hums"] });
        let other = call(&client, "finish", late("fake-other")).await;
        assert_eq!(other["kind"], "refused", "{other}");
        assert!(!written(&world).contains("hums"));
        for _ in 0..2 {
            let said = call(&client, "finish", late("fake-run")).await;
            assert_eq!(said["outcome"], "stopped", "{said}");
            let why = said["why"].as_str().unwrap();
            assert!(why.contains("report.md"), "{said}");
        }
        let md = written(&world);
        assert_eq!(md.matches("- the fake door hums\n").count(), 1, "{md}");
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn a_finish_whose_report_wasnt_written_says_so() {
        let (_, client, world) = playing().await;
        std::fs::create_dir_all(world.evidence().join("report.md")).unwrap();
        let said = call(&client, "finish", json!({ "start": "fake-run" })).await;
        assert_eq!(said["outcome"], "finished", "{said}");
        let why = said["why"].as_str().unwrap();
        assert!(why.contains("the report wasn't written: "), "{said}");
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn a_closed_input_writes_the_report() {
        let (server, world) = served(SENSE, QUICK);
        world.grant();
        let (client, ..) = client(server.clone(), pending()).await;
        call(&client, "start", json!({ "name": "fake-run" })).await;
        let finished = server.end(crate::Ended::Closed).await.unwrap();
        let path = finished.report.unwrap().path.unwrap();
        let md = reported(&path).await;
        assert!(md.contains("the server is stopping"), "{md}");
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn a_lost_turn_writes_the_report() {
        let (server, world) = served(SENSE, QUICK);
        world.grant();
        let (client, ..) = client(server, pending()).await;
        call(&client, "start", json!({ "name": "fake-run" })).await;
        world.lose();
        let md = reported(&world.evidence().join("report.md")).await;
        assert!(md.contains("the turn was lost"), "{md}");
        client.cancel().await.unwrap();
    }

    #[test]
    fn a_run_that_never_had_a_slot_has_no_report_and_no_folder() {
        let world = crate::fake_world::FakeWorld::new();
        let frame = std::sync::Arc::new(crate::frame::Frame::default());
        let files = world.files();
        let runner = std::sync::Arc::new(crate::run::Runner::new(
            std::sync::Arc::new(world.clone()),
            frame,
            QUICK,
            SENSE,
            files.clone(),
        ));
        let finished = runner.end(crate::End::Idle, false).unwrap();
        let report = finished.report.unwrap();
        assert_eq!(report.path, None);
        assert!(report.unwritten.unwrap().contains("never had a slot"));
        assert!(!files.plays.join(&files.run).exists());
    }

    #[tokio::test]
    async fn the_hard_stop_writes_the_report() {
        let times = Times {
            minute: Duration::from_millis(10),
            past: Duration::from_millis(300),
            ..QUICK
        };
        let (server, world) = served(SENSE, times);
        world.grant();
        let (client, ..) = client(server, pending()).await;
        call(&client, "start", json!({ "name": "fake-run" })).await;
        world.seen("free").await;
        let md = reported(&world.evidence().join("report.md")).await;
        assert!(md.contains("past its box with no finish"), "{md}");
        client.cancel().await.unwrap();
    }
}
