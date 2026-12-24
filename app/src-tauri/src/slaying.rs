//! The dev panel's Slay enemies: a fight (`Dev::follow`) on a thread of its
//! own, from the button's press until it's off or the game quits.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr_live::dev::{Followed, WITHIN};
use zootr_services::config::Config;

use crate::dev_panel::dev_game;
use crate::{Res, blocking};

/// Whether the fight runs, and how many it has killed since it was last
/// turned on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Type)]
pub(crate) struct Slaying {
    on: bool,
    killed: u32,
}

/// The fight running, or the last one.
#[derive(Default)]
pub(crate) struct Fight(Mutex<Held>);

#[derive(Default)]
struct Held {
    thread: Option<JoinHandle<()>>,
    /// Shared with the thread.
    told: Arc<Told>,
}

/// What the page and the fight tell each other.
#[derive(Default)]
struct Told {
    stop: AtomicBool,
    killed: AtomicU32,
}

impl Held {
    fn now(&self) -> Slaying {
        Slaying {
            on: self.thread.as_ref().is_some_and(|t| !t.is_finished()),
            killed: self.told.killed.load(Ordering::Relaxed),
        }
    }
}

impl Fight {
    fn now(&self) -> Slaying {
        self.0.lock().unwrap().now()
    }

    /// Run `fight` on a thread, unless one runs already.
    fn start(&self, fight: impl FnOnce(&Told) + Send + 'static) -> Slaying {
        let mut held = self.0.lock().unwrap();
        if !held.now().on {
            held.told = Arc::default();
            let told = held.told.clone();
            held.thread = Some(std::thread::spawn(move || fight(&told)));
        }
        held.now()
    }

    /// Stop the fight and wait for it, so each Life it left at 0 is back.
    pub(crate) fn stop(&self) -> Slaying {
        let mut held = self.0.lock().unwrap();
        held.told.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = held.thread.take()
            && thread.join().is_err()
        {
            log::warn!("Slay enemies crashed");
        }
        held.now()
    }
}

/// Turn Slay enemies on or off, or leave it with `None`: whether it runs,
/// and how many it killed.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_slay(app: AppHandle, on: Option<bool>) -> Res<Slaying> {
    blocking(move || {
        let fight = app.state::<Fight>();
        match on {
            None => Ok(fight.now()),
            Some(false) => Ok(fight.stop()),
            Some(true) => {
                let game = dev_game()?;
                let romfs = Config::load()?.romfs()?;
                Ok(fight.start(move |told| {
                    // Another game, or one an agent's run took, isn't this
                    // fight's.
                    let left = || !dev_game().is_ok_and(|now| Arc::ptr_eq(&now, &game));
                    let stop = || told.stop.load(Ordering::Relaxed) || left();
                    let said = |f: Followed| {
                        log::debug!("Slay enemies: {f}");
                        if let Followed::Died(_) = f {
                            told.killed.fetch_add(1, Ordering::Relaxed);
                        }
                    };
                    if let Err(e) = game.follow(&romfs, WITHIN, stop, said) {
                        log::debug!("Slay enemies ended: {e:#}");
                    }
                }))
            }
        }
    })
    .await
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    /// A fight that kills one, then waits to be stopped.
    fn one(told: &Told) {
        told.killed.fetch_add(1, Ordering::Relaxed);
        while !told.stop.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn turning_it_off_waits_for_the_fight_and_says_how_many_died() {
        let fight = Fight::default();
        assert_eq!(fight.now(), Slaying::default());
        assert!(fight.start(one).on);
        let off = Slaying {
            on: false,
            killed: 1,
        };
        assert_eq!(fight.stop(), off);
        assert_eq!(fight.now(), off);
        assert_eq!(fight.stop(), off, "off already");
    }

    #[test]
    fn a_second_press_starts_no_second_fight() {
        let fight = Fight::default();
        fight.start(one);
        fight.start(|_| panic!("two fights on one game"));
        assert_eq!(fight.stop().killed, 1);
    }

    /// The game quit: the button shows it's off, and a new fight counts from
    /// none.
    #[test]
    fn a_fight_that_ended_by_itself_reads_off() {
        let fight = Fight::default();
        fight.start(|told| {
            told.killed.fetch_add(3, Ordering::Relaxed);
        });
        while fight.now().on {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(fight.now().killed, 3);
        fight.start(one);
        assert_eq!(fight.stop().killed, 1);
    }
}
