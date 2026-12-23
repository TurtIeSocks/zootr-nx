//! `.ootrs` songs, as Ship reads them: a zip of N64 sequences (`.seq`),
//! each beside a `.meta` of the same name. A meta's lines are the song's
//! name, its font in hex (`-` for instruments of its own), `fanfare` or
//! not, then its groups. A pack with a bank of its own (`.zbank`,
//! `.bankmeta`) is left out whole, as Ship leaves it. Read from Ship's
//! loader, never from its code.

use ounce_formats::paths;
use std::path::Path;

use anyhow::{Context, Result, ensure};

use super::MOST_SONGS;
use super::pack::{DESCRIPTION, Pack, Plays, Track};
use super::sequence;
use crate::audio::n64::Sequence;

/// A pack's extension.
pub const KIND: &str = "ootrs";
/// Why a pack with instruments of its own is left out.
const OWN: &str = "brings its own instruments, which aren't read yet";

/// The songs in the pack at `file`, each by its name, or why it's left out.
pub fn tracks(file: &Path) -> Result<Vec<(String, Result<Track>)>> {
    let mut pack = Pack::open(file)?;
    let with = |ext: &str| -> Vec<String> {
        (pack.names.iter())
            .filter(|n| n.to_ascii_lowercase().ends_with(ext))
            .cloned()
            .collect()
    };
    let (seqs, metas) = (with(".seq"), with(".meta"));
    ensure!(
        with(".zbank").is_empty() && with(".bankmeta").is_empty(),
        OWN
    );
    ensure!(
        seqs.len() <= MOST_SONGS,
        "over {MOST_SONGS} songs in one pack"
    );
    let mut out = vec![];
    for seq in &seqs {
        let meta = (metas.iter()).find(|m| stem(m) == stem(seq)).or(
            match (seqs.len(), metas.as_slice()) {
                (1, [only]) => Some(only),
                _ => None,
            },
        );
        let track = meta
            .context("no .meta beside it")
            .and_then(|meta| track(&mut pack, seq, meta));
        let name = match &track {
            Ok(t) => t.name.clone(),
            Err(_) => seq.clone(),
        };
        out.push((name, track));
    }
    let own = (out.iter()).any(|(_, t)| t.as_ref().is_err_and(|e| e.to_string() == OWN));
    ensure!(!own, OWN);
    Ok(out)
}

/// The song in sequence `seq`, as its `meta` names it.
fn track(pack: &mut Pack, seq: &str, meta: &str) -> Result<Track> {
    let data = pack.read_most(seq, sequence::LARGEST)?;
    let text = pack.read_most(meta, DESCRIPTION)?;
    let text = String::from_utf8_lossy(&text);
    let mut lines = (text.trim_start_matches('\u{feff}').lines()).map(str::trim);
    let name = (lines.next())
        .filter(|n| !n.is_empty())
        .with_context(|| format!("{meta} names no song"))?;
    let font = match lines.next() {
        None | Some("" | "-") => anyhow::bail!(OWN),
        Some(hex) => u8::from_str_radix(hex.trim_start_matches("0x"), 16)
            .with_context(|| format!("{meta}'s font {hex} isn't a number"))?,
    };
    let fanfare = lines
        .next()
        .is_some_and(|l| l.eq_ignore_ascii_case("fanfare"));
    let title = name.replace('_', " ");
    Ok(Track {
        name: format!("{title}_{}", if fanfare { "fanfare" } else { "bgm" }),
        title,
        plays: Plays::Sequence(Sequence {
            data,
            fonts: vec![font],
        }),
    })
}

/// `path` without its folders and extension.
fn stem(path: &str) -> &str {
    let name = paths::file_name(path);
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::Write;

    use super::*;

    /// A zip of `files`.
    pub(crate) fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, bytes) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    /// The tracks of `files` zipped as a pack in scratch folder `name`.
    fn try_read(name: &str, files: &[(&str, &[u8])]) -> Result<Vec<(String, Result<Track>)>> {
        let dir = scratch::dir(name);
        std::fs::create_dir_all(&*dir).unwrap();
        let file = dir.join("Fake.ootrs");
        std::fs::write(&file, zip(files)).unwrap();
        tracks(&file)
    }

    fn read(name: &str, files: &[(&str, &[u8])]) -> Vec<(String, Result<Track>)> {
        try_read(name, files).unwrap()
    }

    #[test]
    fn a_pack_reads_each_sequence_with_its_meta() {
        let tracks = read(
            "zootr-ootrs",
            &[
                ("Fake_Town.seq", b"town"),
                (
                    "Fake_Town.meta",
                    b"\xef\xbb\xbfFake_Town\r\n1C\r\nbgm\r\nOverworld",
                ),
                ("chest.seq", b"chest"),
                ("chest.meta", b"Chest\n0x3\nFanfare\n"),
                ("Lost.seq", b"lost"),
            ],
        );
        let read: Vec<_> = (tracks.into_iter())
            .map(|(name, t)| {
                (
                    name,
                    t.map(|t| (t.title, t.plays)).map_err(|e| e.to_string()),
                )
            })
            .collect();
        let seq = |data: &[u8], font| {
            Plays::Sequence(Sequence {
                data: data.to_vec(),
                fonts: vec![font],
            })
        };
        assert_eq!(
            read,
            [
                (
                    "Fake Town_bgm".into(),
                    Ok(("Fake Town".into(), seq(b"town", 0x1C)))
                ),
                (
                    "Chest_fanfare".into(),
                    Ok(("Chest".into(), seq(b"chest", 3)))
                ),
                ("Lost.seq".into(), Err("no .meta beside it".into())),
            ]
        );
    }

    #[test]
    fn a_lone_sequence_takes_the_lone_meta_whatever_its_name() {
        let tracks = read(
            "zootr-ootrs-lone",
            &[("a.seq", b"song"), ("b.meta", b"Song\n2\n")],
        );
        assert_eq!(tracks[0].0, "Song_bgm");
    }

    #[test]
    fn a_pack_with_instruments_of_its_own_is_left_out_whole() {
        for (name, files) in [
            (
                "bank",
                vec![
                    ("a.seq", &b"x"[..]),
                    ("a.meta", b"A\n1\n"),
                    ("a.zbank", b""),
                ],
            ),
            (
                "dash",
                vec![
                    ("a.seq", b"x"),
                    ("a.meta", b"A\n1\n"),
                    ("b.seq", b"y"),
                    ("b.meta", b"B\n-\n"),
                ],
            ),
        ] {
            let err = try_read(&format!("zootr-ootrs-{name}"), &files).unwrap_err();
            assert_eq!(err.to_string(), OWN, "{name}");
        }
    }

    #[test]
    fn a_sequence_too_large_to_play_and_a_pack_of_too_many_are_refused() {
        let big = vec![0; sequence::LARGEST as usize + 1];
        let big = read("zootr-ootrs-big", &[("a.seq", &big), ("a.meta", b"A\n1\n")]);
        let err = big[0].1.as_ref().unwrap_err().to_string();
        assert_eq!(err, "a.seq is over 65536 bytes");
        let names: Vec<_> = (0..=MOST_SONGS).map(|i| format!("{i}.seq")).collect();
        let files: Vec<_> = (names.iter()).map(|n| (n.as_str(), &b"x"[..])).collect();
        let err = try_read("zootr-ootrs-many", &files).unwrap_err();
        assert_eq!(err.to_string(), "over 1024 songs in one pack");
    }
}
