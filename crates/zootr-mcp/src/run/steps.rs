//! `start`'s steps, from reading the start to its setup, each done once.

use std::sync::Arc;

use zootr_game::progress::Stopper;
use zootr_live::play::boot::Unbooted;

use super::{Runner, Step, Stepped};
use crate::build::WrongBuild;
use crate::end::End;
use crate::frame::Run;
use crate::said::Said;

impl Runner {
    pub(super) fn read(&self, name: &str) -> Stepped {
        if let Some(why) = self.world.refuses() {
            return Err(Said::refused("off Linux", why).into());
        }
        let checked = self.world.read(name, &self.shots.files().build);
        let checked = checked.map_err(|e| {
            let outcome = match e.is::<WrongBuild>() {
                true => "wrong build",
                false => "bad start",
            };
            Said::refused(outcome, format!("{e:#}"))
        })?;
        let mut record = self.record();
        record.checked = Some(Arc::new(checked));
        record.step = Step::Queue;
        Ok(())
    }

    /// Join the line, wait for a slot, and hold it: done only once the
    /// game is named, its hold kept, its loss watched and the slot found
    /// empty.
    pub(super) fn queue(self: &Arc<Self>) -> Stepped {
        if !self.record().joined {
            let note = self.checked().note.clone();
            // The game it first kept, else the one its start names.
            let named = self.record().named.clone();
            let named = named.or_else(|| self.checked().on.clone());
            let joined = self.world.join(&note, named.as_deref());
            let mut record = self.record();
            joined.map_err(|e| failed("joining the line", e))?;
            record.joined = true;
            // A cancel or an end that came while joining found nothing to leave.
            if record.given_up {
                record.joined = false;
                drop(record);
                return Err(self.leave().into());
            }
        }
        let granted = self.world.wait();
        let game = {
            let mut record = self.record();
            if record.given_up {
                // The leaving was done by whoever left first.
                let ours = std::mem::take(&mut record.joined);
                let cancelled = record.cancelled();
                drop(record);
                return Err(match ours {
                    true => self.leave(),
                    false => cancelled,
                }
                .into());
            }
            match granted {
                Ok(game) => {
                    record.game = Some(game.clone());
                    game
                }
                Err(e) => {
                    drop(record);
                    return Err(self.ungranted(failed("waiting for a slot", e)));
                }
            }
        };
        self.record().named.get_or_insert_with(|| game.clone());
        let kept = match self.world.keep(&game) {
            Ok(kept) => kept,
            Err(e) => return Err(self.ungranted(failed("holding the slot", e))),
        };
        {
            let mut record = self.record();
            // An end under way gave the turn back: the hold dropped here is never renewed.
            if record.stopping {
                return Err(self
                    .frame
                    .over()
                    .unwrap_or_else(|| record.cancelled())
                    .into());
            }
            record.keeper = Some(kept.stop);
        }
        // A run that can't keep its files can't play: the slot goes back.
        // Slow when old runs are pruned, so only once the hold is kept.
        if let Err(e) = self.shots.claim() {
            let files = self.shots.files();
            let what = format!(
                "keeping the run's files in {}",
                files.plays.join(&files.run).display()
            );
            return Err(self.ungranted(failed(&what, e)));
        }
        let (runner, lost) = (self.clone(), kept.lost);
        std::thread::spawn(move || {
            // Closed with nothing once the keeper stops.
            if lost.recv().is_ok() {
                let _ = runner.end(End::Lost, false);
            }
        });
        match self.world.input().map(|input| input.running()) {
            Ok(false) => {
                self.next(Step::Seed);
                let runner = self.clone();
                std::thread::spawn(move || runner.idle());
                Ok(())
            }
            Ok(true) => Err(self.game_up()),
            Err(e) => Err(self.ungranted(failed(&format!("reaching slot {game}"), e))),
        }
    }

