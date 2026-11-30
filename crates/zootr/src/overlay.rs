//! A local folder of files in romfs layout, laid over every seed last:
//! custom files the player keeps on their own machine.

use std::collections::HashMap;
use std::path::{Component, Path};

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{ModBuilder, Msbt, Romfs};
use roead::sarc::{Sarc, SarcWriter};

/// Each file under `dir` (stored as the game stores it) written into the
/// seed at its path there: over the game's file, or added as a new one.
/// Refuses a link and any file outside the game's romfs folders. An
/// archive the seed changed too merges file by file ([`merged`]). The
/// overlay's size table is skipped: the seed writes its own, sizing every
/// file it holds, the overlay's included.
/// Warns for each other file an earlier step of the seed wrote.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder, dir: &Path) -> Result<()> {
    let mut files = Vec::new();
    walk(dir, dir, &mut files)?;
    files.sort();
    let mut seen = Seen::default();
    let restbl = romfs.restbl_rel()?;
    for rel in files {
        if romfs.resolve(&rel) == restbl {
            log::warn!("the overlay's {rel} is skipped: the seed sizes every file itself");
            continue;
        }
        let raw = std::fs::read(dir.join(&rel))?;
        let contents = romfs.dicts().decompress(&rel, &raw)?;
        let resolved = romfs.resolve(&rel).into_owned();
        if builder.written().contains(&resolved) {
            if contents.starts_with(b"SARC") {
                let game = romfs.read(&rel)?;
                let m = merged(&game, &builder.read(&rel)?, &contents)?;
                for inner in &m.both {
                    log::warn!("the overlay's {rel}/{inner} is left as the seed wrote it");
                }
                sized(builder, &m)?;
                builder.write(&rel, &m.data)?;
                continue;
            }
            log::warn!("the overlay replaces {rel}, which this seed already changed");
        }
        // The dump's cache holds only some of the game's files: the RESTBL
        // knows the rest.
        if builder.read(&rel).is_ok() {
            builder.write(&rel, &contents)?;
        } else if builder.has_entry(&resolved) {
            let (like, size) = like(romfs, &rel, &mut seen)?;
            builder.write_unread_sized(&rel, &contents, &like, size)?;
        } else {
            let (like, size) = like(romfs, &rel, &mut seen)?;
            // A type the RESTBL leaves out (streamed audio) needs no entry.
            match builder.has_entry(&like) {
                true => builder.add_sized(&rel, &contents, &like, size)?,
                false => builder.add_unlisted(&rel, &contents)?,
            }
        }
    }
    Ok(())
}

/// An archive [`merged`]: its bytes, the files left as the seed wrote
/// them, and each file put in, with its size before (`None` if new) and
/// after, which its own RESTBL entry follows.
struct Merged {
    data: Vec<u8>,
    both: Vec<String>,
    put: Vec<(String, Option<usize>, usize)>,
}

/// The overlay's archive `ours` (a pack, a language's text) laid over the
/// seed's file by file, against the `game`'s: each file the overlay
/// changed or added goes in, but where the seed changed it too the seed's
/// stays, and its name comes back to warn of. A message file both changed
/// merges line by line instead ([`merged_lines`]).
fn merged(game: &[u8], seed: &[u8], ours: &[u8]) -> Result<Merged> {
    let (game, theirs, mine) = (Sarc::new(game)?, Sarc::new(ours)?, Sarc::new(seed)?);
    let mut writer = SarcWriter::from_sarc(&mine);
    let (mut both, mut put) = (Vec::new(), Vec::new());
    for file in theirs.files() {
        let Some(name) = file.name else {
            continue;
        };
        let (old, new, current) = (game.get_data(name), file.data, mine.get_data(name));
        if old == Some(new) || current == Some(new) {
            continue;
        }
        let data = match current {
            Some(_) if current != old && !name.ends_with(".msbt") => {
                both.push(name.to_owned());
                continue;
            }
            Some(cur) if current != old => {
                let (data, lines) = merged_lines(old, cur, new)?;
                both.extend(lines.into_iter().map(|l| format!("{name}:{l}")));
                data
            }
            _ => new.to_vec(),
        };
        put.push((name.to_owned(), current.map(<[u8]>::len), data.len()));
        writer.add_file(name, data);
    }
    let data = writer.to_binary();
    Ok(Merged { data, both, put })
}

