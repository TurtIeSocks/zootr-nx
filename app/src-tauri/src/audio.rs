//! The Audio pane's backend: the tracks, the custom music folder's songs,
//! and each song's preview at `zootr-audio://localhost/<track>.wav` (a
//! custom song's at `custom/<id>.wav`).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

use anyhow::{Context, ensure};
use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr_cosmetics::audio::custom::{self, Found, Song};
use zootr_cosmetics::audio::{Pool, TRACKS, Track};
use zootr_services::config::Config;

use crate::{Res, blocking, icon_dump};

/// Serves track `<id>.wav`: its song, decoded from the dump. Refused while
/// game assets are off, as the icons are. A custom song's needs no dump.
pub const SCHEME: &str = "zootr-audio";

/// One track as the pane lists it.
#[derive(Serialize, Type)]
pub struct TrackView {
    id: String,
    label: String,
    pool: Pool,
    /// Its length band in its pool: 0 for a loop or a pool without bands.
    band: u32,
    /// The band in words: `<5s`, `5-12s`, `loop`, or `-` without bands.
    band_label: String,
    /// The song's length in milliseconds.
    ms: u32,
    looping: bool,
    /// Whether it gives a song another track can play.
    song: bool,
    /// Why it gives none, in player words: it only receives.
    gives_none: Option<String>,
    /// A song from the custom music folder: a donor, never a slot.
    custom: bool,
}

impl From<&Track> for TrackView {
    fn from(t: &Track) -> Self {
        TrackView {
            id: t.id.to_owned(),
            label: t.label.to_owned(),
            pool: t.pool,
            band: t.band() as u32,
            band_label: t.band_label(),
            ms: (t.secs * 1000.0).round() as u32,
            looping: t.looping,
            song: t.song.is_some(),
            gives_none: t.gives_none().map(str::to_owned),
            custom: false,
        }
    }
}

impl TrackView {
    /// Custom song `song` as a donor in `pool`.
    fn custom(song: &Song, pool: Pool) -> Self {
        let band = song.band(pool);
        TrackView {
            id: song.donor().to_owned(),
            label: song.title.clone(),
            pool,
            band: band as u32,
            band_label: pool.band_label(band),
            ms: ms(song.secs),
            looping: song.looping(),
            song: true,
            gives_none: None,
            custom: true,
        }
    }
}

fn ms(secs: f32) -> u32 {
    (secs * 1000.0).round() as u32
}

/// A custom song as the pane lists it.
#[derive(Serialize, Type)]
pub struct SongView {
    /// The music folder it was found in, or none for one of the N64
    /// game's own songs, which its pool's tab lists.
    folder: Option<PathBuf>,
    /// Its path in the folder: its key in the folder's `songs.toml`, or
    /// for an N64 song in the audio draft's `n64_pools`.
    path: String,
    title: String,
    pools: Vec<Pool>,
    ms: u32,
    looping: bool,
    /// Where its file says it loops back to, in milliseconds.
    loop_ms: Option<u32>,
    /// Its id as a donor, `custom:<id>`: its tracks' id.
    donor: String,
}

/// A file a music folder holds that isn't a song, and why.
#[derive(Serialize, Type)]
pub struct LeftOut {
    /// Its music folder, or none for the N64 game's songs.
    folder: Option<PathBuf>,
    /// Its path in the folder, empty for the whole folder.
    path: String,
    why: String,
}

/// What the custom music folders hold, with the N64 game's songs.
#[derive(Serialize, Type)]
pub struct MusicView {
    songs: Vec<SongView>,
    /// Each song as a donor of each of its pools, for the picks.
    tracks: Vec<TrackView>,
    left_out: Vec<LeftOut>,
}

