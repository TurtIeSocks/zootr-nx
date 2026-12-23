//! Every end of a run, through one function that runs once: the game
//! this run booted quit first, then the turn given back.

use std::fmt;
use std::sync::TryLockError;
use std::time::{Duration, Instant};

use serde::Serialize;
use zootr_live::play::Closed;

use crate::report::Reported;
use crate::run::{Runner, Step};
use crate::said::Said;
use crate::stream::Ended;
use crate::timings::part;

/// What ended the run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    /// `finish`.
    Finish,
    /// The server stopped serving.
    Served(Ended),
    /// Its box ran out long ago with no `finish`.
    HardStop,
    /// It held its slot with no step running, short of play, for long.
    Idle,
    /// Another took the turn.
    Lost,
    /// The slot granted, named here, had a game up before the boot.
    GameUp(String),
}

impl End {
    /// What every call says from now on.
    pub(crate) fn over(&self) -> Said {
        let (outcome, why) = match self {
            End::Finish => (
                "finished",
                "the run is finished: a new run needs a new server".into(),
            ),
            End::Served(why) => ("stopped", format!("the server is stopping: {why}")),
            End::HardStop => (
                "past the box",
                "the run went on past its box with no finish, so the server finished it".into(),
            ),
            End::Idle => (
                "idle",
                "the run held its slot short of play with no start for too long, so the server \
                 finished it"
                    .into(),
            ),
            End::Lost => ("turn lost", "the turn was lost, so the run is over".into()),
            End::GameUp(game) => (
                "a game was up",
                format!("slot {game} had a game up before this run's boot, so the run is over"),
            ),
        };
        Said::refused(outcome, why)
    }
}

/// How a run ended: what became of its game and of its turn.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Finished {
    /// How the game this run booted closed. `None` when it booted none.
    pub closed: Option<Closed>,
    /// Why the quit failed, when it did.
    pub unclosed: Option<String>,
    /// Whether the turn was given back.
    pub freed: bool,
    /// Why it wasn't, when it was held.
    pub kept: Option<String>,
    /// The run's report, or why there's none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub report: Option<Reported>,
}

impl fmt::Display for Finished {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match (&self.closed, &self.unclosed) {
            (Some(closed), _) => write!(f, "{closed}")?,
            (None, Some(why)) => write!(f, "the game may still be up: {why}")?,
            (None, None) => write!(f, "this run booted no game")?,
        }
        match (self.freed, &self.kept) {
            (true, _) => write!(f, "; the turn is free"),
            (false, Some(why)) => write!(f, "; the turn is still held: {why}"),
            (false, None) => write!(f, "; this run held no turn"),
        }
    }
}

impl Runner {
    /// End the run, once, whatever ended it: every call ended, the line
    /// waited for (a step that writes to the slot to its end, anything
    /// else for a time),
    /// the game this run booted quit, then the turn given back unless it
    /// was lost or the game may still be up. `holding` when the caller
    /// has the line. A run ended before says why.
    pub fn end(&self, why: End, holding: bool) -> Result<Finished, Box<Said>> {
        let mut ended = match self.ended.try_lock() {
            Ok(ended) => ended,
            Err(TryLockError::Poisoned(e)) => e.into_inner(),
            // An end under way waits for the line this caller holds: it goes on.
            Err(TryLockError::WouldBlock) if holding => return Err(self.closed().into()),
            Err(TryLockError::WouldBlock) => self.ended.lock().unwrap_or_else(|e| e.into_inner()),
        };
        if *ended {
            return Err(self.frame.over().unwrap_or_else(|| why.over()).into());
        }
        // Set first: an end that panics part way never runs again.
        *ended = true;
        {
            let mut record = self.record();
            record.stopping = true;
            // Nothing is installed on a slot the run is giving up.
            if let Some(seeding) = record.seeding.take() {
                seeding.stop();
            }
            // Last: a call refused for the end finds no step left to start.
            self.frame.close(why.over());
        }
        // The caller on the line answers for itself.
        if !holding {
            self.frame.stop();
        }
        let leaving = self.leaving.lock().unwrap_or_else(|e| e.into_inner());
        // In line, not yet granted: the place is left, and a failure said.
        let unleft = match self.give_up() {
            true => self.world.free().err(),
            false => None,
        };
        drop(leaving);
        let mut turn = (!holding)
            .then(|| part("line", || self.wait_line(self.times.line)))
            .flatten();
        let (booted, process, joined) = {
            let record = self.record();
            (record.booted, record.process, record.joined)
        };
        // Whatever the quit does, the hold is renewed no more.
        self.record().keeper = None;
        let mut finished = Finished::default();
        if booted {
            let game = self.record().game.clone().unwrap_or_default();
            let quit = match process {
                Some(process) => part("quit", || {
                    (self.world.input()).and_then(|mut input| input.quit_known(process))
                }),
                None => Err(anyhow::anyhow!(
                    "slot {game}: the game this run launched never showed its process, so \
                     it can't be found to quit"
                )),
            };
            match quit {
                Ok(closed) => finished.closed = Some(closed),
                Err(e) => {
                    let process = process.map_or("unread".into(), |p| p.to_string());
                    let why = format!("slot {game}, process {process}: {e:#}");
                    eprintln!("zootr-mcp: the game may still be up: {why}");
                    finished.unclosed = Some(why);
                }
            }
        }
        if let Some(turn) = turn.as_mut() {
            *turn.line() = None;
        }
        finished.kept = match (joined, &why, &finished.unclosed) {
            (false, ..) => unleft.map(|e| format!("leaving the line failed: {e:#}")),
            (true, End::Lost, _) => Some("it was lost, so it isn't this run's".into()),
            (true, _, Some(_)) => Some(
                "a slot whose game may be up isn't given to another: it lapses by itself".into(),
            ),
            (true, ..) => match part("free", || self.world.free()) {
                Ok(()) => None,
                Err(e) => Some(format!("{e:#}")),
            },
        };
        finished.freed = joined && finished.kept.is_none();
        // Last: the game is quit and the turn free whatever becomes of it.
        finished.report = Some(self.report(&why, &finished));
        drop(ended);
        Ok(finished)
    }

