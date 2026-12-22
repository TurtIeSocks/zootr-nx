//! A seed's music written to its mod. A table slot's graph is rekeyed at
//! its new song and its user given the song's call. An ocarina slot's call
//! is repointed at another call of its user. A call swapped across users
//! played silence both ways live, so a call track only trades within its
//! user. An NPC voice slot takes the donor's voice type, or in chaos each
//! of its lines a clip of the same emotion ([`super::voice`]). A custom
//! song is a stream of its own ([`super::custom`]): a slot's user gains a
//! call for it, a copy of the slot's own with its params naming the song.

use std::collections::BTreeMap;

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{
    Byml, BymlDoc, XlinkCall, xlink_add_asset, xlink_asset_names, xlink_call_table, xlink_calls,
    xlink_copy_call,
};
use ounce_romfs::ModBuilder;

use super::custom::{self, Song};
use super::{Audio, CHAOS, HELD, TABLE, Track, Via, cue, track, voice};
use crate::ageless_items::{BANKS as BANK_LIST, SOUNDS};

/// Play each slot's new song, a custom one from `songs`. Writes nothing
/// for a seed in vanilla music. `seed` draws the voice chaos.
pub fn write(builder: &mut ModBuilder, audio: &Audio, songs: &[Song], seed: u64) -> Result<()> {
    let (voice, audio): (Audio, Audio) = (audio.clone().into_iter())
        .partition(|(slot, _)| track(slot).is_ok_and(|t| t.via == Via::Voice));
    let (mut trades, mut chaos) = (vec![], vec![]);
    for (slot, donor) in &voice {
        match donor == CHAOS {
            true => chaos.push(track(slot)?),
            false => trades.push((track(slot)?, track(donor)?)),
        }
    }
    voice::trade(builder, &trades)?;
    voice::chaos(builder, &chaos, seed)?;
    if audio.is_empty() {
        return Ok(());
    }
    let mut doc = BymlDoc::parse(&builder.read(TABLE)?)?;
    let mut slink = builder.read(SOUNDS)?;
    let graphs = (doc.root.as_mut_map()?.get_mut("BGM"))
        .context("the music table has no BGM")?
        .as_mut_map()?;
    let users = graphs
        .iter()
        .map(|(name, graph)| Ok((name.to_string(), user(graph)?)))
        .collect::<Result<BTreeMap<_, _>>>()?;
    let (customs, audio): (Audio, Audio) =
        (audio.into_iter()).partition(|(_, donor)| donor.starts_with(custom::PREFIX));
    let streams = custom::write(builder, customs.values().map(String::as_str), songs)?;
    // Before the swaps below read their places: a new call moves the users.
    for (slot, donor) in &customs {
        let slot = track(slot)?;
        ensure!(
            slot.via == Via::Table,
            "{} can't play a custom song: only the music table's tracks do",
            slot.id
        );
        let graph = (graphs.get_mut(slot.graph)).with_context(|| format!("no {}", slot.graph))?;
        slink = give(slink, graph, slot, Call::New, &streams[donor])?;
    }
    let mut pairs = (audio.iter())
        .map(|(slot, donor)| Ok((track(slot)?, track(donor)?)))
        .collect::<Result<Vec<_>>>()?;
    // Music first: its call copies move every user after theirs, so the
    // places the other swaps write are read only once the file is final.
    pairs.sort_by_key(|(slot, _)| slot.via != Via::Table);
    let (mut repoints, mut loads, mut table) = (vec![], vec![], !customs.is_empty());
    for (slot, donor) in pairs {
        let song = (donor.song).with_context(|| format!("{} gives no song", donor.id))?;
        match (slot.via, donor.via) {
            (Via::Table, Via::Table) => {
                let from =
                    (users.get(donor.graph)).with_context(|| format!("no {}", donor.graph))?;
                let graph =
                    (graphs.get_mut(slot.graph)).with_context(|| format!("no {}", slot.graph))?;
                slink = give(slink, graph, slot, Call::Copy(from), song)?;
                table = true;
            }
            (Via::Call(to), Via::Call(from)) if to == from => {
                // Read now, written once every song is read, so two can trade.
                repoints.push((
                    asset(&slink, to, slot.graph)?.param_at(),
                    asset(&slink, from, donor.graph)?.param,
                ));
            }
            (Via::Cue(to), Via::Cue(from)) if to == from => {
                let params: Vec<_> = (variants(&slink, from, donor.graph)?.into_iter())
                    .map(|(_, call)| call.param)
                    .collect();
                for (i, (_, call)) in variants(&slink, to, slot.graph)?.into_iter().enumerate() {
                    repoints.push((call.param_at(), params[i % params.len()]));
                }
            }
            (Via::Sfx(to), Via::Sfx(from)) => {
                let (user, stem) = from[0];
                let params: Vec<_> = (sfx_gives(&slink, user, stem)?.into_iter())
                    .map(|(_, call)| call.param)
                    .collect();
                for &(to, stem) in to {
                    // By place: a user may repeat a call's name.
                    for (i, (_, call)) in sfx_variants(&slink, to, stem)?.into_iter().enumerate() {
                        repoints.push((call.param_at(), params[i % params.len()]));
                    }
                    loads.push((to, user));
                }
            }
            _ => bail!(
                "{} can't play {}: a call trades only within its user",
                slot.id,
                donor.id
            ),
        }
    }
    for (at, param) in repoints {
        slink[at..at + 4].copy_from_slice(&param.to_le_bytes());
    }
    builder.write(SOUNDS, &slink)?;
    if !loads.is_empty() {
        let banks = cue::load(&builder.read(BANK_LIST)?, &loads)?;
        builder.write(BANK_LIST, &banks)?;
    }
    if table {
        builder.write(TABLE, &doc.to_binary())?;
    }
    Ok(())
}