    /// A grant that couldn't be made whole: its hold no longer renewed and
    /// its turn freed, so the next start joins again.
    fn ungranted(&self, said: Said) -> Box<Said> {
        {
            let mut record = self.record();
            (record.keeper, record.game, record.joined) = (None, None, false);
        }
        let freed = match self.world.free() {
            Ok(()) => "the turn is free: call start to join the line again".to_owned(),
            Err(e) => format!("freeing the turn failed: {e:#}"),
        };
        let why = format!("{}; {freed}", said.why);
        Box::new(Said { why, ..said })
    }

    /// Leave the line, and say how that went.
    pub(super) fn leave(&self) -> Said {
        match self.world.free() {
            Ok(()) => Said::gave_up("cancelled", "left the line"),
            Err(e) => Said::gave_up("cancelled", format!("leaving the line failed: {e:#}")),
        }
    }

    /// The run ended, as the granted slot has a game up this run can't quit:
    /// another's, its turn freed, or its own with no process to find it by.
    fn game_up(&self) -> Box<Said> {
        let (game, launched) = {
            let record = self.record();
            (record.game.clone().unwrap_or_default(), record.booted)
        };
        let ended = self.end(End::GameUp(game.clone()), true);
        let turn = ended.map_or_else(|said| said.why, |finished| finished.to_string());
        let whose = match launched {
            true => "still has the game this run launched up, and its process was never read, so",
            false => "already has a game up, and this run didn't boot it, so",
        };
        let why = format!("slot {game} {whose} it wasn't touched: {turn}");
        Said::gave_up("a game is up", why).into()
    }

    pub(super) fn seed(&self) -> Stepped {
        let stopper = |stopper: Stopper| {
            let mut record = self.record();
            if record.stopping {
                stopper.stop();
            }
            record.seeding = Some(stopper);
        };
        let seed = self.world.seed(&self.checked(), &stopper);
        self.record().seeding = None;
        let seed = seed.map_err(|e| Said::gave_up("failed", format!("the seed: {e:#}")))?;
        let mut record = self.record();
        record.seed = Some(seed);
        record.step = Step::Bake;
        Ok(())
    }

    pub(super) fn bake(&self) -> Stepped {
        let baked = self.world.bake();
        baked.map_err(|e| Said::gave_up("failed", format!("building the game: {e:#}")))?;
        self.next(Step::Boot);
        Ok(())
    }

    pub(super) fn boot(&self, line: &mut Option<Run>) -> Stepped {
        let failed = |e: anyhow::Error| Said::gave_up("failed", format!("booting: {e:#}"));
        let mut input = self.world.input().map_err(failed)?;
        if input.running() {
            // Only a game this run launched, its process still serving it, is quit.
            // The record is free while the quit runs: an end reads it.
            let process = self.record().process;
            if let Some(process) = process {
                input.quit_known(process).map_err(failed)?;
            }
            if input.running() {
                return Err(self.game_up());
            }
        }
        {
            let mut record = self.record();
            if record.stopping {
                return Err(record.cancelled().into());
            }
            (record.booted, record.process) = (false, None);
        }
        let save = self.checked().save.clone();
        let launched = |process| {
            let mut record = self.record();
            (record.booted, record.process) = (true, process);
        };
        match self.world.boot(&mut input, save.as_deref()) {
            Ok(process) => launched(process),
            Err(Unbooted::Refused(_)) if input.running() => return Err(self.game_up()),
            Err(Unbooted::Refused(e)) => return Err(failed(e).into()),
            Err(Unbooted::Failed { error, process }) => {
                launched(process);
                return Err(failed(error).into());
            }
        }
        let (reach, known) = self.world.reach().map_err(failed)?;
        *line = Some(self.frame.run(reach, known));
        self.next(Step::Setup);
        Ok(())
    }

    pub(super) fn setup(&self) -> Stepped {
        let done = self.world.setup(&self.checked());
        let done = done.map_err(|e| Said::gave_up("failed", format!("the setup: {e:#}")))?;
        let mut record = self.record();
        record.setup = done;
        record.step = Step::Play;
        Ok(())
    }
}

/// A step that failed with `e` while doing `what`.
fn failed(what: &str, e: anyhow::Error) -> Said {
    Said::gave_up("failed", format!("{what}: {e:#}"))
}
#[cfg(test)]
mod tests {
    use std::future::pending;
    use std::time::Duration;

