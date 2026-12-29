//! The real world: the turn queue and the slot it grants, or this
//! machine's own game when no queue is set, and the game on it, through
//! `zootr-live` the command line uses.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result, bail, ensure};
use zootr_derive::nav::bounds::{self, Where};
use zootr_game::game;
use zootr_game::gamedata::GameData;
use zootr_game::progress::{Run, Stopper};
use zootr_game::world::Era;
use zootr_live::dev::collect::{self, Dismissed};
use zootr_live::dev::status::Stated;
use zootr_live::dev::{self, Dev, Goal, State};
use zootr_live::gear;
use zootr_live::live::{Bridge, Deadline, Game};
use zootr_live::nav::here;
use zootr_live::play::boot::{self, Unbooted};
use zootr_live::play::{self, Input, Launch};
use zootr_services::build::status;
use zootr_services::config::{Config, TestSetup};
use zootr_services::install::{self, Out};
use zootr_services::turn::held::{self, Kept};
use zootr_services::turn::{self, Ask, JoinRequest, TurnConfig, local};

use crate::build::Build;
use crate::check::Checked;
use crate::frame::{Play, Reach};
use crate::timings::part;
use crate::world::{Known, LAPSES, Near, Seeded, World};

/// Why a slot's game reached through a socket can't be played off Linux.
const OFF_LINUX: &str = "a game reached through a socket is quit through that socket's peer, which \
     only Linux reads: elsewhere the server can't be sure which game it would quit";

/// Why no run can start for a game reached through a socket (`bridged`)
/// or not, on Linux (`linux`) or not.
fn refusal(bridged: bool, linux: bool) -> Option<&'static str> {
    (bridged && !linux).then_some(OFF_LINUX)
}

/// The real world for session `session`, its starts in `starts`, waiting
/// for game `on` when a start names none, else for any.
pub struct Slot {
    starts: PathBuf,
    session: String,
    on: Option<String>,
}

impl Slot {
    pub fn new(starts: PathBuf, session: String, on: Option<String>) -> Self {
        Self {
            starts,
            session,
            on,
        }
    }
}

/// Who hands out the game a run plays.
enum Turns {
    Queue(TurnConfig),
    /// No queue is set: this machine's own game, by the local turn.
    Local(TurnConfig),
}

impl Turns {
    /// A queue that's set decides, whether or not it answers: the local
    /// turn never stands in for it.
    fn of(turn: TurnConfig) -> Self {
        match turn.remote() {
            true => Turns::Queue(turn),
            false => Turns::Local(turn),
        }
    }
}

fn turns() -> Result<Turns> {
    Ok(Turns::of(Config::load()?.turn))
}

impl Slot {
    /// Whether this run holds the slot, as the queue or the local turn says.
    fn held(&self) -> Result<()> {
        held::renewed(&self.session).held()
    }
}

