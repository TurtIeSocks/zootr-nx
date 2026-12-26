//! The notes an ocarina song lights. The staff lights a note at each of the
//! playing song's note markers, and the song's scene goes on once all of
//! them are lit or the song has ended. A shuffled song brings its own
//! markers, so one with fewer notes than its slot's (Serenade has five,
//! Bolero eight) held the last ones, and a warp song's question, to its end.

use std::collections::{BTreeMap, HashMap};

use anyhow::{Context, Result};
use ounce_formats::{amta, bars};
use ounce_romfs::ModBuilder;

use super::files::OCARINA_BANK;
use super::{OCARINA, Track, Via};

/// The markers that light a note.
const NOTE: &str = "UI";

/// Gives each song played in another's ocarina slot at least as many note
/// markers as that slot has notes. `pairs` are each slot and its donor.
pub fn write(builder: &mut ModBuilder, pairs: &[(&Track, &Track)]) -> Result<()> {
    let songs = (pairs.iter())
        .filter(|(slot, _)| slot.via == Via::Call(OCARINA))
        .map(|(slot, donor)| Some((slot.song?, donor.song?)))
        .collect::<Option<Vec<_>>>()
        .context("an ocarina track with no song")?;
    if songs.is_empty() {
        return Ok(());
    }
    let bank = builder.read(OCARINA_BANK)?;
    let notes =
        |song: &str| -> Result<usize> { Ok(amta::marks(bars::amta(&bank, song)?, NOTE)?.len()) };
    let mut most: BTreeMap<&str, usize> = BTreeMap::new();
    for (slot, donor) in songs {
        let needs = notes(slot)?;
        if needs > notes(donor)? {
            let most = most.entry(donor).or_default();
            *most = needs.max(*most);
        }
    }
    if most.is_empty() {
        return Ok(());
    }
    let longer = (most.into_iter())
        .map(|(song, count)| {
            Ok((
                song,
                amta::with_marks(bars::amta(&bank, song)?, NOTE, count)?,
            ))
        })
        .collect::<Result<HashMap<_, _>>>()?;
    builder.write(OCARINA_BANK, &bars::with_amtas(&bank, &longer)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{Audio, track};

    /// The note markers of `donor` in the bank a seed writes with it in
    /// `slot`'s place, or `None` when the seed leaves the bank alone.
    fn marks_of(slot: &str, donor: &str) -> Option<Vec<u32>> {
        let romfs = crate::game::dev_dump()?;
        let dir = scratch::dir("zootr-ocarina-notes");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let audio = Audio::from([(slot.into(), donor.into())]);
        crate::audio::write(&mut builder, &audio, &[], 0).unwrap();
        builder.finish().unwrap();
        if !dir.join("romfs").join(OCARINA_BANK).exists() {
            return None;
        }
        let bank = crate::game::read_built(&romfs, &dir, OCARINA_BANK);
        let song = track(donor).unwrap().song.unwrap();
        Some(amta::marks(bars::amta(&bank, song).unwrap(), NOTE).unwrap())
    }

    /// Issue #1819: Serenade's five notes in the Prelude's slot left its
    /// sixth to the end of the song.
    #[test]
    fn a_shorter_song_lights_every_note_of_its_slot() {
        if crate::game::dev_dump().is_none() {
            return;
        }
        let marks = marks_of("played-prelude-of-light", "played-serenade-of-water").unwrap();
        assert_eq!(marks.len(), 6);
        assert!(marks.is_sorted());
        assert!(marks[5] < 4 * 48_000, "the last note at {}", marks[5]);
        let bolero = marks_of("taught-bolero-of-fire", "taught-serenade-of-water").unwrap();
        assert_eq!(bolero.len(), 8);
        let longer = marks_of("played-serenade-of-water", "played-bolero-of-fire");
        assert_eq!(longer, None, "a longer song has notes enough");
    }
}
