//! Rewrite the next reserved map change as soon as it's written: where a
//! door sends Link (the map, the arrival point, the arrival event), to
//! learn which of them the load still reads afterwards.

use std::mem::offset_of;
use std::time::{Duration, Instant};

use anyhow::{Result, bail, ensure};
use zootr_hook::Shared;
use zootr_hook::rescue::{RESERVED, Watch};

use super::Dev;
use crate::live::{self, Memory};
use zootr_game::saved::{NEXT_STARTER, PENDING_MAP};

/// How long a redirect waits for a map change, unless told otherwise.
pub const REDIRECT_WAIT: Duration = Duration::from_secs(60);

/// The names a redirect writes over a reserved map change: an empty one is
/// left alone and `-` empties it.
pub struct Reserved<'a> {
    pub map: &'a str,
    pub spot: &'a str,
    pub event: &'a str,
    /// The event's starter, the spot when empty.
    pub starter: &'a str,
}

impl<M: Memory> Dev<M> {
    /// Waits up to `secs` for a map change to reserve, writes `to` over it
    /// and says what it replaced, how fast, and whether the game was loading
    /// by then.
    pub fn redirect(&self, to: &Reserved, secs: u64, after: u64) -> Result<String> {
        let starter = if to.starter.is_empty() {
            to.spot
        } else {
            to.starter
        };
        let to = [to.map, to.spot, to.event, starter];
        let [map, spot, event] = RESERVED;
        let names = [map, spot, event, NEXT_STARTER];
        let locate = || -> Result<Vec<(u64, usize)>> {
            (names.iter())
                .map(|id| {
                    live::locate(&self.game, self.global, id.id()).map(|(_, a, len)| (a, len))
                })
                .collect()
        };
        let at = locate()?;
        for (text, (_, len)) in to.iter().zip(&at) {
            ensure!(text.len() < *len, "{text} doesn't fit {len} bytes");
        }
        let start = Instant::now();
        while self.game.read(at[0].0, 1)?[0] == 0 {
            if start.elapsed() > Duration::from_secs(secs) {
                bail!("no map change reserved in {secs} s");
            }
        }
        let (reserved, seen) = (Instant::now(), start.elapsed());
        // The rescue's `armed` word, which the hook's map load sets.
        let armed_at = self
            .main
            .shared(offset_of!(Shared, rescue) + offset_of!(Watch, armed));
        let armed_then = self.game.u32(armed_at)? != 0;
        // The rescue's copy, which Link's update makes once it sees the
        // reserve (and the map load, which `armed` marks).
        let (_, pending_at, _) = live::locate(&self.game, self.global, PENDING_MAP.id())?;
        let mut marks = Marks {
            pending: (pending_at, self.game.read(pending_at, 1)?[0] != 0),
            armed: (armed_at, armed_then),
            said: vec![],
        };
        if marks.pending.1 {
            marks.said.push("pending already at the reserve".into());
        }
        while reserved.elapsed() < Duration::from_millis(after) {
            marks.look(&self.game, reserved)?;
        }
        let was: Vec<String> = (at.iter())
            .map(|&(a, len)| (self.game.read(a, len)).map(|b| live::cstr(&b).into_owned()))
            .collect::<Result<_>>()?;
        // The waits are long: a reload moves the names, and the game may
        // have used the reserve, which a late write would make again.
        ensure!(
            locate()? == at,
            "the game's data reloaded while this waited, nothing written"
        );
        ensure!(
            self.game.read(at[0].0, 1)?[0] != 0,
            "the game took the map change before it could be written, nothing written"
        );
        for (text, &(a, _)) in to.iter().zip(&at) {
            if !text.is_empty() {
                let text = if *text == "-" { "" } else { text };
                let mut bytes = text.as_bytes().to_vec();
                bytes.push(0);
                self.game.write(a, &bytes)?;
            }
        }
        let wrote = reserved.elapsed();
        let mut used = false;
        while reserved.elapsed() < Duration::from_secs(15) {
            marks.look(&self.game, reserved)?;
            if !used && self.game.read(at[0].0, 1)?[0] == 0 {
                used = true;
                (marks.said).push(format!("emptied at +{} ms", reserved.elapsed().as_millis()));
            }
        }
        Ok(format!(
            "replaced {} after {} ms, written by +{} ms (armed at reserve: {armed_then}); {}",
            was.join(" / "),
            seen.as_millis(),
            wrote.as_millis(),
            marks.said.join(", ")
        ))
    }
}

