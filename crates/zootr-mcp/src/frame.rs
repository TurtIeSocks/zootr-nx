//! The frame every tool runs in: one call at a time in the order they
//! came, each on a worker thread within its budget, a crash caught.

use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use tokio::sync::{Mutex, OwnedMutexGuard, oneshot, watch};
use zootr_derive::nav::bounds::Where;
use zootr_live::dev::collect::Dismissed;
use zootr_live::dev::death::Died;
use zootr_live::dev::status::Stated;
use zootr_live::dev::{Goal, State};
use zootr_live::live::{self, Deadline};
use zootr_services::config::TestSetup;

use crate::lock;
use crate::said::{Kind, Link, Said};
use crate::slot::Reached;
use crate::world::Known;

/// A sense's budget.
pub const SENSE: Duration = Duration::from_secs(10);

/// The game a run holds, as the tools reach it.
pub trait Play: Send {
    /// What the game is doing, as `zootr dev state` reads it.
    fn stated(&mut self) -> Result<Stated>;

    /// Where Link stands once he's still.
    fn settled(&mut self) -> Result<[f32; 3]>;

    /// Whether `at` is in bounds, on the map and age `state` read after
    /// the settle, or read now when not given.
    fn judged(&mut self, at: [f32; 3], state: Option<&State>) -> Result<Where>;

    /// Loading or in an event, so not in play.
    fn busy(&mut self) -> Result<bool>;

    /// Link's hearts, in quarters.
    fn hearts(&mut self) -> Result<i32>;

    /// Link died, and no fairy brings him back.
    fn died(&mut self) -> Result<bool>;

    /// The menu's name for what ZR holds.
    fn zr(&mut self) -> Result<String>;

    /// A PNG of the game's picture, written to `to`.
    fn shot(&mut self, to: &Path) -> Result<()>;

    /// `lines`, goal lines (`zootr_live::dev::GoalLine`), as the game holds
    /// them now.
    fn goals(&mut self, lines: &[String]) -> Result<Vec<Goal>>;

    /// The spot beside `setup`'s `near`, on its spawn's map or Link's.
    fn beside(&mut self, setup: &TestSetup) -> Result<Option<[f32; 3]>>;

    /// Press A while the screen is busy, up to 24 times.
    fn dismiss(&mut self) -> Result<Dismissed>;

    /// The game and its files as a tool's verb in `zootr-live` takes them.
    fn reached(&mut self) -> Result<Reached<'_>>;

    /// Where Link stands, and whether that's in bounds, as `zootr dev
    /// where` reads it.
    fn placed(&mut self) -> Result<Where> {
        let at = self.settled()?;
        self.judged(at, None)
    }

    /// `state`'s reads: where Link settles, then the state once, then the
    /// verdict on that state. Where he stands is its own result, unless
    /// its error ends the connection.
    fn read(&mut self) -> Result<(Stated, Result<Where>)> {
        let at = unless_final(self.settled())?;
        let stated = self.stated()?;
        let placed = unless_final(at.and_then(|at| self.judged(at, Some(&stated.state))))?;
        Ok((stated, placed))
    }
}

/// `read` as it is, or its error once that error ends the connection.
fn unless_final<T>(read: Result<T>) -> Result<Result<T>> {
    match read {
        Err(e) if live::is_final(&e) => Err(e),
        read => Ok(read),
    }
}

/// A verb's answer, its refusal when `zootr-live` refused, or its give-up
/// when it failed short of ending the connection.
pub(crate) fn settle(done: Result<Said>) -> Result<Said> {
    let said = |err| Said::refusal(&err).unwrap_or_else(|| failed(&err));
    unless_final(done).map(|done| done.unwrap_or_else(said))
}

