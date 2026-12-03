//! The frame every tool runs in: one call at a time in the order they
//! came, each on a worker thread within its budget, a crash caught.

use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use tokio::sync::{Mutex, OwnedMutexGuard, oneshot, watch};
use zootr::dev::Dev;
use zootr::dev::status::Stated;
use zootr::live::{self, Deadline};

use crate::said::Said;

/// A sense's budget.
pub const SENSE: Duration = Duration::from_secs(10);

/// The game a run holds, as the tools reach it.
pub trait Play: Send {
    /// What the game is doing, as `zootr dev state` reads it.
    fn stated(&mut self) -> Result<Stated>;
}

impl Play for Dev {
    fn stated(&mut self) -> Result<Stated> {
        Dev::stated(self)
    }
}

/// Opens a connection to the run's game whose waits end at the deadline
/// given.
pub type Reach = Box<dyn FnMut(&Deadline) -> Result<Box<dyn Play>> + Send>;

/// The run: how to reach its game, and the connection while one is open.
pub struct Run {
    reach: Reach,
    deadline: Deadline,
    game: Option<Box<dyn Play>>,
}

impl Run {
    pub fn new(reach: Reach) -> Self {
        Self {
            reach,
            deadline: Deadline::default(),
            game: None,
        }
    }

    /// `verb` on the game, connecting first when no connection is open.
    /// A verb out of time or crashed drops the connection. `tried` says
    /// what ran, for a give-up.
    fn call<T>(
        &mut self,
        tried: impl FnOnce() -> String,
        verb: impl FnOnce(&mut dyn Play) -> Result<T>,
    ) -> Result<T, Box<Said>> {
        let done = catch_unwind(AssertUnwindSafe(|| {
            let mut game = match self.game.take() {
                Some(game) => game,
                None => (self.reach)(&self.deadline)?,
            };
            let done = verb(&mut *game);
            if !matches!(&done, Err(err) if live::is_final(err)) {
                self.game = Some(game);
            }
            done
        }));
        match done {
            Ok(Ok(done)) => Ok(done),
            Ok(Err(err)) if live::is_final(&err) => {
                Err(Said::gave_up("out of time", format!("{}: {err:#}", tried())).into())
            }
            Ok(Err(err)) => Err(Said::gave_up("failed", format!("{err:#}")).into()),
            Err(panic) => Err(Said::gave_up("the tool crashed", panicked(&*panic)).into()),
        }
    }
}

/// A panic's message.
fn panicked(panic: &(dyn Any + Send)) -> String {
    let text = (panic.downcast_ref::<&str>().copied())
        .or_else(|| panic.downcast_ref::<String>().map(String::as_str));
    text.unwrap_or("a panic with no message").into()
}

/// The line calls wait in, and the run they share.
pub struct Frame {
    line: Arc<Mutex<Option<Run>>>,
    stop: watch::Sender<bool>,
}

impl Default for Frame {
    fn default() -> Self {
        Self {
            line: Arc::default(),
            stop: watch::Sender::new(false),
        }
    }
}

/// The line while a call has its turn. Wherever it ends, the run is left
/// with no deadline, then the next call has the line.
struct Turn(OwnedMutexGuard<Option<Run>>);

impl Drop for Turn {
    fn drop(&mut self) {
        if let Some(run) = self.0.as_mut() {
            run.deadline.set(None);
        }
    }
}

impl Frame {
    /// Hold `run`, in place of any run before it.
    pub async fn hold(&self, run: Run) {
        *self.line.lock().await = Some(run);
    }

    /// End every call now and from now on.
    pub fn stop(&self) {
        self.stop.send_replace(true);
    }