/// Size the RESTBL entry of each file `m` put in: one the table lists
/// follows its growth, a new one is sized from a file like it in the same
/// archive ([`pick`]). A file the table leaves out needs none.
fn sized(builder: &mut ModBuilder, m: &Merged) -> Result<()> {
    let archive = Sarc::new(&m.data[..])?;
    let names: Vec<String> = (archive.files())
        .filter_map(|f| Some(f.name?.to_owned()))
        .filter(|n| builder.has_entry(n))
        .collect();
    for (name, was, now) in &m.put {
        match was {
            Some(was) if builder.has_entry(name) => builder.resize(name, *was, *now)?,
            Some(_) => {}
            None if builder.has_entry(name) => builder.resize(name, 0, *now)?,
            None => {
                let (folder, file) = name.rsplit_once('/').unwrap_or(("", name));
                let siblings: Vec<String> = (names.iter())
                    .filter_map(|n| Some(n.strip_prefix(folder)?.strip_prefix('/')?.to_owned()))
                    .collect();
                let Some(like) = pick(&siblings, file) else {
                    continue;
                };
                let like = format!("{folder}/{like}");
                let size = archive.get_data(&like).map_or(0, <[u8]>::len);
                builder.add_entry(name, &like, size, *now)?;
            }
        }
    }
    Ok(())
}

/// The overlay's message file `ours` laid over the seed's line by line,
/// against the game's `old`: each line the overlay changed goes in, but
/// where the seed changed it too the seed's stays, and its label comes
/// back. So does a new line the seed's file can't take.
fn merged_lines(old: Option<&[u8]>, seed: &[u8], ours: &[u8]) -> Result<(Vec<u8>, Vec<String>)> {
    let old = old.map(Msbt::parse).transpose()?;
    let (mut mine, theirs) = (Msbt::parse(seed)?, Msbt::parse(ours)?);
    let mut both = Vec::new();
    for label in theirs.labels()? {
        let new = theirs.get(label)?;
        let was = match &old {
            Some(o) => o.get(label)?,
            None => None,
        };
        let current = mine.get(label)?;
        if new == was || new == current {
            continue;
        }
        if current != was {
            both.push(label.to_owned());
        } else if mine.set(label, &new.unwrap_or_default()).is_err() {
            both.push(format!("{label} (a new line its file can't take)"));
        }
    }
    Ok((mine.to_binary(), both))
}

/// Every file under `at`, as paths from `root` with `/` between parts.
fn walk(root: &Path, at: &Path, out: &mut Vec<String>) -> Result<()> {
    for entry in std::fs::read_dir(at).with_context(|| format!("reading {}", at.display()))? {
        let path = entry?.path();
        let kind = std::fs::symlink_metadata(&path)?.file_type();
        ensure!(
            !kind.is_symlink(),
            "the overlay holds a link: {}",
            path.display()
        );
        if kind.is_dir() {
            walk(root, &path, out)?;
            continue;
        }
        let rel = path.strip_prefix(root)?;
        out.push(rel_text(rel)?);
    }
    Ok(())
}

/// `rel` as a romfs path, refused unless every part is a plain name.
fn rel_text(rel: &Path) -> Result<String> {
    let mut parts = Vec::new();
    for c in rel.components() {
        match c {
            Component::Normal(p) => parts.push(p.to_str().context("a name that isn't text")?),
            _ => bail!("{}: not a path inside the overlay", rel.display()),
        }
    }
    ensure!(
        parts.len() >= 2,
        "{}: a file outside any romfs folder",
        rel.display()
    );
    Ok(parts.join("/"))
}

/// The first of `names` (sorted) like `name`, first rule that matches:
/// 1. the same type: the name after its first dot (`.Skeleton.bfres.zs`);
/// 2. the same stem and extension: `A.B.bfres.zs` like `A.A.bfres.zs`;
/// 3. the same extension, its last two parts (`.bfres.zs`).
fn pick<'a>(names: &'a [String], name: &str) -> Option<&'a String> {
    let (stem, kind) = name.split_once('.').unwrap_or((name, ""));
    let ext = (name.match_indices('.').map(|(i, _)| &name[i..]))
        .nth_back(1)
        .unwrap_or(kind);
    let rules: [&dyn Fn(&str) -> bool; 3] = [
        &|n| n.split_once('.').is_some_and(|(_, k)| k == kind),
        &|n| n.split_once('.').is_some_and(|(s, _)| s == stem) && n.ends_with(ext),
        &|n| n.ends_with(ext),
    ];
    let mut sorted: Vec<&String> = names.iter().collect();
    sorted.sort();
    rules
        .iter()
        .find_map(|r| sorted.iter().find(|n| r(n)).copied())
}

