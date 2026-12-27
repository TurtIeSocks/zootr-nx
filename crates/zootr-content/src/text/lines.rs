//! Lines copied to name another item: a vanilla line naming its item,
//! with the name swapped for the dealt item's, as each language spells it.

use std::collections::HashMap;
use std::ops::Range;

use anyhow::{Context, Result};
use ounce_formats::{Msbt, Part, messages, replace_file};
use roead::sarc::Sarc;

use crate::known::ItemName;
use crate::names::{ITEMS, name_label};
use crate::silver_items::spoken_label;
use ounce_romfs::Romfs;

/// New lines for one message file, each a copy of a vanilla line that
/// names an item, naming another instead.
pub struct Lines<'a> {
    /// The message file, as `EventFlowMsg/NAME`.
    pub file: &'a str,
    /// The vanilla line's label, and the item it names.
    pub like: (&'a str, &'a ItemName),
    /// The line copied instead where a language's vanilla line doesn't
    /// hold its item's name as written, or the new item has no name.
    pub fallback: &'a str,
    /// Each new line's label, with the item it names.
    pub new: Vec<(String, &'a ItemName)>,
}

impl Lines<'_> {
    /// Every item its lines name.
    pub(super) fn items(&self) -> impl Iterator<Item = ItemName> {
        (self.new.iter().map(|(_, i)| **i)).chain([*self.like.1])
    }
}

/// The label of the line a sentence names each of `items` by.
pub(super) fn name_labels(
    romfs: &Romfs,
    items: impl IntoIterator<Item = ItemName>,
) -> Result<HashMap<ItemName, String>> {
    let mut out = HashMap::new();
    for item in items {
        let label = match spoken_label(&item) {
            Some(label) => Some(label),
            None => name_label(romfs, &item)?,
        };
        if let Some(label) = label {
            out.insert(item, label);
        }
    }
    Ok(out)
}

/// The archive at `rel` with `lines` added, and the labels that copied the
/// fallback.
pub(super) fn language<'l>(
    data: &[u8],
    rel: &str,
    lines: &'l Lines,
    labels: &HashMap<ItemName, String>,
) -> Result<(Vec<u8>, Vec<&'l str>)> {
    let sarc = Sarc::new(data).with_context(|| format!("reading {rel}"))?;
    let get = |path: &str| {
        sarc.get_data(path)
            .with_context(|| format!("{rel} has no {path}"))
    };
    let pouch = messages(get(ITEMS)?)?;
    // Polish names are empty here.
    let name = |item: &ItemName| {
        let name = labels.get(item).and_then(|l| pouch.get(l));
        name.filter(|n| !n.is_empty())
    };
    let path = format!("{}.msbt", lines.file);
    let mut msbt = Msbt::parse(get(&path)?)?;
    let line = |label: &str| {
        let found = msbt.get(label)?;
        found.with_context(|| format!("{rel} {path} has no {label}"))
    };
    let fallback = line(lines.fallback)?;
    // Which spelling of the vanilla name the line uses, so the new name
    // takes the same one. A line naming it in the plural (the carpet
    // merchant's "Bombchus") loses the plural with it.
    let spelled = |line: &[Part]| {
        let all = spellings(name(lines.like.1)?);
        let at = all.iter().position(|s| names(line, s))?;
        let plural = format!("{}s", all[at]);
        let old = if names(line, &plural) {
            plural
        } else {
            all[at].clone()
        };
        Some((old, at))
    };
    let vanilla = line(lines.like.0)?;
    let spelt = spelled(&vanilla)
        .map(|old| (vanilla.clone(), old))
        .or_else(|| {
            let joined = joined(&vanilla);
            spelled(&joined).map(|old| (joined, old))
        });
    // A line holding no spelling names its one red run instead.
    let red = (spelt.is_none())
        .then(|| red_run(&vanilla, &colour_end(&msbt)))
        .flatten();
    let mut missed = Vec::new();
    for (label, item) in &lines.new {
        let text = match (name(item), &spelt, &red) {
            (Some(new), Some((like, (old, at))), _) => swap(like, old, &respelled(new, *at)),
            (Some(new), None, Some(run)) => renamed(&vanilla, run, new),
            _ => {
                missed.push(label.as_str());
                fallback.clone()
            }
        };
        msbt.set(label, &text)?;
    }
    Ok((replace_file(data, &path, &msbt.to_binary())?, missed))
}

/// `name` as written, then with a lower case first letter, the way most
/// European languages write an item mid-sentence, then all in lower case,
/// the way English writes a plain thing (Anju's "empty bottle"), then
/// that with a capital, as a plain thing starts a line (the bean seller's
/// "Magic beans?").
fn spellings(name: &str) -> [String; 4] {
    let first = |s: &str, case: fn(char) -> String| {
        let mut chars = s.chars();
        (chars.next())
            .map(|c| case(c) + chars.as_str())
            .unwrap_or_default()
    };
    let plain = name.to_lowercase();
    [
        name.to_owned(),
        first(name, |c| c.to_lowercase().collect()),
        plain.clone(),
        first(&plain, |c| c.to_uppercase().collect()),
    ]
}

/// The spelling of a new name in place of an old one's [`spellings`] at
/// `at`: the same, but as written for a plain thing's, as the new item
/// may not be one.
fn respelled(name: &str, at: usize) -> String {
    let [written, lower, ..] = spellings(name);
    match at {
        1 => lower,
        _ => written,
    }
}

/// Whether a text run of `line` holds `name`.
fn names(line: &[Part], name: &str) -> bool {
    line.iter()
        .any(|p| matches!(p, Part::Text(t) if t.contains(name)))
}