/// Where a slot's user gets a song's call it lacks.
enum Call<'a> {
    /// A copy of this user's.
    Copy(&'a str),
    /// A new one, made from the slot's own: a custom song's stream.
    New,
}

/// A music slot's graph keys repointed at the call `song`, and its user
/// given that call when it lacks one.
fn give(slink: Vec<u8>, graph: &mut Byml, slot: &Track, call: Call, song: &str) -> Result<Vec<u8>> {
    if let Call::Copy(from) = call {
        asset(&slink, from, song)?;
    }
    let to = user(graph)?;
    let own = xlink_calls(&slink, &to)?;
    let replaced = rekey(graph, song)?;
    ensure!(!replaced.is_empty(), "{}: no stream to replace", slot.id);
    // A key its own user lacks: the table isn't the one the dump has.
    if let Some(old) = replaced.iter().find(|k| !own.contains(&k.as_str())) {
        bail!("{}: plays {old}, which its user {to} lacks", slot.id);
    }
    match (own.contains(&song), call) {
        (true, _) => Ok(slink),
        (false, Call::Copy(from)) => xlink_copy_call(&slink, from, song, &to, song),
        (false, Call::New) => xlink_add_asset(&slink, &to, &replaced[0], &to, song),
    }
}

/// The voice calls of `user` in the cue `stem`: `stem` and a number, or
/// numbers (`_01`, `00`, `_03_02`), maybe an `_alt` take, in their order.
pub(super) fn variants(slink: &[u8], user: &str, stem: &str) -> Result<Vec<(String, XlinkCall)>> {
    takes(slink, user, |name, fields| {
        is_variant(name, stem) && fields.contains(&(2, VOICE))
    })
    .and_then(|found| match found.is_empty() {
        true => bail!("{user} has no voice calls {stem}"),
        false => Ok(found),
    })
}

/// The calls of `user` in the sound cue `stem`: as [`variants`], or the
/// one call named `stem`, or with a `stem` ending in `*` every call it
/// starts; any category, each playing a sound.
pub(super) fn sfx_variants(
    slink: &[u8],
    user: &str,
    stem: &str,
) -> Result<Vec<(String, XlinkCall)>> {
    sfx_takes(slink, user, stem, |_| true)
}

