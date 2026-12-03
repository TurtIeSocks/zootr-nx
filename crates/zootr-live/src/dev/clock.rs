//! `zootr dev time`: the game's hour of day.

use std::fmt;

use anyhow::Result;
use serde::Serialize;

use super::{Dev, Request};
use crate::live::Memory;

/// An hour the game's clock was set to, with the hook's word for it.
#[derive(Debug, Serialize)]
pub struct Timed {
    pub hour: u32,
    pub done: &'static str,
}

impl fmt::Display for Timed {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self.done)
    }
}

impl<M: Memory> Dev<M> {
    /// Set the game's clock to `hour`, 0 to 23.
    pub fn set_time(&self, hour: u32) -> Result<Timed> {
        let done = self.ask(&Request::Time(hour))?;
        Ok(Timed { hour, done })
    }
}

#[cfg(test)]
mod tests {
    use crate::dev::tests::hooked;

    #[test]
    fn setting_the_clock_says_the_hooks_word() {
        let dev = hooked();
        assert_eq!(dev.set_time(6).unwrap().to_string(), "set");
        let err = dev.set_time(24).unwrap_err();
        assert_eq!(err.to_string(), "an hour is 0 to 23");
    }
}
