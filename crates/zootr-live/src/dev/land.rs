//! Waiting for a teleport to land, and what held it when it never does.

use std::time::Duration;

use anyhow::Result;

use super::{Dev, State, StillBusy, TICK, wait_while};
use crate::live::Memory;
use zootr_game::known::MapName;

/// How long a teleport gets to land and its arrival to end.
pub(super) const LAND: Duration = Duration::from_secs(30);
/// How [`Dev::land`] fails: the game took the teleport and never moved,
/// as it does after some scenes a `Play` request started.
pub const NEVER_LANDED: &str = "the teleport never landed";

impl<M: Memory> Dev<M> {
    /// Wait for a teleport to land in `map` and its arrival event to end.
    /// The flags alone read quiet for a moment while the screen fades out,
    /// so the map has to be the new one too.
    pub fn land(&self, map: &MapName) -> Result<()> {
        self.land_holding(map, || Ok(()))
    }

    /// [`Dev::land`], running `hold` at every look until Link lands. A value
    /// the load resets, written again while it loads, is there when the
    /// map's actors spawn and read it.
    pub fn land_holding(&self, map: &MapName, mut hold: impl FnMut() -> Result<()>) -> Result<()> {
        std::thread::sleep(Duration::from_secs(1));
        let mut last = None;
        let busy = || {
            hold()?;
            let s = self.state()?;
            let busy = s.loading || s.event || s.map != *map;
            last = Some(s);
            Ok(busy)
        };
        let landed = wait_while(busy, LAND, TICK);
        landed.map_err(|e| unlanded(e, last.as_ref(), map))
    }
}

/// `e`, said as a teleport to `map` that never landed only when the wait ran
/// out: a look or a hold that failed says nothing of the landing.
fn unlanded(e: anyhow::Error, last: Option<&State>, map: &MapName) -> anyhow::Error {
    match (e.is::<StillBusy>(), last) {
        (false, _) => e,
        (true, Some(s)) => e.context(format!("{NEVER_LANDED} in {map}: {}", busy_with(s, map))),
        (true, None) => e.context(format!("{NEVER_LANDED} in {map}")),
    }
}

/// What still holds a teleport to `map` off, by the last look.
fn busy_with(s: &State, map: &MapName) -> String {
    let mut why = Vec::new();
    if s.loading {
        why.push("loading".to_owned());
    }
    if s.event {
        why.push("an event playing".to_owned());
    }
    if s.map != *map {
        why.push(format!("Link in {}", s.map));
    }
    why.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dev::Switches;
    use zootr_game::known::map;

    #[test]
    fn only_a_wait_that_ran_out_never_landed() {
        let said = |e: anyhow::Error| format!("{:#}", unlanded(e, None, &MapName::of("FakeHill")));
        let out = said(StillBusy(LAND).into());
        assert_eq!(
            out,
            format!("{NEVER_LANDED} in FakeHill: still busy after 30s")
        );
        assert_eq!(said(anyhow::anyhow!("no entry")), "no entry");
    }

    #[test]
    fn a_teleport_that_never_lands_says_what_held_it() {
        let state = |map: &str, loading, event| State {
            map: map.into(),
            child: true,
            loading,
            event,
            switches: Switches::default(),
        };
        let home = state(map::KOKIRI_FOREST_CHILD, false, false);
        assert_eq!(
            busy_with(&home, map::GERUDO_FORTRESS_ADULT),
            format!("Link in {}", map::KOKIRI_FOREST_CHILD)
        );
        let there = state(map::GERUDO_FORTRESS_ADULT, true, true);
        assert_eq!(
            busy_with(&there, map::GERUDO_FORTRESS_ADULT),
            "loading, an event playing"
        );
    }
}
