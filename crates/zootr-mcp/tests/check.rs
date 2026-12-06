//! `zootr-mcp check` as a lead runs it: what it prints and its exit code.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The dev dump, from the repository's root, when there is one.
fn dump() -> Option<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dump/oot.nup");
    path.exists().then_some(path)
}

/// `zootr-mcp check` of the start `text`, with a config of its own that
/// names only `dump`, in a folder gone after.
fn check(dump: &Path, name: &str, text: &str) -> Output {
    let dir = std::env::temp_dir().join(format!("zootr-mcp-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let config = serde_json::json!({ "game": dump });
    std::fs::write(dir.join("config.json"), config.to_string()).unwrap();
    std::fs::write(dir.join(format!("{name}.toml")), text).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_zootr-mcp"))
        .args(["check", name, "--starts"])
        .arg(&dir)
        .env("ZOOTR_CONFIG", dir.join("config.json"))
        .output()
        .unwrap();
    std::fs::remove_dir_all(&dir).ok();
    out
}

const QUESTION: &str = r#"
[[question]]
ask = "Does the fake check pass?"
minutes = 5
"#;

#[test]
fn a_bad_start_exits_non_zero_with_its_refusals() {
    let Some(dump) = dump() else {
        return;
    };
    let text = format!(
        "note = \"a fake bad start\"\n[setup]\ngive = [\"Item_FakeHammer\"]\nhour = 24\n{QUESTION}"
    );
    let out = check(&dump, "fake-bad", &text);
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "{said}");
    assert!(said.contains("Item_FakeHammer"), "{said}");
    assert!(said.contains("0 to 23"), "{said}");
}

#[test]
fn a_good_start_exits_zero_and_prints_itself() {
    let Some(dump) = dump() else {
        return;
    };
    let out = check(
        &dump,
        "fake-good",
        &format!("note = \"a fake good start\"\n{QUESTION}"),
    );
    let printed = String::from_utf8_lossy(&out.stdout);
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{said}");
    assert!(
        printed.contains("fake-good: a fake good start"),
        "{printed}"
    );
    assert!(printed.contains("builds: "), "{printed}");
    assert_eq!(printed.lines().next(), Some("build: main"), "{printed}");
}

#[test]
fn a_start_for_another_build_exits_non_zero_with_its_line() {
    let Some(dump) = dump() else {
        return;
    };
    let text = format!(
        "build = \"fake-other\"\nnote = \"a fake start\"\n[setup]\ngive = [\"Item_FakeHammer\"]\n{QUESTION}"
    );
    let out = check(&dump, "fake-away", &text);
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "{said}");
    let line = "start fake-away is for build fake-other and this server is main's: \
        the lead runs `zootr-mcp check fake-away`, then dispatches again";
    assert!(said.contains(line), "{said}");
    assert!(!said.contains("Item_FakeHammer"), "{said}");
}