/// `said` with what every answer from the game says beside the verb's
/// own: where Link is and what he has, and whether the screen is busy.
/// What can't be read is left out, and nothing more is read once a read
/// is `spent`, failed for good: the connection is dropped after the call.
/// Where Link stands isn't read for a verb that found it `unplaced`.
pub(crate) fn completed(game: &mut dyn Play, said: Said, spent: &mut bool) -> Said {
    let link = match said.link {
        Some(link) => Some(link),
        None if said.unplaced => None,
        None => best(spent, || game.placed()).map(|p| Link::placed(&p)),
    };
    let link = link.map(|link| Link {
        hearts: best(spent, || game.hearts()).map(|q| q as f32 / 4.0),
        zr: best(spent, || game.zr()),
        ..link
    });
    let open = best(spent, || game.busy());
    Said { link, open, ..said }
}

/// `said`, an act's answer, or its give-up when Link died in it: what the
/// act was after no longer matters.
pub(crate) fn survived(game: &mut dyn Play, said: Said, spent: &mut bool) -> Said {
    match best(spent, || game.died()) {
        Some(true) => Said {
            kind: Kind::GaveUp,
            outcome: "died".into(),
            why: format!("{Died}. dismiss takes its Try Again. The act: {}", said.why),
            ..said
        },
        _ => said,
    }
}

/// `read`, unless an earlier read was `spent`: failed for good. A read
/// that fails is `None`, and spends the rest when it failed for good.
pub(crate) fn best<T>(spent: &mut bool, read: impl FnOnce() -> Result<T>) -> Option<T> {
    if *spent {
        return None;
    }
    match read() {
        Ok(read) => Some(read),
        Err(e) => {
            *spent = live::is_final(&e);
            None
        }
    }
}

/// Opens a connection to the run's game whose waits end at the deadline
/// given.
pub type Reach = Box<dyn FnMut(&Deadline) -> Result<Box<dyn Play>> + Send>;

/// The run: how to reach its game, what its calls check their arguments
/// by, and the connection while one is open.
pub struct Run {
    reach: Reach,
    known: Arc<Known>,
    deadline: Deadline,
    game: Option<Box<dyn Play>>,
}

impl Run {
    pub fn new(reach: Reach, known: Arc<Known>) -> Self {
        Self {
            reach,
            known,
            deadline: Deadline::default(),
            game: None,
        }
    }

    /// `verb` on the game within `budget`, connecting first when no
    /// connection is open. A verb out of time or crashed drops the
    /// connection, and so does any read in it that failed for good,
    /// whatever the verb made of it. `tried` says what ran, for a give-up.
    pub(crate) fn within<T>(
        &mut self,
        budget: Duration,
        tried: impl FnOnce() -> String,
        verb: impl FnOnce(&mut dyn Play) -> Result<T>,
    ) -> Result<T, Box<Said>> {
        self.deadline.within(budget);
        let done = self.call(tried, verb);
        self.deadline.set(None);
        done
    }

    fn call<T>(
        &mut self,
        tried: impl FnOnce() -> String,
        verb: impl FnOnce(&mut dyn Play) -> Result<T>,
    ) -> Result<T, Box<Said>> {
        let done = catch_unwind(AssertUnwindSafe(|| {
            let mut game = match self.game.take() {
                Some(game) => game,
                None => crate::timings::part("connect", || (self.reach)(&self.deadline))?,
            };
            let mut watched = Watched {
                game: &mut *game,
                spent: false,
            };
            let done = verb(&mut watched);
            let spent = watched.spent || matches!(&done, Err(err) if live::is_final(err));
            if !spent {
                self.game = Some(game);
            }
            done
        }));
        match done {
            Ok(Ok(done)) => Ok(done),
            Ok(Err(err)) if live::is_final(&err) => {
                Err(Said::gave_up("out of time", format!("{}: {err:#}", tried())).into())
            }
            Ok(Err(err)) => Err(failed(&err).into()),
            Err(panic) => Err(Said::gave_up("the tool crashed", panicked(&*panic)).into()),
        }
    }
}

/// The game as a verb reaches it, noting any read that ended the
/// connection.
struct Watched<'a> {
    game: &'a mut dyn Play,
    spent: bool,
}

