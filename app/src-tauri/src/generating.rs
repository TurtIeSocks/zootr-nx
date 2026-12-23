//! A seed being generated: its steps sent to the window as they go, its
//! Stop, and its log for Copy log.

use std::sync::Mutex;

use tauri::State;
use tauri::ipc::Channel;
use zootr_game::progress::{Run, StepEvent, Stopper};
use zootr_seed::generate::Report;
use zootr_services::config::Config;
use zootr_services::install::Job;

/// The run going now, to stop.
#[derive(Default)]
pub(crate) struct Generating {
    stop: Mutex<Option<Stopper>>,
}

impl Generating {
    /// Builds `job`'s seed, each step sent to `steps` ([`Job::build`]).
    pub(crate) fn build(
        &self,
        steps: Channel<StepEvent>,
        job: Job,
    ) -> anyhow::Result<Option<Report>> {
        let run = Self::run(steps);
        self.stoppable(run.stopper(), || job.build(run))
    }

    /// Rebuild the target named `name`, its output sent to `steps`. A stop
    /// kills the rebuild.
    pub(crate) fn rebuild(&self, steps: Channel<StepEvent>, name: &str) -> anyhow::Result<()> {
        let config = Config::load()?;
        let target = config.named(name)?;
        let run = Self::run(steps);
        self.stoppable(run.stopper(), || {
            let done =
                zootr_services::build::rebuild(target, config.game.as_deref(), &run).map(drop);
            run.end(&done);
            done
        })
    }

    /// A run whose every step goes to `steps`.
    fn run(steps: Channel<StepEvent>) -> Run {
        Run::silent().with(move |e| {
            let _ = steps.send(e.clone());
        })
    }

    /// Do `work`, which Stop Generate stops by `stop` until it ends.
    /// Refused while another job holds that.
    fn stoppable<T>(
        &self,
        stop: Stopper,
        work: impl FnOnce() -> anyhow::Result<T>,
    ) -> anyhow::Result<T> {
        /// Empties the slot as the job ends, a panic too.
        struct Ended<'a>(&'a Mutex<Option<Stopper>>);
        impl Drop for Ended<'_> {
            fn drop(&mut self) {
                *self.0.lock().unwrap() = None;
            }
        }
        {
            let mut slot = self.stop.lock().unwrap();
            anyhow::ensure!(slot.is_none(), "A build is already running");
            *slot = Some(stop);
        }
        let _ended = Ended(&self.stop);
        work()
    }
}

/// Stop the seed being generated, or the game being rebuilt, at its next
/// checkpoint.
#[tauri::command]
#[specta::specta]
pub(crate) fn stop_generate(generating: State<Generating>) {
    if let Some(stop) = &*generating.stop.lock().unwrap() {
        stop.stop();
    }
}

#[cfg(test)]
mod tests {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    use zootr_game::progress::Step;

    use super::*;

    #[test]
    fn a_second_job_is_refused_and_stop_still_reaches_the_first() {
        let generating = Generating::default();
        let first = Run::silent();
        let job = || {
            let second = generating.stoppable(Run::silent().stopper(), || Ok(()));
            assert!(second.is_err(), "one job at a time");
            if let Some(stop) = &*generating.stop.lock().unwrap() {
                stop.stop();
            }
            assert!(first.step(Step::Writing).is_err(), "Stop reached it");
            Ok(())
        };
        generating.stoppable(first.stopper(), job).unwrap();
    }

    #[test]
    fn a_job_that_panics_leaves_room_for_the_next() {
        let generating = Generating::default();
        let broke = AssertUnwindSafe(|| {
            let job = || -> anyhow::Result<()> { panic!("FakeBuild broke") };
            generating.stoppable(Run::silent().stopper(), job)
        });
        assert!(catch_unwind(broke).is_err());
        let next = generating.stoppable(Run::silent().stopper(), || Ok(()));
        assert!(next.is_ok());
    }
}