    use serde_json::json;

    use super::super::tests::named;
    use crate::fake_world::{QUICK, SLOT, call, client, served, served_as};

    const SENSE: Duration = Duration::from_secs(10);

    #[tokio::test]
    async fn after_a_boot_that_failed_start_boots_again_with_no_second_join_or_seed() {
        let (server, world) = served(SENSE, QUICK);
        world.grant();
        world.failing(1);
        let (client, ..) = client(server, pending()).await;
        let failed = call(&client, "start", named("fake-run")).await;
        assert_eq!(failed["kind"], "gave up", "{failed}");
        assert!(
            failed["why"].as_str().unwrap().contains("quit before play"),
            "{failed}"
        );
        let said = call(&client, "start", named("fake-run")).await;
        assert_eq!(said["kind"], "done", "{said}");
        let order = [
            "read",
            "join",
            "wait",
            "keep FakeSlot",
            "input",
            "seed",
            "bake",
            "input",
            "boot",
            "input",
            "boot",
            "setup",
        ];
        assert_eq!(world.log(), order);
        client.cancel().await.unwrap();
    }

    /// It was said to be a game this run didn't boot.
    #[tokio::test]
    async fn a_game_this_run_launched_and_cant_find_is_said_to_be_its_own() {
        let (server, world) = served(SENSE, QUICK);
        world.grant();
        world.unread_boot();
        let (client, ..) = client(server, pending()).await;
        let failed = call(&client, "start", named("fake-run")).await;
        assert_eq!(failed["kind"], "gave up", "{failed}");
        let said = call(&client, "start", named("fake-run")).await;
        assert_eq!(said["outcome"], "a game is up", "{said}");
        let why = said["why"].as_str().unwrap();
        assert!(why.contains("the game this run launched up"), "{said}");
        assert!(!why.contains("didn't boot it"), "{said}");
        client.cancel().await.unwrap();
        assert!(world.is_up());
        assert_eq!(world.log().iter().filter(|s| *s == "free").count(), 0);
    }

    /// The step stayed where it was, so no start after it booted again.
    #[tokio::test]
    async fn a_game_that_quits_before_play_is_booted_again_by_the_next_start() {
        for step in ["setup", "in play"] {
            let (server, world) = served(SENSE, QUICK);
            world.grant();
            match step {
                "setup" => world.hold("setup"),
                _ => world.crash_once_set_up(),
            }
            let (client, ..) = client(server, pending()).await;
            let started = tokio::spawn({
                let client = client.clone();
                async move { call(&client, "start", named("fake-run")).await }
            });
            world.seen("setup").await;
            if step == "setup" {
                world.crash();
                world.release("setup");
            }
            let said = started.await.unwrap();
            assert_eq!(said["kind"], "gave up", "{step}: {said}");
            assert!(
                said["why"].as_str().unwrap().contains("no fake game runs"),
                "{step}: {said}"
            );
            let said = call(&client, "start", named("fake-run")).await;
            assert_eq!(said["kind"], "done", "{step}: {said}");
            let log = world.log();
            let count = |what: &str| log.iter().filter(|s| *s == what).count();
            assert_eq!((count("boot"), count("setup")), (2, 2), "{step}: {log:?}");
            assert_eq!((count("join"), count("seed")), (1, 1), "{step}: {log:?}");
            client.cancel().await.unwrap();
        }
    }

    #[tokio::test]
    async fn a_slot_with_a_game_up_gives_up_frees_the_turn_names_the_slot_and_quits_nothing() {
        let (server, world) = served(SENSE, QUICK);
        world.up();
        world.grant();
        let (client, ..) = client(server, pending()).await;
        let said = call(&client, "start", named("fake-run")).await;
        assert_eq!(
            (&said["kind"], &said["outcome"]),
            (&json!("gave up"), &json!("a game is up"))
        );
        let why = said["why"].as_str().unwrap();
        assert!(
            why.contains(SLOT) && why.contains("the turn is free"),
            "{said}"
        );
        assert_eq!(
            world.log(),
            ["read", "join", "wait", "keep FakeSlot", "input", "free"]
        );
        assert!(world.is_up(), "the game that was up stays up");
        let again = call(&client, "start", named("fake-run")).await;
        assert_eq!(again["kind"], "refused", "{again}");
        client.cancel().await.unwrap();
        assert!(!world.log().iter().any(|s| s.starts_with("quit")));
    }

