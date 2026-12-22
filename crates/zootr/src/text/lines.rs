//! Lines copied to name another item: a vanilla line naming its item,
//! with the name swapped for the dealt item's, as each language spells it.

use std::collections::HashMap;
use std::ops::Range;

use anyhow::{Context, Result};
use ounce_formats::{Msbt, Part, messages, replace_file};
use roead::sarc::Sarc;

use crate::names::{ITEMS, name_label};
use ounce_formats::Romfs;

/// New lines for one message file, each a copy of a vanilla line that
/// names an item, naming another instead.
pub struct Lines<'a> {
    /// The message file, as `EventFlowMsg/NAME`.
    pub file: &'a str,
    /// The vanilla line's label, and the item it names.
    pub like: (&'a str, &'a str),
    /// The line copied instead where a language's vanilla line doesn't
    /// hold its item's name as written, or the new item has no name.
    pub fallback: &'a str,
    /// Each new line's label, with the item it names.
    pub new: Vec<(String, &'a str)>,
}

/// The label naming each of `items`.
pub(super) fn name_labels<'a>(
    romfs: &Romfs,
    items: impl IntoIterator<Item = &'a str>,
) -> Result<HashMap<&'a str, String>> {
    let mut out = HashMap::new();
    for item in items {
        if let Some(label) = name_label(romfs, item)? {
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
    labels: &HashMap<&str, String>,
) -> Result<(Vec<u8>, Vec<&'l str>)> {
    let sarc = Sarc::new(data).with_context(|| format!("reading {rel}"))?;
    let get = |path: &str| {
        sarc.get_data(path)
            .with_context(|| format!("{rel} has no {path}"))
    };
    let pouch = messages(get(ITEMS)?)?;
    // Polish names are empty here.
    let name = |item: &str| {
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
    use ounce_formats::frame_dict_id;

    use super::super::tests::split;
    use super::super::{Copies, archives, copied};
    use super::*;
    use crate::checks::Drop;
    use crate::game::dev_dump;
    use crate::known::{Name, actor, field, flag, item, scene};
    use crate::scrubs::{self, SCRUBS};
    use crate::settings::{NewGame, Setting};

    fn hammer_at_kokiri() -> HashMap<u64, Drop> {
        HashMap::from([(SCRUBS[0].hash(), Drop::from(item::HAMMER.to_string()))])
    }

    /// A mod dealing `drops` with scrubs on, in a folder of its own.
    fn scrub_mod(romfs: &Romfs, drops: &HashMap<u64, Drop>, tag: &str) -> scratch::Scratch {
        let dir = scratch::dir(&format!("zootr-text-{tag}"));
        let new_game = NewGame {
            scrubs: crate::settings::Scrubs::All,
            ..Default::default()
        };
        let run = crate::progress::Run::silent();
        crate::generate::write_mod(romfs, &dir, drops, &new_game, &[], &[], &[], &run).unwrap();
        dir
    }

    /// In every language of the mod in `dir`, `lines`' line naming the
    /// hammer keeps its vanilla line's tags, or is its fallback. In English
    /// it reads as the vanilla line with the Piece of Heart swapped out.
    fn hammer_named(romfs: &Romfs, dir: &std::path::Path, lines: &Lines) {
        let (label, _) = lines.new.iter().find(|(_, i)| *i == item::HAMMER).unwrap();
        let rels = archives(romfs).unwrap();
        assert_eq!(rels.len(), 16);
        for rel in &rels {
            let raw = std::fs::read(dir.join("romfs").join(rel)).unwrap();
            let vanilla = std::fs::read(romfs.root().join(rel)).unwrap();
            assert_eq!(frame_dict_id(&raw), frame_dict_id(&vanilla), "{rel}");
            let data = romfs.dicts().decompress(rel, &raw).unwrap();
            let sarc = Sarc::new(&data).unwrap();
            let path = format!("{}.msbt", lines.file);
            let msbt = Msbt::parse(sarc.get_data(&path).unwrap()).unwrap();
            let line = |label: &str| msbt.get(label).unwrap().unwrap();
            let (new, like) = (line(label), line(lines.like.0));
            let ((new_text, new_tags), (old_text, old_tags)) = (split(&new), split(&like));
            assert!(new == line(lines.fallback) || new_tags == old_tags, "{rel}");
            if rel.contains("USen") {
                assert!(old_text.contains("Piece of Heart"));
                assert_eq!(
                    new_text,
                    old_text.replace("Piece of Heart", "Megaton Hammer")
                );
                assert!(!new_tags.is_empty());
                assert_eq!(new_tags, old_tags);
            }
        }
    }

    #[test]
    fn a_hammer_at_kokiris_scrub_is_named_in_every_language() {
        let Some(romfs) = dev_dump() else { return };
        let drops = hammer_at_kokiri();
        let dir = scrub_mod(&romfs, &drops, "kokiri");
        let lines = scrubs::lines(&drops, crate::settings::Scrubs::All, Default::default());
        hammer_named(&romfs, &dir, &lines);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_riddle_scrub_says_a_fairy_bought_what_it_was_dealt() {
        let Some(romfs) = dev_dump() else { return };
        let riddle =
            (SCRUBS.iter()).find(|s| s.area == flag::HYRULE_FIELD && s.name == "heart piece");
        let drops = HashMap::from([(riddle.unwrap().hash(), Drop::from(item::HAMMER.to_string()))]);
        let dir = scrub_mod(&romfs, &drops, "riddle");
        let lines = scrubs::sold_out(&drops, crate::settings::Scrubs::All);
        assert_eq!(lines.len(), 3);
        for l in &lines {
            hammer_named(&romfs, &dir, l);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_scrub_and_link_the_goron_both_name_what_they_give() {
        let Some(romfs) = dev_dump() else { return };
        let dir = scratch::dir("zootr-text-two");
        let mut drops = hammer_at_kokiri();
        let goron = crate::gifts::GIFTS
            .iter()
            .find(|g| g.giver == "Link the Goron");
        drops.insert(goron.unwrap().hash(), Drop::from(item::HAMMER.to_string()));
        let new_game = NewGame {
            scrubs: crate::settings::Scrubs::All,
            ..Default::default()
        };
        crate::generate::write_mod(
            &romfs,
            &dir,
            &drops,
            &new_game,
            &[],
            &[],
            &[],
            &crate::progress::Run::silent(),
        )
        .unwrap();
        let mut lines = crate::gifts::lines(&drops, Default::default());
        lines.push(scrubs::lines(
            &drops,
            crate::settings::Scrubs::All,
            Default::default(),
        ));
        assert_eq!(lines.len(), 2);
        let rel = archives(&romfs)
            .unwrap()
            .into_iter()
            .find(|r| r.contains("USen"));
        let rel = rel.unwrap();
        let data = crate::game::read_built(&romfs, &dir, &rel);
        let sarc = Sarc::new(&data).unwrap();
        for l in &lines {
            let msbt = Msbt::parse(sarc.get_data(&format!("{}.msbt", l.file)).unwrap()).unwrap();
            let line = |label: &str| split(&msbt.get(label).unwrap().unwrap()).0;
            let (new, old) = (line(&l.new[0].0), line(l.like.0));
            assert_ne!(new, old, "{}", l.file);
            assert!(new.contains("Megaton Hammer"), "{}: {new}", l.file);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_line_naming_bombchus_in_the_plural_names_the_dealt_item() {
        let Some(romfs) = dev_dump() else { return };
        let dir = scratch::dir("zootr-text-chus");
        let carpet = crate::gifts::GIFTS
            .iter()
            .find(|g| g.giver == "Carpet merchant");
        let drops = HashMap::from([(carpet.unwrap().hash(), Drop::from(item::HAMMER.to_string()))]);
        let new_game = NewGame {
            on: [Setting::Merchants.word().into()].into(),
            ..Default::default()
        };
        crate::generate::write_mod(
            &romfs,
            &dir,
            &drops,
            &new_game,
            &[],
            &[],
            &[],
            &crate::progress::Run::silent(),
        )
        .unwrap();
        let lines = crate::gifts::lines(&drops, Default::default());
        let [l] = &lines[..] else {
            panic!("{} lines", lines.len())
        };
        let rel = archives(&romfs)
            .unwrap()
            .into_iter()
            .find(|r| r.contains("USen"));
        let rel = rel.unwrap();
        let data = crate::game::read_built(&romfs, &dir, &rel);
        let sarc = Sarc::new(&data).unwrap();
        let msbt = Msbt::parse(sarc.get_data(&format!("{}.msbt", l.file)).unwrap()).unwrap();
        let line = |label: &str| split(&msbt.get(label).unwrap().unwrap()).0;
        let (new, old) = (line(&l.new[0].0), line(l.like.0));
        assert!(old.contains("Bombchus"), "{old}");
        assert_eq!(new, old.replace("Bombchus", "Megaton Hammer"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Dealt the hammer, the bean seller's offer, his choice and his thanks
    /// name it in place of his beans, whichever way they spell them.
    #[test]
    fn the_bean_sellers_lines_name_the_dealt_item_in_place() {
        let Some(romfs) = dev_dump() else { return };
        let dir = scratch::dir("zootr-text-beans");
        let seller = crate::gifts::GIFTS
            .iter()
            .find(|g| g.giver == "Bean seller");
        let drops = HashMap::from([(seller.unwrap().hash(), Drop::from(item::HAMMER.to_string()))]);
        let new_game = NewGame {
            on: [crate::settings::BEANS_SHUFFLED.into()].into(),
            ..Default::default()
        };
        crate::generate::write_mod(
            &romfs,
            &dir,
            &drops,
            &new_game,
            &[],
            &[],
            &[],
            &crate::progress::Run::silent(),
        )
        .unwrap();
        let lines = crate::gifts::lines(&drops, Default::default());
        assert_eq!(lines.len(), 3);
        let rel = archives(&romfs)
            .unwrap()
            .into_iter()
            .find(|r| r.contains("USen"))
            .unwrap();
        let msbt = |data: &[u8], file: &str| {
            let sarc = Sarc::new(data).unwrap();
            Msbt::parse(sarc.get_data(&format!("{file}.msbt")).unwrap()).unwrap()
        };
        let (built, vanilla) = (
            crate::game::read_built(&romfs, &dir, &rel),
            romfs.read(&rel).unwrap(),
        );
        for l in &lines {
            assert_eq!(l.new, [(l.like.0.to_owned(), item::HAMMER.get())]);
            let line = |data: &[u8], label: &str| {
                split(&msbt(data, l.file).get(label).unwrap().unwrap()).0
            };
            let (new, old) = (line(&built, l.like.0), line(&vanilla, l.like.0));
            assert!(old.to_lowercase().contains("magic beans"), "{old}");
            let named = (old.replace("magic beans", "Megaton Hammer"))
                .replace("Magic beans", "Megaton Hammer");
            assert_eq!(new, named);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn dampe_names_his_chest_s_item_in_english() {
        let Some(romfs) = dev_dump() else { return };
        let chest = crate::dampe::HOOKSHOT_CHEST;
        let drops = HashMap::from([(chest.hash(), Drop::from(item::HAMMER.to_string()))]);
        let lines = crate::gifts::lines(&drops, Default::default());
        let line = in_english(&romfs, &[], &lines, lines[0].file);
        assert_eq!(lines.len(), 3);
        for l in &lines {
            let (new, old) = (line(&l.new[0].0), line(l.like.0));
            assert_eq!(
                new,
                old.replace("Hookshot", "Megaton Hammer"),
                "{}",
                l.like.0
            );
            assert_ne!(new, old);
        }
        let ten = format!("{}_{}", field::TALK_10, item::HAMMER);
        assert!(
            line(&ten).contains("The Megaton Hammer's in that"),
            "{}",
            line(&ten)
        );
    }

    /// The words of each line of `file` in English, as a seed writes
    /// `copies`, then `lines`.
    fn in_english(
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

    /// Anju's promises in English, her check dealt the Hammer, wanting
    /// `cuccos` of hers or all: each line's words, and its copy's.
    fn anju_promises(cuccos: Option<i32>) -> Vec<(String, String)> {
        let romfs = dev_dump().unwrap();
        let flow = crate::known::flow::MINIGAME_CATCH_CUCCO;
        let anju = crate::gifts::GIFTS.iter().find(|g| g.flow == flow);
        let hash = anju.unwrap().hash();
        let drops = HashMap::from([(hash, Drop::from(item::HAMMER.to_string()))]);
        let lines = crate::gifts::lines(&drops, Default::default());
        let copies = crate::time_savers::captions(&crate::settings::NewGame {
            anju_cuccos: cuccos,
            ..Default::default()
        });
        let file = format!("{}/{}", field::EVENT_FLOW_MSG, actor::NPC_HYLIA_049_CHILD);
        let line = in_english(&romfs, &copies, &lines, &file);
        let anju = lines.iter().filter(|l| l.file == file);
        anju.map(|l| (line(l.like.0), line(&l.new[0].0))).collect()
    }

    #[test]
    fn anju_promises_the_hammer_her_check_holds_in_english() {
        if dev_dump().is_none() {
            return;
        }
        let promises = anju_promises(None);
        assert_eq!(promises.len(), 3);
        for (old, new) in &promises {
            assert!(old.contains("empty bottle"), "{old}");
            assert_eq!(*new, old.replace("empty bottle", "Megaton Hammer"));
        }
        let (_, taken_up) = &promises[2];
        assert!(
            taken_up.contains(
                "If you find and return all seven cuccos for me, I'll\nreward you with a nice Megaton Hammer!"
            ),
            "{taken_up}"
        );
    }

    /// Her one cucco rewording and the dealt item's name both hold.
    #[test]
    fn anju_promises_the_hammer_for_one_cucco() {
        if dev_dump().is_none() {
            return;
        }
        let promises = anju_promises(Some(1));
        let (_, taken_up) = &promises[2];
        assert!(
            taken_up.contains(
                "If you bring back just one of my cuccos, I'll\nreward you with a nice Megaton Hammer!"
            ),
            "{taken_up}"
        );
    }

    /// Anju's offer as adult in English, her check dealt the Hammer: each
    /// line's words, and its copy's.
    fn anju_adult_offers() -> Vec<(String, String)> {
        let romfs = dev_dump().unwrap();
        let anju = crate::gifts::GIFTS
            .iter()
            .find(|g| g.flow == actor::NPC_HYLIA_049_ADULT);
        let hash = anju.unwrap().hash();
        let drops = HashMap::from([(hash, Drop::from(item::HAMMER.to_string()))]);
        let lines = crate::gifts::lines(&drops, Default::default());
        let file = format!("{}/{}", field::EVENT_FLOW_MSG, actor::NPC_HYLIA_049_ADULT);
        let line = in_english(&romfs, &[], &lines, &file);
        let anju = lines.iter().filter(|l| l.file == file);
        anju.map(|l| (line(l.like.0), line(&l.new[0].0))).collect()
    }

    #[test]
    fn anju_adult_offers_the_hammer_her_check_holds_in_english() {
        if dev_dump().is_none() {
            return;
        }
        let offers = anju_adult_offers();
        assert_eq!(offers.len(), 3);
        for (old, new) in &offers[..2] {
            assert!(old.contains("pocket cucco"), "{old}");
            assert_eq!(*new, old.replace("pocket cucco", "Megaton Hammer"));
        }
        // Her offer once turned down breaks the name across two rows, so
        // its red run is named.
        let (old, new) = &offers[2];
        let (at, to) = (old.find("pocket").unwrap(), old.find("cucco").unwrap());
        assert!(old[at..to].contains('\n'), "{old}");
        let named = format!("{}Megaton Hammer{}", &old[..at], &old[to + "cucco".len()..]);
        assert_eq!(*new, named);
    }

    /// The gift `giver`'s line `line` of `file` in English, and its copy,
    /// the gift dealt the Hammer.
    fn dealt_the_hammer(giver: &str, file: &Name, line: &Name) -> (String, String) {
        let romfs = dev_dump().unwrap();
        let gift = crate::gifts::GIFTS.iter().find(|g| g.giver == giver);
        let drops = HashMap::from([(gift.unwrap().hash(), Drop::from(item::HAMMER.to_string()))]);
        let lines = crate::gifts::lines(&drops, Default::default());
        let file = format!("{}/{file}", field::EVENT_FLOW_MSG);
        let said = in_english(&romfs, &[], &lines, &file);
        (said(line), said(&format!("{line}_{}", item::HAMMER)))
    }

    /// Bowling's prizes, each line naming its prize by a spelling of its
    /// own: the second all in lower case, the third as written, the first
    /// in the plural.
    #[test]
    fn bowlings_prizes_name_the_hammer_in_english() {
        if dev_dump().is_none() {
            return;
        }
        let keeper = actor::NPC_HYLIA_067_SHOP_CHILD;
        for (prize, line, words) in [
            ("second", field::TALK_06, "bigger bomb bag"),
            ("third", field::TALK_05, "Piece of Heart"),
            ("first", field::TALK_37, "Bombchus"),
        ] {
            let giver = format!("Bombchu bowling: {prize} prize");
            let (old, new) = dealt_the_hammer(&giver, keeper, line);
            assert!(old.contains(words), "{old}");
            assert_eq!(new, old.replace(words, "Megaton Hammer"), "{line}");
        }
    }

    /// Zelda's letter isn't named by its own name, so the line's red run
    /// is, the space after it kept.
    #[test]
    fn zelda_names_the_hammer_by_her_lines_red_run() {
        if dev_dump().is_none() {
            return;
        }
        let (file, line) = (scene::HRL_CASTLE_0050, field::HRL_CASTLE_0050_0042);
        let (old, new) = dealt_the_hammer("Zelda's letter", file, line);
        assert_eq!(old.matches("letter ").count(), 1, "{old}");
        assert_eq!(new, old.replace("letter ", "Megaton Hammer "));
    }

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

    #[test]
    fn only_languages_without_item_names_fall_back() {
        let Some(romfs) = dev_dump() else { return };
        let drops = hammer_at_kokiri();
        let lines = scrubs::lines(&drops, crate::settings::Scrubs::All, Default::default());
        let items = lines.new.iter().map(|(_, i)| *i).chain([lines.like.1]);
        let labels = name_labels(&romfs, items).unwrap();
        let mut fell_back = Vec::new();
        for rel in archives(&romfs).unwrap() {
            let data = romfs.read(&rel).unwrap();
            let (_, missed) = language(&data, &rel, &lines, &labels).unwrap();
            let lang = rel.trim_start_matches("Mals/").split('.').next().unwrap();
            fell_back.extend(missed.iter().map(|m| format!("{lang} {m}")));
        }
        // Polish item names are empty in this file.
        let langs = ["EUpl"];
        let want = langs.iter().flat_map(|lang| {
            let labels = lines.new.iter().map(move |(l, _)| format!("{lang} {l}"));
            labels.collect::<Vec<_>>()
        });
        assert_eq!(fell_back, want.collect::<Vec<_>>());
    }
}