    /// `verb` on the run's game on a worker thread, after the calls that
    /// came before it, within `budget`. `cancelled` or a stop ends it.
    /// The worker holds the line until it ends, whatever becomes of this
    /// call, so no two verbs ever run at once and the run is never lost.
    pub async fn call<T: Send + 'static>(
        &self,
        tool: &'static str,
        budget: Duration,
        cancelled: impl Future<Output = ()>,
        verb: impl FnOnce(&mut dyn Play) -> Result<T> + Send + 'static,
    ) -> Result<T, Box<Said>> {
        let mut stop = self.stop.subscribe();
        let ended = async {
            tokio::select! {
                () = cancelled => {}
                _ = stop.wait_for(|stopped| *stopped) => {}
            }
        };
        tokio::pin!(ended);
        let mut turn = tokio::select! {
            biased;
            () = &mut ended => {
                let said = Said::gave_up("cancelled", "the call was cancelled before its turn");
                return Err(said.into());
            }
            turn = self.line.clone().lock_owned() => Turn(turn),
        };
        let Some(run) = turn.0.as_mut() else {
            let why = "this server holds no run yet: call start first";
            return Err(Said::refused("no game", why).into());
        };
        let deadline = run.deadline.clone();
        deadline.within(budget);
        let (answer, answered) = oneshot::channel();
        let worker = std::thread::Builder::new().name(tool.into());
        let started = worker.spawn(move || {
            let Some(run) = turn.0.as_mut() else { return };
            let done = run.call(|| format!("tried {tool} for {budget:?}"), verb);
            let _ = answer.send((turn, done));
        });
        if let Err(err) = started {
            let why = format!("no thread to run {tool} on: {err}");
            return Err(Said::gave_up("failed", why).into());
        }
        tokio::pin!(answered);
        let answer = tokio::select! {
            biased;
            answer = &mut answered => answer,
            () = &mut ended => {
                deadline.now();
                answered.await
            }
        };
        let Ok((turn, done)) = answer else {
            let why = format!("{tool}'s worker ended without an answer");
            return Err(Said::gave_up("the tool crashed", why).into());
        };
        drop(turn);
        done
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;
    use std::time::Instant;

    use tokio::task::JoinHandle;

    use super::*;
    use crate::fake::{Act, Fakes};
    use crate::said::Kind;

    const SHORT: Duration = Duration::from_millis(300);
    const LONG: Duration = Duration::from_secs(60);
    /// What a call may take past its budget: only "not forever".
    const MARGIN: Duration = Duration::from_secs(5);

    async fn held(acts: impl IntoIterator<Item = Act>) -> (Arc<Frame>, Fakes) {
        let (run, fakes) = Fakes::run(acts);
        let frame = Arc::new(Frame::default());
        frame.hold(run).await;
        (frame, fakes)
    }

    /// Whether the game says Link is a child.
    async fn child(frame: &Frame, budget: Duration) -> Result<bool, Box<Said>> {
        let verb = |game: &mut dyn Play| Ok(game.stated()?.state.child);
        frame
            .call("state", budget, std::future::pending(), verb)
            .await
    }

    #[tokio::test]
    async fn with_no_run_the_frame_refuses_and_says_to_start() {
        let said = child(&Frame::default(), SHORT).await.unwrap_err();
        assert_eq!(said.kind, Kind::Refused);
        assert!(said.why.contains("call start"), "{said}");
    }

    #[tokio::test]
    async fn a_game_that_never_answers_runs_out_of_time_and_the_next_call_connects_again() {
        let (frame, fakes) = held([Act::Hangs]).await;
        let start = Instant::now();
        let said = child(&frame, SHORT).await.unwrap_err();
        assert_eq!(
            (said.kind, said.outcome.as_str()),
            (Kind::GaveUp, "out of time")
        );
        assert!(start.elapsed() < SHORT + MARGIN, "{:?}", start.elapsed());
        assert!(child(&frame, SHORT).await.is_ok());
        assert_eq!(fakes.reached.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn a_verb_that_panics_is_caught_and_the_next_call_connects_again() {
        let (frame, fakes) = held([Act::Panics]).await;
        let said = child(&frame, SHORT).await.unwrap_err();
        assert_eq!(
            said.to_string(),
            "gave up: the tool crashed, the fake game panicked"
        );
        assert!(child(&frame, SHORT).await.is_ok());
        assert_eq!(fakes.reached.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn an_ordinary_error_keeps_the_connection() {
        let (frame, fakes) = held([Act::Fails]).await;
        let said = child(&frame, SHORT).await.unwrap_err();
        assert_eq!(said.to_string(), "gave up: failed, the fake game failed");
        assert!(child(&frame, SHORT).await.is_ok());
        assert_eq!(fakes.reached.load(Ordering::SeqCst), 1);
    }

    /// A call to `frame` that `cancelled` cancels, on a task of its own.
    fn cancellable(
        frame: &Arc<Frame>,
        cancelled: oneshot::Receiver<()>,
    ) -> JoinHandle<Result<bool, Box<Said>>> {
        let frame = frame.clone();
        tokio::spawn(async move {
            let cancelled = async {
                let _ = cancelled.await;
            };
            let verb = |game: &mut dyn Play| Ok(game.stated()?.state.child);
            frame.call("state", LONG, cancelled, verb).await
        })
    }

    #[tokio::test]
    async fn a_cancel_ends_a_blocked_call_at_once_and_a_waiting_one_leaves_the_line() {
        let (frame, fakes) = held([Act::Hangs]).await;
        let (cancel_first, first_cancelled) = oneshot::channel();
        let (cancel_second, second_cancelled) = oneshot::channel();
        let first = cancellable(&frame, first_cancelled);
        fakes.entered().await;
        let second = cancellable(&frame, second_cancelled);
        cancel_second.send(()).unwrap();
        let said = second.await.unwrap().unwrap_err();
        assert_eq!(said.outcome, "cancelled");
        let start = Instant::now();
        cancel_first.send(()).unwrap();
        let said = first.await.unwrap().unwrap_err();
        assert_eq!(said.outcome, "out of time");
        assert!(said.why.starts_with("tried state for 60s: "), "{said}");
        assert!(start.elapsed() < MARGIN, "{:?}", start.elapsed());
        assert!(child(&frame, SHORT).await.is_ok());
        assert_eq!(fakes.called.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn a_cancel_once_the_verb_is_done_keeps_its_answer_and_leaves_no_deadline() {
        let (frame, _) = held([]).await;
        let (cancel, cancelled) = oneshot::channel();
        let verb = move |game: &mut dyn Play| {
            let child = game.stated()?.state.child;
            let _ = cancel.send(());
            Ok(child)
        };
        let cancelled = async {
            let _ = cancelled.await;
        };
        assert!(frame.call("state", LONG, cancelled, verb).await.unwrap());
        let line = frame.line.lock().await;
        assert_eq!(line.as_ref().unwrap().deadline.left(), Ok(None));
        drop(line);
        assert!(child(&frame, SHORT).await.is_ok());
    }

    #[tokio::test]
    async fn a_dropped_call_keeps_the_run_and_the_next_waits_for_its_verb() {
        let (frame, fakes) = held([Act::Waits]).await;
        let (_keep, never) = oneshot::channel();
        let dropped = cancellable(&frame, never);
        fakes.entered().await;
        dropped.abort();
        assert!(dropped.await.unwrap_err().is_cancelled());
        let next = tokio::spawn({
            let frame = frame.clone();
            async move { child(&frame, LONG).await }
        });
        fakes.release();
        assert!(!next.await.unwrap().unwrap());
        assert_eq!(fakes.reached.load(Ordering::SeqCst), 1);
        assert_eq!(fakes.called.load(Ordering::SeqCst), 2);
    }

    /// A panic payload that panics again when dropped, after the catch.
    struct Bomb;

    impl Drop for Bomb {
        fn drop(&mut self) {
            panic!("the payload went off");
        }
    }

    #[tokio::test]
    async fn a_worker_that_ends_without_an_answer_is_a_crash_and_the_run_stays() {
        let (frame, fakes) = held([]).await;
        let verb = |_: &mut dyn Play| -> Result<bool> { std::panic::panic_any(Bomb) };
        let said = frame
            .call("state", SHORT, std::future::pending(), verb)
            .await;
        assert_eq!(
            said.unwrap_err().to_string(),
            "gave up: the tool crashed, state's worker ended without an answer"
        );
        assert!(child(&frame, SHORT).await.is_ok());
        assert_eq!(fakes.reached.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn after_a_stop_no_call_reaches_the_game() {
        let (frame, fakes) = held([]).await;
        frame.stop();
        // With the line free, an unbiased select would let about half in.
        for _ in 0..16 {
            let said = child(&frame, SHORT).await.unwrap_err();
            let cancelled = "gave up: cancelled, the call was cancelled before its turn";
            assert_eq!(said.to_string(), cancelled);
        }
        assert_eq!(fakes.called.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn a_stop_ends_a_blocked_call() {
        let (frame, fakes) = held([Act::Hangs]).await;
        let blocked = tokio::spawn({
            let frame = frame.clone();
            async move { child(&frame, LONG).await }
        });
        fakes.entered().await;
        frame.stop();
        let said = tokio::time::timeout(MARGIN, blocked)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(said.unwrap_err().outcome, "out of time");
    }

    #[tokio::test]
    async fn calls_sent_together_run_one_at_a_time_in_order() {
        let (frame, _) = held([]).await;
        let (first, second) = tokio::join!(child(&frame, SHORT), child(&frame, SHORT));
        assert_eq!((first.unwrap(), second.unwrap()), (true, false));
    }
}
