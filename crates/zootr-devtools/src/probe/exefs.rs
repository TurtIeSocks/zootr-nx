//! `zootr probe version`: which build the dump holds. `zootr probe main`:
//! a build's code, decoded from the dump. `zootr probe
//! plain-main`: that code as an NSO stored plain. `zootr probe port`:
//! 1.1.1's table mapped into another build. `zootr probe addr`: code
//! addresses mapped between the builds.

use std::path::Path;

use anyhow::{Context, Result, bail};
use nup_format::nso::{Nso, SEGMENTS, build_id_hex};
use zootr_hook::V131072;

use ounce_romfs::Romfs;

use zootr_game::game::{Release, dump_id, is_romfs, main_image, main_nso, version};
use zootr_patch::port::{
    CONFIRMED, Image, LIKE, Matcher, SOLE_CALLS, base_source, hand, liked, port as map, sole_calls,
    usual,
};

/// The version of the game zootr reads from the dump, its cache key,
/// then each of its packages of the game.
pub(super) fn version(romfs: &Romfs, game: &Path) -> Result<()> {
    println!("{}", version::of(romfs)?);
    println!("cache key {}", dump_id(game)?);
    if is_romfs(game) {
        return Ok(());
    }
    for p in version::packages(game)? {
        let kind = format!("{:?}", p.kind).to_lowercase();
        let named = p.version.as_deref().unwrap_or("no romfs");
        println!("{kind:<6} {:016x} ncm {:<6} {named}", p.title, p.ncm);
    }
    Ok(())
}

/// Writes `build`'s `main` flat to `out` and prints its build ID, where
/// each segment lies and how it was stored, and MOD0.
pub(super) fn print_main(game: &Path, build: Release, out: &Path) -> Result<()> {
    let (nso, image) = main_image(game, build)?;
    println!("{} build ID {}", build.name(), build_id_hex(&nso.build_id));
    for (s, name) in nso.segments.iter().zip(SEGMENTS) {
        let (from, to) = (s.address, s.end());
        let how = format!("{:?}", s.compression);
        println!(
            "{name:<6} {from:#09x}..{to:#09x} {how}, {} bytes stored",
            s.stored
        );
    }
    println!(
        "{:<6} {:#09x}..{:#09x}",
        "bss",
        nso.segments[2].end(),
        nso.end()
    );
    println!("{:<6} {:#09x}", "MOD0", nso.mod0(&image)?);
    std::fs::write(out, &image).with_context(|| format!("writing {}", out.display()))?;
    println!("wrote {} bytes to {}", image.len(), out.display());
    Ok(())
}

/// Writes `build`'s `main`, unmodified, to `out/exefs/main` as an NSO
/// stored plain, where a loader taking whole code files finds it.
pub(super) fn plain_main(game: &Path, build: Release, out: &Path) -> Result<()> {
    let (nso, plain) = plain(game, build)?;
    let at = out.join("exefs").join("main");
    std::fs::create_dir_all(out.join("exefs"))
        .with_context(|| format!("making {}", out.display()))?;
    std::fs::write(&at, &plain).with_context(|| format!("writing {}", at.display()))?;
    let id = build_id_hex(&nso.build_id);
    println!(
        "{} build ID {id}: wrote {} bytes to {}",
        build.name(),
        plain.len(),
        at.display()
    );
    Ok(())
}

/// `build`'s `main` from the dump, its header and the file stored plain.
fn plain(game: &Path, build: Release) -> Result<(Nso, Vec<u8>)> {
    let file = main_nso(game, build)?;
    let nso = Nso::parse(&file)?;
    let image = (nso.image(&file)).with_context(|| format!("decoding {}'s main", build.name()))?;
    let plain = nso.plain(&file, &image)?;
    Ok((nso, plain))
}