    /// `finish` of the start `start`, on the line: the game quit, then the
    /// turn given back, then the report written with the player's
    /// `surprises`. Another start's `finish` is refused and the run goes on.
    pub fn finish(
        &self,
        line: &mut Option<crate::frame::Run>,
        start: &str,
        surprises: Vec<String>,
    ) -> Said {
        let running = self.record().checked.as_ref().map(|c| c.name.clone());
        if let Some(running) = running
            && running != start
        {
            let why = format!(
                "this run is {running}'s, not {start}'s: it was left running. If your own start was refused, \
                 your run never began: stop and report this refusal"
            );
            return Said::refused("another start", why);
        }
        if !self.record().joined {
            return crate::frame::no_run();
        }
        *line = None;
        self.log.surprised(surprises);
        match self.end(End::Finish, true) {
            Ok(finished) => {
                let said = match finished.unclosed.is_none() && finished.freed {
                    true => Said::done("finished", finished.to_string()),
                    false => Said::gave_up("failed", finished.to_string()),
                };
                let unwritten = (finished.report.as_ref()).and_then(|r| r.unwritten.as_ref());
                let why = match unwritten {
                    Some(why) => format!("{}; the report wasn't written: {why}", said.why),
                    None => said.why,
                };
                Said {
                    why,
                    evidence: Some(serde_json::json!(finished)),
                    ..said
                }
            }
            Err(said) => *said,
        }
    }

