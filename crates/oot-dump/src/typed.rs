//! Hashes typed as numbers in our source, where a name belongs.

use std::path::Path;

use anyhow::Result;

use crate::code::{code, in_word};
use crate::uses::sources;

/// Where such a number is at home: the heights `zootr probe heights` wrote,
/// by placement, and the game's names by hash, which are also the ids of the
/// checks with no placement.
const HOMES: [&str; 2] = [
    "crates/zootr-content/src/heights/table.rs",
    "crates/zootr-game/src/known/",
];

/// Each number in the source under `root` that `named` has a name for, as
/// `FILE:LINE: NUMBER is NAME`. A comment and a string hold none.
pub fn typed(root: &Path, named: impl Fn(u64) -> Option<String>) -> Result<Vec<String>> {
    let mut found = Vec::new();
    for (rel, path) in sources(root)? {
        if HOMES.iter().any(|home| rel.starts_with(home)) {
            continue;
        }
        let text = std::fs::read_to_string(path)?;
        for (line, number) in numbers(&code(&text)) {
            if let Some(name) = named(number) {
                found.push(format!("{rel}:{line}: {number} is {name}"));
            }
        }
    }
    Ok(found)
}

/// Each whole number in `code`, with its line.
fn numbers(code: &str) -> Vec<(usize, u64)> {
    let mut found = Vec::new();
    for (i, text) in code.lines().enumerate() {
        for word in text.split(|c| !in_word(c)) {
            let word = word.replace('_', "");
            let digits = word.strip_suffix("u64").unwrap_or(&word);
            let number = match digits.strip_prefix("0x") {
                Some(hex) => u64::from_str_radix(hex, 16),
                None => digits.parse(),
            };
            found.extend(number.ok().map(|n| (i + 1, n)));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_read_however_it_is_written() {
        let code = "[335, 12345678901234567890u64,\n0x1_4f, 336_u64]; x335; 3.5; 1..337";
        assert_eq!(
            numbers(code),
            [
                (1, 335),
                (1, 12345678901234567890),
                (2, 335),
                (2, 336),
                (2, 3),
                (2, 5),
                (2, 1),
                (2, 337)
            ]
        );
    }

    #[test]
    fn a_named_hash_typed_as_a_number_is_told_by_its_line() {
        let root = scratch::dir("typed");
        for (rel, text) in [
            (
                "crates/fake/src/a.rs",
                "// 335\nlet s = \"335\";\nf(335, 336);",
            ),
            ("app/src-tauri/src/b.rs", "f(335)"),
            ("crates/oot-api/src/lib.rs", "f(335)"),
            ("crates/zootr-content/src/heights/table.rs", "f(335)"),
            ("crates/zootr-game/src/known/scene.rs", "f(335)"),
        ] {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let named = |hash| (hash == 335).then(|| "Check::FHFakeChest".to_owned());
        assert_eq!(
            typed(&root, named).unwrap(),
            [
                "crates/fake/src/a.rs:3: 335 is Check::FHFakeChest",
                "app/src-tauri/src/b.rs:1: 335 is Check::FHFakeChest",
            ]
        );
    }
}
