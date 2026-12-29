//! A run's turn with no queue set: this machine's own game, held in the
//! local `turn.json`. There's no line, so it's free or the run is refused,
//! and no lease, so a run that was killed leaves it held.

use std::path::Path;

use anyhow::{Result, bail};

use super::held::Renewed;
use super::{Player, Turn, TurnConfig, Who};

/// Frees a turn whose run is gone.
pub const FREES: &str = "zootr turn free --force";

/// What this machine's game is called when the config names none.
const UNNAMED: &str = "this machine's";

/// This machine's game, as a run names it.
pub fn game(turn: &TurnConfig) -> &str {
    match turn.here.is_empty() {
        true => UNNAMED,
        false => &turn.here,
    }
}

/// Take the local turn for `session`'s run, saying `note`. Refused while
/// someone else holds it, or for a game `on` that isn't this machine's.
pub fn take(turn: &TurnConfig, session: &str, note: &str, on: Option<&str>) -> Result<()> {
    take_at(&Turn::path()?, game(turn), session, note, on)
}

fn take_at(path: &Path, game: &str, session: &str, note: &str, on: Option<&str>) -> Result<()> {
    if let Some(on) = on.filter(|on| *on != game) {
        bail!(
            "the run asks for the game {on}, and naming a game needs a turn queue: leave `on` \
             out, or set turn.url in the config"
        );
    }
    let now = zootr_game::clock::now() as i64;
    Turn::edit_at(path, |held| {
        match held.player {
            Some(Player::Maintainer) => bail!(
                "the game isn't free ({held}): only who is playing gives it back, with \
                 `zootr turn free` in their own terminal"
            ),
            Some(Player::Claude) if held.session != session => {
                bail!("the game isn't free ({held}): if that run is over, `{FREES}` gives it back")
            }
            _ => {}
        }
        let to = Some(Player::Claude);
        held.hand(to, note.into(), session.into(), now, Who::Claude)
    })
    .map(drop)
}

/// Whether the local turn is still `session`'s.
pub(super) fn renewed(session: &str) -> Renewed {
    match Turn::path() {
        Ok(path) => renewed_at(&path, session),
        Err(e) => Renewed::Unreached(e),
    }
}

fn renewed_at(path: &Path, session: &str) -> Renewed {
    match Turn::read(path) {
        Ok(turn) => (turn.ensure_held(session)).map_or_else(Renewed::Refused, |()| Renewed::Held),
        Err(e) => Renewed::Unreached(e),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn file(name: &str) -> PathBuf {
        scratch::dir(name).join("turn.json")
    }

    fn give(path: &Path, to: Option<Player>, session: &str) {
        let hand = |turn: Turn| turn.hand(to, String::new(), session.into(), 2, Who::Maintainer);
        Turn::edit_at(path, hand).unwrap();
    }

    fn refused(path: &Path, on: Option<&str>) -> String {
        let took = take_at(path, UNNAMED, "fake-mine", "notes", on);
        took.unwrap_err().to_string()
    }

    #[test]
    fn a_free_turn_is_taken_and_held_until_its_handed_on() {
        let path = file("local-turn-free");
        take_at(&path, UNNAMED, "fake-mine", "notes", None).unwrap();
        let turn = Turn::read(&path).unwrap();
        assert_eq!((&*turn.session, &*turn.note), ("fake-mine", "notes"));
        assert!(matches!(renewed_at(&path, "fake-mine"), Renewed::Held));
        give(&path, Some(Player::Maintainer), "");
        let lost = renewed_at(&path, "fake-mine");
        assert!(matches!(lost, Renewed::Refused(_)), "{lost:?}");
    }

    #[test]
    fn another_runs_turn_is_refused_with_its_name_and_what_frees_it() {
        let path = file("local-turn-other");
        give(&path, Some(Player::Claude), "fake-other");
        let why = refused(&path, None);
        assert!(why.contains("fake-other") && why.contains(FREES), "{why}");
        assert_eq!(Turn::read(&path).unwrap().session, "fake-other");
        give(&path, None, "");
        take_at(&path, UNNAMED, "fake-mine", "notes", None).unwrap();
    }

    #[test]
    fn a_persons_turn_is_refused_without_a_way_to_force_it() {
        let path = file("local-turn-person");
        give(&path, Some(Player::Maintainer), "");
        let why = refused(&path, None);
        assert!(why.contains("their own terminal"), "{why}");
        assert!(!why.contains("--force"), "{why}");
    }

    #[test]
    fn a_named_game_needs_a_queue_unless_its_this_machines() {
        let path = file("local-turn-on");
        let why = refused(&path, Some("FakeGame"));
        assert!(
            why.contains("FakeGame") && why.contains("turn.url"),
            "{why}"
        );
        assert_eq!(Turn::read(&path).unwrap(), Turn::default(), "not taken");
        take_at(&path, UNNAMED, "fake-mine", "notes", Some(UNNAMED)).unwrap();
    }

    #[test]
    fn this_machines_game_goes_by_the_configs_name() {
        let named = TurnConfig {
            here: "near".into(),
            ..TurnConfig::default()
        };
        assert_eq!(game(&named), "near");
        assert_eq!(game(&TurnConfig::default()), UNNAMED);
    }

    #[test]
    fn a_turn_file_that_cant_be_read_isnt_a_lost_hold() {
        let path = file("local-turn-broken");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "{").unwrap();
        let read = renewed_at(&path, "fake-mine");
        assert!(matches!(read, Renewed::Unreached(_)), "{read:?}");
    }
}