/// The takes of [`sfx_variants`] a cue gives as a donor: those playing
/// one recording, not one picked by the ground (field 25), whose choice
/// table only their own user loads.
pub(super) fn sfx_gives(slink: &[u8], user: &str, stem: &str) -> Result<Vec<(String, XlinkCall)>> {
    sfx_takes(slink, user, stem, |fields| {
        fields.iter().all(|&(bit, _)| bit != 25)
    })
}

fn sfx_takes(
    slink: &[u8],
    user: &str,
    stem: &str,
    keep: impl Fn(&[(u32, &str)]) -> bool,
) -> Result<Vec<(String, XlinkCall)>> {
    let named = |name: &str| match stem.strip_suffix('*') {
        Some(start) => name.starts_with(start),
        None => name == stem || is_variant(name, stem),
    };
    takes(slink, user, |name, fields| {
        named(name)
            && (fields.iter()).any(|&(bit, s)| bit == 1 && !s.contains("Blank"))
            && keep(fields)
    })
    .and_then(|found| match found.is_empty() {
        true => bail!("{user} has no sound calls {stem}"),
        false => Ok(found),
    })
}

/// `user`'s asset calls that `keep` takes by name and fields, in order.
fn takes(
    slink: &[u8],
    user: &str,
    keep: impl Fn(&str, &[(u32, &str)]) -> bool,
) -> Result<Vec<(String, XlinkCall)>> {
    let names = xlink_calls(slink, user)?;
    let mut found = vec![];
    for (name, call) in names.into_iter().zip(xlink_call_table(slink, user)?) {
        if !call.container && keep(name, &xlink_asset_names(slink, call.param)?) {
            found.push((name.to_string(), call));
        }
    }
    Ok(found)
}

/// The category of Link's voice calls.
pub(super) const VOICE: &str = "PlayerVoice";