/// Maps 1.1.1's table into `to`'s `main`, prints or writes the report, and
/// writes `to`'s table to `out` once every row is matched.
pub(super) fn port(game: &Path, to: Release, report: Option<&Path>, out: &Path) -> Result<()> {
    if to == Release::V111 {
        bail!("1.1.1 is the build the table is mapped from: try --to 1.0.0");
    }
    let (from_nso, from_bytes) = main_image(game, Release::V111)?;
    let (to_nso, to_bytes) = main_image(game, to)?;
    let from = Image::new(&from_nso, &from_bytes).context("reading 1.1.1's main")?;
    let into =
        Image::new(&to_nso, &to_bytes).with_context(|| format!("reading {}'s main", to.name()))?;
    let ported = map(
        &from,
        &V131072,
        &into,
        usual(Release::V111, to),
        zootr_patch::patch::needs(),
    );
    let liked = liked(&from, &V131072, &into, CONFIRMED);
    let sole = sole_calls(&from, &V131072, &into, &ported);
    let text = ported.report("1.1.1", to.name(), CONFIRMED, &liked, &sole);
    match report {
        Some(path) => {
            std::fs::write(path, &text).with_context(|| format!("writing {}", path.display()))?
        }
        None => print!("{text}"),
    }
    let rows = CONFIRMED.iter().zip(&liked);
    if let Some(((name, ..), l)) = rows.into_iter().find(|(_, l)| **l < LIKE) {
        bail!("{name} is only {l:.3} like its 1.1.1 code, under {LIKE}: not confirmed");
    }
    if let Some(((name, ..), _)) = SOLE_CALLS.iter().zip(&sole).find(|(_, h)| !**h) {
        bail!("{name} isn't the sole call where it sits: not confirmed");
    }
    let build = ported.build(&hand())?;
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("making {}", dir.display()))?;
    }
    std::fs::write(out, base_source(&build))
        .with_context(|| format!("writing {}", out.display()))?;
    println!("wrote {}", out.display());
    Ok(())
}

/// Prints where each of `addrs` in `from`'s `main` lies in the other
/// build's: its function there, matched as the port matches a table row.
pub(super) fn map_addrs(game: &Path, from: Release, addrs: &[String]) -> Result<()> {
    let to = match from {
        Release::V100 => Release::V111,
        Release::V111 => Release::V100,
    };
    let (from_nso, from_bytes) = main_image(game, from)?;
    let (to_nso, to_bytes) = main_image(game, to)?;
    let src = Image::new(&from_nso, &from_bytes).context("reading the first main")?;
    let dst = Image::new(&to_nso, &to_bytes).context("reading the second main")?;
    let mut matcher = Matcher::new(&src, &dst);
    println!(
        "{:<10} {:<10} {:<10} {:<8} {:<7} note",
        from.name(),
        "function",
        to.name(),
        "method",
        "conf"
    );
    for text in addrs {
        let at = u32::from_str_radix(text.trim_start_matches("0x"), 16)
            .with_context(|| format!("{text} isn't a hex offset"))?;
        let Some(func) = src.function(at) else {
            println!("{at:<#10x} not in a function");
            continue;
        };
        let into = at - func.start;
        let found = matcher.code(&[func.start], true).remove(0);
        match found {
            Ok(f) => println!(
                "{at:<#10x} {:<#10x} {:<#10x} {:<8} {:<7} {}",
                func.start,
                f.value + into,
                f.method.name(),
                f.confidence.name(),
                f.note
            ),
            Err(why) => println!("{at:<#10x} {:<#10x} -          {why}", func.start),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_builds_main_written_plain_decodes_to_the_dumps() {
        let dump = Path::new(zootr_game::game::DEV_DUMP);
        if !dump.exists() {
            return;
        }
        for build in zootr_patch::patch::Hook::all().iter().map(|h| h.release) {
            let (nso, plain) = plain(dump, build).unwrap();
            let back = Nso::parse(&plain).unwrap();
            assert_eq!(back.build_id, nso.build_id, "{}", build.name());
            let (_, image) = main_image(dump, build).unwrap();
            assert!(back.image(&plain).unwrap() == image, "{}", build.name());
        }
    }
}