impl World for Slot {
    fn refuses(&self) -> Option<&'static str> {
        // Without a config the read that follows says why.
        let target = Config::load().and_then(|c| c.target()).ok()?;
        refusal(target.bridge.is_some(), cfg!(target_os = "linux"))
    }

    fn read(&self, name: &str, build: &Build) -> Result<Checked> {
        let dump = Config::load()?.dump();
        crate::check::read(&dump, &self.starts, name, build)
    }

    fn join(&self, note: &str, on: Option<&str>) -> Result<usize> {
        let on = on.or(self.on.as_deref());
        let queue = match turns()? {
            Turns::Queue(queue) => queue,
            Turns::Local(turn) => {
                local::take(&turn, &self.session, note, on)?;
                return Ok(0);
            }
        };
        let joined = queue.ask(Ask::Join(JoinRequest {
            session: self.session.clone(),
            note: note.into(),
            urgent: false,
            both: false,
            on: on.map(Into::into),
            patch: None,
        }))?;
        Ok(joined.place.unwrap_or_default())
    }

    fn wait(&self) -> Result<String> {
        let queue = match turns()? {
            Turns::Queue(queue) => queue,
            Turns::Local(turn) => return Ok(local::game(&turn).into()),
        };
        let session = self.session.clone();
        let granted = queue.ask(Ask::Wait { session })?;
        granted.game.context("the queue granted no game")
    }

    fn place(&self) -> Result<Option<usize>> {
        let Turns::Queue(queue) = turns()? else {
            return Ok(None);
        };
        let status = queue.ask(Ask::Status)?;
        let waiting = status.queue.unwrap_or_default().waiting;
        Ok((waiting.iter())
            .position(|w| w.session == self.session)
            .map(|at| at + 1))
    }

    fn free(&self) -> Result<()> {
        turn::free(&self.session)
    }

    fn keep(&self, game: &str) -> Result<Kept> {
        let session = self.session.clone();
        Ok(match turns()? {
            Turns::Queue(_) => {
                turn::name_game(game)?;
                held::queued(session)
            }
            Turns::Local(turn) => {
                turn::name_game(&turn.here)?;
                held::local(session)
            }
        })
    }

    fn unfreed(&self) -> String {
        match turns() {
            Ok(Turns::Local(_)) => format!("once it's quit, `{}` frees the turn", local::FREES),
            _ => LAPSES.into(),
        }
    }

    fn input(&self) -> Result<Box<dyn Input>> {
        let config = Config::load()?;
        Ok(play::input(&config.target()?, config.game.as_deref())?)
    }

    fn seed(&self, checked: &Checked, stopper: &dyn Fn(Stopper)) -> Result<Seeded> {
        self.held()?;
        let dump = Config::load()?.dump();
        let run = Run::silent();
        stopper(run.stopper());
        let placed = install::place(checked.order(&dump, Out::Targets)?, run)?;
        // A stale build isn't said: the bake after this rebuilds it.
        let mut warnings: Vec<String> = (placed.took.iter())
            .filter_map(|t| status(t).filter(|s| !s.stale())?.text(&t.name))
            .collect();
        ensure!(
            placed.installed,
            "seed {} was built but not installed{}",
            placed.seed,
            (placed.running).map_or(String::new(), |t| format!(": {t} has a game up"))
        );
        warnings.extend((placed.unrecorded).map(|e| format!("not in the history: {e:#}")));
        Ok(Seeded {
            number: placed.seed,
            warnings,
        })
    }

    fn bake(&self) -> Result<()> {
        self.held()?;
        boot::built(&Config::load()?.target()?)
    }

    fn boot(
        &self,
        input: &mut Box<dyn Input>,
        save: Option<&str>,
    ) -> Result<Option<u32>, Unbooted> {
        let target = (Config::load().and_then(|c| c.target())).map_err(Unbooted::Refused)?;
        let launch = match save {
            Some(name) => Launch::Kept(name.into()),
            None => Launch::New,
        };
        let held = || self.held();
        let booted = boot::held(input, &target, &launch, held, false, boot::LIMIT)?;
        Ok(booted.process)
    }

    fn setup(&self, checked: &Checked) -> Result<Vec<String>> {
        let config = Config::load()?;
        let romfs = game::prepare(&config.dump(), None, &Run::silent())?;
        let dev = Dev::new(Game::attach(&config.target()?)?)?;
        let switches = dev.switched(Some(checked.switches))?;
        let mut done = vec![format!("switches: {switches}")];
        if let Some(age) = checked.age
            && Era::from(dev.state()?.child) != age
        {
            done.push(dev.switch_age_in(&romfs)?.to_string());
        }
        if !checked.live.is_empty() {
            done.extend(dev.apply_in(&romfs, &checked.live)?.done);
        }
        Ok(done)
    }

    fn reach(&self) -> Result<(Reach, Arc<Known>)> {
        let config = Config::load()?;
        let target = config.target()?;
        let release = target.release.unwrap_or_default();
        let game = config.game.clone();
        let dump = config.dump();
        let romfs = game::prepare(&dump, None, &Run::silent())?;
        // The installed seed's, with the names the game's maps and flows spell.
        let mut gd = zootr_services::config::Config::game_data(&romfs)?;
        GameData::named(&romfs)?
            .names()
            .for_each(|name| gd.learn(name));
        let gd = Arc::new(gd);
        let places = dev::places(&romfs)?;
        let items = zootr_live::find::items(&romfs)?;
        let enemies = dev::enemies(&romfs)?;
        let events = dev::event::installed(&romfs)?;
        let reader = Arc::new(bounds::Reader::new(romfs)?);
        let read = reader.clone();
        let near: Near = Box::new(move |setup| {
            let unread = || bail!("Link's map is read once the game is reached");
            dev::near(read.romfs(), setup, unread)
        });
        let known = Arc::new(Known {
            gd: gd.clone(),
            places,
            items,
            enemies,
            events,
            near,
        });
        let reach: Reach = Box::new(move |deadline: &Deadline| {
            // A socket's game obeys the call's deadline; one read by its
            // process answers at once.
            let game_of = match &target.bridge {
                Some(socket) => {
                    Game::over(Bridge::connect(socket)?.obeying(deadline.clone()), release)
                }
                None => Game::attach(&target),
            };
            let dev = Dev::new(game_of?)?;
            let mut input = play::input(&target, game.as_deref())?;
            input.obey(deadline.clone());
            Ok(Box::new(Live {
                dev,
                reader: reader.clone(),
                gd: gd.clone(),
                input,
                deadline: deadline.clone(),
            }) as Box<dyn Play>)
        });
        Ok((reach, known))
    }
}