/// What a redirect's looks saw the game do after the reserve, and when.
struct Marks {
    /// Where the rescue's copy of the map change is, and whether it was seen.
    pending: (u64, bool),
    /// Where the rescue's `armed` word is, and whether it was seen set.
    armed: (u64, bool),
    said: Vec<String>,
}

impl Marks {
    /// Note what showed up, timed from the reserve at `since`.
    fn look(&mut self, mem: &impl Memory, since: Instant) -> Result<()> {
        let now = || since.elapsed().as_millis();
        if !self.pending.1 && mem.read(self.pending.0, 1)?[0] != 0 {
            self.pending.1 = true;
            self.said.push(format!("pending at +{} ms", now()));
        }
        if !self.armed.1 && mem.u32(self.armed.0)? != 0 {
            self.armed.1 = true;
            self.said.push(format!("armed at +{} ms", now()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use zootr_game::game::Release;

    use super::*;
    use crate::dev::tests::fake_main;
    use crate::live::tests::{Fake, holding};

    /// A game that takes the map change once it has been seen reserved.
    struct Takes {
        fake: Fake,
        reserve: u64,
        taken: Cell<bool>,
    }

    impl Memory for Takes {
        fn read(&self, at: u64, len: usize) -> Result<Vec<u8>> {
            let got = self.fake.read(at, len)?;
            if at == self.reserve && len == 1 && !self.taken.replace(true) {
                self.fake.write(at, &[0])?;
            }
            Ok(got)
        }

        fn write(&self, at: u64, data: &[u8]) -> Result<()> {
            self.fake.write(at, data)
        }
    }

    #[test]
    fn a_look_marks_each_thing_once() {
        let fake = Fake::new(vec![(0x100, vec![1]), (0x200, vec![0; 4])]);
        let mut marks = Marks {
            pending: (0x100, false),
            armed: (0x200, false),
            said: vec![],
        };
        let since = Instant::now();
        marks.look(&fake, since).unwrap();
        fake.write(0x200, &[1]).unwrap();
        marks.look(&fake, since).unwrap();
        marks.look(&fake, since).unwrap();
        let said: Vec<_> = (marks.said.iter())
            .map(|m| m.split_once(" at +").unwrap().0)
            .collect();
        assert_eq!(said, ["pending", "armed"]);
    }

    #[test]
    fn a_reserve_the_game_took_during_the_wait_isnt_written_over() {
        let [map, spot, event] = RESERVED;
        let names = [map, spot, event, NEXT_STARTER, PENDING_MAP];
        let values = names.map(|id| ("String64", id.id(), &b"FakeHill"[..]));
        let fake = holding(&values);
        let (_, reserve, _) = live::locate(&fake, 0x1000, map.id()).unwrap();
        let main = fake_main(Release::V111);
        let mut blocks = fake.blocks();
        blocks.push((main.shared(0), vec![0; size_of::<Shared>()]));
        let game = Takes {
            fake: Fake::new(blocks),
            reserve,
            taken: Cell::new(false),
        };
        let dev = Dev {
            global: 0x1000,
            ..Dev::unchecked(game, main)
        };
        let to = Reserved {
            map: "FakeVillage",
            spot: "FakeGate",
            event: "",
            starter: "",
        };
        assert!(dev.redirect(&to, 1, 0).is_err());
        assert_eq!(dev.game.fake.read(reserve, 1).unwrap(), [0]);
    }
}
