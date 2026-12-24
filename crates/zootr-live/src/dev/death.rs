//! Link's hearts and his death: what tells it, and how a verb that plays
//! him ends on it. At no hearts the game plays his death, then waits on
//! its Game Over screen inside that event, so every later input goes to
//! its menu.

use std::fmt;
use std::time::{Duration, Instant};

use anyhow::{Result, ensure};

use super::Dev;
use crate::live::Memory;

/// How long a bottled fairy gets to bring him back: his hearts were back
/// 5.8 s after a death on a slot.
const SAVED: Duration = Duration::from_secs(10);

/// How often his hearts are read while she might.
const TICK: Duration = Duration::from_millis(250);

/// Link is dead: a typed failure of [`Dev::alive`].
#[derive(Debug)]
pub struct Died;

impl fmt::Display for Died {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("Link died: the game waits on its Game Over screen")
    }
}

impl std::error::Error for Died {}

impl<M: Memory> Dev<M> {
    /// Link's hearts now, in quarters.
    pub fn hearts(&self) -> Result<i32> {
        self.read(zootr_game::saved::HEARTS)
    }

    /// Link has no hearts left. The title screen, with no Link, has none
    /// either, and a map loading is past his death.
    pub fn dead(&self) -> Result<bool> {
        if self.hearts()? > 0 {
            return Ok(false);
        }
        let state = self.state()?;
        Ok(!state.loading && !state.map.is_empty())
    }

    /// [`Dev::dead`], and no fairy brings him back.
    pub fn died(&self) -> Result<bool> {
        stays(SAVED, TICK, || self.dead())
    }

    /// Fails with [`Died`] once Link has [`Dev::died`].
    pub fn alive(&self) -> Result<()> {
        self.alive_after(SAVED)
    }

    /// [`Dev::alive`], giving a fairy `within`.
    fn alive_after(&self, within: Duration) -> Result<()> {
        ensure!(!stays(within, TICK, || self.dead())?, Died);
        Ok(())
    }
}

/// Whether `dead` holds at every look, one a `tick`, for `within`.
fn stays(within: Duration, tick: Duration, mut dead: impl FnMut() -> Result<bool>) -> Result<bool> {
    let start = Instant::now();
    while dead()? {
        if start.elapsed() >= within {
            return Ok(true);
        }
        std::thread::sleep(tick);
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dev::tests::playing;
    use zootr_game::saved::HEARTS;

    #[test]
    fn link_died_only_if_no_fairy_brings_him_back() {
        let ms = Duration::from_millis;
        let after = |looks: usize| {
            let mut n = 0;
            stays(ms(20), ms(1), move || {
                n += 1;
                Ok(n <= looks)
            })
        };
        assert!(!after(0).unwrap(), "alive");
        assert!(!after(2).unwrap(), "back on his feet");
        assert!(after(usize::MAX).unwrap());
    }

    #[test]
    fn a_death_is_told_apart_from_any_other_failure() {
        let dev = playing("FakeHill", &[("Int", HEARTS.id(), &[0; 4])]);
        let failed = dev
            .alive_after(Duration::ZERO)
            .unwrap_err()
            .context("dev go");
        assert!(failed.is::<Died>(), "{failed:#}");
        dev.write(HEARTS, 12).unwrap();
        dev.alive_after(Duration::ZERO).unwrap();
    }
}