/// The slot's game and the game files, as `zootr-live`'s verbs take them,
/// for one call.
pub struct Reached<'a> {
    pub dev: &'a Dev,
    /// Where Link stands is judged by it, and it holds the game files.
    pub reader: &'a bounds::Reader,
    /// The installed seed's GameData, with the names the game's maps and
    /// flows spell: the run's [`Known`] one.
    pub gd: &'a GameData,
    pub input: &'a mut Box<dyn Input + Send>,
    /// The call's, which the input's waits obey.
    pub deadline: &'a Deadline,
}

/// A PNG of the game's picture through `input`, written to `to` by
/// `deadline`.
pub(crate) fn shoot<I: Input + ?Sized>(
    input: &mut I,
    deadline: &Deadline,
    to: &Path,
) -> Result<()> {
    part("shot", || input.shot(to))?;
    part("landed", || crate::shots::landed(to, deadline))
}

/// The slot's game as the tools reach it, with the game files where Link
/// stands is judged by and its names read by.
struct Live {
    dev: Dev,
    reader: Arc<bounds::Reader>,
    gd: Arc<GameData>,
    /// The game's input for the connection's life, its presses ended at
    /// the connection's deadline.
    input: Box<dyn Input + Send>,
    deadline: Deadline,
}

impl Play for Live {
    fn stated(&mut self) -> Result<Stated> {
        self.dev.stated()
    }

    fn settled(&mut self) -> Result<[f32; 3]> {
        part("settle", || here::settled(&self.dev))
    }

    fn judged(&mut self, at: [f32; 3], state: Option<&State>) -> Result<Where> {
        let (dev, reader) = (&self.dev, &self.reader);
        let read;
        let state = match state {
            Some(state) => state,
            None => {
                read = part("state", || dev.state())?;
                &read
            }
        };
        part("verdict", || here::judged_at(dev, reader, state, at))
    }

    fn busy(&mut self) -> Result<bool> {
        part("busy", || self.dev.busy())
    }

    fn hearts(&mut self) -> Result<i32> {
        part("hearts", || self.dev.hearts())
    }

    fn died(&mut self) -> Result<bool> {
        part("died", || self.dev.died())
    }

    fn zr(&mut self) -> Result<String> {
        part("zr", || gear::on_zr(&self.dev, &self.gd))
    }

    fn shot(&mut self, to: &Path) -> Result<()> {
        shoot(&mut self.input, &self.deadline, to)
    }

    fn goals(&mut self, lines: &[String]) -> Result<Vec<Goal>> {
        let setup = TestSetup {
            goals: lines.to_vec(),
            ..Default::default()
        };
        part("goals", || self.dev.goals(&self.gd, &setup))
    }

    fn dismiss(&mut self) -> Result<Dismissed> {
        part("dismiss", || collect::dismiss(&self.dev, &mut self.input))
    }

    fn beside(&mut self, setup: &TestSetup) -> Result<Option<[f32; 3]>> {
        let romfs = self.reader.romfs();
        part("near", || dev::near(romfs, setup, || self.dev.map()))
    }

    fn reached(&mut self) -> Result<Reached<'_>> {
        Ok(Reached {
            dev: &self.dev,
            reader: &self.reader,
            gd: &self.gd,
            input: &mut self.input,
            deadline: &self.deadline,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_local_turn_is_gone_by_only_when_no_queue_is_set() {
        assert!(matches!(Turns::of(TurnConfig::default()), Turns::Local(_)));
        // Nothing answers there, and it's still the queue that's asked.
        let set = TurnConfig {
            url: "127.0.0.1:1".into(),
            ..TurnConfig::default()
        };
        let Turns::Queue(queue) = Turns::of(set) else {
            panic!("a set queue was passed over");
        };
        assert!(queue.ask(Ask::Status).is_err());
    }

    #[test]
    fn only_a_bridged_game_off_linux_is_refused() {
        assert_eq!(refusal(true, false), Some(OFF_LINUX));
        assert_eq!(refusal(true, true), None);
        assert_eq!(refusal(false, false), None);
        assert_eq!(refusal(false, true), None);
    }
}
