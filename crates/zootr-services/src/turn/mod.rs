//! Whose turn it is on the game: the maintainer's, Claude's, or nobody's.
//! Kept in a file beside the config, so it outlives any one session.
//! Claude plays only on its own turn, and never takes the maintainer's.
//! Each Claude session names itself, so one session's turn isn't taken
//! for another's.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};

use zootr_game::durable;

use crate::config::Config;

pub mod baked;
pub mod build;
pub mod held;
mod identity;
pub mod queue;
pub mod remote;
pub mod serve;
pub mod sweep;

use held::Renewed;
pub use remote::{Ask, TurnConfig};

/// Names the Claude session running a command, for every command that
/// touches the game without a `--session` of its own.
pub const SESSION: &str = "ZOOTR_SESSION";

/// Names the queue's game a command plays, for a machine with several
/// (`other`, `other-2`): `export ZOOTR_GAME=$(zootr turn wait)`.
pub const GAME: &str = "ZOOTR_GAME";

/// The game this shell plays: the one named in code, else [`GAME`], else
/// this machine's (`here`).
pub fn playing(turn: &TurnConfig) -> String {
    (identity::IDENTITY.game()).unwrap_or_else(|| turn.here.clone())
}

/// Names the game this process plays, in place of [`GAME`]. Once: naming
/// another game later is an error.
pub fn name_game(game: &str) -> Result<()> {
    identity::IDENTITY.name_game(game)
}

