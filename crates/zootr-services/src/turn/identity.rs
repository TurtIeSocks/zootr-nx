//! Who this process plays as: its session and its game, named once in
//! code by a long-lived process, else read from the environment.

use std::ffi::OsString;
use std::sync::OnceLock;

use anyhow::{Result, ensure};

use super::{GAME, SESSION};

/// The process's one identity, behind [`super::session`] and [`super::playing`].
pub(super) static IDENTITY: Identity = Identity::new(|key| std::env::var_os(key));

pub(super) struct Identity {
    session: OnceLock<String>,
    game: OnceLock<String>,
    env: fn(&str) -> Option<OsString>,
}

impl Identity {
    pub(super) const fn new(env: fn(&str) -> Option<OsString>) -> Self {
        Self {
            session: OnceLock::new(),
            game: OnceLock::new(),
            env,
        }
    }

    pub(super) fn name_session(&self, session: &str) -> Result<()> {
        once(&self.session, "session", session)
    }

    pub(super) fn name_game(&self, game: &str) -> Result<()> {
        once(&self.game, "game", game)
    }

    /// The named session, else [`SESSION`].
    pub(super) fn session(&self) -> String {
        match self.session.get() {
            Some(session) => session.clone(),
            None => self.var(SESSION).unwrap_or_default(),
        }
    }

    /// The named game, else a non-empty [`GAME`].
    pub(super) fn game(&self) -> Option<String> {
        match self.game.get() {
            Some(game) => Some(game.clone()),
            None => self.var(GAME).filter(|g| !g.is_empty()),
        }
    }

    pub(super) fn claude(&self) -> bool {
        (self.env)("CLAUDECODE").is_some()
    }

    /// Checks `session`'s hold when this process named its session or runs
    /// from Claude's shell.
    pub(super) fn holds(&self, session: &str, look: bool) -> Result<()> {
        if self.session.get().is_none() && !self.claude() {
            return Ok(());
        }
        super::checked(session, look)
    }

    fn var(&self, key: &str) -> Option<String> {
        (self.env)(key).and_then(|v| v.into_string().ok())
    }
}

fn once(cell: &OnceLock<String>, what: &str, name: &str) -> Result<()> {
    let named = cell.get_or_init(|| name.to_owned());
    ensure!(
        named == name,
        "this process's {what} is already {named}, not {name}"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bare() -> Identity {
        Identity::new(|_| None)
    }

    fn shell() -> Identity {
        Identity::new(|key| match key {
            SESSION => Some("fake-shell".into()),
            GAME => Some("other-2".into()),
            _ => None,
        })
    }

    #[test]
    fn a_named_session_is_read_back() {
        let id = shell();
        id.name_session("fake-mine").unwrap();
        assert_eq!(id.session(), "fake-mine");
    }

    #[test]
    fn a_session_is_named_once() {
        let id = bare();
        id.name_session("fake-mine").unwrap();
        assert!(id.name_session("fake-mine").is_ok());
        let err = id.name_session("fake-other").unwrap_err().to_string();
        assert!(err.contains("already fake-mine"), "{err}");
        assert_eq!(id.session(), "fake-mine");
    }

    #[test]
    fn a_named_game_is_read_back() {
        let id = shell();
        id.name_game("other").unwrap();
        assert_eq!(id.game().as_deref(), Some("other"));
    }

    #[test]
    fn a_game_is_named_once() {
        let id = bare();
        id.name_game("other").unwrap();
        assert!(id.name_game("other").is_ok());
        let err = id.name_game("other-2").unwrap_err().to_string();
        assert!(err.contains("already other"), "{err}");
        assert_eq!(id.game().as_deref(), Some("other"));
    }

    #[test]
    fn nothing_named_falls_back_to_the_environment() {
        assert_eq!(shell().session(), "fake-shell");
        assert_eq!(shell().game().as_deref(), Some("other-2"));
        assert_eq!(bare().session(), "");
        assert_eq!(bare().game(), None);
        let empty = Identity::new(|_| Some("".into()));
        assert_eq!(empty.game(), None);
    }

    #[test]
    fn a_named_session_has_its_hold_checked_outside_claudes_shell() {
        let id = bare();
        assert!(!id.claude());
        assert!(id.holds("", false).is_ok(), "the maintainer's shell");
        id.name_session("fake-mine").unwrap();
        let err = id.holds("", false).unwrap_err().to_string();
        assert!(err.contains(SESSION), "{err}");
    }
}
