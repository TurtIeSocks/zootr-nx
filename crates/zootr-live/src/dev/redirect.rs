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

impl<M: Memory> Dev<M> {
    /// Waits up to `secs` for a map change to reserve, then writes `to`
    /// (the map, the spot, the event and the event's starter; an empty
    /// text leaves that name alone, `-` empties it, and an empty starter is
    /// the spot) and
    /// says what it replaced, how fast, and whether the game was loading
    /// by then.
    pub fn redirect(&self, to: [&str; 4], secs: u64, after: u64) -> Result<String> {
        let starter = if to[3].is_empty() { to[1] } else { to[3] };
        let to = [to[0], to[1], to[2], starter];
        let [map, spot, event] = RESERVED;
        let names = [map, spot, event, NEXT_STARTER];
        let at = names.map(|id| live::locate(&self.game, self.global, id.id()));
        let at: Vec<(u64, usize)> = (at.into_iter())
            .map(|r| r.map(|(_, a, len)| (a, len)))
            .collect::<Result<_>>()?;
        for (text, (_, len)) in to.iter().zip(&at) {
            ensure!(text.len() < *len, "{text} doesn't fit {len} bytes");
        }
        let start = Instant::now();
        while self.game.read(at[0].0, 1)?[0] == 0 {
            if start.elapsed() > Duration::from_secs(secs) {
                bail!("no map change reserved in {secs} s");
            }
        }
        let seen = start.elapsed();
        // The rescue's `armed` word, which the hook's map load sets.
        let armed_at = self
            .main
            .shared(offset_of!(Shared, rescue) + offset_of!(Watch, armed));
        let armed = |g: &M| g.u32(armed_at).map(|a| a != 0);
        let armed_then = armed(&self.game)?;
        let mut marks = vec![];
        let mut was_armed = armed_then;
        // The rescue's copy, which Link's update makes once it sees the
        // reserve (and the map load, which `armed` marks).
        let (pending_at, _) =
            live::locate(&self.game, self.global, PENDING_MAP.id()).map(|(_, a, len)| (a, len))?;
        let pending = |g: &M| g.read(pending_at, 1).map(|b| b[0] != 0);
        let mut was_pending = pending(&self.game)?;
        if was_pending {
            marks.push("pending already at the reserve".into());
        }
        while start.elapsed() - seen < Duration::from_millis(after) {
            if !was_pending && pending(&self.game)? {
                was_pending = true;
                marks.push(format!(
                    "pending at +{} ms",
                    (start.elapsed() - seen).as_millis()
                ));
            }
            if !was_armed && armed(&self.game)? {
                was_armed = true;
                marks.push(format!(
                    "armed at +{} ms",
                    (start.elapsed() - seen).as_millis()
                ));
            }
        }
        let was: Vec<String> = (at.iter())
            .map(|&(a, len)| self.game.read(a, len).map(|b| text(&b)))
            .collect::<Result<_>>()?;
        for (text, &(a, _)) in to.iter().zip(&at) {
            if !text.is_empty() {
                let text = if *text == "-" { "" } else { text };
                let mut bytes = text.as_bytes().to_vec();
                bytes.push(0);
                self.game.write(a, &bytes)?;
            }
        }
        let wrote = start.elapsed() - seen;
        let mut used = false;
        while start.elapsed() - seen < Duration::from_secs(15) {
            if !was_pending && pending(&self.game)? {
                was_pending = true;
                marks.push(format!(
                    "pending at +{} ms",
                    (start.elapsed() - seen).as_millis()
                ));
            }
            if !was_armed && armed(&self.game)? {
                was_armed = true;
                marks.push(format!(
                    "armed at +{} ms",
                    (start.elapsed() - seen).as_millis()
                ));
            }
            if !used && self.game.read(at[0].0, 1)?[0] == 0 {
                used = true;
                marks.push(format!(
                    "emptied at +{} ms",
                    (start.elapsed() - seen).as_millis()
                ));
            }
        }
        Ok(format!(
            "replaced {} after {} ms, written by +{} ms (armed at reserve: {armed_then}); {}",
            was.join(" / "),
            seen.as_millis(),
            wrote.as_millis(),
            marks.join(", ")
        ))
    }
}

fn text(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into()
}
