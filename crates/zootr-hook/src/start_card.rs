//! The card that tells a new file about Warp (N64), in seeds with
//! [`crate::WARP`]. See `game/start.rs`.

/// The seed's event that opens the card, in the map change flow.
pub const EVENT: &[u8] = b"Rando_StartCard\0";
/// How long Link has to have been free to move before the card comes up.
/// Asked for as the load ends, it's spent while the screen is still black.
pub const SETTLE_MS: u64 = 3000;

/// Since when Link has been free to move, 0 while he isn't.
#[derive(Clone, Copy, Debug, Default)]
#[repr(transparent)]
pub struct Settle(pub(crate) u64);

impl Settle {
    /// Whether he's been free long enough, on an update at `ms`.
    pub fn step(&mut self, free: bool, ms: u64) -> bool {
        match (free, self.0) {
            (false, _) => self.0 = 0,
            (true, 0) => self.0 = ms,
            (true, since) => return ms.saturating_sub(since) >= SETTLE_MS,
        }
        false
    }

    /// `event`, once Link has been free long enough to run it. Called on
    /// every update: one with nothing due starts the wait over.
    pub fn due<T>(&mut self, event: Option<T>, free: bool, ms: u64) -> Option<T> {
        let ready = self.step(free && event.is_some(), ms);
        event.filter(|_| ready)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_waits_until_link_has_been_free_a_while() {
        let mut settle = Settle::default();
        assert!(!settle.step(false, 10));
        assert!(!settle.step(true, 20));
        assert!(!settle.step(true, 19 + SETTLE_MS));
        assert!(settle.step(true, 20 + SETTLE_MS));
        // An event or a load in between starts the wait over.
        assert!(!settle.step(false, 5000));
        assert!(!settle.step(true, 5001));
        assert!(!settle.step(true, 5000 + SETTLE_MS));
        assert!(settle.step(true, 5001 + SETTLE_MS));
    }

    #[test]
    fn a_wait_starts_over_once_nothing_is_due() {
        let mut settle = Settle::default();
        assert_eq!(settle.due(Some("key"), true, 10), None);
        // Another file is loaded, with nothing due in it.
        assert_eq!(settle.due(None::<&str>, true, 20), None);
        assert_eq!(settle.due(Some("key"), true, 10 + SETTLE_MS), None);
        assert_eq!(
            settle.due(Some("key"), true, 10 + 2 * SETTLE_MS),
            Some("key")
        );
    }
}