impl From<&Found> for MusicView {
    fn from(found: &Found) -> Self {
        let songs = &found.songs;
        MusicView {
            songs: (songs.iter())
                .map(|s| SongView {
                    folder: s.folder.clone(),
                    path: s.path.clone(),
                    title: s.title.clone(),
                    pools: s.pools.clone(),
                    ms: ms(s.secs),
                    looping: s.looping(),
                    loop_ms: s.loop_start.map(ms),
                    donor: s.donor().to_owned(),
                })
                .collect(),
            tracks: (songs.iter())
                .flat_map(|s| s.pools.iter().map(|&p| TrackView::custom(s, p)))
                .collect(),
            left_out: (found.left_out.iter())
                .map(|l| LeftOut {
                    folder: l.folder.clone(),
                    path: l.path.clone(),
                    why: l.why.clone(),
                })
                .collect(),
        }
    }
}

/// The songs last read: what a custom song's preview plays.
#[derive(Default)]
pub struct Customs(Mutex<Vec<Song>>);

/// The songs in the custom music folders `folders`, their N64 sequences
/// played with the N64 ROM at `rom`, and with `n64` the N64 game's own
/// songs, in the pools `n64_pools` sets them. Their songs are kept for
/// their previews.
#[tauri::command]
#[specta::specta]
pub async fn custom_songs(
    app: AppHandle,
    folders: Vec<PathBuf>,
    rom: Option<PathBuf>,
    n64: bool,
    n64_pools: BTreeMap<String, Vec<Pool>>,
) -> Res<MusicView> {
    blocking(move || {
        let sources = custom::Sources {
            folders,
            rom,
            n64_pools,
        };
        let found = custom::found(&sources, n64);
        let view = MusicView::from(&found);
        *app.state::<Customs>().0.lock().unwrap() = found.songs;
        Ok(view)
    })
    .await
}

/// Sets the song at `path` in music folder `folder` to join `pools`, in
/// the folder's list: [`custom_songs`] reads it so after.
#[tauri::command]
#[specta::specta]
pub async fn set_song_pools(folder: PathBuf, path: String, pools: Vec<Pool>) -> Res<()> {
    blocking(move || custom::set_pools(&folder, &path, &pools)).await
}

/// Every track a seed can change: the fixed pool is left out.
#[tauri::command]
#[specta::specta]
pub fn audio_catalog() -> Vec<TrackView> {
    (TRACKS.iter())
        .filter(|t| t.pool != Pool::Fixed)
        .map(TrackView::from)
        .collect()
}

/// The WAV for a request's path: `/<track id>.wav`, or a custom song's
/// `/custom/<id>.wav` from `customs`, encoded first when the cache lacks it.
pub fn serve(customs: &Customs, path: &str) -> anyhow::Result<Vec<u8>> {
    let id = path.trim_start_matches('/');
    let id = id.strip_suffix(".wav").context("a song is a .wav")?;
    if let Some(id) = id.strip_prefix("custom/") {
        let song = (customs.0.lock().unwrap().iter())
            .find(|s| s.id == id)
            .cloned()
            .with_context(|| format!("no custom song {id}: read its folder again"))?;
        return custom::wav(&song);
    }
    // Checked before the config: a bad URL never reads it.
    let track = zootr_cosmetics::audio::track(id)?;
    ensure!(track.song.is_some(), "{id} has no song of its own");
    let game = icon_dump(&Config::load()?)?;
    Ok(std::fs::read(zootr_cosmetics::audio::song_wav(&game, id)?)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_catalog_leaves_out_the_fixed_pool() {
        let catalog = audio_catalog();
        assert!(catalog.iter().all(|t| t.pool != Pool::Fixed));
        let kokiri = catalog.iter().find(|t| t.id == "kokiri-forest").unwrap();
        assert!(kokiri.song && kokiri.looping && kokiri.band_label == "-");
    }

    #[test]
    fn a_bad_song_url_is_refused() {
        let paths = [
            "/kokiri-forest",
            "/fake-track.wav",
            "/market.wav",
            "/custom/00000000.wav",
        ];
        for path in paths {
            assert!(serve(&Customs::default(), path).is_err(), "{path}");
        }
    }
}
