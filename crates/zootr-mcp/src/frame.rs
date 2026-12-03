//! The frame every tool runs in: one call at a time in the order they
//! came, each on a worker thread within its budget, a crash caught.

use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

use anyhow::Result;
use tokio::sync::{Mutex, oneshot, watch};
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
    /// A verb out of time or crashed drops the connection.
    fn call<T>(&mut self, verb: impl FnOnce(&mut dyn Play) -> Result<T>) -> Result<T, Box<Said>> {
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
                Err(Said::gave_up("out of time", format!("{err:#}")).into())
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
    line: Mutex<Option<Run>>,
    stop: watch::Sender<bool>,
}

impl Default for Frame {
    fn default() -> Self {
        Self {
            line: Mutex::new(None),
            stop: watch::Sender::new(false),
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
    pub async fn call<T: Send + 'static>(
        &self,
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
        let mut line = tokio::select! {
            line = self.line.lock() => line,
            () = &mut ended => {
                let said = Said::gave_up("cancelled", "the call was cancelled before its turn");
                return Err(said.into());
            }
        };
        let Some(mut run) = line.take() else {
            let why = "this server holds no run yet: call start first";
            return Err(Said::refused("no game", why).into());
        };
        let deadline = run.deadline.clone();
        deadline.within(budget);
        let (answer, answered) = oneshot::channel();
        std::thread::spawn(move || {
            let done = run.call(verb);
            run.deadline.set(None);
            let _ = answer.send((run, done));
        });
        tokio::pin!(answered);
        let answer = tokio::select! {
            answer = &mut answered => answer,
            () = &mut ended => {
                deadline.now();
                answered.await
            }
        };
        let (run, done) = answer.expect("the worker always answers");
        *line = Some(run);
        done
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::Ordering;
    use std::time::Instant;

    use super::*;
    use crate::fake::{Act, Fakes};
    use crate::said::Kind;

    const SHORT: Duration = Duration::from_millis(300);
    /// What a call may take past its budget.
    const MARGIN: Duration = Duration::from_secs(2);

    async fn held(acts: impl IntoIterator<Item = Act>) -> (Arc<Frame>, Fakes) {
        let (run, fakes) = Fakes::run(acts);
        let frame = Arc::new(Frame::default());
        frame.hold(run).await;
        (frame, fakes)
    }

    /// Whether the game says Link is a child.
    async fn child(frame: &Frame, budget: Duration) -> Result<bool, Box<Said>> {
        let verb = |game: &mut dyn Play| Ok(game.stated()?.state.child);
        frame.call(budget, std::future::pending(), verb).await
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

    #[tokio::test]
    async fn a_cancel_ends_a_blocked_call_at_once_and_a_waiting_one_leaves_the_line() {
        let long = Duration::from_secs(60);
        let (frame, fakes) = held([Act::Hangs]).await;
        let (cancel_first, first_cancelled) = oneshot::channel::<()>();
        let (cancel_second, second_cancelled) = oneshot::channel::<()>();
        let call = |cancelled: oneshot::Receiver<()>| {
            let frame = frame.clone();
            tokio::spawn(async move {
                let cancelled = async {
                    let _ = cancelled.await;
                };
                let verb = |game: &mut dyn Play| Ok(game.stated()?.state.child);
                frame.call(long, cancelled, verb).await
            })
        };
        let first = call(first_cancelled);
        tokio::time::sleep(Duration::from_millis(100)).await;
        let second = call(second_cancelled);
        tokio::time::sleep(Duration::from_millis(100)).await;
        cancel_second.send(()).unwrap();
        let said = second.await.unwrap().unwrap_err();
        assert_eq!(said.outcome, "cancelled");
        let start = Instant::now();
        cancel_first.send(()).unwrap();
        let said = first.await.unwrap().unwrap_err();
        assert_eq!(said.outcome, "out of time");
        assert!(start.elapsed() < MARGIN, "{:?}", start.elapsed());
        assert!(child(&frame, SHORT).await.is_ok());
        assert_eq!(fakes.called.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn a_stop_ends_a_blocked_call() {
        let (frame, _) = held([Act::Hangs]).await;
        let blocked = tokio::spawn({
            let frame = frame.clone();
            async move { child(&frame, Duration::from_secs(60)).await }
        });
        tokio::time::sleep(Duration::from_millis(100)).await;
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
