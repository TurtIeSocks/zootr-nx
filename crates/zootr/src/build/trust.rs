//! Whether a launcher profile's game takes the hook patch: it builds a
//! mod's exefs patch in only once the player accepted that code in its
//! Mods tab, which the profile's [`TRUST`] keeps by the hash of the mod's
//! exefs files. It never asks: until the player looks, the game runs
//! without the hook. One OK holds while the patch stays the same.

use std::path::Path;

use serde_json::Value;
use sha2::{Digest, Sha256};

/// The profile's file of accepted code.
pub const TRUST: &str = "trust.json";

/// Whether the player accepted the code of the mod at `mod_dir`, a folder
/// of the profile at `profile`'s `mods/`, as it is now. A mod with no code
/// files asks nothing.
pub fn accepted(profile: &Path, mod_dir: &Path) -> bool {
    let Some(hash) = code_hash(mod_dir) else {
        return true;
    };
    let Some(folder) = mod_dir.file_name() else {
        return false;
    };
    let id = format!("local/{}", folder.to_string_lossy());
    let trust = std::fs::read(profile.join(TRUST)).ok();
    let trust: Option<Value> = trust.and_then(|t| serde_json::from_slice(&t).ok());
    // The first entry for the id counts, and only for the copy it names.
    let entry = (trust.as_ref())
        .and_then(|t| t["mods"].as_array())
        .and_then(|mods| mods.iter().find(|m| m["id"] == id.as_str()));
    entry.is_some_and(|e| e["from"] == from_plain().as_str() && e["accepted"] == hash.as_str())
}

/// The hash an acceptance keeps of a mod's code: SHA-256 over each code
/// file in `exefs/`, in its names' order, as its name, a 0 byte, its size
/// (8 bytes, little-endian) and its bytes. None with no code files.
fn code_hash(mod_dir: &Path) -> Option<String> {
    let mut names: Vec<String> = std::fs::read_dir(mod_dir.join("exefs"))
        .ok()?
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| code_file(n))
        .collect();
    if names.is_empty() {
        return None;
    }
    names.sort();
    let mut h = Sha256::new();
    for name in names {
        // A file that can't be read is left out, as the game does.
        let Ok(bytes) = std::fs::read(mod_dir.join("exefs").join(&name)) else {
            continue;
        };
        h.update(format!("exefs/{name}").as_bytes());
        h.update([0]);
        h.update((bytes.len() as u64).to_le_bytes());
        h.update(&bytes);
    }
    Some(format!("sha256:{}", hex(h)))
}

/// Whether a file of a mod's `exefs/` is code: a patch (`.ips`, `.pchtxt`,
/// any case) or a code module (`subsdk0` to `subsdk9`).
fn code_file(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    let module = (name.strip_prefix("subsdk"))
        .is_some_and(|d| d.len() == 1 && d.as_bytes()[0].is_ascii_digit());
    (l.len() > 4 && l.ends_with(".ips")) || (l.len() > 7 && l.ends_with(".pchtxt")) || module
}

/// The copy an acceptance is bound to, for a mod folder with no manifest,
/// sites or scripts: the hash of no files.
fn from_plain() -> String {
    format!("content:sha256:{}", hex(Sha256::new()))
}

/// Accept the mod at `mod_dir` as it is now, as the player would.
#[cfg(test)]
pub(super) fn accept(profile: &Path, mod_dir: &Path) {
    let id = format!("local/{}", mod_dir.file_name().unwrap().to_string_lossy());
    let entry = serde_json::json!({"id": id, "from": from_plain(), "accepted": code_hash(mod_dir)});
    let text = serde_json::json!({ "mods": [entry] }).to_string();
    std::fs::write(profile.join(TRUST), text).unwrap();
}

fn hex(h: Sha256) -> String {
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A profile holding `mods/zootr/exefs/zootr.pchtxt` with `patch`.
    fn profile(name: &str, patch: &[u8]) -> scratch::Scratch {
        let dir = scratch::dir(&format!("zootr-trust-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("mods/zootr/exefs")).unwrap();
        std::fs::write(dir.join("mods/zootr/exefs/zootr.pchtxt"), patch).unwrap();
        dir
    }

    fn trust(dir: &Path, id: &str, from: &str, hash: &str) {
        let text =
            format!(r#"{{"mods": [{{"id": "{id}", "from": "{from}", "accepted": "{hash}"}}]}}"#);
        std::fs::write(dir.join(TRUST), text).unwrap();
    }

    /// The hash the game computes for a mod whose only code is
    /// `exefs/zootr.pchtxt` holding `@stop\n`, and the plain `from`,
    /// worked out by hand from its rule.
    #[test]
    fn the_hashes_match_the_games_rule() {
        let dir = profile("rule", b"@stop\n");
        let mut h = Sha256::new();
        h.update(b"exefs/zootr.pchtxt\0");
        h.update(6u64.to_le_bytes());
        h.update(b"@stop\n");
        let want = format!("sha256:{}", hex(h));
        assert_eq!(code_hash(&dir.join("mods/zootr")), Some(want));
        assert_eq!(
            from_plain(),
            "content:sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn only_the_code_as_it_is_now_counts_as_accepted() {
        let dir = profile("accepted", b"@stop\n");
        let m = dir.join("mods/zootr");
        assert!(!accepted(&dir, &m), "no trust file");
        let hash = code_hash(&m).unwrap();
        trust(&dir, "local/zootr", &from_plain(), &hash);
        assert!(accepted(&dir, &m));
        std::fs::write(m.join("exefs/notes.txt"), "not code").unwrap();
        assert!(accepted(&dir, &m), "a file that isn't code");
        std::fs::write(m.join("exefs/zootr.pchtxt"), "changed").unwrap();
        assert!(!accepted(&dir, &m), "the patch changed");
        let hash = code_hash(&m).unwrap();
        trust(&dir, "local/zootr", "content:sha256:other", &hash);
        assert!(!accepted(&dir, &m), "another copy's");
        trust(&dir, "local/FakeMod", &from_plain(), &hash);
        assert!(!accepted(&dir, &m), "another mod's");
        std::fs::remove_dir_all(m.join("exefs")).unwrap();
        assert!(accepted(&dir, &m), "no code asks nothing");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn code_files_are_patches_and_modules() {
        for name in ["a.pchtxt", "A.IPS", "subsdk0", "subsdk9"] {
            assert!(code_file(name), "{name}");
        }
        for name in [".ips", "notes.txt", "subsdk", "subsdk10", "SUBSDK1", "main"] {
            assert!(!code_file(name), "{name}");
        }
    }
}