    #[tokio::test]
    async fn a_game_up_after_the_grant_and_before_the_boot_is_never_quit() {
        let (server, world) = served(SENSE, QUICK);
        world.grant();
        world.hold("bake");
        let (client, ..) = client(server, pending()).await;
        let started = tokio::spawn({
            let client = client.clone();
            async move { call(&client, "start", named("fake-run")).await }
        });
        world.seen("bake").await;
        world.up();
        world.release("bake");
        let said = started.await.unwrap();
        assert_eq!(
            (&said["kind"], &said["outcome"]),
            (&json!("gave up"), &json!("a game is up"))
        );
        let again = call(&client, "start", named("fake-run")).await;
        assert_eq!(again["kind"], "refused", "{again}");
        client.cancel().await.unwrap();
        assert!(world.is_up(), "the other game stays up");
        assert!(
            !world.log().iter().any(|s| s.starts_with("quit")),
            "{:?}",
            world.log()
        );
        assert_eq!(world.log().iter().filter(|s| *s == "free").count(), 1);
    }

    #[tokio::test]
    async fn a_seed_installed_but_not_recorded_is_said_in_the_evidence_not_failed() {
        let (server, world) = served(SENSE, QUICK);
        world.grant();
        world.unrecorded();
        let (client, ..) = client(server, pending()).await;
        let said = call(&client, "start", named("fake-run")).await;
        assert_eq!(said["kind"], "done", "{said}");
        let warnings = &said["evidence"]["warnings"];
        assert_eq!(
            warnings,
            &json!(["not in the history: the fake history is full"])
        );
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn a_hold_that_cant_be_kept_frees_the_turn_and_the_next_start_joins_again_for_its_slot() {
        let (server, world) = served(SENSE, QUICK);
        world.grant();
        world.failing_keep(true);
        let (client, ..) = client(server, pending()).await;
        let said = call(&client, "start", named("fake-run")).await;
        assert_eq!(
            (&said["kind"], &said["outcome"]),
            (&json!("gave up"), &json!("failed"))
        );
        assert!(
            said["why"]
                .as_str()
                .unwrap()
                .contains("call start to join the line again"),
            "{said}"
        );
        world.failing_keep(false);
        let said = call(&client, "start", named("fake-run")).await;
        assert_eq!(said["kind"], "done", "{said}");
        let log = world.log();
        let joins = log.iter().filter(|s| *s == "join").count();
        assert_eq!(joins, 2, "{log:?}");
        // The process plays the game it first kept: it rejoins for that one.
        let rejoined = ["free", "join on FakeSlot", "join", "wait", "keep FakeSlot"];
        assert_eq!(log[..4], ["read", "join", "wait", "keep FakeSlot"]);
        assert_eq!(log[4..9], rejoined, "{log:?}");
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn a_start_that_names_its_game_joins_the_line_for_it() {
        let (server, world) = served(SENSE, QUICK);
        world.grant();
        let (client, ..) = client(server, pending()).await;
        let said = call(&client, "start", named("fake-on")).await;
        assert_eq!(said["kind"], "done", "{said}");
        let log = world.log();
        assert_eq!(log[..3], ["read", "join on FakeGame", "join"], "{log:?}");
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn a_run_that_cant_keep_its_files_frees_the_turn_and_the_next_start_joins_again() {
        let (server, world) = served(SENSE, QUICK);
        world.grant();
        let files = world.files();
        let folder = files.plays.join(&files.run);
        // A file where the run's folder goes: it can't be made.
        std::fs::create_dir_all(&files.plays).unwrap();
        std::fs::write(&folder, "fake").unwrap();
        let (client, ..) = client(server, pending()).await;
        let said = call(&client, "start", named("fake-run")).await;
        assert_eq!(
            (&said["kind"], &said["outcome"]),
            (&json!("gave up"), &json!("failed"))
        );
        let why = said["why"].as_str().unwrap();
        assert!(why.contains(&folder.display().to_string()), "{said}");
        assert!(why.contains("call start to join the line again"), "{said}");
        world.unkept().await;
        assert!(
            world.log().contains(&"free".to_owned()),
            "{:?}",
            world.log()
        );
        std::fs::remove_file(&folder).unwrap();
        let said = call(&client, "start", named("fake-run")).await;
        assert_eq!(said["kind"], "done", "{said}");
        let joins = world.log().iter().filter(|s| *s == "join").count();
        assert_eq!(joins, 2, "{:?}", world.log());
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn an_end_after_the_keep_and_its_pruning_leaves_no_hold_kept() {
        let (server, world) = served(SENSE, QUICK);
        world.grant();
        // The step after the claim and its pruning: the end comes there.
        world.hold("input");
        let (client, ..) = client(server.clone(), pending()).await;
        let started = tokio::spawn({
            let client = client.clone();
            async move { call(&client, "start", named("fake-run")).await }
        });
        world.seen("input").await;
        let ending = tokio::spawn(async move { server.end(crate::Ended::Closed).await });
        world.seen("free").await;
        world.release("input");
        let said = started.await.unwrap();
        assert_ne!(said["kind"], "done", "{said}");
        ending.await.unwrap().unwrap();
        world.unkept().await;
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn a_start_for_another_build_is_refused_and_nothing_is_joined() {
        let (server, world) = served(SENSE, QUICK);
        let (client, ..) = client(server, pending()).await;
        let said = call(&client, "start", named("fake-other")).await;
        assert_eq!(
            (&said["kind"], &said["outcome"]),
            (&json!("refused"), &json!("wrong build"))
        );
        let why = "start fake-other is for build fake-branch and this server is main's: \
            the lead runs `zootr-mcp check fake-other`, then dispatches again";
        assert_eq!(said["why"], why, "{said}");
        client.cancel().await.unwrap();
        assert_eq!(world.log(), ["read"]);
    }

    #[tokio::test]
    async fn a_start_for_another_build_is_wrong_build_even_with_names_this_build_refuses() {
        let (server, world) = served(SENSE, QUICK);
        let (client, ..) = client(server, pending()).await;
        let said = call(&client, "start", named("fake-other-bad")).await;
        assert_eq!(said["outcome"], "wrong build", "{said}");
        let why = "start fake-other-bad is for build fake-branch and this server is main's: \
            the lead runs `zootr-mcp check fake-other-bad`, then dispatches again";
        assert_eq!(said["why"], why, "{said}");
        client.cancel().await.unwrap();
        assert_eq!(world.log(), ["read"]);
    }

    #[tokio::test]
    async fn a_start_for_the_servers_own_build_goes_on() {
        let build = crate::Build::new(Some("fake-branch".into()), None);
        let (server, world) = served_as(SENSE, QUICK, build);
        world.grant();
        let (client, ..) = client(server, pending()).await;
        let said = call(&client, "start", named("fake-other")).await;
        assert_eq!(said["kind"], "done", "{said}");
        client.cancel().await.unwrap();
    }

    #[tokio::test]
    async fn a_bad_start_is_refused_with_why_and_nothing_is_joined() {
        let (server, world) = served(SENSE, QUICK);
        let (client, ..) = client(server, pending()).await;
        let said = call(&client, "start", named("fake-bad")).await;
        assert_eq!(
            (&said["kind"], &said["outcome"]),
            (&json!("refused"), &json!("bad start"))
        );
        assert!(
            said["why"]
                .as_str()
                .unwrap()
                .contains("FakeItem isn't an item"),
            "{said}"
        );
        client.cancel().await.unwrap();
        assert_eq!(world.log(), ["read"]);
    }
}
