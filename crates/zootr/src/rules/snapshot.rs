//! The logic snapshot: everything the rule, room, name, key and silver
//! rupee files load, cut into sections, one digest each. The committed
//! `snapshot.tsv` holds the digests, so a change that moves files around
//! and means no logic change keeps it the same (logic layout spec).
//!
//! A logic change changes it on purpose. Rewrite it with
//! `ZOOTR_LOGIC_SNAPSHOT=update cargo test -p zootr --lib -- rules::snapshot`.
//! To see what changed, write the full text on both sides with
//! `ZOOTR_LOGIC_SNAPSHOT=/some/file.txt` and diff the two.
//!
//! Like every test that loads the logic, it needs the game's names, so
//! it runs where the dump is: locally, and in the tests after a merge.

use std::collections::BTreeMap;
use std::fmt::Debug;

use sha2::{Digest, Sha256};

use super::Book;
use super::rooms::Room;

/// The committed digests, beside this file.
const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/rules/snapshot.tsv");
/// The variable that rewrites the digests (`update`) or writes the full
/// text to a path.
const ENV: &str = "ZOOTR_LOGIC_SNAPSHOT";

/// Each section's text, by its name.
type Sections = BTreeMap<String, String>;

fn put(out: &mut Sections, name: String, text: String) {
    let mut key = name.clone();
    let mut n = 1;
    while out.contains_key(&key) {
        n += 1;
        key = format!("{name} #{n}");
    }
    out.insert(key, text);
}

/// Each entry's text on its own line, sorted: the order files list
/// entries in means nothing to logic.
fn sorted<T: Debug>(entries: &[T]) -> String {
    let mut lines: Vec<String> = entries.iter().map(|e| format!("{e:?}")).collect();
    lines.sort();
    lines.join("\n")
}

/// One room or area map: what derive and the hand overrides leave of it,
/// table by table. Its folder is left out: that's where it's kept, not
/// what it says.
fn room(r: &Room) -> String {
    let f = &r.file;
    let s = &r.spots;
    let tables = [
        ("link", sorted(&f.link)),
        ("check", sorted(&f.check)),
        ("flag", sorted(&f.flag)),
        ("knowledge", sorted(&f.knowledge)),
        ("exit", sorted(&f.exit)),
        ("arrival", sorted(&f.arrival)),
        ("spot link", sorted(&f.spot_link)),
        ("floor", sorted(&f.floor)),
        ("part", sorted(&f.part)),
        ("wall", sorted(&f.wall)),
        ("bean", sorted(&f.bean)),
        ("pushable", sorted(&f.pushable)),
        ("spots link", sorted(&s.link)),
        ("spots flag", sorted(&s.flag)),
        ("spots floor", sorted(&s.floor)),
        ("spots part", sorted(&s.part)),
        ("spots wall", sorted(&s.wall)),
    ];
    let mut out = format!("name {:?} hot {} live {}", f.name, f.hot, r.live);
    for (table, text) in tables {
        out += &format!("\n[{table}]\n{text}");
    }
    out
}

/// Every section of the logic as loaded.
fn sections(book: &Book) -> Sections {
    let mut out = Sections::new();
    for (word, expr) in &book.abilities {
        put(&mut out, format!("ability {word}"), format!("{expr:?}"));
    }
    // A check's name is the `names` section's alone.
    for (hash, c) in &book.checks {
        let text = format!(
            "needs {:?}\nplace {:?}\nregion {:?}\noptional {}\nroom {}\nquest-gate-ok {:?}",
            c.needs, c.place, c.region, c.optional, c.room, c.quest_gate_ok
        );
        put(&mut out, format!("check {hash}"), text);
    }
    for k in &book.kinds {
        put(&mut out, format!("kind #{:08x}", k.hash), format!("{k:?}"));
    }
    for (hash, expr) in &book.keepers {
        put(&mut out, format!("keeper #{hash:08x}"), format!("{expr:?}"));
    }
    put(&mut out, "toggles".into(), format!("{:?}", book.toggles));
    put(&mut out, "exits".into(), sorted(&book.exits));
    put(&mut out, "alternatives".into(), sorted(&book.alternatives));
    put(&mut out, "insides".into(), sorted(&book.insides));
    put(&mut out, "sources".into(), sorted(&book.sources));
    put(&mut out, "regions".into(), sorted(&book.regions));
    put(&mut out, "rides".into(), sorted(&book.rides));
    for r in &book.rooms {
        // Named by its node in kebab case: the same wherever its file is kept.
        let node = super::rooms::folder(&r.node);
        put(&mut out, format!("room {node} {:02}", r.file.room), room(r));
    }
    let names = crate::check_names::all();
    put(&mut out, "names".into(), format!("{names:?}"));
    put(&mut out, "keys".into(), crate::key_rooms::snapshot());
    // In file order: the order numbers the puzzles.
    let silver = &*crate::silver::PUZZLES;
    put(&mut out, "silver rupees".into(), format!("{silver:?}"));
    let (impossible, gaps) = crate::impossible::snapshot();
    put(&mut out, "impossible".into(), impossible);
    put(&mut out, "gaps".into(), gaps);
    out
}

