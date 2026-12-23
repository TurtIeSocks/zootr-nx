//! What a move leaves of a moved place's hand files (hand-owned places
//! spec, A5 step 7): the entries it folded into the drawn files go, and
//! the hand rules stay, each kept line as it was.

use std::collections::{BTreeMap, BTreeSet};

use zootr_logic::rules::halves::{Block, blocks};

/// The tables a hand file of each kind loses whole: the room layer's
/// links and switches, and the seeds only derive read.
const GONE: [(&str, &[&str]); 3] = [
    ("links", &["link"]),
    ("flags", &["flag", "bean", "rupee", "level"]),
    (
        "spots",
        &["part", "wall", "floor", "exit", "arrival", "grotto"],
    ),
];

/// The fields a folded `[[check]]` loses: its rule and where it stands.
/// Its name, and why it's impossible or a gap, stay.
const RULE: [&str; 7] = [
    "needs",
    "why",
    "guess",
    "evidence",
    "part",
    "part-at",
    "quest-gate-ok",
];

/// What a move does to one hand file's entries, by their table lines
/// (from 0).
#[derive(Default)]
pub(super) struct Edits {
    /// The `[[check]]` entries folded into a drawn file.
    pub folded: BTreeSet<usize>,
    /// Each `[[part-name]]` the move changes: its new text, or none.
    pub names: BTreeMap<usize, Option<String>>,
}

/// What a move leaves of the `kind` file `text`: `None` when it holds no
/// entry and no key of its room any more.
pub(super) fn strip(kind: &str, text: &str, edits: &Edits) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let gone = (GONE.iter())
        .find(|(k, _)| *k == kind)
        .map_or(&[][..], |(_, t)| *t);
    let mut out: Vec<Option<String>> = lines.iter().map(|l| Some((*l).to_owned())).collect();
    let all = blocks(&lines);
    for (i, b) in all.iter().enumerate() {
        let start = b.lines.start;
        let end = body_end(&lines, &b.lines);
        let name = edits.names.get(&start);
        let cut = gone.contains(&b.table.as_str()) || name.is_some_and(Option::is_none);
        if cut {
            out[note(&lines, &all, i)].fill(None);
            out[start..end].fill(None);
        } else if let Some(Some(new)) = name {
            out[start..end].fill(None);
            out[start] = Some(new.trim_end().to_owned());
        } else if b.table == "check" && edits.folded.contains(&start) {
            let fields = fields(&lines, start + 1..end);
            let rule = |k: &str| RULE.contains(&k);
            let named = (fields.iter()).any(|(k, _)| k != "hash" && !rule(k));
            out[note(&lines, &all, i)].fill(None);
            if !named {
                out[start..end].fill(None);
            }
            for (_, range) in fields.iter().filter(|(k, _)| rule(k)) {
                out[range.clone()].fill(None);
            }
        }
    }
    let kept: Vec<String> = out.into_iter().flatten().collect();
    let entries = kept
        .iter()
        .any(|l| l.starts_with('[') || key_of(l).is_some());
    entries.then(|| tidy(&kept))
}

/// The comment lines just over block `i` of `all`, which the drawn file
/// takes with its entry. Blank lines at either end are left out.
pub(super) fn note(lines: &[&str], all: &[Block], i: usize) -> std::ops::Range<usize> {
    let end = all[i].lines.start;
    let loose = |j: usize| {
        let l = lines[j].trim();
        l.is_empty() || l.starts_with('#')
    };
    let mut start = end;
    while start > 0 && loose(start - 1) {
        start -= 1;
    }
    let blank = |j: usize| lines[j].trim().is_empty();
    let mut stop = end;
    while stop > start && blank(stop - 1) {
        stop -= 1;
    }
    while start < stop && blank(start) {
        start += 1;
    }
    start..stop
}

/// The end of a block's own lines: past its last field, before the
/// blank and comment lines that open the next.
fn body_end(lines: &[&str], block: &std::ops::Range<usize>) -> usize {
    (block.clone())
        .rev()
        .find(|&i| {
            let l = lines[i].trim();
            !l.is_empty() && !l.starts_with('#')
        })
        .map_or(block.start + 1, |i| i + 1)
}

