//! What tests ask of the catalog: whether the dump's music is as it lists.

use std::collections::BTreeMap;
use std::path::Path;

use ounce_formats::{Byml, BymlDoc, BymlMap, bars, bwav, murmur3, xlink};
use ounce_romfs::Romfs;
use roead::sarc::Sarc;

use super::custom::level::{Loudness, of_stream, pool_of, summed};
use super::{
    HELD, LINK_BANKS, LOUDNESS, MUSIC_BANK, Pool, STREAMS, TABLE, TRACKS, Track, VOICE_PACKS, Via,
    cue, voice, write,
};
use crate::known::{BANKS, SOUNDS};

/// The dump's streams, and every bank a track's clip is in. Streams stay out
/// of the extract cache, so all of it is read in one walk of the dump.
pub struct Heard {
    romfs: Romfs,
    slink: Vec<u8>,
    /// The bank list.
    list: BymlDoc,
    /// By name.
    streams: BTreeMap<String, Vec<u8>>,
    /// By path, decompressed.
    banks: BTreeMap<String, Vec<u8>>,
}

impl Heard {
    /// The dump at `game`, which `romfs` is of.
    pub fn read(romfs: &Romfs, game: &Path) -> Self {
        let list = BymlDoc::parse(&romfs.read(BANKS).unwrap()).unwrap();
        let mut heard = Self {
            romfs: romfs.clone(),
            slink: romfs.read(SOUNDS).unwrap(),
            list,
            streams: BTreeMap::new(),
            banks: BTreeMap::new(),
        };
        let wanted: Vec<_> = TRACKS.iter().flat_map(|t| heard.banks_of(t)).collect();
        crate::game::each_where(
            romfs,
            game,
            |p| p.starts_with(STREAMS) || wanted.iter().any(|w| w == p),
            |path, data| {
                match path.strip_prefix(STREAMS) {
                    Some(name) => {
                        let name = name.trim_end_matches(".bwav").to_owned();
                        heard.streams.insert(name, data);
                    }
                    None => {
                        let bank = romfs.dicts().decompress(&path, &data)?;
                        heard.banks.insert(path, bank);
                    }
                }
                Ok(())
            },
        )
        .unwrap();
        heard
    }

    /// The banks `track`'s clips are in where they aren't streamed.
    fn banks_of(&self, track: &Track) -> Vec<String> {
        match track.via {
            Via::Voice => vec![voice::bank(track.graph, voice::ENGLISH)],
            Via::Sfx(pairs) => (cue::banks_of(&self.list, pairs[0].0).unwrap().iter())
                .map(|bank| format!("Sound/Resource/{bank}.zs"))
                .collect(),
            _ => LINK_BANKS.map(str::to_owned).into(),
        }
    }

    /// Fails unless the music table's graphs are the catalog's, and each
    /// track plays the song listed, as long and looping as listed.
    pub fn tracks_match(&self) {
        let table = BymlDoc::parse(&self.romfs.read(TABLE).unwrap()).unwrap();
        let graphs = table.root.as_map().unwrap()["BGM"].as_map().unwrap();
        let mut names: Vec<_> = graphs.keys().map(|k| k.to_string()).collect();
        let music = TRACKS.iter().filter(|t| t.via == Via::Table);
        let mut listed: Vec<_> = music.map(|t| t.graph.to_owned()).collect();
        names.sort();
        listed.sort();
        assert_eq!(names, listed);
        for t in &TRACKS {
            let takes = self.takes(t, graphs);
            if let Some(song) = t.song {
                assert_eq!(takes[0], song, "{}", t.id);
            }
            let banks = self.banks_of(t);
            let heads: Vec<_> = takes.iter().map(|take| self.head(&banks, take)).collect();
            let secs = heads.iter().map(|h| h.seconds()).fold(0.0, f32::max);
            assert!((secs - t.secs).abs() < 0.01, "{}: {secs} s", t.id);
            let looping = heads.iter().any(|h| h.loop_start.is_some());
            assert_eq!(looping, t.looping, "{}", t.id);
        }
    }