impl Watched<'_> {
    fn watch<T>(&mut self, read: Result<T>) -> Result<T> {
        watch(&mut self.spent, read)
    }
}

/// `read` as it is, `spent` set once its error ends the connection.
fn watch<T>(spent: &mut bool, read: Result<T>) -> Result<T> {
    if let Err(e) = &read {
        *spent |= live::is_final(e);
    }
    read
}

impl Play for Watched<'_> {
    fn stated(&mut self) -> Result<Stated> {
        let read = self.game.stated();
        self.watch(read)
    }

    fn settled(&mut self) -> Result<[f32; 3]> {
        let read = self.game.settled();
        self.watch(read)
    }

    fn judged(&mut self, at: [f32; 3], state: Option<&State>) -> Result<Where> {
        let read = self.game.judged(at, state);
        self.watch(read)
    }

    fn busy(&mut self) -> Result<bool> {
        let read = self.game.busy();
        self.watch(read)
    }

    fn hearts(&mut self) -> Result<i32> {
        let read = self.game.hearts();
        self.watch(read)
    }

    fn died(&mut self) -> Result<bool> {
        let read = self.game.died();
        self.watch(read)
    }

    fn zr(&mut self) -> Result<String> {
        let read = self.game.zr();
        self.watch(read)
    }

    fn shot(&mut self, to: &Path) -> Result<()> {
        let read = self.game.shot(to);
        self.watch(read)
    }

    fn goals(&mut self, lines: &[String]) -> Result<Vec<Goal>> {
        let read = self.game.goals(lines);
        self.watch(read)
    }

    fn beside(&mut self, setup: &TestSetup) -> Result<Option<[f32; 3]>> {
        let read = self.game.beside(setup);
        self.watch(read)
    }

    fn dismiss(&mut self) -> Result<Dismissed> {
        let read = self.game.dismiss();
        self.watch(read)
    }

    fn reached(&mut self) -> Result<Reached<'_>> {
        watch(&mut self.spent, self.game.reached())
    }
}

/// A verb that failed with `err`.
fn failed(err: &anyhow::Error) -> Said {
    Said::gave_up("failed", format!("{err:#}"))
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
    /// The deadline the run on the line reads by.
    deadline: Deadline,
    stop: watch::Sender<bool>,
    /// Why every call is refused from now on, once the run is over.
    over: std::sync::Mutex<Option<Said>>,
}

impl Default for Frame {
    fn default() -> Self {
        Self {
            line: Arc::default(),
            deadline: Deadline::default(),
            stop: watch::Sender::new(false),
            over: std::sync::Mutex::default(),
        }
    }
}

/// The line while a call has its turn. Wherever it ends, the run is left
/// with no deadline, then the next call has the line.
pub(crate) struct Turn(OwnedMutexGuard<Option<Run>>);

impl Turn {
    /// The run on the line.
    pub(crate) fn line(&mut self) -> &mut Option<Run> {
        &mut self.0
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        if let Some(run) = self.0.as_mut() {
            run.deadline.set(None);
        }
    }
}

impl Frame {
    /// Hold `run`, in place of any run before it. For tests.
    #[cfg(test)]
    pub async fn hold(&self, mut run: Run) {
        run.deadline = self.deadline.clone();
        *self.line.lock().await = Some(run);
    }

    /// A run reached by `reach`, its calls checked by `known`, reading by
    /// the line's deadline.
    pub(crate) fn run(&self, reach: Reach, known: Arc<Known>) -> Run {
        Run {
            deadline: self.deadline.clone(),
            ..Run::new(reach, known)
        }
    }

    /// End every call now and from now on.
    pub fn stop(&self) {
        self.stop.send_replace(true);
    }

    /// Refuse every call that takes its turn from now on with `why`.
    pub fn close(&self, why: Said) {
        lock(&self.over).get_or_insert(why);
    }