    /// Why the end under way ended the run: it closes the frame as soon
    /// as it holds `ended`.
    fn closed(&self) -> Said {
        loop {
            if let Some(over) = self.frame.over() {
                return over;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// The line once free: at once, or after a step that writes to the
    /// slot whatever it takes (a stopped seed ends at its next check, a
    /// boot at its own limit), or after `within` for anything else, the
    /// setup included. `None` once it's given up on.
    fn wait_line(&self, within: Duration) -> Option<crate::frame::Turn> {
        let start = Instant::now();
        loop {
            if let Some(turn) = self.frame.free() {
                return Some(turn);
            }
            let step = self.record().step;
            if ![Step::Seed, Step::Bake, Step::Boot].contains(&step) && start.elapsed() >= within {
                return None;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::future::pending;
    use std::time::Duration;

    use serde_json::{Value, json};
    use tokio::sync::oneshot;

    use crate::fake::{Act, Fakes};
    use crate::fake_world::{Client, FakeWorld, QUICK, Renewal, call, client, served};
    use crate::stream::Ended;
    use crate::world::Times;

    const SENSE: Duration = Duration::from_secs(10);
    const FULL: &str = "quit 4242";

    /// A run on a fake world, in play, served until `signal`.
    async fn playing(
        times: Times,
        signal: impl Future<Output = Ended> + Send + 'static,
    ) -> (
        Client,
        FakeWorld,
        tokio::task::JoinHandle<anyhow::Result<Ended>>,
    ) {
        let (said, client, world, serving) = started(times, signal).await;
        assert_eq!(said["kind"], "done", "{said}");
        (client, world, serving)
    }

    /// A run on a fake world, served until `signal`, with start's answer.
    async fn started(
        times: Times,
        signal: impl Future<Output = Ended> + Send + 'static,
    ) -> (
        Value,
        Client,
        FakeWorld,
        tokio::task::JoinHandle<anyhow::Result<Ended>>,
    ) {
        let (server, world) = served(SENSE, times);
        world.grant();
        let (client, _, serving) = client(server, signal).await;
        let said = call(&client, "start", json!({ "name": "fake-run" })).await;
        (said, client, world, serving)
    }

    fn count(world: &FakeWorld, what: &str) -> usize {
        world.log().iter().filter(|s| *s == what).count()
    }

    /// The log from the first quit on.
    fn ending(world: &FakeWorld) -> Vec<String> {
        let log = world.log();
        let at = log
            .iter()
            .position(|s| s.starts_with("quit"))
            .unwrap_or(log.len());
        log[at..].to_vec()
    }

    #[tokio::test]
    async fn finish_quits_the_game_then_frees_the_turn_and_ends_the_run() {
        let (client, world, serving) = playing(QUICK, pending()).await;
        while world.renewed() == 0 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let said = call(&client, "finish", json!({ "start": "fake-run" })).await;
        assert_eq!(
            (&said["kind"], &said["outcome"]),
            (&json!("done"), &json!("finished"))
        );
        assert_eq!(said["why"], "the game quit when asked; the turn is free");
        assert_eq!(said["evidence"]["closed"], "asked");
        assert_eq!(said["evidence"]["freed"], true);
        assert_eq!(ending(&world), [FULL, "free"]);
        assert!(!world.is_up());
        world.unkept().await;
        for tool in ["finish", "start", "state"] {
            let args = match tool {
                "start" => json!({ "name": "fake-run" }),
                "finish" => json!({ "start": "fake-run" }),
                _ => json!({}),
            };
            let again = call(&client, tool, args).await;
            assert_eq!(
                (&again["kind"], &again["outcome"]),
                (&json!("refused"), &json!("finished"))
            );
        }
        client.cancel().await.unwrap();
        serving.await.unwrap().unwrap();
        assert_eq!(
            ending(&world),
            [FULL, "free"],
            "the close ended nothing more"
        );
    }

    #[tokio::test]
    async fn a_second_starts_finish_leaves_the_first_run_going() {
        let (client, world, serving) = playing(QUICK, pending()).await;
        let second = call(&client, "start", json!({ "name": "fake-second" })).await;
        assert_eq!(second["outcome"], "another start", "{second}");
        let why = second["why"].as_str().unwrap();
        assert!(why.contains("your run never began"), "{second}");
        assert!(why.contains("don't call finish"), "{second}");
        assert!(why.contains("report this refusal"), "{second}");
        let wrong = call(&client, "finish", json!({ "start": "fake-second" })).await;
        assert_eq!(wrong["kind"], "refused", "{wrong}");
        assert_eq!(wrong["outcome"], "another start", "{wrong}");
        let why = wrong["why"].as_str().unwrap();
        assert!(why.contains("fake-run's"), "{wrong}");
        assert!(why.contains("left running"), "{wrong}");
        assert_eq!(count(&world, "free"), 0);
        assert!(world.is_up());
        let state = call(&client, "state", json!({})).await;
        assert_eq!(state["kind"], "done", "the first run still plays: {state}");
        let said = call(&client, "finish", json!({ "start": "fake-run" })).await;
        assert_eq!(said["outcome"], "finished", "{said}");
        assert_eq!(ending(&world), [FULL, "free"]);
        client.cancel().await.unwrap();
        serving.await.unwrap().unwrap();
    }

    #[tokio::test]
    async fn finish_with_no_run_is_refused() {
        let (server, world) = served(SENSE, QUICK);
        let (client, _, serving) = client(server, pending()).await;
        let said = call(&client, "finish", json!({ "start": "fake-run" })).await;
        assert_eq!(said["kind"], "refused");
        assert!(
            said["why"].as_str().unwrap().contains("call start"),
            "{said}"
        );
        client.cancel().await.unwrap();
        serving.await.unwrap().unwrap();
        assert!(world.log().is_empty());
    }

    #[tokio::test]
    async fn a_closed_input_quits_the_game_and_frees_the_turn_once() {
        let (client, world, serving) = playing(QUICK, pending()).await;
        client.cancel().await.unwrap();
        let ended = serving.await.unwrap().unwrap();
        assert_eq!(ended, Ended::Closed);
        assert_eq!(ending(&world), [FULL, "free"]);
    }

    /// A run in play ended by `signal`: how its game was quit.
    async fn signalled(signal: Ended) -> Vec<String> {
        let (send, signalled) = oneshot::channel();
        let signals = async move { signalled.await.unwrap() };
        let (_client, world, serving) = playing(QUICK, signals).await;
        send.send(signal).unwrap();
        serving.await.unwrap().unwrap();
        ending(&world)
    }

    #[tokio::test]
    async fn each_signal_quits_the_game_it_booted_then_frees_the_turn() {
        assert_eq!(signalled(Ended::Interrupted).await, [FULL, "free"]);
        assert_eq!(signalled(Ended::Terminated).await, [FULL, "free"]);
        assert_eq!(signalled(Ended::HungUp).await, [FULL, "free"]);
    }

    #[tokio::test]
    async fn signals_during_an_end_change_nothing_and_it_runs_once_with_the_first_ones_time() {
        let (server, world) = served(SENSE, QUICK);
        world.grant();
        let (client, ..) = client(server.clone(), pending()).await;
        let said = call(&client, "start", json!({ "name": "fake-run" })).await;
        assert_eq!(said["kind"], "done", "{said}");
        world.hold("quit");
        let first = tokio::spawn({
            let server = server.clone();
            async move { server.end(Ended::Closed).await }
        });
        world.seen(FULL).await;
        let later = [Ended::Terminated, Ended::HungUp, Ended::Interrupted];
        let later = later.map(|why| {
            let server = server.clone();
            tokio::spawn(async move { server.end(why).await })
        });
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(ending(&world), [FULL], "nothing more began");
        world.release("quit");
        let finished = first.await.unwrap().unwrap();
        assert!(finished.freed, "{finished}");
        for later in later {
            let said = later.await.unwrap().unwrap_err();
            assert_eq!(said.outcome, "stopped", "{said}");
            assert!(
                said.why.ends_with("the client closed the connection"),
                "{said}"
            );
        }
        assert_eq!(ending(&world), [FULL, "free"]);
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn an_end_that_panics_part_way_never_runs_again() {
        let (server, world) = served(SENSE, QUICK);
        world.grant();
        let (client, _, serving) = client(server.clone(), pending()).await;
        let said = call(&client, "start", json!({ "name": "fake-run" })).await;
        assert_eq!(said["kind"], "done", "{said}");
        world.panicking_quit();
        let crashed = server.end(Ended::Interrupted).await.unwrap_err();
        assert_eq!(crashed.outcome, "the tool crashed", "{crashed}");
        world.unkept().await;
        let again = server.end(Ended::Closed).await.unwrap_err();
        assert_eq!(again.outcome, "stopped", "{again}");
        assert!(again.why.ends_with("SIGINT"), "{again}");
        client.cancel().await.unwrap();
        serving.await.unwrap().unwrap();
        assert_eq!(ending(&world), [FULL], "one quit, and no free after it");
    }

    #[tokio::test]
    async fn the_hard_stop_finishes_the_run_once_and_later_calls_say_why() {
        let times = Times {
            minute: Duration::from_millis(10),
            past: Duration::from_millis(300),
            ..QUICK
        };
        let (client, world, serving) = playing(times, pending()).await;
        world.seen("free").await;
        assert_eq!(ending(&world), [FULL, "free"]);
        let said = call(&client, "state", json!({})).await;
        assert_eq!(
            (&said["kind"], &said["outcome"]),
            (&json!("refused"), &json!("past the box"))
        );
        client.cancel().await.unwrap();
        serving.await.unwrap().unwrap();
        assert_eq!(ending(&world), [FULL, "free"]);
    }

    #[tokio::test]
    async fn a_hard_stop_and_a_close_together_end_the_run_once() {
        let times = Times {
            minute: Duration::ZERO,
            past: Duration::ZERO,
            ..QUICK
        };
        // A box of no time is over as soon as Link is in play: the hard stop
        // may end the run before start's answer leaves, and start says so.
        let (said, client, world, serving) = started(times, pending()).await;
        assert!(
            said["kind"] == "done" || said["outcome"] == "past the box",
            "{said}"
        );
        client.cancel().await.unwrap();
        serving.await.unwrap().unwrap();
        world.seen("free").await;
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(
            (count(&world, FULL), count(&world, "free")),
            (1, 1),
            "{:?}",
            world.log()
        );
    }

    #[tokio::test]
    async fn a_worker_that_never_returns_still_has_its_game_ended() {
        let (server, world) = served(SENSE, QUICK);
        world.grant();
        world.hold("setup");
        let (client, _, serving) = client(server, pending()).await;
        let starting = tokio::spawn({
            let client = client.clone();
            async move { call(&client, "start", json!({ "name": "fake-run" })).await }
        });
        world.seen("setup").await;
        client.cancel().await.unwrap();
        let ended = tokio::time::timeout(SENSE, serving)
            .await
            .expect("the end didn't wait on");
        assert_eq!(ended.unwrap().unwrap(), Ended::Closed);
        assert_eq!(ending(&world), [FULL, "free"]);
        assert!(!world.is_up());
        world.release("setup");
        starting.abort();
    }

    #[tokio::test]
    async fn an_end_during_the_boot_waits_for_it_then_quits_its_game_before_the_free() {
        let (server, world) = served(SENSE, QUICK);
        world.grant();
        world.hold("booting");
        let (client, _, serving) = client(server, pending()).await;
        let starting = tokio::spawn({
            let client = client.clone();
            async move { call(&client, "start", json!({ "name": "fake-run" })).await }
        });
        world.seen("boot").await;
        client.cancel().await.unwrap();
        // Past the line's time: anything but a bake or a boot is given up on by now.
        tokio::time::sleep(QUICK.line * 2).await;
        assert!(
            !world
                .log()
                .iter()
                .any(|s| s == "free" || s.starts_with("quit")),
            "{:?}",
            world.log()
        );
        world.release("booting");
        serving.await.unwrap().unwrap();
        assert_eq!(ending(&world), [FULL, "free"]);
        assert!(!world.is_up());
        starting.abort();
    }

    /// Waits until `state` is refused with `outcome`: its end has begun.
    async fn refused_with(client: &Client, outcome: &str) {
        let refused = async {
            while call(client, "state", json!({})).await["outcome"] != outcome {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        let refused = tokio::time::timeout(SENSE, refused).await;
        refused.unwrap_or_else(|_| panic!("no call was refused with {outcome}"));
    }

    /// A start whose boot finds another holder's game up while `end`,
    /// which says `outcome`, waits for it. Its answer, the world and the
    /// server.
    async fn up_in_the_boot_while(
        end: impl AsyncFnOnce(crate::Server, FakeWorld),
        outcome: &str,
    ) -> (Value, FakeWorld, crate::Server) {
        let (server, world) = served(SENSE, QUICK);
        world.grant();
        world.hold("boot");
        let (client, ..) = client(server.clone(), pending()).await;
        let starting = tokio::spawn({
            let client = client.clone();
            async move { call(&client, "start", json!({ "name": "fake-run" })).await }
        });
        world.seen("boot").await;
        world.up();
        end(server.clone(), world.clone()).await;
        refused_with(&client, outcome).await;
        tokio::time::sleep(QUICK.line * 2).await;
        world.release("boot");
        let said = tokio::time::timeout(SENSE, starting).await;
        let said = said
            .expect("the end and the boot waited for each other")
            .unwrap();
        (said, world, server)
    }

    #[tokio::test]
    async fn a_boot_that_finds_a_game_up_while_an_end_waits_lets_the_end_go_and_quits_nothing() {
        let closed = async |server: crate::Server, _: FakeWorld| {
            tokio::spawn(async move { server.end(Ended::Closed).await });
        };
        let (said, world, _) = up_in_the_boot_while(closed, "stopped").await;
        assert_eq!(said["outcome"], "stopped", "{said}");
        world.seen("free").await;
        let log = world.log();
        assert!(!log.iter().any(|s| s.starts_with("quit")), "{log:?}");
        assert_eq!(log.iter().filter(|s| *s == "free").count(), 1, "{log:?}");
        let lost = async |_: crate::Server, world: FakeWorld| world.lose();
        let (said, world, server) = up_in_the_boot_while(lost, "turn lost").await;
        assert_eq!(said["outcome"], "turn lost", "{said}");
        // A later end answers at once only once the first is done.
        let later = tokio::time::timeout(SENSE, server.end(Ended::Closed)).await;
        assert_eq!(
            later.expect("the lost end finished").unwrap_err().outcome,
            "turn lost"
        );
        let log = world.log();
        assert!(
            !log.iter().any(|s| s.starts_with("quit") || s == "free"),
            "{log:?}"
        );
    }

    #[tokio::test]
    async fn renewals_that_cant_reach_the_queue_dont_end_the_run_and_a_refusal_does() {
        let (client, world, serving) = playing(QUICK, pending()).await;
        world.renewals(Renewal::Unreached);
        tokio::time::sleep(Duration::from_millis(300)).await;
        let said = call(&client, "state", json!({})).await;
        assert_eq!(said["kind"], "done", "{said}");
        assert_eq!(ending(&world), Vec::<String>::new());
        world.renewals(Renewal::Refused);
        world.seen(FULL).await;
        let said = call(&client, "state", json!({})).await;
        assert_eq!(said["outcome"], "turn lost", "{said}");
        client.cancel().await.unwrap();
        serving.await.unwrap().unwrap();
        assert_eq!(ending(&world), [FULL]);
    }

    #[tokio::test]
    async fn a_turn_lost_while_the_seed_builds_installs_nothing_and_starts_no_step() {
        let (server, world) = served(SENSE, QUICK);
        world.grant();
        world.hold("seed");
        let (client, _, serving) = client(server, pending()).await;
        let starting = tokio::spawn({
            let client = client.clone();
            async move { call(&client, "start", json!({ "name": "fake-run" })).await }
        });
        world.seen("seed").await;
        world.lose();
        // The queue's refusal reaches the run through the keeper: wait for the run's end.
        refused_with(&client, "turn lost").await;
        world.release("seed");
        let said = starting.await.unwrap();
        assert_eq!(said["outcome"], "turn lost", "{said}");
        let said = call(&client, "state", json!({})).await;
        assert_eq!(said["outcome"], "turn lost", "{said}");
        client.cancel().await.unwrap();
        world.seen("stopped").await;
        serving.await.unwrap().unwrap();
        let log = world.log();
        assert!(
            !log.iter()
                .any(|s| ["bake", "boot", "free"].contains(&s.as_str())),
            "{log:?}"
        );
    }

    /// A start on a fresh fake world, granted, with `step` held, once it
    /// has come.
    async fn held_at(
        step: &'static str,
        seen: &str,
    ) -> (
        crate::Server,
        FakeWorld,
        tokio::task::JoinHandle<Value>,
        Client,
    ) {
        let (server, world) = served(SENSE, QUICK);
        world.grant();
        world.hold(step);
        let (client, ..) = client(server.clone(), pending()).await;
        let starting = tokio::spawn({
            let client = client.clone();
            async move { call(&client, "start", json!({ "name": "fake-run" })).await }
        });
        world.seen(seen).await;
        (server, world, starting, client)
    }

    #[tokio::test]
    async fn an_end_waits_for_the_seed_to_stop_before_it_frees_the_turn() {
        let (server, world, starting, client) = held_at("seed", "seed").await;
        let ending = tokio::spawn(async move { server.end(Ended::Closed).await });
        refused_with(&client, "stopped").await;
        tokio::time::sleep(QUICK.line * 2).await;
        assert!(!world.log().contains(&"free".into()), "{:?}", world.log());
        world.release("seed");
        assert!(ending.await.unwrap().unwrap().freed);
        assert_eq!(starting.await.unwrap()["outcome"], "stopped");
        world.seen("stopped").await;
        let log = world.log();
        let at = |what: &str| log.iter().position(|s| s == what).unwrap();
        assert!(at("stopped") < at("free"), "{log:?}");
    }

    #[tokio::test]
    async fn a_hold_kept_once_an_end_is_under_way_stops_being_renewed() {
        let (server, world, starting, _client) = held_at("keep", "keep FakeSlot").await;
        let ended = server.end(Ended::Closed).await.unwrap();
        assert!(ended.freed, "{ended}");
        world.release("keep");
        assert_eq!(starting.await.unwrap()["outcome"], "stopped");
        world.unkept().await;
    }

    fn quits(world: &FakeWorld) -> Vec<String> {
        let log = world.log();
        log.into_iter().filter(|s| s.starts_with("quit")).collect()
    }

    #[tokio::test]
    async fn an_end_during_the_bake_starts_no_boot() {
        let (server, world, starting, client) = held_at("bake", "bake").await;
        let ending = tokio::spawn(async move { server.end(Ended::Closed).await });
        refused_with(&client, "stopped").await;
        tokio::time::sleep(QUICK.line * 2).await;
        world.release("bake");
        assert!(ending.await.unwrap().unwrap().freed);
        let said = starting.await.unwrap();
        assert_eq!(said["outcome"], "stopped", "{said}");
        let log = world.log();
        let bake = log.iter().position(|s| s == "bake").unwrap();
        assert!(!log[bake..].contains(&"input".into()), "{log:?}");
        assert!(!log.contains(&"boot".into()), "{log:?}");
    }

    #[tokio::test]
    async fn a_boot_refused_before_its_launch_quits_nothing_and_frees_the_turn() {
        let (_, world, starting, _client) = held_at("boot", "boot").await;
        world.up();
        world.release("boot");
        let said = starting.await.unwrap();
        assert_eq!(said["outcome"], "a game is up", "{said}");
        world.seen("free").await;
        let log = world.log();
        assert_eq!(log.iter().filter(|s| *s == "free").count(), 1, "{log:?}");
        assert_eq!(quits(&world), Vec::<String>::new());
    }

    #[tokio::test]
    async fn no_end_quits_another_holder_s_game() {
        let idle = Times {
            past: Duration::from_millis(200),
            ..QUICK
        };
        for (end, times) in [
            ("finish", QUICK),
            ("closed", QUICK),
            ("lost", QUICK),
            ("idle", idle),
        ] {
            let (server, world) = served(SENSE, times);
            world.grant();
            world.failing_seed();
            let (client, ..) = client(server.clone(), pending()).await;
            let said = call(&client, "start", json!({ "name": "fake-run" })).await;
            assert_eq!(said["outcome"], "failed", "{said}");
            world.up();
            match end {
                "finish" => {
                    let said = call(&client, "finish", json!({ "start": "fake-run" })).await;
                    assert_eq!(said["outcome"], "finished", "{said}");
                }
                "closed" => assert!(server.end(Ended::Closed).await.unwrap().freed),
                "lost" => {
                    world.lose();
                    refused_with(&client, "turn lost").await;
                    let over = server.end(Ended::Closed).await.unwrap_err();
                    assert_eq!(over.outcome, "turn lost", "{over}");
                }
                _ => world.seen("free").await,
            }
            assert_eq!(quits(&world), Vec::<String>::new(), "{end}");
            assert!(world.is_up(), "{end}");
            client.cancel().await.unwrap();
        }
    }

    #[tokio::test]
    async fn start_behind_a_stuck_verb_answers_stopped_while_the_verb_is_stuck() {
        let (server, _) = served(SENSE, QUICK);
        let (run, fakes) = Fakes::run([Act::Stuck]);
        server.hold(run).await;
        let (client, ..) = client(server.clone(), pending()).await;
        let state = tokio::spawn({
            let client = client.clone();
            async move { call(&client, "state", json!({})).await }
        });
        fakes.entered().await;
        let starting = tokio::spawn({
            let client = client.clone();
            async move { call(&client, "start", json!({ "name": "fake-run" })).await }
        });
        tokio::time::sleep(QUICK.line).await;
        let _ = server.end(Ended::Closed).await;
        let said = tokio::time::timeout(Duration::from_secs(2), starting).await;
        let said = said
            .expect("start answered while the verb was stuck")
            .unwrap();
        assert_eq!(said["outcome"], "stopped", "{said}");
        assert!(!state.is_finished(), "the verb is still stuck");
        fakes.release();
        state.await.unwrap();
        client.cancel().await.unwrap();
    }

    #[test]
    fn finish_on_the_line_while_another_end_waits_for_it_answers_with_that_end() {
        let world = FakeWorld::new();
        let frame = std::sync::Arc::new(crate::frame::Frame::default());
        let runner = crate::run::Runner::new(
            std::sync::Arc::new(world.clone()),
            frame.clone(),
            QUICK,
            SENSE,
            world.files(),
        );
        let runner = std::sync::Arc::new(runner);
        {
            let mut record = runner.record();
            // A bake on the line: the end waits for it without limit.
            (record.joined, record.step) = (true, crate::run::Step::Bake);
        }
        let mut turn = frame.free().expect("the line is free");
        let lost = std::thread::spawn({
            let runner = runner.clone();
            move || runner.end(super::End::Lost, false)
        });
        while runner.ended.try_lock().is_ok() {
            std::thread::yield_now();
        }
        let (send, said) = std::sync::mpsc::channel();
        std::thread::spawn({
            let runner = runner.clone();
            move || {
                send.send(runner.finish(turn.line(), "fake-run", vec![]))
                    .unwrap()
            }
        });
        let said = said.recv_timeout(Duration::from_secs(5));
        let said = said.expect("finish answered while the end waited for its line");
        assert_eq!(said.outcome, "turn lost", "{said}");
        let lost = lost.join().unwrap().unwrap();
        assert!(!lost.freed, "{lost}");
    }

    #[tokio::test]
    async fn an_end_while_start_is_in_line_leaves_the_line_once() {
        let (server, world) = served(SENSE, QUICK);
        let (client, _, serving) = client(server, pending()).await;
        let starting = tokio::spawn({
            let client = client.clone();
            async move { call(&client, "start", json!({ "name": "fake-run" })).await }
        });
        world.seen("wait").await;
        client.cancel().await.unwrap();
        assert_eq!(serving.await.unwrap().unwrap(), Ended::Closed);
        let log = world.log();
        assert_eq!(log.iter().filter(|s| *s == "free").count(), 1, "{log:?}");
        assert!(
            !log.iter()
                .any(|s| s.starts_with("quit") || s.starts_with("keep")),
            "{log:?}"
        );
        starting.abort();
    }

    #[tokio::test]
    async fn a_place_in_line_that_cant_be_left_is_said() {
        let (server, world) = served(SENSE, QUICK);
        world.failing_free();
        let (client, ..) = client(server.clone(), pending()).await;
        let starting = tokio::spawn({
            let client = client.clone();
            async move { call(&client, "start", json!({ "name": "fake-run" })).await }
        });
        world.seen("wait").await;
        let finished = server.end(Ended::Closed).await.unwrap();
        let kept = finished.kept.expect("the failed leave is said");
        assert!(kept.contains("the fake queue is down"), "{kept}");
        assert!(!finished.freed);
        starting.abort();
        // The fake's wait is still on its thread: let it go.
        world.grant();
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn a_game_that_wont_quit_keeps_the_turn_and_finish_says_both() {
        let (client, world, _) = playing(QUICK, pending()).await;
        world.failing_quit();
        let said = call(&client, "finish", json!({ "start": "fake-run" })).await;
        assert_eq!(
            (&said["kind"], &said["outcome"]),
            (&json!("gave up"), &json!("failed")),
            "{said}"
        );
        let why = said["why"].as_str().unwrap();
        assert!(why.contains("the fake game won't quit"), "{said}");
        assert!(why.contains("the turn is still held"), "{said}");
        assert_eq!(count(&world, "free"), 0, "{:?}", world.log());
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn a_turn_that_cant_be_freed_is_said() {
        let (client, world, _) = playing(QUICK, pending()).await;
        world.failing_free();
        let said = call(&client, "finish", json!({ "start": "fake-run" })).await;
        assert_eq!(said["outcome"], "failed", "{said}");
        assert_eq!(said["evidence"]["freed"], false, "{said}");
        assert_eq!(said["evidence"]["kept"], "the fake queue is down", "{said}");
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn a_failed_boot_left_with_no_start_ends_the_run_once_its_wait_is_past() {
        let times = Times {
            past: Duration::from_millis(300),
            ..QUICK
        };
        let (server, world) = served(SENSE, times);
        world.grant();
        world.failing(1);
        let (client, _, serving) = client(server, pending()).await;
        let said = call(&client, "start", json!({ "name": "fake-run" })).await;
        assert_eq!(said["outcome"], "failed", "{said}");
        world.seen("free").await;
        assert_eq!(ending(&world), [FULL, "free"]);
        let said = call(&client, "state", json!({})).await;
        assert_eq!(said["outcome"], "idle", "{said}");
        client.cancel().await.unwrap();
        serving.await.unwrap().unwrap();
        assert_eq!(ending(&world), [FULL, "free"]);
    }

    #[tokio::test]
    async fn a_lost_turn_quits_the_game_frees_nothing_and_later_calls_say_why() {
        let (client, world, serving) = playing(QUICK, pending()).await;
        world.lose();
        world.seen(FULL).await;
        let said: Value = call(&client, "state", json!({})).await;
        assert_eq!(
            (&said["kind"], &said["outcome"]),
            (&json!("refused"), &json!("turn lost"))
        );
        let finish = call(&client, "finish", json!({ "start": "fake-run" })).await;
        assert_eq!(finish["outcome"], "turn lost");
        client.cancel().await.unwrap();
        serving.await.unwrap().unwrap();
        assert_eq!(ending(&world), [FULL]);
    }
}
