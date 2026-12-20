//! The custom songs a seed plays, made streams the game knows: each
//! song's file, unlisted as the game's own streams are, and its entry in
//! the music bank, an AMTA copied from a vanilla song of its kind and the
//! stream's head. The SLink2 calls and the table's keys are the music
//! writer's ([`crate::audio::write`]).

use std::collections::{BTreeMap, BTreeSet, HashSet};

use anyhow::{Context, Result};
use ounce_formats::{ModBuilder, bars, bwav, crc32};

use super::{NAME, Song, stream};
use crate::audio::{MUSIC_BANK, STREAMS, track};

/// The vanilla songs whose AMTAs a new song's entry starts from, by kind.
const LOOP_LIKE: &str = "goron-city";
const ONCE_LIKE: &str = "item-get-large";

/// Writes each of `donors`, custom donor ids, from `songs`, and gives
/// each one's stream name.
pub fn write<'a>(
    builder: &mut ModBuilder,
    donors: impl IntoIterator<Item = &'a str>,
    songs: &[Song],
) -> Result<BTreeMap<String, String>> {
    let donors: BTreeSet<&str> = donors.into_iter().collect();
    if donors.is_empty() {
        return Ok(BTreeMap::new());
    }
    let bank = builder.read(MUSIC_BANK)?;
    let mut taken: HashSet<u32> = (bars::names(&bank)?.iter())
        .map(|n| crc32(n.as_bytes()))
        .collect();
    let (mut names, mut made) = (BTreeMap::new(), vec![]);
    for donor in donors {
        let song = (songs.iter())
            .find(|s| s.donor() == donor)
            .with_context(|| format!("no custom song {donor}: is its music folder set?"))?;
        let stream = stream(song)?;
        let name = free(&song.id, &mut taken);
        let like = track(if song.looping() { LOOP_LIKE } else { ONCE_LIKE })?;
        let like = like.song.context("a template with a song")?;
        // A one-shot's head holds its start, as the game's fanfares do.
        let head = bwav::head(&stream, !song.looping())?;
        builder.add_unlisted(&format!("{STREAMS}{name}.bwav"), &stream)?;
        made.push((name.clone(), like, head));
        names.insert(donor.to_owned(), name);
    }
    let new: Vec<_> = (made.iter())
        .map(|(name, like, head)| bars::New { name, like, head })
        .collect();
    builder.write(MUSIC_BANK, &bars::add(&bank, &new)?)?;
    Ok(names)
}

/// The stream name for song `id`: its own, or with `_N` after when that
/// one's hash is taken. The name it gives is taken from then on.
fn free(id: &str, taken: &mut HashSet<u32>) -> String {
    let mut name = format!("{NAME}{id}");
    let mut n = 1;
    while !taken.insert(crc32(name.as_bytes())) {
        name = format!("{NAME}{id}_{n}");
        n += 1;
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_taken_hash_moves_the_name_on() {
        let mut taken = HashSet::from([crc32(format!("{NAME}0badf00d").as_bytes())]);
        assert_eq!(free("0badf00d", &mut taken), format!("{NAME}0badf00d_1"));
        assert_eq!(free("0badf00d", &mut taken), format!("{NAME}0badf00d_2"));
        assert_eq!(free("12345678", &mut taken), format!("{NAME}12345678"));
    }
}