    /// Why calls are refused, once the run is over.
    pub fn over(&self) -> Option<Said> {
        lock(&self.over).clone()
    }

    /// The line, once free, without waiting for it.
    pub(crate) fn free(&self) -> Option<Turn> {
        self.line.clone().try_lock_owned().ok().map(Turn)
    }

    /// The line, after the calls that came before. `ended` (a cancel or
    /// the stop) leaves it.
    async fn turn(&self, ended: Pin<&mut impl Future<Output = ()>>) -> Result<Turn, Box<Said>> {
        let turn = tokio::select! {
            biased;
            () = ended => {
                let said = Said::gave_up("cancelled", "the call was cancelled before its turn");
                return Err(self.over().unwrap_or(said).into());
            }
            turn = self.line.clone().lock_owned() => Turn(turn),
        };
        match self.over() {
            Some(over) => Err(over.into()),
            None => Ok(turn),
        }
    }

    /// `cancelled`, or the stop.
    fn ended(&self, cancelled: impl Future<Output = ()>) -> impl Future<Output = ()> {
        let mut stop = self.stop.subscribe();
        async move {
            tokio::select! {
                () = cancelled => {}
                _ = stop.wait_for(|stopped| *stopped) => {}
            }
        }
    }

    /// `verb` on the run's game on a worker thread, after the calls that
    /// came before it, within `budget`, timed as `tool`'s call. Once the
    /// call has its turn and a run, `gate` refuses it before the game is
    /// reached, or gives what the verb is handed.
    /// `cancelled` or a stop ends it. The worker holds the line until it
    /// ends, whatever becomes of this call, so no two verbs ever run at
    /// once and the run is never lost. The turn comes back with the answer,
    /// for the caller to keep it in the log before an end has the line.
    pub(crate) async fn holding<G: Send + 'static, T: Send + 'static>(
        &self,
        tool: &'static str,
        budget: Duration,
        cancelled: impl Future<Output = ()>,
        gate: impl FnOnce(&Known) -> Result<G, Box<Said>>,
        verb: impl FnOnce(&mut dyn Play, G) -> Result<T> + Send + 'static,
    ) -> Result<(Turn, Result<T, Box<Said>>), Box<Said>> {
        let ended = self.ended(cancelled);
        tokio::pin!(ended);
        let mut turn = self.turn(ended.as_mut()).await?;
        let Some(run) = turn.0.as_mut() else {
            return Err(no_run().into());
        };
        let given = gate(&run.known)?;
        let deadline = run.deadline.clone();
        deadline.within(budget);
        let answered = worker(tool, turn, move |line| {
            let run = line
                .as_mut()
                .expect("the run was there when the turn began");
            let tried = || format!("tried {tool} for {budget:?}");
            crate::timings::call(tool, || run.call(tried, |game| verb(game, given)))
        })?;
        tokio::pin!(answered);
        let answer = tokio::select! {
            biased;
            answer = &mut answered => answer,
            () = &mut ended => {
                deadline.now();
                answered.await
            }
        };
        answer.map_err(|_| crashed(tool).into())
    }

    /// [`Frame::holding`], the turn let go before the answer. For tests.
    #[cfg(test)]
    pub(crate) async fn gated<G: Send + 'static, T: Send + 'static>(
        &self,
        tool: &'static str,
        budget: Duration,
        cancelled: impl Future<Output = ()>,
        gate: impl FnOnce(&Known) -> Result<G, Box<Said>>,
        verb: impl FnOnce(&mut dyn Play, G) -> Result<T> + Send + 'static,
    ) -> Result<T, Box<Said>> {
        let ran = self.holding(tool, budget, cancelled, gate, verb).await;
        ran.and_then(|(_, done)| done)
    }

