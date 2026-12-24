//! The custom songs a seed plays, made streams the game knows: each
//! song's file, unlisted as the game's own streams are, and its entry in
//! the music bank, an AMTA copied from a vanilla song of its kind and the
//! stream's head. The SLink2 calls and the table's keys are the music
//! writer's ([`crate::audio::write`]).

use std::collections::{BTreeMap, BTreeSet, HashSet};

use anyhow::{Context, Result};
use ounce_formats::{bars, bwav, crc32};
use ounce_romfs::ModBuilder;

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

    /// The music bank rebuilt with nothing new is the game's byte for byte,
    /// and with a new file added, every file there before keeps its head
    /// byte for byte and the new one reads back.
    #[test]
    fn the_music_bank_keeps_its_files_when_one_is_added() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let bank = romfs.read(MUSIC_BANK).unwrap();
        assert!(bars::rebuild(&bank, |_| None).unwrap() == bank);
        let like = track(LOOP_LIKE).unwrap().song.unwrap();
        let stream = bwav::encode(&[vec![0; 4000], vec![0; 4000]], 48_000, Some(0)).unwrap();
        let head = bwav::head(&stream, false).unwrap();
        let name = format!("{NAME}fake0001");
        let added = bars::add(
            &bank,
            &[bars::New {
                name: &name,
                like,
                head: &head,
            }],
        )
        .unwrap();
        let names = bars::names(&bank).unwrap();
        for n in &names {
            assert!(
                bars::bwav(&added, n).unwrap() == bars::bwav(&bank, n).unwrap(),
                "{n}"
            );
        }
        assert_eq!(bars::names(&added).unwrap().len(), names.len() + 1);
        assert!(bars::bwav(&added, &name).unwrap() == Some(&head[..]));
    }

    /// The game's music streams: each one the bank lists, by name. Streams
    /// stay out of the extract cache, so they come from the dump itself.
    fn game_streams(romfs: &ounce_romfs::Romfs) -> BTreeMap<String, Vec<u8>> {
        let bank = romfs.read(MUSIC_BANK).unwrap();
        let names: BTreeSet<String> = (bars::names(&bank).unwrap().into_iter())
            .map(|n| format!("{STREAMS}{n}.bwav"))
            .collect();
        let mut found = BTreeMap::new();
        crate::game::each_where(
            romfs,
            std::path::Path::new(crate::game::DEV_DUMP),
            |p| names.contains(p),
            |path, data| {
                found.insert(path[STREAMS.len()..path.len() - 5].to_owned(), data);
                Ok(())
            },
        )
        .unwrap();
        found
    }

    /// The head [`bwav::head`] makes of each of the game's music streams is
    /// the one the game's bank holds, with or without its start held. 346
    /// of the 347 match byte for byte.
    #[test]
    fn a_made_head_is_the_games_own() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let bank = romfs.read(MUSIC_BANK).unwrap();
        let mut held = [0; 2];
        for (name, stream) in game_streams(&romfs) {
            let want = bars::bwav(&bank, &name).unwrap().unwrap();
            let prefetch = want[0x0C] == 1;
            let got = bwav::head(&stream, prefetch).unwrap();
            // One of the game's heads stops at its last channel's info,
            // without the zero padding the others carry to their end.
            let (same, pad) = got.split_at(want.len().min(got.len()));
            assert!(same == want && pad.iter().all(|&b| b == 0), "{name}");
            held[usize::from(prefetch)] += 1;
        }
        assert!(held[0] > 300 && held[1] > 0, "{held:?}");
    }

    /// A game stream decoded and encoded again comes back close: the
    /// encoder holds up on real music, not only on test tones.
    #[test]
    fn a_game_stream_survives_a_round_trip() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let song = track(LOOP_LIKE).unwrap().song.unwrap();
        let stream = &game_streams(&romfs)[song];
        let rate = bwav::header(stream).unwrap().rate;
        // Ten seconds keep a debug build quick.
        let want: Vec<Vec<i16>> = (bwav::decode(stream).unwrap().into_iter())
            .map(|c| c.into_iter().take(rate as usize * 10).collect())
            .collect();
        let got = bwav::decode(&bwav::encode(&want, rate, None).unwrap()).unwrap();
        for (w, g) in want.iter().zip(&got) {
            let signal: f64 = w.iter().map(|&s| (s as f64).powi(2)).sum();
            let noise: f64 = (w.iter().zip(g))
                .map(|(&a, &b)| (a as f64 - b as f64).powi(2))
                .sum();
            let snr = 10.0 * (signal / noise.max(1.0)).log10();
            assert!(snr > 25.0, "{snr:.1} dB");
        }
    }
}
