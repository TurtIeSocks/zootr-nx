//! A local folder of files in romfs layout, laid over every seed last:
//! custom files the player keeps on their own machine.

use std::path::{Component, Path};

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{ModBuilder, Romfs};

/// Each file under `dir` (stored as the game stores it) written into the
/// seed at its path there: over the game's file, or added as a new one. Refuses a link and any file the game's romfs has no
/// folder for. Warns for each file an earlier step of the seed wrote.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder, dir: &Path) -> Result<()> {
    let mut files = Vec::new();
    walk(dir, dir, &mut files)?;
    files.sort();
    for rel in files {
        let raw = std::fs::read(dir.join(&rel))?;
        let contents = romfs.dicts().decompress(&rel, &raw)?;
        let resolved = romfs.resolve(&rel).into_owned();
        if builder.written().contains(&resolved) {
            log::warn!("the overlay replaces {rel}, which this seed already changed");
        }
        // The dump's cache holds only some of the game's files: the RESTBL
        // knows the rest.
        if builder.read(&rel).is_ok() {
            builder.write(&rel, &contents)?;
        } else if builder.has_entry(&resolved) {
            builder.write_unread(&rel, &contents, &like(romfs, &rel)?)?;
        } else {
            builder.add(&rel, &contents, &like(romfs, &rel)?)?;
        }
    }
    Ok(())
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

/// A file the game ships beside `rel`, of its type (the same name after
/// the first dot), whose size a new file's entry is sized from.
fn like(romfs: &Romfs, rel: &str) -> Result<String> {
    let (folder, name) = rel.rsplit_once('/').context("no folder")?;
    let kind = name.split_once('.').map_or("", |(_, k)| k);
    let dir = romfs.root().join(folder);
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .with_context(|| format!("the game has no folder {folder}"))?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.split_once('.').is_some_and(|(_, k)| k == kind))
        .collect();
    names.sort();
    let first = names
        .first()
        .with_context(|| format!("no .{kind} file in {folder} to size {name} from"))?;
    Ok(format!("{folder}/{first}"))
}

#[cfg(test)]
mod tests {
    use super::*;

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