    /// `work` on the line on a worker thread, after the calls that came
    /// before it, with no budget: a wait for the queue, or a bake, ends
    /// when it ends. Meanwhile `notes` runs. `cancelled` or a stop ends
    /// the read the work is in and answers `left()`, run off the runtime,
    /// while the work runs on to its end, holding the line till then.
    pub async fn alone(
        &self,
        tool: &'static str,
        cancelled: impl Future<Output = ()>,
        notes: impl Future<Output = ()>,
        work: impl FnOnce(&mut Option<Run>) -> Said + Send + 'static,
        left: impl FnOnce() -> Said + Send + 'static,
    ) -> Said {
        let ended = self.ended(cancelled);
        tokio::pin!(ended);
        let turn = match self.turn(ended.as_mut()).await {
            Ok(turn) => turn,
            Err(said) => return *said,
        };
        let answered = worker(tool, turn, move |line| {
            let done = catch_unwind(AssertUnwindSafe(|| work(line)));
            done.unwrap_or_else(|panic| Said::gave_up("the tool crashed", panicked(&*panic)))
        });
        let answered = match answered {
            Ok(answered) => answered,
            Err(said) => return *said,
        };
        tokio::pin!(answered, notes);
        let mut noting = true;
        loop {
            tokio::select! {
                biased;
                answer = &mut answered => {
                    return answer.map_or_else(|_| crashed(tool), |(_, said)| said);
                }
                () = &mut ended => {
                    self.deadline.now();
                    return off(left).await.unwrap_or_else(|| crashed(tool));
                }
                () = &mut notes, if noting => noting = false,
            }
        }
    }
}

/// `work` on the line on a thread named after `tool`, which sends the
/// turn back with what it did. Dropped there when nobody waits for it.
fn worker<T: Send + 'static>(
    tool: &'static str,
    mut turn: Turn,
    work: impl FnOnce(&mut Option<Run>) -> T + Send + 'static,
) -> Result<oneshot::Receiver<(Turn, T)>, Box<Said>> {
    let (answer, answered) = oneshot::channel();
    let started = std::thread::Builder::new()
        .name(tool.into())
        .spawn(move || {
            let done = work(turn.line());
            let _ = answer.send((turn, done));
        });
    match started {
        Ok(_) => Ok(answered),
        Err(err) => {
            let why = format!("no thread to run {tool} on: {err}");
            Err(Said::gave_up("failed", why).into())
        }
    }
}

/// `work` on a thread of its own, awaited. `None` if it panicked.
pub(crate) async fn off<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (done, finished) = oneshot::channel();
    std::thread::spawn(move || {
        let _ = done.send(work());
    });
    finished.await.ok()
}

/// The answer to a call that needs a run before any start.
pub(crate) fn no_run() -> Said {
    Said::refused("no run", "this server holds no run yet: call start first")
}