    /// The streams `track` plays, its song first, or alone where that's all
    /// it gives. None for a silence.
    fn takes(&self, track: &Track, graphs: &BymlMap) -> Vec<String> {
        let id = track.id;
        // Field 1 of an asset's param record names the stream it plays.
        let plays = |call: &xlink::Call| -> String {
            let names = xlink::asset_names(&self.slink, call.param).unwrap();
            let (_, stream) = names.into_iter().find(|(field, _)| *field == 1).unwrap();
            stream.to_owned()
        };
        let all = |calls: Vec<(String, xlink::Call)>| calls.iter().map(|(_, c)| plays(c)).collect();
        match track.via {
            Via::Table => {
                let graph = &graphs[track.graph];
                let mut keys = write::keys(graph);
                keys.retain(|k| !HELD.contains(&k.as_str()));
                keys.dedup();
                if track.pool == Pool::Fixed {
                    assert!(keys.is_empty() && track.song.is_none(), "{id}");
                    return keys;
                }
                let user = write::user(graph).unwrap();
                let calls = xlink::call_names(&self.slink, &user).unwrap();
                let Some(song) = track.song else { return keys };
                assert!(calls.contains(&song), "{id}: {user} lacks {song}");
                vec![song.to_owned()]
            }
            Via::Call(user) => {
                vec![plays(
                    &write::asset(&self.slink, user, track.graph).unwrap(),
                )]
            }
            Via::Cue(user) => {
                assert!(track.secs < 6.0, "{id} is a yell");
                all(write::variants(&self.slink, user, track.graph).unwrap())
            }
            Via::Voice => vec![track.song.unwrap().to_owned()],
            Via::Sfx(pairs) => {
                for &(user, stem) in pairs {
                    cue::banks_of(&self.list, user).unwrap_or_else(|e| panic!("{id}: {e}"));
                    write::sfx_variants(&self.slink, user, stem)
                        .unwrap_or_else(|e| panic!("{id}: {e}"));
                }
                all(write::sfx_gives(&self.slink, pairs[0].0, pairs[0].1).unwrap())
            }
        }
    }

    /// The head of `take`, a stream or a clip in one of `banks`.
    fn head(&self, banks: &[String], take: &str) -> bwav::Header {
        let clip = || (banks.iter()).find_map(|b| bars::bwav(&self.banks[b], take).unwrap());
        let data = self.streams.get(take).map(Vec::as_slice).or_else(clip);
        bwav::header(data.unwrap_or_else(|| panic!("no stream {take}"))).unwrap()
    }

    /// Fails unless each pack listed as a voice's names its type. Only the
    /// two types with cutscene clips alone lack a track.
    pub fn voice_packs_match(&self) {
        let voiced = |kind: &str| (TRACKS.iter()).any(|t| t.via == Via::Voice && t.graph == kind);
        let listed = |kind: &str| VOICE_PACKS.iter().any(|(k, ..)| *k == kind);
        let voices = TRACKS.iter().filter(|t| t.via == Via::Voice);
        voices.for_each(|t| assert!(listed(t.graph), "{} has no pack", t.id));
        let mut untracked: Vec<_> = VOICE_PACKS.iter().map(|(kind, ..)| *kind).collect();
        untracked.retain(|kind| !voiced(kind));
        untracked.dedup();
        assert_eq!(untracked.len(), 2, "{untracked:?}");
        for (kind, pack, param) in &VOICE_PACKS {
            let data = self.romfs.read(&ounce_romfs::pack_file(pack)).unwrap();
            let sarc = Sarc::new(&data[..]).unwrap();
            let member = format!("Component/VoiceParam/{param}.game__component__VoiceParam.bgyml");
            let doc = BymlDoc::parse(sarc.get_data(&member).unwrap()).unwrap();
            let map = doc.root.as_map().unwrap();
            assert_eq!(map["NpcVoiceType"], Byml::U32(murmur3(kind)), "{pack}");
        }
    }

    /// Fails unless each pool's songs, measured again as `probe loudness`
    /// does, are as loud as listed.
    pub fn loudness_matches(&self) {
        let mut heard = BTreeMap::<Pool, Vec<Loudness>>::new();
        for (name, data) in &self.streams {
            if let Some(pool) = pool_of(name) {
                let loudness = of_stream(data).unwrap();
                heard.entry(pool).or_default().push(loudness);
            }
        }
        assert_eq!(LOUDNESS.len(), heard.len());
        for ((pool, want), (heard_in, songs)) in LOUDNESS.iter().zip(heard) {
            assert_eq!(*pool, heard_in);
            let got = summed(songs);
            assert!((want.rms - got.rms).abs() < 0.05, "{pool:?}: {got:?}");
            assert!((want.peak - got.peak).abs() < 0.05, "{pool:?}: {got:?}");
        }
    }

    /// Fails unless the head [`bwav::head`] makes of each of the game's music
    /// streams is the one its bank holds, with or without its start held.
    pub fn heads_match(&self) {
        let bank = self.romfs.read(MUSIC_BANK).unwrap();
        let mut held = [0; 2];
        for (name, stream) in &self.streams {
            let Some(want) = bars::bwav(&bank, name).unwrap() else {
                continue;
            };
            let prefetch = want[0x0C] == 1;
            let got = bwav::head(stream, prefetch).unwrap();
            // One of the game's heads stops at its last channel's info,
            // without the zero padding the others carry to their end.
            let (same, pad) = got.split_at(want.len().min(got.len()));
            assert!(same == want && pad.iter().all(|&b| b == 0), "{name}");
            held[usize::from(prefetch)] += 1;
        }
        assert!(held[0] > 300 && held[1] > 0, "{held:?}");
    }
}
