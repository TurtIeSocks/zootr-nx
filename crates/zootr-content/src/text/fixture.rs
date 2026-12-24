//! What the text tests, here and above, read a message by.

use ounce_formats::{Msbt, Part};
use ounce_romfs::Romfs;
use roead::sarc::Sarc;

use super::lines::{language, name_labels};
use super::{Copies, Lines, archives, copied, language_of};

/// A message's text runs joined, and its tags.
pub fn split(parts: &[Part]) -> (String, Vec<&Part>) {
    let text = parts.iter().filter_map(|p| match p {
        Part::Text(t) => Some(t.as_str()),
        Part::Tag(_) => None,
    });
    let tags = parts.iter().filter(|p| matches!(p, Part::Tag(_)));
    (text.collect(), tags.collect())
}

/// `file` in the message archive `rel`, as a seed writes `copies`, then
/// `lines`.
fn written(romfs: &Romfs, rel: &str, copies: &[Copies], lines: &[Lines], file: &str) -> Msbt {
    let mut data = romfs.read(rel).unwrap();
    for c in copies {
        data = copied(&data, rel, c).unwrap();
    }
    for l in lines {
        let labels = name_labels(romfs, l.items()).unwrap();
        data = language(&data, rel, l, &labels).unwrap().0;
    }
    let sarc = Sarc::new(&data).unwrap();
    Msbt::parse(sarc.get_data(&format!("{file}.msbt")).unwrap()).unwrap()
}

/// The words of each line of `file` in English, as a seed writes
/// `copies`, then `lines`.
pub fn in_english(
    romfs: &Romfs,
    copies: &[Copies],
    lines: &[Lines],
    file: &str,
) -> impl Fn(&str) -> String {
    let rels = archives(romfs).unwrap();
    let rel = rels.iter().find(|r| r.contains("USen")).unwrap();
    let msbt = written(romfs, rel, copies, lines, file);
    move |label: &str| split(&msbt.get(label).unwrap().unwrap()).0
}

/// `lines`' own file in each language, by its archive's path, as a seed
/// writes them.
pub fn in_each_language(romfs: &Romfs, lines: &Lines) -> Vec<(String, Msbt)> {
    let rels = archives(romfs).unwrap().into_iter();
    let one = std::slice::from_ref(lines);
    rels.map(|rel| {
        let msbt = written(romfs, &rel, &[], one, lines.file);
        (rel, msbt)
    })
    .collect()
}

/// Each language and label where `lines` finds no name for an item, and
/// says its fallback.
pub fn fell_back(romfs: &Romfs, lines: &Lines) -> Vec<String> {
    let labels = name_labels(romfs, lines.items()).unwrap();
    let mut out = Vec::new();
    for rel in archives(romfs).unwrap() {
        let data = romfs.read(&rel).unwrap();
        let (_, missed) = language(&data, &rel, lines, &labels).unwrap();
        let lang = language_of(&rel);
        out.extend(missed.iter().map(|m| format!("{lang} {m}")));
    }
    out
}