/// A worker that ended without an answer.
fn crashed(tool: &str) -> Said {
    let why = format!("{tool}'s worker ended without an answer");
    Said::gave_up("the tool crashed", why)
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
            .gated(
                "state",
                budget,
                std::future::pending(),
                |_| Ok(()),
                move |game, ()| verb(game),
            )
            .await
    }

    /// `alone` on `frame`, its work one read of the game within `LONG`,
    /// cancelled when `cancel` fires, its notes `notes`.
    fn reading(
        frame: &Arc<Frame>,
        cancel: oneshot::Receiver<()>,
        notes: impl Future<Output = ()> + Send + 'static,
    ) -> JoinHandle<Said> {
        let frame = frame.clone();
        tokio::spawn(async move {
            let work = |line: &mut Option<Run>| {
                let run = line.as_mut().expect("held");
                let read = run.within(LONG, || "tried a read".into(), |game| game.stated());
                read.map_or_else(|said| *said, |_| Said::done("read", "the fake game read"))
            };
            let cancelled = async {
                let _ = cancel.await;
            };
            let left = || Said::gave_up("cancelled", "the fake call left");
            frame.alone("start", cancelled, notes, work, left).await
        })
    }

    #[tokio::test]
    async fn a_cancel_ends_the_read_an_alone_call_is_in() {
        let (frame, fakes) = held([Act::Hangs]).await;
        let (cancel, cancelled) = oneshot::channel();
        let alone = reading(&frame, cancelled, std::future::pending());
        fakes.entered().await;
        let began = Instant::now();
        cancel.send(()).unwrap();
        assert_eq!(alone.await.unwrap().outcome, "cancelled");
        child(&frame, SHORT).await.unwrap();
        assert!(
            began.elapsed() < MARGIN,
            "the line was held {:?}",
            began.elapsed()
        );
    }

    #[tokio::test]
    async fn notes_that_end_leave_the_alone_call_to_answer() {
        let (frame, _) = held([]).await;
        let (_cancel, cancelled) = oneshot::channel();
        let alone = reading(&frame, cancelled, async {});
        let said = tokio::time::timeout(MARGIN, alone).await;
        assert_eq!(said.expect("it answered").unwrap().outcome, "read");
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
    async fn a_call_its_gate_refuses_never_reaches_the_game() {
        let (frame, fakes) = held([]).await;
        let refused = |_: &_| Err(Said::refused("FakeRefused", "fake").into());
        let verb = |game: &mut dyn Play, ()| Ok(game.stated()?.state.child);
        let said = frame.gated("state", SHORT, std::future::pending(), refused, verb);
        assert_eq!(said.await.unwrap_err().outcome, "FakeRefused");
        assert_eq!(fakes.reached.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn a_read_that_failed_for_good_drops_the_connection_though_the_verb_answered() {
        let (frame, fakes) = held([Act::Hangs]).await;
        let verb = |game: &mut dyn Play| Ok(game.stated().is_err());
        let call = frame.gated(
            "state",
            SHORT,
            std::future::pending(),
            |_| Ok(()),
            move |game, ()| verb(game),
        );
        assert!(call.await.unwrap(), "the read failed");
        assert!(child(&frame, SHORT).await.is_ok());
        assert_eq!(fakes.reached.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn completing_an_answer_stops_at_a_read_that_failed_for_good() {
        let (frame, fakes) = held([Act::Hangs]).await;
        let verb = |game: &mut dyn Play| {
            let _ = game.stated();
            Ok(completed(game, Said::done("FakeDone", "fake"), &mut false))
        };
        let said = frame.gated(
            "state",
            SHORT,
            std::future::pending(),
            |_| Ok(()),
            move |game, ()| verb(game),
        );
        let said = said.await.unwrap();
        // The busy read answers whatever the deadline: it was never asked.
        assert_eq!((said.link, said.open), (None, None));
        assert!(child(&frame, SHORT).await.is_ok());
        assert_eq!(fakes.reached.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn an_answer_the_verb_found_unplaced_makes_no_read_of_where_link_stands() {
        for (unplaced, reads) in [(true, 0), (false, 1)] {
            let (frame, fakes) = held([]).await;
            let verb = move |game: &mut dyn Play, ()| {
                let said = Said {
                    unplaced,
                    ..Said::done("FakeDone", "fake")
                };
                Ok(completed(game, said, &mut false))
            };
            let call = frame.gated("state", SHORT, std::future::pending(), |_| Ok(()), verb);
            let said = call.await.unwrap();
            assert_eq!(
                fakes.states.load(Ordering::SeqCst),
                reads,
                "unplaced {unplaced}"
            );
            assert_eq!(said.link.is_some(), !unplaced, "unplaced {unplaced}");
        }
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
            frame
                .gated(
                    "state",
                    LONG,
                    cancelled,
                    |_| Ok(()),
                    move |game, ()| verb(game),
                )
                .await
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
        assert!(
            frame
                .gated(
                    "state",
                    LONG,
                    cancelled,
                    |_| Ok(()),
                    move |game, ()| verb(game)
                )
                .await
                .unwrap()
        );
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
            .gated(
                "state",
                SHORT,
                std::future::pending(),
                |_| Ok(()),
                move |game, ()| verb(game),
            )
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