/// The slot this shell plays: [`playing`], `None` when that's this
/// machine's own game.
pub fn slot(turn: &TurnConfig) -> Option<String> {
    Some(playing(turn)).filter(|g| *g != turn.here)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Player {
    Maintainer,
    Claude,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Turn {
    /// `None` when the game is free.
    pub player: Option<Player>,
    /// Unix seconds.
    pub since: i64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// The Claude session holding a Claude turn, as it named itself.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub session: String,
}

/// Whether zootr runs from Claude's shell, where turns are enforced.
pub fn from_claude() -> bool {
    identity::IDENTITY.claude()
}

/// This Claude session's name: the one named in code, else [`SESSION`].
pub fn session() -> String {
    identity::IDENTITY.session()
}

/// Names this process's session, in place of [`SESSION`], and has every
/// hold checked from any shell. Once: naming another later is an error.
pub fn name_session(session: &str) -> Result<()> {
    identity::IDENTITY.name_session(session)
}

/// Refuses a command playing the game from Claude's shell unless session
/// `session` holds it, and renews that hold. With a queue configured the
/// service decides, else the local `turn.json` (also when the service
/// can't be reached). The maintainer's own commands always go through.
pub fn hold(session: &str) -> Result<()> {
    holds(session, false)
}

/// [`hold`] for a command that only reads the game: the hold's lease
/// isn't renewed, so reads alone never keep a game from the queue. A
/// named session may also read the game the maintainer plays or keeps,
/// holding nothing (maintainer, 2026-12-07).
pub fn sees(session: &str) -> Result<()> {
    holds(session, true)
}

fn holds(session: &str, look: bool) -> Result<()> {
    identity::IDENTITY.holds(session, look)
}

/// Whether `session` holds this machine's game, renewing the hold unless
/// `look`, from any shell.
fn checked(session: &str, look: bool) -> Result<()> {
    ensure!(
        !session.is_empty(),
        "name this Claude session: set {SESSION} (or pass --session) to the name it joined the queue with"
    );
    let turn = Config::load()?.turn;
    if turn.remote() {
        match renewal(&turn, session, look) {
            Renewed::Held => return Ok(()),
            Renewed::Refused(e) => return Err(e),
            Renewed::Unreached(e) => eprintln!("{e:#}: going by the local turn"),
        }
    }
    let turn = Turn::load()?;
    match look && turn.player == Some(Player::Maintainer) {
        true => Ok(()),
        false => turn.ensure_held(session),
    }
}

/// What the queue `turn` says to `session`'s hold of this machine's game,
/// renewing it unless `look`.
fn renewal(turn: &TurnConfig, session: &str, look: bool) -> Renewed {
    let ask = Ask::Renew {
        session: session.into(),
        here: turn.here.clone(),
        look,
    };
    match turn.ask(ask) {
        Ok(held) => match here(turn, session, held.game.as_deref()) {
            Ok(()) => Renewed::Held,
            Err(e) => Renewed::Refused(e),
        },
        Err(e) if unreachable(&e) => Renewed::Unreached(e),
        Err(e) => Renewed::Refused(e),
    }
}

/// For a run that touches the game long after it starts: renews
/// `session`'s hold every `every` on a thread of its own. The returned
/// channel closes once a renewal is refused, so the run stops rather than
/// outlive its turn.
pub fn kept(session: String, every: std::time::Duration) -> std::sync::mpsc::Receiver<()> {
    keeping(every, move || hold(&session))
}

/// Give back the game Claude session `session` holds, once its run has
/// quit it: to the queue's next in line, or free in the local turn file.
pub fn free(session: &str) -> Result<()> {
    let config = crate::config::Config::load()?.turn;
    if config.remote() {
        config.ask(Ask::Free {
            session: session.into(),
        })?;
        return Ok(());
    }
    let now = jiff::Timestamp::now().as_second();
    let free = |turn: Turn| turn.hand(None, String::new(), session.into(), now, true, false);
    Turn::edit(free).map(drop)
}

/// [`kept`] for a harness run (the drill ladder), from any shell: a
/// systemd unit isn't Claude's shell, yet its run must hold its turn like
/// one. Refused unless `session` holds this machine's game now.
pub fn harness(
    session: String,
    every: std::time::Duration,
) -> Result<std::sync::mpsc::Receiver<()>> {
    checked(&session, false)?;
    Ok(keeping(every, move || checked(&session, false)))
}

/// [`held::keep`] for a run that stops on any failed renewal: the
/// returned channel closes once one fails.
fn keeping(
    every: std::time::Duration,
    mut renew: impl FnMut() -> Result<()> + Send + 'static,
) -> std::sync::mpsc::Receiver<()> {
    let (keep, stop) = std::sync::mpsc::channel();
    let renew = move || renew().map_or_else(Renewed::Refused, |()| Renewed::Held);
    let kept = held::keep(every, every, std::time::Duration::ZERO, renew);
    std::thread::spawn(move || {
        if let Ok(why) = kept.lost.recv() {
            eprintln!("{why}: stopping");
        }
        drop((keep, kept.stop));
    });
    stop
}

/// Whether the run [`kept`] or [`harness`] keeps has lost its turn.
pub fn lost(stop: &std::sync::mpsc::Receiver<()>) -> bool {
    matches!(
        stop.try_recv(),
        Err(std::sync::mpsc::TryRecvError::Disconnected)
    )
}

/// How often [`plays`] and a launch's watch look at the game, and how long
/// they wait for it to come up. A launch holds its target as running until
/// its watch sees the game quit, so a slow look keeps the app's buttons
/// off that long.
const LOOK: std::time::Duration = std::time::Duration::from_millis(500);
const LAUNCH: std::time::Duration = std::time::Duration::from_secs(120);

/// The maintainer pressed Play: take this machine's game in the queue at
/// once, and give it back once `running` says the game quit, on the
/// returned thread. Does nothing without a queue, and the queue not
/// answering never stops Play.
pub fn plays(
    turn: TurnConfig,
    running: impl FnMut() -> bool + Send + 'static,
) -> Option<std::thread::JoinHandle<()>> {
    if !turn.remote() || turn.here.is_empty() {
        return None;
    }
    let game = turn.here.clone();
    if let Err(e) = turn.ask(Ask::Take { game: game.clone() }) {
        eprintln!("taking {game} in the turn queue: {e:#}");
        return None;
    }
    Some(std::thread::spawn(move || {
        quits(running);
        if let Err(e) = turn.ask(Ask::Leave { game }) {
            eprintln!("giving the game back to the turn queue: {e:#}");
        }
    }))
}

/// Returns once the game came up and quit, or never came up within two
/// minutes, looking twice a second: a launch's watch.
pub fn quits(running: impl FnMut() -> bool) {
    played(running, LOOK, LAUNCH)
}

/// Returns once the game came up and quit, or never came up within
/// `launch`, looking every `look`.
fn played(
    mut running: impl FnMut() -> bool,
    look: std::time::Duration,
    launch: std::time::Duration,
) {
    let start = std::time::Instant::now();
    while !running() {
        if start.elapsed() >= launch {
            return;
        }
        std::thread::sleep(look);
    }
    while running() {
        std::thread::sleep(look);
    }
}

/// Refuses unless `held`, the game `session` holds, is the one this shell
/// plays ([`playing`]): a hold on another game doesn't cover this one.
fn here(turn: &TurnConfig, session: &str, held: Option<&str>) -> Result<()> {
    holds_played(&playing(turn), session, held)
}

fn holds_played(here: &str, session: &str, held: Option<&str>) -> Result<()> {
    match held {
        Some(game) if !here.is_empty() && game != here => {
            if queue::machine(game) == queue::machine(here) {
                bail!("{session} holds {game}, and this shell plays {here}: set {GAME}={game}")
            }
            bail!("{session} holds {game}, and this machine's game is {here}: run it there")
        }
        _ => Ok(()),
    }
}

/// Whether `e` is the service not answering, rather than refusing.
pub(crate) fn unreachable(e: &anyhow::Error) -> bool {
    e.chain()
        .any(|c| c.downcast_ref::<std::io::Error>().is_some())
}

impl Turn {
    pub fn path() -> Result<PathBuf> {
        Ok(zootr_game::platform::config_file()?.with_file_name("turn.json"))
    }

    /// The saved turn, or a free game when there is none.
    pub fn load() -> Result<Self> {
        Self::read(&Self::path()?)
    }

    fn read(path: &Path) -> Result<Self> {
        match std::fs::read(path) {
            Ok(b) => {
                serde_json::from_slice(&b).with_context(|| format!("reading {}", path.display()))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
        }
    }

    /// Changes the saved turn to what `f` makes of it, and gives it. The
    /// file stays locked from the read to the write, so two sessions never
    /// both take a free game.
    pub fn edit(f: impl FnOnce(Self) -> Result<Self>) -> Result<Self> {
        Self::edit_at(&Self::path()?, f)
    }

    fn edit_at(path: &Path, f: impl FnOnce(Self) -> Result<Self>) -> Result<Self> {
        let lock = path.with_extension("lock");
        let _held = durable::hold(&lock).with_context(|| format!("locking {}", lock.display()))?;
        let turn = f(Self::read(path)?)?;
        let mut json = serde_json::to_vec_pretty(&turn)?;
        json.push(b'\n');
        durable::replace(path, json).with_context(|| format!("writing {}", path.display()))?;
        Ok(turn)
    }

    /// `claude`, `maintainer` or `free`.
    pub fn player(name: &str) -> Result<Option<Player>> {
        Ok(match name {
            "claude" => Some(Player::Claude),
            "maintainer" => Some(Player::Maintainer),
            "free" => None,
            _ => bail!("{name} isn't claude, maintainer or free"),
        })
    }

    /// Refuses unless the turn is Claude session `session`'s.
    pub fn ensure_held(&self, session: &str) -> Result<()> {
        ensure!(
            self.player == Some(Player::Claude) && self.session == session && !session.is_empty(),
            "the game isn't this session's to play ({self}): take a free turn with `zootr turn claude --session NAME`"
        );
        Ok(())
    }

    /// The turn handed to `to` by Claude session `session`. From Claude's
    /// shell, unless `force`: the maintainer's turn can only be handed back
    /// by her, a Claude turn only by the session holding it, and Claude
    /// takes a turn only naming its session.
    pub fn hand(
        &self,
        to: Option<Player>,
        note: String,
        session: String,
        now: i64,
        claude: bool,
        force: bool,
    ) -> Result<Self> {
        if claude && !force {
            if self.player == Some(Player::Maintainer) && to != Some(Player::Maintainer) {
                bail!(
                    "it's the maintainer's turn: only she hands it over (from her own terminal, or with --force)"
                );
            }
            if self.player == Some(Player::Claude) && self.session != session {
                bail!(
                    "it's another Claude session's turn ({self}): only that session hands it over (or --force)"
                );
            }
            if to == Some(Player::Claude) && session.is_empty() {
                bail!(
                    "name this Claude session with --session, so other sessions know the turn isn't theirs"
                );
            }
        }
        let session = match to {
            Some(Player::Claude) => session,
            _ => String::new(),
        };
        Ok(Self {
            player: to,
            since: now,
            note,
            session,
        })
    }
}

impl std::fmt::Display for Turn {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let since = jiff::Timestamp::from_second(self.since)
            .map(|t| {
                t.to_zoned(jiff::tz::TimeZone::system())
                    .strftime("%b %d %H:%M")
                    .to_string()
            })
            .unwrap_or_default();
        match self.player {
            None if self.since == 0 => write!(f, "free")?,
            None => write!(f, "free since {since}")?,
            Some(Player::Maintainer) => write!(f, "the maintainer's turn since {since}")?,
            Some(Player::Claude) if self.session.is_empty() => {
                write!(f, "Claude's turn since {since}")?
            }
            Some(Player::Claude) => write!(f, "Claude's turn ({}) since {since}", self.session)?,
        }
        match self.note.is_empty() {
            true => Ok(()),
            false => write!(f, ": {}", self.note),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_harness_run_names_its_session_from_any_shell() {
        let err = harness(String::new(), std::time::Duration::ZERO).unwrap_err();
        assert!(err.to_string().contains(SESSION), "{err:#}");
    }

    #[test]
    fn a_run_has_lost_its_turn_once_the_keeper_lets_go() {
        let (keep, stop) = std::sync::mpsc::channel::<()>();
        assert!(!lost(&stop));
        drop(keep);
        assert!(lost(&stop));
    }

    #[test]
    fn a_kept_run_stops_once_a_renewal_is_refused() {
        let tries = std::sync::Arc::new(std::sync::Mutex::new(0));
        let counted = tries.clone();
        let stop = keeping(std::time::Duration::from_millis(1), move || {
            let mut tries = counted.lock().unwrap();
            *tries += 1;
            ensure!(*tries < 3, "FakeOther took the game");
            Ok(())
        });
        let closed = stop.recv_timeout(std::time::Duration::from_secs(5));
        assert_eq!(closed, Err(std::sync::mpsc::RecvTimeoutError::Disconnected));
        assert_eq!(*tries.lock().unwrap(), 3);
    }

    #[test]
    fn a_hold_covers_only_this_machine_s_game() {
        let turn = TurnConfig {
            here: "near".into(),
            ..TurnConfig::default()
        };
        assert!(here(&turn, "a", Some("near")).is_ok());
        let far = here(&turn, "a", Some("far")).unwrap_err().to_string();
        assert!(
            far.contains("a holds far, and this machine's game is near"),
            "{far}"
        );
        assert!(
            here(&TurnConfig::default(), "a", Some("far")).is_ok(),
            "no `here` set"
        );
    }

    #[test]
    fn played_returns_once_the_game_came_up_and_quit_or_never_came_up() {
        let ms = std::time::Duration::from_millis(1);
        let mut looks = [false, false, true, true, false].into_iter();
        played(|| looks.next().unwrap(), ms, ms * 1000);
        assert_eq!(looks.next(), None, "looked until it quit");
        let mut never = 0;
        played(
            || {
                never += 1;
                false
            },
            ms,
            ms * 20,
        );
        assert!(never > 1);
    }

    /// Two sessions asking at once: one gets the free game, the other is told
    /// whose it is.
    #[test]
    fn only_one_session_takes_a_free_turn() {
        let path = scratch::dir("turn-file").join("turn.json");
        let took = std::thread::scope(|s| {
            let asks: Vec<_> = (0..8)
                .map(|n| {
                    let path = &path;
                    s.spawn(move || {
                        let to = Some(Player::Claude);
                        Turn::edit_at(path, |turn| {
                            turn.hand(to, String::new(), format!("s{n}"), 1, true, false)
                        })
                        .is_ok()
                    })
                })
                .collect();
            asks.into_iter()
                .map(|a| a.join().unwrap())
                .filter(|&ok| ok)
                .count()
        });
        assert_eq!(took, 1);
    }

    fn held(player: Option<Player>) -> Turn {
        Turn {
            player,
            since: 1,
            note: String::new(),
            session: String::new(),
        }
    }

    fn claudes(session: &str) -> Turn {
        Turn {
            session: session.into(),
            ..held(Some(Player::Claude))
        }
    }

    #[test]
    fn only_the_session_holding_the_turn_plays_from_claudes_shell() {
        assert!(claudes("fake-mine").ensure_held("fake-mine").is_ok());
        assert!(claudes("fake-other").ensure_held("fake-mine").is_err());
        assert!(claudes("").ensure_held("").is_err());
        assert!(held(None).ensure_held("fake-mine").is_err());
        assert!(
            held(Some(Player::Maintainer))
                .ensure_held("fake-mine")
                .is_err()
        );
    }

    #[test]
    fn claude_never_takes_the_maintainers_turn() {
        let hers = held(Some(Player::Maintainer));
        assert!(
            hers.hand(
                Some(Player::Claude),
                String::new(),
                "fake-mine".into(),
                2,
                true,
                false
            )
            .is_err()
        );
        assert!(
            hers.hand(None, String::new(), "fake-mine".into(), 2, true, false)
                .is_err()
        );
        assert!(
            hers.hand(
                Some(Player::Claude),
                String::new(),
                "fake-mine".into(),
                2,
                true,
                true
            )
            .is_ok()
        );
        assert!(
            hers.hand(
                Some(Player::Claude),
                String::new(),
                String::new(),
                2,
                false,
                false
            )
            .is_ok()
        );
    }

    #[test]
    fn claude_takes_a_free_turn_and_hands_its_own_back() {
        let free = held(None).hand(
            Some(Player::Claude),
            "notes".into(),
            "fake-mine".into(),
            2,
            true,
            false,
        );
        let mine = free.unwrap();
        assert_eq!((mine.player, mine.since), (Some(Player::Claude), 2));
        assert!(
            mine.hand(
                Some(Player::Maintainer),
                String::new(),
                "fake-mine".into(),
                3,
                true,
                false
            )
            .is_ok()
        );
        assert!(
            mine.hand(None, String::new(), "fake-mine".into(), 3, true, false)
                .is_ok()
        );
    }

    #[test]
    fn a_session_hands_over_only_its_own_turn() {
        let theirs = claudes("fake-other");
        let to = |to, session: &str, force| {
            theirs.hand(to, String::new(), session.into(), 2, true, force)
        };
        assert!(to(None, "fake-mine", false).is_err());
        assert!(to(Some(Player::Claude), "fake-mine", false).is_err());
        assert!(to(None, "", false).is_err());
        assert!(to(None, "fake-other", false).is_ok());
        assert!(to(Some(Player::Claude), "fake-mine", true).is_ok());
        assert!(
            theirs
                .hand(None, String::new(), String::new(), 2, false, false)
                .is_ok()
        );
    }

    #[test]
    fn a_turn_without_a_session_is_handed_back_without_one() {
        let old = claudes("");
        assert!(
            old.hand(None, String::new(), String::new(), 2, true, false)
                .is_ok()
        );
        assert!(
            old.hand(None, String::new(), "fake-mine".into(), 2, true, false)
                .is_err()
        );
    }

    #[test]
    fn claude_takes_a_turn_only_naming_its_session() {
        let free = held(None);
        let take = |session: &str| {
            free.hand(
                Some(Player::Claude),
                String::new(),
                session.into(),
                2,
                true,
                false,
            )
        };
        assert!(take("").is_err());
        let mine = take("fake-mine").unwrap();
        assert_eq!(mine.session, "fake-mine");
        assert_eq!(
            mine.to_string().split(" since").next(),
            Some("Claude's turn (fake-mine)")
        );
    }

    #[test]
    fn a_turn_handed_away_from_claude_drops_the_session() {
        let back =
            claudes("fake-mine").hand(None, String::new(), "fake-mine".into(), 2, true, false);
        assert_eq!(back.unwrap().session, "");
    }

    #[test]
    fn an_old_file_without_a_session_loads() {
        let old: Turn = serde_json::from_str(r#"{"player":"claude","since":1}"#).unwrap();
        assert_eq!(old, claudes(""));
    }

    #[test]
    fn a_missing_note_stays_out_of_the_file() {
        let json = serde_json::to_string(&held(Some(Player::Claude))).unwrap();
        assert_eq!(json, r#"{"player":"claude","since":1}"#);
        assert_eq!(Turn::default().to_string(), "free");
    }

    #[test]
    fn a_hold_covers_the_game_this_shell_plays_and_says_how_to_play_another_slot() {
        assert!(holds_played("other-2", "a", Some("other-2")).is_ok());
        assert!(holds_played("other", "a", None).is_ok());
        let slot = holds_played("other", "a", Some("other-2"))
            .unwrap_err()
            .to_string();
        assert!(slot.contains(&format!("{GAME}=other-2")), "{slot}");
        let away = holds_played("other", "a", Some("mac"))
            .unwrap_err()
            .to_string();
        assert!(away.contains("run it there"), "{away}");
    }
}