fn is_variant(name: &str, stem: &str) -> bool {
    let Some(rest) = name.strip_prefix(stem) else {
        return false;
    };
    let rest = rest.strip_suffix("_alt").unwrap_or(rest);
    let rest = rest.strip_prefix('_').unwrap_or(rest);
    !rest.is_empty()
        && rest
            .split('_')
            .all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// `user`'s call `name`, which must play an asset of its own.
pub(super) fn asset(slink: &[u8], user: &str, name: &str) -> Result<XlinkCall> {
    let i = (xlink_calls(slink, user)?.iter().position(|n| *n == name))
        .with_context(|| format!("{user} has no call {name}"))?;
    let call = xlink_call_table(slink, user)?.swap_remove(i);
    ensure!(!call.container, "{user}'s {name} isn't an asset");
    Ok(call)
}

pub(super) fn user(graph: &Byml) -> Result<String> {
    match graph.as_map()?.get("SLinkUserName") {
        Some(Byml::String(s)) => Ok(s.to_string()),
        _ => bail!("a music graph without an SLinkUserName"),
    }
}

/// A graph's nodes, kept as an array or a map.
pub(super) fn nodes(graph: &mut Byml) -> Result<Vec<&mut Byml>> {
    Ok(match graph.as_mut_map()?.get_mut("Node") {
        Some(Byml::Array(a)) => a.iter_mut().collect(),
        Some(Byml::Map(m)) => m.values_mut().collect(),
        None => vec![],
        _ => bail!("a music graph's Node is neither array nor map"),
    })
}

/// Point every asset key but the held ones at `song`, returning the keys
/// replaced.
fn rekey(graph: &mut Byml, song: &str) -> Result<Vec<String>> {
    let mut replaced = Vec::new();
    for node in nodes(graph)? {
        if let Ok(map) = node.as_mut_map()
            && let Some(Byml::String(key)) = map.get_mut("Key")
            && !HELD.contains(&key.as_str())
        {
            replaced.push(key.to_string());
            *key = song.into();
        }
    }
    Ok(replaced)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::OCARINA;

    /// Goron City's song into Kokiri Forest, a sectioned track whose user
    /// lacks it, and the medallion's into a get with the held build-up.
    #[test]
    fn a_slot_plays_its_donors_song_and_its_user_gains_the_call() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-audio");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let audio = Audio::from([
            ("kokiri-forest".into(), "goron-city".into()),
            ("item-get-small".into(), "medal-get".into()),
        ]);
        write(&mut builder, &audio, &[], 0).unwrap();
        builder.finish().unwrap();
        let doc = BymlDoc::parse(&crate::game::read_built(&romfs, &dir, TABLE)).unwrap();
        let slink = crate::game::read_built(&romfs, &dir, SOUNDS);
        std::fs::remove_dir_all(dir).unwrap();
        let graphs = doc.root.as_map().unwrap()["BGM"].as_map().unwrap();
        for (slot, donor) in &audio {
            let (slot, song) = (track(slot).unwrap(), track(donor).unwrap().song.unwrap());
            let mut graph = graphs[slot.graph].clone();
            let keys: Vec<String> = (nodes(&mut graph).unwrap().into_iter())
                .filter_map(|n| match n.as_map().ok()?.get("Key") {
                    Some(Byml::String(k)) => Some(k.to_string()),
                    _ => None,
                })
                .collect();
            assert!(keys.iter().all(|k| k == song || HELD.contains(&k.as_str())));
            assert!(keys.iter().any(|k| k == song), "{}", slot.id);
            let user = user(&graph).unwrap();
            assert!(xlink_calls(&slink, &user).unwrap().contains(&song));
        }
    }

    /// Custom songs from a folder: a loop in Kokiri Forest and a fanfare in
    /// two gets. Each gets its stream file and bank entry once, and each
    /// slot's keys name its stream, which its user's new call plays.
    #[test]
    fn a_custom_song_gets_its_stream_bank_entry_and_call() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let songs = custom::tests::folder(
            "zootr-custom-write",
            &[("Woods.wav", 3.0), ("Chime_fanfare.wav", 1.5)],
            "",
        );
        let songs = custom::found(&custom::Sources::of(&songs), false).songs;
        let (chime, woods) = (&songs[0], &songs[1]);
        let dir = scratch::dir("zootr-custom-seed");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let audio = Audio::from([
            ("kokiri-forest".into(), woods.donor().into()),
            ("item-get-large".into(), chime.donor().into()),
            ("item-get-medium".into(), chime.donor().into()),
        ]);
        write(&mut builder, &audio, &songs, 0).unwrap();
        builder.finish().unwrap();
        let doc = BymlDoc::parse(&crate::game::read_built(&romfs, &dir, TABLE)).unwrap();
        let slink = crate::game::read_built(&romfs, &dir, SOUNDS);
        let bank = crate::game::read_built(&romfs, &dir, super::super::MUSIC_BANK);
        let graphs = doc.root.as_map().unwrap()["BGM"].as_map().unwrap();
        for (slot, song) in [
            ("kokiri-forest", woods),
            ("item-get-large", chime),
            ("item-get-medium", chime),
        ] {
            let name = format!("{}{}", custom::NAME, song.id);
            let file = dir
                .join("romfs")
                .join(format!("{}{name}.bwav", super::super::STREAMS));
            let header = ounce_formats::bwav::header(&std::fs::read(file).unwrap()).unwrap();
            assert_eq!(header.loop_start.is_some(), song.looping(), "{slot}");
            let head = ounce_formats::bars::bwav(&bank, &name).unwrap().unwrap();
            assert_eq!(
                ounce_formats::bwav::header(head).unwrap().samples,
                header.samples
            );
            let mut graph = graphs[track(slot).unwrap().graph].clone();
            let keys: Vec<String> = (nodes(&mut graph).unwrap().into_iter())
                .filter_map(|n| match n.as_map().ok()?.get("Key") {
                    Some(Byml::String(k)) => Some(k.to_string()),
                    _ => None,
                })
                .collect();
            assert!(keys.contains(&name), "{slot}: {keys:?}");
            let call = asset(&slink, &user(&graph).unwrap(), &name).unwrap();
            let names = xlink_asset_names(&slink, call.param).unwrap();
            assert!(names.iter().any(|(_, n)| *n == name), "{slot}: {names:?}");
        }
        let vanilla =
            ounce_formats::bars::names(&romfs.read(super::super::MUSIC_BANK).unwrap()).unwrap();
        assert_eq!(
            ounce_formats::bars::names(&bank).unwrap().len(),
            vanilla.len() + 2
        );
    }

    /// A new song's call: Goron City's copied into Kokiri Forest's user
    /// under a new name, with params of its own naming that name. Goron
    /// City's call and Kokiri Forest's own calls are as they were.
    #[test]
    fn a_new_call_names_its_own_stream() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let vanilla = romfs.read(SOUNDS).unwrap();
        let doc = BymlDoc::parse(&romfs.read(TABLE).unwrap()).unwrap();
        let graphs = doc.root.as_map().unwrap()["BGM"].as_map().unwrap();
        let user_of = |id: &str| user(&graphs[track(id).unwrap().graph]).unwrap();
        let (from, to) = (user_of("goron-city"), user_of("kokiri-forest"));
        let song = track("goron-city").unwrap().song.unwrap();
        let name = "BGM_FakeSong";
        let built = xlink_add_asset(&vanilla, &from, song, &to, name).unwrap();
        let names = |file: &[u8], user: &str, call: &str| {
            let call = asset(file, user, call).unwrap();
            let names = xlink_asset_names(file, call.param).unwrap();
            names
                .into_iter()
                .map(|(bit, n)| (bit, n.to_string()))
                .collect::<Vec<_>>()
        };
        let donor = names(&vanilla, &from, song);
        let renamed: Vec<_> = (donor.iter())
            .map(|(bit, n)| (*bit, if n == song { name.into() } else { n.clone() }))
            .collect();
        assert_ne!(donor, renamed);
        assert_eq!(names(&built, &to, name), renamed);
        assert_eq!(names(&built, &from, song), donor);
        let own = xlink_calls(&vanilla, &to).unwrap();
        for call in own.iter().filter(|c| asset(&vanilla, &to, c).is_ok()) {
            assert_eq!(
                names(&built, &to, call),
                names(&vanilla, &to, call),
                "{call}"
            );
        }
        let grown = xlink_calls(&built, &to).unwrap();
        assert_eq!(grown.len(), own.len() + 1);
        assert!(grown.contains(&name));
    }

    /// Two ocarina songs trade places: each call plays the other's asset,
    /// and the music table is left alone.
    #[test]
    fn two_ocarina_songs_trade_places() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-ocarina");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let audio = Audio::from([
            ("played-eponas-song".into(), "played-suns-song".into()),
            ("played-suns-song".into(), "played-eponas-song".into()),
        ]);
        write(&mut builder, &audio, &[], 0).unwrap();
        builder.finish().unwrap();
        let built = crate::game::read_built(&romfs, &dir, SOUNDS);
        let wrote_table = dir.join("romfs").join(TABLE).exists();
        std::fs::remove_dir_all(dir).unwrap();
        assert!(!wrote_table);
        let param = |file: &[u8], id: &str| {
            let names = xlink_calls(file, OCARINA).unwrap();
            let i = names
                .iter()
                .position(|n| *n == track(id).unwrap().graph)
                .unwrap();
            xlink_call_table(file, OCARINA).unwrap()[i].param
        };
        let vanilla = romfs.read(SOUNDS).unwrap();
        for (slot, donor) in &audio {
            assert_eq!(param(&built, slot), param(&vanilla, donor), "{slot}");
        }
    }

    /// A cue's variants take the donor's in turn: child Link's five light
    /// swings get his three deaths, the fourth starting them over.
    #[test]
    fn a_cue_takes_its_donors_variants_in_turn() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-voice");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let audio = Audio::from([("child-sword-light".into(), "child-death".into())]);
        write(&mut builder, &audio, &[], 0).unwrap();
        builder.finish().unwrap();
        let built = crate::game::read_built(&romfs, &dir, SOUNDS);
        std::fs::remove_dir_all(dir).unwrap();
        let params = |file: &[u8], id: &str| -> Vec<u32> {
            let t = track(id).unwrap();
            let Via::Cue(user) = t.via else {
                unreachable!()
            };
            let found = variants(file, user, t.graph).unwrap();
            found.into_iter().map(|(_, call)| call.param).collect()
        };
        let deaths = params(&romfs.read(SOUNDS).unwrap(), "child-death");
        let swings = params(&built, "child-sword-light");
        assert_eq!((swings.len(), deaths.len()), (5, 3));
        for (i, param) in swings.iter().enumerate() {
            assert_eq!(*param, deaths[i % 3], "variant {i}");
        }
    }

    /// A sound cue plays another user's: each of its pairs' takes gets the
    /// donor's in turn, and each pair's user loads the donor's banks
    /// beside its own.
    #[test]
    fn a_sound_cue_plays_another_users_with_its_banks() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-sfx");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let audio = Audio::from([("bomb-explosion".into(), "moo".into())]);
        write(&mut builder, &audio, &[], 0).unwrap();
        builder.finish().unwrap();
        let built = crate::game::read_built(&romfs, &dir, SOUNDS);
        let list = crate::game::read_built(&romfs, &dir, BANK_LIST);
        std::fs::remove_dir_all(dir).unwrap();
        let pairs = |id: &str| match track(id).unwrap().via {
            Via::Sfx(pairs) => pairs,
            _ => unreachable!(),
        };
        let params = |file: &[u8], (user, stem): (&str, &str)| -> Vec<u32> {
            let found = sfx_variants(file, user, stem).unwrap();
            found.into_iter().map(|(_, call)| call.param).collect()
        };
        let (shipped, donor) = (romfs.read(SOUNDS).unwrap(), pairs("moo")[0]);
        let moos = params(&shipped, donor);
        let (old, new) = (
            BymlDoc::parse(&romfs.read(BANK_LIST).unwrap()).unwrap(),
            BymlDoc::parse(&list).unwrap(),
        );
        for &pair in pairs("bomb-explosion") {
            for (i, param) in params(&built, pair).iter().enumerate() {
                assert_eq!(*param, moos[i % moos.len()], "{} take {i}", pair.0);
            }
            let banks = cue::banks_of(&new, pair.0).unwrap();
            let wanted = (cue::banks_of(&old, pair.0).unwrap().into_iter())
                .chain(cue::banks_of(&old, donor.0).unwrap());
            assert!(wanted.into_iter().all(|b| banks.contains(&b)), "{banks:?}");
        }
    }

    /// A ground-picked cue's takes all receive (the repoint replaces the
    /// choice), and it gives only its plain ones: the trot gives its
    /// wet-track steps.
    #[test]
    fn a_ground_picked_cue_receives_whole_and_gives_its_plain_takes() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-trot");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let audio = Audio::from([
            ("horse-trot".into(), "moo".into()),
            ("moo".into(), "horse-trot".into()),
        ]);
        write(&mut builder, &audio, &[], 0).unwrap();
        builder.finish().unwrap();
        let built = crate::game::read_built(&romfs, &dir, SOUNDS);
        std::fs::remove_dir_all(dir).unwrap();
        let shipped = romfs.read(SOUNDS).unwrap();
        let first = |id: &str| match track(id).unwrap().via {
            Via::Sfx(pairs) => pairs[0],
            _ => unreachable!(),
        };
        let params = |found: Vec<(String, XlinkCall)>| -> Vec<u32> {
            found.into_iter().map(|(_, call)| call.param).collect()
        };
        let ((horse, trot), (cow, moo)) = (first("horse-trot"), first("moo"));
        let moos = params(sfx_gives(&shipped, cow, moo).unwrap());
        let steps = params(sfx_variants(&built, horse, trot).unwrap());
        assert!(steps.len() > params(sfx_gives(&shipped, horse, trot).unwrap()).len());
        assert!(steps.iter().all(|p| moos.contains(p)));
        let wet = params(sfx_gives(&shipped, horse, trot).unwrap());
        let mooed = params(sfx_variants(&built, cow, moo).unwrap());
        assert!(mooed.iter().all(|p| wet.contains(p)), "{mooed:x?}");
    }

    /// Music swaps copy calls into their users, which moves every user
    /// after them. A call, cue or sound swap beside them, sorted before or
    /// after, still plays its donor's takes in the file as written: a
    /// stale place corrupted the file, and the game crashed at boot.
    #[test]
    fn swaps_beside_music_copies_land_on_their_own_calls() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-mixed");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let audio = Audio::from([
            ("armos".into(), "moo".into()),
            ("bark".into(), "horse-neigh".into()),
            ("bottle-cork".into(), "moo".into()),
            ("child-sword-light".into(), "child-death".into()),
            ("cucco-crow".into(), "scrub-spit".into()),
            ("dungeon-boss-ganon".into(), "enemy-battle".into()),
            ("item-get-small".into(), "medal-get".into()),
            ("kokiri-forest".into(), "goron-city".into()),
            ("played-eponas-song".into(), "played-suns-song".into()),
            ("zora-domain".into(), "drugstore".into()),
        ]);
        write(&mut builder, &audio, &[], 0).unwrap();
        builder.finish().unwrap();
        let built = crate::game::read_built(&romfs, &dir, SOUNDS);
        std::fs::remove_dir_all(dir).unwrap();
        let params = |found: Vec<(String, XlinkCall)>| -> Vec<u32> {
            found.into_iter().map(|(_, call)| call.param).collect()
        };
        for (slot, donor) in &audio {
            let (slot, donor) = (track(slot).unwrap(), track(donor).unwrap());
            let (heard, given) = match (slot.via, donor.via) {
                (Via::Table, _) => continue,
                (Via::Call(user), _) => (
                    vec![asset(&built, user, slot.graph).unwrap().param],
                    vec![asset(&built, user, donor.graph).unwrap().param],
                ),
                (Via::Cue(user), _) => (
                    params(variants(&built, user, slot.graph).unwrap()),
                    params(variants(&built, user, donor.graph).unwrap()),
                ),
                (Via::Sfx(to), Via::Sfx(from)) => (
                    params(sfx_variants(&built, to[0].0, to[0].1).unwrap()),
                    params(sfx_gives(&built, from[0].0, from[0].1).unwrap()),
                ),
                _ => unreachable!("{}", slot.id),
            };
            for (i, param) in heard.iter().enumerate() {
                assert_eq!(*param, given[i % given.len()], "{} take {i}", slot.id);
            }
        }
    }

    /// A call never trades across users, either way, and a sound cue trades
    /// only with sound cues.
    #[test]
    fn a_call_stays_in_its_user() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-refuse");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut refused = |slot: &str, donor: &str| {
            let audio = Audio::from([(slot.into(), donor.into())]);
            write(&mut builder, &audio, &[], 0).is_err()
        };
        assert!(refused("drugstore", "played-eponas-song"));
        assert!(refused("played-eponas-song", "drugstore"));
        assert!(refused("child-sword-light", "adult-death"));
        assert!(refused("npc-navi", "drugstore"));
        assert!(refused("drugstore", "npc-navi"));
        assert!(refused("moo", "child-death"));
        assert!(refused("child-death", "moo"));
        std::fs::remove_dir_all(dir).ok();
    }
}