/// The tag some lines put between the words of an item's name, as in
/// Link the Goron's "Goron " and "Tunic".
const BETWEEN_WORDS: [u8; 2] = [14, 201];

/// `line` with each `BETWEEN_WORDS` tag between two text runs dropped and
/// the runs joined, so a name broken by one reads whole.
fn joined(line: &[Part]) -> Vec<Part> {
    let text = |p: Option<&Part>| matches!(p, Some(Part::Text(_)));
    let mut out: Vec<Part> = Vec::new();
    for (i, part) in line.iter().enumerate() {
        match part {
            Part::Tag(t)
                if t.starts_with(&BETWEEN_WORDS) && text(out.last()) && text(line.get(i + 1)) => {}
            Part::Text(t) => match out.last_mut() {
                Some(Part::Text(last)) => last.push_str(t),
                _ => out.push(part.clone()),
            },
            tag => out.push(tag.clone()),
        }
    }
    out
}

/// The colour tag ending a run of colour, as `msbt` writes it.
fn colour_end(msbt: &Msbt) -> Vec<u8> {
    let (group, kind) = super::COLOR_TAG;
    match msbt.tag_with(group, kind, &[0xff, 0xff]) {
        Part::Tag(end) => end,
        Part::Text(_) => unreachable!("a tag is a tag"),
    }
}

/// The parts of `line`'s one coloured run holding words, between its
/// colour tag and the next one: none if no run holds words, or several do.
/// The game draws an item's name in red: a colour tag like `end`, the tag
/// ending a run, but with a colour.
fn red_run(line: &[Part], end: &[u8]) -> Option<Range<usize>> {
    let head = &end[..end.len() - 2];
    // Whether a part is a colour tag, and if so whether it starts one.
    let starts = |p: &Part| match p {
        Part::Tag(t) if t.len() == end.len() && t.starts_with(head) => Some(*t != end),
        _ => None,
    };
    let mut runs = Vec::new();
    let mut open = None;
    for (i, part) in line.iter().enumerate() {
        let Some(starts) = starts(part) else { continue };
        if let Some(from) = open.take() {
            runs.push(from..i);
        }
        open = starts.then_some(i + 1);
    }
    runs.extend(open.map(|from| from..line.len()));
    let worded = |run: &Range<usize>| {
        (line[run.clone()].iter()).any(|p| matches!(p, Part::Text(t) if !t.trim().is_empty()))
    };
    let mut worded = runs.into_iter().filter(worded);
    let run = worded.next()?;
    worded.next().is_none().then_some(run)
}

/// `line` with the words of its parts `run` swapped for `name`, the spaces
/// around them and every tag kept.
fn renamed(line: &[Part], run: &Range<usize>, name: &str) -> Vec<Part> {
    let text = |i: &usize| match &line[*i] {
        Part::Text(t) => Some(t.as_str()),
        Part::Tag(_) => None,
    };
    let words: String = run.clone().filter_map(|i| text(&i)).collect();
    let (lead, trail) = (
        words.len() - words.trim_start().len(),
        words.trim_end().len(),
    );
    let named = format!("{}{name}{}", &words[..lead], &words[trail..]);
    let first = run.clone().find(|i| text(i).is_some());
    (0..line.len())
        .filter_map(|i| match &line[i] {
            Part::Text(_) if Some(i) == first => Some(Part::Text(named.clone())),
            Part::Text(_) if run.contains(&i) => None,
            part => Some(part.clone()),
        })
        .collect()
}

/// `line` with `old` swapped for `new` in its text, tags untouched.
fn swap(line: &[Part], old: &str, new: &str) -> Vec<Part> {
    line.iter()
        .map(|p| match p {
            Part::Text(t) => Part::Text(t.replace(old, new)),
            tag => tag.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A narrow colour tag, as English files write it, ending a run.
    const END: [u8; 9] = [0x0e, 0, 0, 3, 0, 2, 0, 0xff, 0xff];

    /// A narrow colour tag starting a run of colour `param`.
    fn colour(param: [u8; 2]) -> Part {
        Part::Tag([&END[..7], &param].concat())
    }

    fn text(t: &str) -> Part {
        Part::Text(t.to_owned())
    }

    #[test]
    fn a_line_with_two_red_runs_names_neither() {
        let (on, end) = (colour([0, 0]), Part::Tag(END.to_vec()));
        let line = [
            text("a "),
            on.clone(),
            text("place"),
            end.clone(),
            text(" and "),
            on,
            text("thing "),
            end,
        ];
        assert_eq!(red_run(&line, &END), None);
    }

    /// A run with no words, here only tags, isn't the red run.
    #[test]
    fn the_one_red_run_holding_words_is_named() {
        let (on, end) = (colour([0, 0]), Part::Tag(END.to_vec()));
        let pause = Part::Tag(vec![0x0e, 3, 0, 0, 0, 0, 0]);
        let line = [
            on.clone(),
            pause.clone(),
            end.clone(),
            text("a "),
            on.clone(),
            text("thing"),
            pause.clone(),
            text("\nhere "),
            end.clone(),
            text("now"),
        ];
        let run = red_run(&line, &END).unwrap();
        assert_eq!(run, 5..8);
        let named = [
            on.clone(),
            pause.clone(),
            end.clone(),
            text("a "),
            on,
            text("Hammer "),
            pause,
            end,
            text("now"),
        ];
        assert_eq!(renamed(&line, &run, "Hammer"), named);
    }
}
