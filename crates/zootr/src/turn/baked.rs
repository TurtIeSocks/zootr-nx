//! Which hook patch each game's last build baked in, so the queue can offer
//! a session a free game that already has its patch. The service reads each
//! build's manifest ([`crate::build`]) where the games are.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::build;
use crate::config::Target;

/// Where one game's build lists the patches it baked in.
#[derive(Clone, Debug, PartialEq)]
pub struct Bake {
    pub game: String,
    pub manifest: PathBuf,
    /// The mod folder's name, which the manifest's lines are filed under.
    pub mod_name: String,
}

/// The hash a manifest and a session both give a hook patch: FNV-1a in
/// eight lowercase hex digits.
pub fn hash(bytes: &[u8]) -> String {
    format!("{:08x}", build::fnv1a(bytes))
}

/// The hash of the patch file at `path`.
pub fn hash_of(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    Ok(hash(&bytes))
}

/// The games of `targets` that bake patches in. A target with no `game` is
/// `here`'s.
pub fn bakes(targets: &[Target], here: &str) -> Vec<Bake> {
    (targets.iter())
        .filter(|t| t.rebuild.is_some())
        .filter_map(|t| {
            Some(Bake {
                game: t.game.clone().unwrap_or_else(|| here.to_owned()),
                manifest: t.manifest()?,
                mod_name: t.mod_dir.file_name()?.to_string_lossy().into_owned(),
            })
        })
        .collect()
}

/// The hook patch's hash each game's manifest lists, for the games whose
/// manifest can be read and names one. A game with several targets takes
/// the first that does.
pub fn read(bakes: &[Bake]) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    for b in bakes {
        if found.iter().any(|(game, _)| *game == b.game) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&b.manifest) else {
            continue;
        };
        let line = (build::parse(&text).into_iter()).find(|l| l.is_hook_of(&b.mod_name));
        if let Some(l) = line {
            found.push((b.game.clone(), l.hash.to_ascii_lowercase()));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::patch;

    #[test]
    fn a_manifest_s_hash_for_the_hook_patch_is_read_per_game() {
        let dir = scratch::dir("zootr-test-turn-baked");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let manifest = dir.join("exefs_patches.txt");
        let text = format!(
            "# built\nFakeMod\tother.txt\t11111111\tpchtxt\t\nFakeMod\t{}\tABCDEF12\tpchtxt\t\n",
            patch::EXEFS
        );
        std::fs::write(&manifest, text).unwrap();
        let bake = |game: &str, manifest: &Path| Bake {
            game: game.into(),
            manifest: manifest.into(),
            mod_name: "FakeMod".into(),
        };
        let by_id = dir.join("by-id");
        std::fs::write(
            &by_id,
            format!("local/FakeMod\t{}\t3456789A\tcode\t\n", patch::EXEFS),
        )
        .unwrap();
        let got = read(&[
            bake("near", &manifest),
            bake("by-id", &by_id),
            bake("near", &dir.join("none")),
            bake("far", &dir.join("none")),
        ]);
        let want = |g: &str, h: &str| (g.to_owned(), h.to_owned());
        assert_eq!(got, [want("near", "abcdef12"), want("by-id", "3456789a")]);
        assert_eq!(hash(b""), "811c9dc5");
    }
}
