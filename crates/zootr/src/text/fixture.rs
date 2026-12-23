//! What the text tests, here and above, read a message by.

use ounce_formats::{Msbt, Part};
use ounce_romfs::Romfs;
use roead::sarc::Sarc;

use super::lines::{language, name_labels};
use super::{Copies, Lines, archives, copied};

/// A message's text runs joined, and its tags.
pub fn split(parts: &[Part]) -> (String, Vec<&Part>) {
    let text = parts.iter().filter_map(|p| match p {
        Part::Text(t) => Some(t.as_str()),
        Part::Tag(_) => None,
    });
    let tags = parts.iter().filter(|p| matches!(p, Part::Tag(_)));
    (text.collect(), tags.collect())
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
    let mut data = romfs.read(rel).unwrap();
    for c in copies {
        data = copied(&data, rel, c).unwrap();
    }
    for l in lines {
        let items = l.new.iter().map(|(_, i)| *i).chain([l.like.1]);
        let labels = name_labels(romfs, items).unwrap();
        data = language(&data, rel, l, &labels).unwrap().0;
    }
    let sarc = Sarc::new(&data).unwrap();
    let msbt = Msbt::parse(sarc.get_data(&format!("{file}.msbt")).unwrap()).unwrap();
    move |label: &str| split(&msbt.get(label).unwrap().unwrap()).0
}

/// Each language and label where `lines` finds no name for an item, and
/// says its fallback.
pub fn fell_back(romfs: &Romfs, lines: &Lines) -> Vec<String> {
    let items = lines.new.iter().map(|(_, i)| *i).chain([lines.like.1]);
    let labels = name_labels(romfs, items).unwrap();
    let mut out = Vec::new();
    for rel in archives(romfs).unwrap() {
        let data = romfs.read(&rel).unwrap();
        let (_, missed) = language(&data, &rel, lines, &labels).unwrap();
        let lang = rel.trim_start_matches("Mals/").split('.').next().unwrap();
        out.extend(missed.iter().map(|m| format!("{lang} {m}")));
    }
    out
}
