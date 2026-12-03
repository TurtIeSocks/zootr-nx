//! A game for the tests: it answers, fails, hangs until its deadline, or
//! panics, call by call as its script says.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Result, bail};
use zootr::dev::status::Stated;
use zootr::dev::{State, Switches};
use zootr::live::Deadline;

use crate::frame::{Play, Run};

/// What the fake game does on a call. Past its script, it answers.
#[derive(Clone, Copy)]
pub enum Act {
    Fails,
    Hangs,
    Panics,
}

/// The fake games one run reaches, and what they saw.
#[derive(Clone, Default)]
pub struct Fakes {
    script: Arc<Mutex<VecDeque<Act>>>,
    /// Connections opened.
    pub reached: Arc<AtomicUsize>,
    /// Calls begun.
    pub called: Arc<AtomicUsize>,
    busy: Arc<AtomicBool>,
}

impl Fakes {
    /// A run whose game does `acts`, one a call.
    pub fn run(acts: impl IntoIterator<Item = Act>) -> (Run, Fakes) {
        let fakes = Fakes {
            script: Arc::new(Mutex::new(acts.into_iter().collect())),
            ..Fakes::default()
        };
        let reach = fakes.clone();
        let run = Run::new(Box::new(move |deadline: &Deadline| {
            reach.reached.fetch_add(1, Ordering::SeqCst);
            Ok(Box::new(Fake {
                fakes: reach.clone(),
                deadline: deadline.clone(),
            }) as Box<dyn Play>)
        }));
        (run, fakes)
    }
}

struct Fake {
    fakes: Fakes,
    deadline: Deadline,
}

impl Play for Fake {
    fn stated(&mut self) -> Result<Stated> {
        let fakes = &self.fakes;
        assert!(
            !fakes.busy.swap(true, Ordering::SeqCst),
            "two calls at once"
        );
        let call = fakes.called.fetch_add(1, Ordering::SeqCst);
        let act = fakes.script.lock().unwrap().pop_front();
        std::thread::sleep(Duration::from_millis(50));
        fakes.busy.store(false, Ordering::SeqCst);
        match act {
            None => {}
            Some(Act::Fails) => bail!("the fake game failed"),
            Some(Act::Hangs) => loop {
                self.deadline.left()?;
                std::thread::sleep(Duration::from_millis(10));
            },
            Some(Act::Panics) => panic!("the fake game panicked"),
        }
        let state = State {
            map: "FakeHill_Child".into(),
            child: call == 0,
            loading: false,
            event: true,
            switches: Switches::default(),
        };
        Ok(Stated {
            state,
            rescue: None,
        })
    }
}