/// The key a field's first line sets: `needs` of `needs = "bombs"`.
fn key_of(line: &str) -> Option<&str> {
    let (key, _) = line.split_once('=')?;
    let key = key.trim_end();
    let named = |c: char| c.is_ascii_alphanumeric() || "-_".contains(c);
    (!key.is_empty() && key.chars().all(named)).then_some(key)
}

/// Each field of `range`, by its key, with its lines: a field runs from
/// its key's line to the next key's, an array's lines in it.
fn fields(lines: &[&str], range: std::ops::Range<usize>) -> Vec<(String, std::ops::Range<usize>)> {
    let mut out: Vec<(String, std::ops::Range<usize>)> = vec![];
    for i in range.clone() {
        if let Some(key) = key_of(lines[i]) {
            if let Some(last) = out.last_mut() {
                last.1.end = i;
            }
            out.push((key.to_owned(), i..range.end));
        }
    }
    out
}

/// `lines` with no run of blank lines past one, and none at the end.
fn tidy(lines: &[String]) -> String {
    let mut out: Vec<&str> = vec![];
    for l in lines {
        let blank = l.trim().is_empty();
        if blank && out.last().is_none_or(|p| p.trim().is_empty()) {
            continue;
        }
        out.push(l);
    }
    while out.last().is_some_and(|l| l.trim().is_empty()) {
        out.pop();
    }
    out.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINKS: &str = r#"# The lobby's ways.

[[exit]]
from = "fake-village"
to = "fake-dungeon"
needs = "always"

# Up the vines.
[[link]]
to = 3
needs = "climb"
via = "climb"
why = "fake vines"
evidence = [
    "fake play",
]
"#;

    /// The room layer's links go with their own lines and the comment
    /// over them, which the drawn file takes, and a hand rule stays as
    /// it was.
    #[test]
    fn a_links_file_keeps_its_hand_rules_alone() {
        let left = strip("links", LINKS, &Edits::default()).unwrap();
        assert_eq!(
            left,
            "# The lobby's ways.\n\n[[exit]]\nfrom = \"fake-village\"\nto = \"fake-dungeon\"\nneeds = \"always\"\n"
        );
        let only_links = &LINKS[LINKS.find("# Up").unwrap()..];
        assert_eq!(strip("links", only_links, &Edits::default()), None);
    }

    /// A folded check keeps its name and loses its rule; one that names
    /// nothing else goes whole.
    #[test]
    fn a_folded_check_keeps_its_name() {
        let text = "[[check]]\nhash = 1\nname = \"Fake Chest\"\nneeds = \"bombs\"\nwhy = \"fake\"\nevidence = [\n    \"fake\",\n]\n\n[[check]]\nhash = 2\nneeds = \"bombs\"\nwhy = \"fake\"\n\n[[check]]\nhash = 3\nneeds = \"hammer\"\nwhy = \"a hand rule\"\n";
        let edits = Edits {
            folded: BTreeSet::from([0, 9]),
            ..Edits::default()
        };
        let left = strip("checks", text, &edits).unwrap();
        assert_eq!(
            left,
            "[[check]]\nhash = 1\nname = \"Fake Chest\"\n\n[[check]]\nhash = 3\nneeds = \"hammer\"\nwhy = \"a hand rule\"\n"
        );
    }

    /// An entry's note is the run of comments right over it, a file's
    /// opening lines too, blank lines at its ends left out.
    #[test]
    fn a_note_is_the_comments_over_an_entry() {
        let lines: Vec<&str> = LINKS.lines().collect();
        let all = blocks(&lines);
        assert_eq!(lines[note(&lines, &all, 0)], ["# The lobby's ways."]);
        assert_eq!(lines[note(&lines, &all, 1)], ["# Up the vines."]);
    }

    /// A part's name moves to the part it joined, or goes with it.
    #[test]
    fn part_names_follow_their_parts() {
        let text = "[[part-name]]\npart = \"c\"\nname = \"Fake Ledge\"\n\n[[part-name]]\npart = \"d\"\nname = \"Fake Pit\"\n";
        let edits = Edits {
            names: BTreeMap::from([
                (
                    0,
                    Some("[[part-name]]\npart = \"b\"\nname = \"Fake Ledge\"".into()),
                ),
                (4, None),
            ]),
            ..Edits::default()
        };
        assert_eq!(
            strip("spots", text, &edits).unwrap(),
            "[[part-name]]\npart = \"b\"\nname = \"Fake Ledge\"\n"
        );
    }
}