/// One line a section: its name, a tab, the first 16 hex digits of its
/// text's SHA-256.
fn digests(sections: &Sections) -> String {
    let mut out = String::new();
    for (name, text) in sections {
        let hash = Sha256::digest(text.as_bytes());
        let hex: String = hash[..8].iter().map(|b| format!("{b:02x}")).collect();
        out += &format!("{name}\t{hex}\n");
    }
    out
}

/// The full text, every section under its name.
fn full(sections: &Sections) -> String {
    let mut out = String::new();
    for (name, text) in sections {
        out += &format!("== {name}\n{text}\n");
    }
    out
}

/// What differs between two digest files, a line each.
fn changes(want: &str, got: &str) -> Vec<String> {
    let parse = |s: &str| -> BTreeMap<String, String> {
        (s.lines())
            .filter_map(|l| l.split_once('\t'))
            .map(|(n, d)| (n.to_owned(), d.to_owned()))
            .collect()
    };
    let (want, got) = (parse(want), parse(got));
    let mut out = Vec::new();
    for (name, digest) in &got {
        match want.get(name) {
            None => out.push(format!("added: {name}")),
            Some(d) if d != digest => out.push(format!("changed: {name}")),
            Some(_) => {}
        }
    }
    for name in want.keys().filter(|n| !got.contains_key(*n)) {
        out.push(format!("removed: {name}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_logic_matches_its_snapshot() {
        // The logic loads only with the game's names: here, and after a merge.
        needs_names!();
        let sections = sections(&Book::load().expect("the logic loads"));
        let got = digests(&sections);
        match std::env::var(ENV).as_deref() {
            Ok("update") => std::fs::write(FILE, &got).expect("snapshot.tsv written"),
            Ok(path) if !path.is_empty() => {
                std::fs::write(path, full(&sections)).expect("the full snapshot written")
            }
            _ => {}
        }
        let want = std::fs::read_to_string(FILE).unwrap_or_default();
        let changes = changes(&want, &got);
        assert!(
            changes.is_empty(),
            "the logic differs from rules/snapshot.tsv in {} sections:\n{}\n\n\
             A change that means to change logic rewrites it: \
             {ENV}=update cargo test -p zootr --lib -- rules::snapshot\n\
             To see what changed, run with {ENV}=/some/file.txt on both sides and diff them.",
            changes.len(),
            changes
                .iter()
                .take(40)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n"),
        );
    }

    #[test]
    fn a_change_names_its_section() {
        let want = "check 1\taa\ncheck 2\tbb\n";
        let got = "check 1\taa\ncheck 2\tcc\ncheck 3\tdd\n";
        assert_eq!(changes(want, got), ["changed: check 2", "added: check 3"]);
        assert_eq!(changes(got, want), ["changed: check 2", "removed: check 3"]);
    }

    #[test]
    fn entry_order_means_nothing() {
        assert_eq!(sorted(&["b", "a"]), sorted(&["a", "b"]));
    }

    #[test]
    fn a_section_named_twice_keeps_both() {
        let mut out = Sections::new();
        put(&mut out, "kind #1".into(), "a".into());
        put(&mut out, "kind #1".into(), "b".into());
        assert_eq!(out.len(), 2);
    }
}
