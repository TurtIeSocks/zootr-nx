//! What the client tells its front end, and how each note reads in a log.

use std::time::Duration;

use super::room_state::RoomHints;
use zootr_content::foreign::brief;

/// What the core tells its front end.
#[derive(Clone, Debug, PartialEq)]
pub enum Note {
    Connecting,
    Connected,
    /// The server refused the slot, with its reasons. No retry.
    Refused(String),
    /// Lost, retrying after the wait.
    Lost(String, Duration),
    /// Locations sent, by name.
    Sent(Vec<String>),
    /// Locations the server has taken from us, by name: its item-send
    /// message for each, the only reply a check gets.
    Confirmed(Vec<String>),
    Received {
        item: String,
        from: String,
    },
    Goal,
    /// Link died, and the room was told.
    Died,
    /// Link was killed for a death in the room.
    Killed {
        from: String,
        cause: Option<String>,
    },
    /// Something went wrong that the core keeps going past. Said once
    /// while it lasts.
    Trouble(String),
    /// A trouble that lasted has cleared.
    Cleared(String),
    /// The game can't be read, and why. Nothing reaches Link until
    /// [`Note::Reachable`].
    Unreachable(String),
    Reachable,
    /// Checks the room has marked checked, by hash: each one on connecting,
    /// then the new ones. A `!collect` or `!release` changes no flag in the
    /// game, so only the room knows.
    RoomChecked(Vec<u64>),
    /// The room's hints at our checks and at our items elsewhere, the
    /// whole lists each time.
    RoomHints(RoomHints),
}

/// The most a log shows of a DeathLink's words, in characters. Any player
/// in the room can write them.
const LONGEST: usize = 200;

impl std::fmt::Display for Note {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Self::Connecting => write!(f, "connecting"),
            Self::Connected => write!(f, "connected"),
            Self::Refused(why) => write!(f, "refused: {why}"),
            Self::Lost(why, wait) => write!(f, "lost ({why}), retrying in {} s", wait.as_secs()),
            Self::Sent(names) => write!(f, "sent {}", names.join(", ")),
            Self::Confirmed(names) => write!(f, "server has {}", names.join(", ")),
            Self::Received { item, from } => write!(f, "received {item} from {from}"),
            Self::Goal => write!(f, "goal sent"),
            Self::Died => write!(f, "Link died, DeathLink sent"),
            Self::Killed { from, cause } => match cause {
                Some(cause) => write!(f, "DeathLink: {}", brief(cause, LONGEST)),
                None => write!(f, "DeathLink: {} died", brief(from, LONGEST)),
            },
            Self::Trouble(why) => write!(f, "{why}"),
            Self::Cleared(why) => write!(f, "cleared: {why}"),
            Self::Unreachable(why) => write!(f, "can't reach the game: {why}"),
            Self::Reachable => write!(f, "the game answers again"),
            Self::RoomChecked(spots) => write!(f, "the room checked {} of ours", spots.len()),
            Self::RoomHints(hints) => write!(
                f,
                "the room hints {} of ours, {} elsewhere",
                hints.ours.len(),
                hints.elsewhere.len()
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A terminal acts on control characters, and any player writes a cause.
    #[test]
    fn another_player_s_words_read_as_plain_short_text() {
        let killed = |from: &str, cause: Option<&str>| {
            let (from, cause) = (from.into(), cause.map(Into::into));
            Note::Killed { from, cause }.to_string()
        };
        let cause = "\u{1b}[2JFake fell\ninto a pit";
        assert_eq!(
            killed("Fake", Some(cause)),
            "DeathLink: [2JFake fellinto a pit"
        );
        assert_eq!(killed("Fa\u{7}ke", None), "DeathLink: Fake died");
        let long = killed("Fake", Some(&"a".repeat(LONGEST + 1)));
        assert_eq!(long, format!("DeathLink: {}…", "a".repeat(LONGEST - 1)));
    }
}
