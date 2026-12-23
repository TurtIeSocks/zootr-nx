//! A moved room's drawn files, written from its entries as logic loads
//! them (hand-owned places spec, A5 steps 2 and 7). A drawn file is its
//! leaf's baseline, so it names parts by key and pins none.

use std::collections::BTreeMap;
use std::fmt::Write;

use zootr_logic::rules::rooms::tree::{self, DRAWN};
use zootr_logic::rules::rooms::{Check, Entry, Key, Link, MAIN, Room};
use zootr_logic::rules::{Origin, quote};

/// A file's first lines.
fn header(kind: &str) -> String {
    format!(
        "# Moved from derive by `zootr logic move` (hand-owned places spec).\n\
         # Edit it here; {kind}.toml overrides it.\n"
    )
}

/// One table's fields, each a key and its value as TOML writes it.
type Fields = Vec<(&'static str, String)>;

/// The files of one room, by kind.
#[derive(Default)]
pub(super) struct Files {
    kinds: BTreeMap<&'static str, String>,
}

impl Files {
    /// `room`'s files, the spots file opening with `top`, the keys at the
    /// top of its derived one. Every room has a spots file, empty or not.
    pub fn new(top: &str) -> Self {
        let mut out = Self::default();
        out.kinds.insert("spots", header("spots") + top);
        out
    }

    /// Adds a `table` entry, under the comment lines its hand entry had.
    pub fn add(&mut self, table: &str, note: Option<String>, fields: Fields) {
        let kind = tree::kind_of(table).expect("a move writes room tables alone");
        let out = self.kinds.entry(kind).or_insert_with(|| header(kind));
        out.push('\n');
        for line in note.iter().flat_map(|n| n.lines()) {
            writeln!(out, "{line}").unwrap();
        }
        writeln!(out, "[[{table}]]").unwrap();
        for (k, v) in fields {
            writeln!(out, "{k} = {v}").unwrap();
        }
    }

    /// Each file under `leaf`, by its path.
    pub fn paths(self, leaf: &str) -> Vec<(String, String)> {
        (self.kinds.into_iter())
            .map(|(kind, text)| (format!("{leaf}/{kind}{DRAWN}"), text))
            .collect()
    }
}

/// Whether `e` came from derive, so is written a guess.
pub(super) fn derived<E: Entry>(e: &E) -> bool {
    tree::is_baseline(&e.origin().path)
}

/// `part` as a field, none for the room's own.
fn part(part: Option<Key>) -> Fields {
    (part
        .filter(|&k| k != MAIN)
        .map(|k| ("part", quote(&k.to_string()))))
    .into_iter()
    .collect()
}

/// A guess and the evidence, as fields.
fn proof(guess: bool, evidence: &[String]) -> Fields {
    let mut out: Fields = vec![];
    if guess {
        out.push(("guess", "true".into()));
    }
    if !evidence.is_empty() {
        let each: Vec<String> = evidence
            .iter()
            .map(|e| format!("    {},", quote(e)))
            .collect();
        out.push(("evidence", format!("[\n{}\n]", each.join("\n"))));
    }
    out
}

/// A `[[link]]`, from its room `room`.
pub(super) fn link(room: u32, l: &Link) -> Fields {
    let to = match (l.to == room, l.to_part) {
        (_, MAIN) if l.to != room => l.to.to_string(),
        (true, k) => quote(&k.to_string()),
        (false, k) => quote(&format!("{}{k}", l.to)),
    };
    let mut out: Fields = (l.from != MAIN)
        .then(|| ("from", quote(&l.from.to_string())))
        .into_iter()
        .collect();
    out.extend([
        ("to", to),
        ("needs", quote(&l.needs)),
        ("via", quote(l.via.word())),
        ("why", quote(&l.why)),
    ]);
    if l.off {
        out.push(("off", "true".into()));
    }
    out.extend(proof(l.guess || derived(l), &l.evidence));
    out
}

/// A `[[check]]`: its own rule when `own`, else none (its kind's).
pub(super) fn check(c: &Check, own: Option<(&str, &str)>) -> Fields {
    let mut out: Fields = vec![("hash", c.hash.to_string())];
    if let Some((needs, why)) = own {
        out.extend([("needs", quote(needs)), ("why", quote(why))]);
    }
    if let Some(ok) = &c.quest_gate_ok {
        out.push(("quest-gate-ok", quote(ok)));
    }
    out.extend(part(c.part));
    out.extend(proof(c.guess || derived(c), &c.evidence));
    out
}

/// Every entry of `room` but its links and checks, with `at` re-pointing
/// each part (`None` for one dropped, which takes its entries nowhere:
/// the move drops only parts that hold none).
pub(super) fn rest(
    room: &Room,
    files: &mut Files,
    at: impl Fn(Key) -> Option<Key>,
    note: impl Fn(&Origin) -> Option<String>,
) {
    let f = &room.file;
    let moved = |p: Option<Key>| at(p.unwrap_or(MAIN));
    for p in f.part.iter().filter(|p| at(p.key) == Some(p.key)) {
        let p = super::played::part(p, room);
        let mut fields: Fields = vec![
            ("key", quote(&p.key.to_string())),
            ("at", quote(&p.at.to_string())),
            ("why", quote(&p.why)),
        ];
        fields.extend(p.region.as_deref().map(|r| ("region", quote(r))));
        if !p.outline.is_empty() {
            let corners: Vec<String> = p
                .outline
                .iter()
                .map(|[x, z]| format!("[{x}, {z}]"))
                .collect();
            fields.push(("outline", format!("[{}]", corners.join(", "))));
        }
        fields.extend(p.floor.as_deref().map(|l| ("floor", quote(l))));
        fields.extend(proof(false, &p.evidence));
        files.add("part", note(&p.origin), fields);
    }
    for (table, spots) in [("arrival", &f.arrival), ("exit", &f.exit)] {
        for s in spots {
            let mut fields: Fields = vec![
                ("hash", format!("0x{:08x}", s.hash)),
                ("name", quote(&s.name)),
            ];
            fields.extend(part(moved(s.part)));
            fields.extend(proof(false, &s.evidence));
            files.add(table, note(&s.origin), fields);
        }
    }
    for g in &f.grotto {
        let mut parts: Vec<Key> = vec![];
        for k in g.parts.iter().filter_map(|&k| at(k)) {
            if !parts.contains(&k) {
                parts.push(k);
            }
        }
        let list = |each: Vec<String>| format!("[{}]", each.join(", "));
        let mut fields: Fields = vec![
            ("mouth", quote(&g.mouth.to_string())),
            (
                "parts",
                list(parts.iter().map(|k| quote(&k.to_string())).collect()),
            ),
        ];
        if !g.checks.is_empty() {
            fields.push((
                "checks",
                list(g.checks.iter().map(u64::to_string).collect()),
            ));
        }
        if !g.stones.is_empty() {
            fields.push((
                "stones",
                list(g.stones.iter().map(u64::to_string).collect()),
            ));
        }
        files.add("grotto", note(&g.origin), fields);
    }
    for fl in &f.flag {
        let mut fields: Fields = vec![
            ("hash", format!("0x{:08x}", fl.hash)),
            ("name", quote(&fl.name)),
            ("needs", quote(&fl.needs)),
            ("why", quote(&fl.why)),
        ];
        fields.extend(part(moved(fl.part)));
        if !fl.defeats.is_empty() {
            let each: Vec<String> = fl.defeats.iter().map(u64::to_string).collect();
            fields.push(("defeats", format!("[{}]", each.join(", "))));
        }
        fields.extend(proof(fl.guess || derived(fl), &fl.evidence));
        files.add("flag", note(&fl.origin), fields);
    }
    for b in &f.bean {
        let mut fields: Fields = vec![
            ("soil", b.soil.to_string()),
            ("needs", quote(&b.needs)),
            ("why", quote(&b.why)),
        ];
        fields.extend(b.name.as_deref().map(|n| ("name", quote(n))));
        fields.extend(part(moved(b.part)));
        fields.extend(proof(b.guess || derived(b), &b.evidence));
        files.add("bean", note(&b.origin), fields);
    }
    for r in &f.rupee {
        let mut fields: Fields = vec![
            ("rupee", r.rupee.to_string()),
            ("puzzle", quote(&r.puzzle)),
            ("needs", quote(&r.needs)),
            ("why", quote(&r.why)),
        ];
        fields.extend(part(moved(r.part)));
        fields.extend(proof(r.guess || derived(r), &r.evidence));
        files.add("rupee", note(&r.origin), fields);
    }
    for l in &f.level {
        let mut fields: Fields = vec![
            ("level", quote(&l.level)),
            ("marker", l.marker.to_string()),
            ("needs", quote(&l.needs)),
            ("why", quote(&l.why)),
        ];
        fields.extend(part(moved(l.part)));
        fields.extend(proof(false, &l.evidence));
        files.add("level", note(&l.origin), fields);
    }
}