/// What [`like`] read from the dump: each folder's names, each file's size.
#[derive(Default)]
struct Seen {
    listings: HashMap<String, Vec<String>>,
    sizes: HashMap<String, usize>,
}

/// A file the game ships beside `rel`, like it ([`pick`]), and its size,
/// which a new file's entry is sized from (its size table entry's overhead
/// carries over). Looked up in the whole game.
fn like(romfs: &Romfs, rel: &str, seen: &mut Seen) -> Result<(String, usize)> {
    let (folder, name) = rel.rsplit_once('/').context("no folder")?;
    if !seen.listings.contains_key(folder) {
        let mut names = crate::game::listing(romfs, folder)?;
        names.sort();
        seen.listings.insert(folder.to_owned(), names);
    }
    let Some(first) = pick(&seen.listings[folder], name) else {
        bail!("no file like {name} in {folder} to size it from");
    };
    let like = format!("{folder}/{first}");
    let size = match seen.sizes.get(&like) {
        Some(&size) => size,
        None => crate::game::read_any(romfs, &like)?.len(),
    };
    seen.sizes.insert(like.clone(), size);
    Ok((like, size))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ounce_formats::replace_file;

    #[test]
    fn an_overlay_path_stays_inside_a_romfs_folder() {
        assert_eq!(
            rel_text(Path::new("Tex/Fake_Alb.bntx.zs")).unwrap(),
            "Tex/Fake_Alb.bntx.zs"
        );
        for bad in ["Fake.bntx.zs", "../Tex/Fake.bntx.zs", "/Tex/Fake.bntx.zs"] {
            assert!(rel_text(Path::new(bad)).is_err(), "{bad}");
        }
    }

    /// A file the game has and a file it doesn't, both laid over a seed
    /// that already changed the first: each lands, and the new one gets a
    /// RESTBL entry.
    #[test]
    fn an_overlay_writes_over_a_file_and_adds_a_new_one() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let root = std::env::temp_dir().join(format!("zootr-overlay-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&root);
        let (dir, mod_dir) = (root.join("overlay"), root.join("mod"));
        let put = |rel: &str, contents: &[u8]| {
            let at = dir.join(rel);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, romfs.dicts().compress(rel, contents).unwrap()).unwrap();
        };
        let model = crate::colors::files::ADULT;
        let link = romfs.read(model).unwrap();
        put(model, &link);
        let mut textures: Vec<_> = std::fs::read_dir(romfs.root().join("Tex"))
            .unwrap()
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|n| n.ends_with(".bntx.zs"))
            .collect();
        textures.sort();
        let texture = romfs.read(&format!("Tex/{}", textures[0])).unwrap();
        let name = ounce_formats::top_level(&texture).unwrap().name;
        let to = format!("Q{}", &name[1..]);
        let new = format!("Tex/{to}.bntx.zs");
        put(&new, &ounce_formats::rename(&texture, &name, &to).unwrap());

        let mut builder = ModBuilder::new(&romfs, &mod_dir).unwrap();
        builder.write(model, &link).unwrap();
        write(&romfs, &mut builder, &dir).unwrap();
        assert!(builder.has_entry(&new));
        builder.finish().unwrap();
        for rel in [model, new.as_str()] {
            assert!(mod_dir.join("romfs").join(rel).exists(), "{rel}");
        }
    }

    /// A file of a type the cache holds none of is sized from one in the
    /// dump.
    #[test]
    fn a_new_type_is_sized_from_the_whole_game() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rel = "Model/Fake_Animation.Skeleton.bfres.zs";
        let seen = &mut Seen::default();
        let (skeleton, size) = like(&romfs, rel, seen).unwrap();
        assert!(skeleton.starts_with("Model/") && skeleton.ends_with(".Skeleton.bfres.zs"));
        assert!(size > 0);
        let rel = "Model/Fake_Actor.Fake_Model.bfres.zs";
        let (model, _) = like(&romfs, rel, seen).unwrap();
        assert!(
            model.ends_with(".bfres.zs") && !model.contains("Fake"),
            "{model}"
        );
    }

    /// The seed changed one line, the overlay that one and another: the
    /// other takes the overlay's, the first keeps the seed's and is named.
    #[test]
    fn text_merges_line_by_line_and_the_seed_keeps_its_own() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rel = crate::text::archives(&romfs).unwrap().remove(0);
        let game = romfs.read(&rel).unwrap();
        let sarc = Sarc::new(&game[..]).unwrap();
        let (name, msbt) = (sarc.files())
            .filter_map(|f| Some((f.name?.to_owned(), Msbt::parse(f.data).ok()?)))
            .find(|(n, m)| n.ends_with(".msbt") && m.labels().is_ok_and(|l| l.len() >= 2))
            .unwrap();
        let labels: Vec<String> = msbt
            .labels()
            .unwrap()
            .iter()
            .map(|l| l.to_string())
            .collect();
        let said = |text: &str| vec![ounce_formats::Part::Text(text.into())];
        let edit = |lines: &[(&str, &str)]| {
            let mut m = Msbt::parse(sarc.get_data(&name).unwrap()).unwrap();
            for (label, text) in lines {
                m.set(label, &said(text)).unwrap();
            }
            replace_file(&game, &name, &m.to_binary()).unwrap()
        };
        let (a, b) = (labels[0].as_str(), labels[1].as_str());
        let seed = edit(&[(a, "Fake seed")]);
        let ours = edit(&[(a, "Fake overlay"), (b, "Fake overlay too")]);
        let m = merged(&game, &seed, &ours).unwrap();
        let (merged, both) = (Sarc::new(&m.data[..]).unwrap(), m.both);
        let m = Msbt::parse(merged.get_data(&name).unwrap()).unwrap();
        assert_eq!(m.get(a).unwrap(), Some(said("Fake seed")));
        assert_eq!(m.get(b).unwrap(), Some(said("Fake overlay too")));
        assert_eq!(both, [format!("{name}:{a}")]);
    }

    /// A pack the seed and the overlay both changed: the overlay's other
    /// file goes in, the one the seed changed stays the seed's and is named.
    #[test]
    fn a_pack_merges_file_by_file() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut packs = crate::game::listing(&romfs, "Pack/Actor").unwrap();
        packs.sort();
        let game = (packs.iter())
            .filter(|p| p.ends_with(".pack.zs"))
            .filter_map(|p| romfs.read(&format!("Pack/Actor/{p}")).ok())
            .find(|g| Sarc::new(&g[..]).is_ok_and(|s| s.files().count() >= 2))
            .unwrap();
        let sarc = Sarc::new(&game[..]).unwrap();
        let names: Vec<String> = (sarc.files())
            .filter_map(|f| Some(f.name?.to_owned()))
            .take(2)
            .collect();
        let (a, b) = (names[0].as_str(), names[1].as_str());
        let changed = |name: &str, tag: u8| {
            let mut data = sarc.get_data(name).unwrap().to_vec();
            *data.last_mut().unwrap() ^= tag;
            data
        };
        let seed = replace_file(&game, a, &changed(a, 1)).unwrap();
        let ours = replace_file(&game, a, &changed(a, 2)).unwrap();
        let ours = replace_file(&ours, b, &changed(b, 2)).unwrap();
        let new = "Component/Fake.bgyml";
        let ours = {
            let mut w = SarcWriter::from_sarc(&Sarc::new(&ours[..]).unwrap());
            w.add_file(new, changed(b, 3));
            w.to_binary()
        };
        let m = merged(&game, &seed, &ours).unwrap();
        let out = Sarc::new(&m.data[..]).unwrap();
        assert_eq!(out.get_data(a).unwrap(), changed(a, 1));
        assert_eq!(out.get_data(b).unwrap(), changed(b, 2));
        assert_eq!(out.get_data(new).unwrap(), changed(b, 3));
        assert_eq!(m.both, [a]);
        let put: Vec<_> = m
            .put
            .iter()
            .map(|(n, was, _)| (n.as_str(), was.is_some()))
            .collect();
        assert_eq!(put, [(b, true), (new, false)]);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_in_the_overlay_is_refused() {
        let dir = std::env::temp_dir().join(format!("zootr-overlay-link-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Tex")).unwrap();
        std::os::unix::fs::symlink("/etc/hosts", dir.join("Tex/Fake.bntx.zs")).unwrap();
        let mut files = Vec::new();
        let error = walk(&dir, &dir, &mut files).unwrap_err();
        assert!(error.to_string().contains("a link"), "{error}");
    }
}
