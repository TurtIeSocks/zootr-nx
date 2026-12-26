//! Gossip stone hints: each stone names where an item Link needs is. See
//! `docs/superpowers/specs/2026-11-12-hints-design.md`.

use std::collections::HashMap;

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::ainb::{self, File};
use ounce_formats::{EventKind, Flowchart, Link, Msbt, Part, messages, replace_file};
use ounce_romfs::{ActorPack, Romfs};
use roead::sarc::Sarc;

use crate::flows::{self, Rewrites};
use crate::generate::{StoneHint, StoneWay};
use crate::known::{ActorName, EntryName, FlowName, ItemName, actor, entry, field, flow, item};
use crate::names::{AREAS, ITEMS, pretty};
use crate::progressive::Lines;
use crate::settings::StoneHints;
use crate::text;

pub mod area;
pub mod barren;
mod dedicated;
pub mod door;
mod pick;

pub use dedicated::{Dedicated, Line, Names, SPECS, Spec, dedicated, named};
pub(crate) use dedicated::{article, phrase, whereabouts};
pub use pick::{Given, Pick, given};

/// The stones' message file, without `.msbt`.
pub const FILE: &str = "EventFlowMsg/GossipStone";
const FLOW: &FlowName = flow::GOSSIP_STONE;
/// Every stone's line is labelled with its instance name, `GOSSIP_<AREA>_NN`.
const STONE: &str = "GOSSIP_";
/// The two lines a stone may add after its own, also `GOSSIP_` labels.
const RUMOR: &str = "GOSSIP_RumorCommon_";
pub const STONES: usize = 40;
/// The stone's own line, read by the placed actor's instance name.
const READ: (&ActorName, &EntryName) = (
    actor::NPC_EVENT_STARTER,
    entry::EVENT_TALK_WITH_INSTANCE_NAME_LABEL,
);
/// The call that turns Link to the stone before the reading.
const INIT: (&FlowName, &EntryName) = (flow::INIT_TALK, entry::INIT_TALK_GOSSIP_STONE);
/// The query which stone is talking: its place in [`names`]' order, or
/// [`STONES`] for a stone with no name.
const WHICH: (&ActorName, &EntryName) = (
    actor::NPC_EVENT_STARTER,
    entry::EVENT_QUERY_GOSSIP_STONE_CHECK_INSTANCE_NAME,
);

/// The Bool set once stone `name` is read in the game. A stone in both
/// ages' maps has one.
pub fn read_flag(name: &str) -> String {
    format!("ReadGossipStone.{name}")
}

/// What a hint says.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// Where an item is.
    #[default]
    Item,
    /// An area where nothing Link needs is hidden ([`barren`]). It carries
    /// an area and no item.
    Barren,
    /// Where a shuffled way leads ([`door`]). It carries the way and no
    /// item.
    Door,
}

impl Kind {
    /// For `skip_serializing_if`: a report keeps a kind only when it isn't
    /// the old one.
    pub fn is_item(&self) -> bool {
        *self == Kind::Item
    }
}

/// One hint: an item and where it is, an area with nothing needed, or
/// where a way leads.
#[derive(Debug, Clone, PartialEq)]
pub struct Hint {
    pub kind: Kind,
    pub place: Place,
    /// None for any hint but a [`Kind::Item`] one.
    pub item: Option<ItemName>,
    /// The hinted spot, when it's in this seed.
    pub hash: Option<u64>,
}

/// Where a hinted item is.
#[derive(Debug, Clone, PartialEq)]
pub enum Place {
    /// An area, named in each language: a stone's is the pause map's
    /// ([`area`]), a dedicated hint's a Banc folder.
    Area(String),
    /// A check inside such an area, by its own name.
    Check { area: String, name: String },
    /// Words written as they are: another Archipelago slot's check.
    Words(String),
    /// A way and where it leads, for a [`Kind::Door`] hint. Its area is
    /// the one it stands in.
    Way(door::Way),
}

impl Place {
    /// The area it's in, of this world's.
    pub fn area(&self) -> Option<&str> {
        match self {
            Place::Area(area) | Place::Check { area, .. } => Some(area),
            Place::Way(way) => Some(&way.from),
            Place::Words(_) => None,
        }
    }
}

/// Every stone's name, sorted: the order [`language`] hands hints out in.
pub fn names(romfs: &Romfs) -> Result<Vec<String>> {
    let rels = text::archives(romfs)?;
    let rel = rels.first().context("no message archives")?;
    let data = romfs.read(rel)?;
    let sarc = Sarc::new(&data).with_context(|| format!("reading {rel}"))?;
    let path = format!("{FILE}.msbt");
    let file = (sarc.get_data(&path)).with_context(|| format!("{rel} has no {path}"))?;
    Ok(stones(&messages(file)?)
        .into_iter()
        .map(str::to_owned)
        .collect())
}

/// Each of the stones `names` with the hint it reads, as [`language`]
/// hands them out: in turn, repeating when there are fewer. `area` and
/// `item` name an area and an item.
pub fn on_stones(
    names: &[String],
    hints: &[Hint],
    area: impl Fn(&str) -> String,
    item: impl Fn(&ItemName) -> String,
) -> Vec<StoneHint> {
    (names.iter().zip(hints.iter().cycle()))
        .map(|(name, hint)| {
            let (id, area_name) = match (&hint.place, hint.place.area()) {
                (_, Some(a)) => (a.to_owned(), area(a)),
                (Place::Words(words), _) => (words.clone(), words.clone()),
                (_, None) => Default::default(),
            };
            StoneHint {
                kind: hint.kind,
                name: name.clone(),
                area: id,
                area_name,
                place: match &hint.place {
                    Place::Check { name, .. } => name.clone(),
                    _ => String::new(),
                },
                item: hint.item.map_or_else(String::new, |i| i.to_string()),
                item_name: hint.item.as_ref().map_or_else(String::new, &item),
                hash: hint.hash,
                way: match &hint.place {
                    Place::Way(way) => Some(StoneWay {
                        vanilla_name: area(&way.vanilla),
                        to_name: area(&way.to),
                        way: way.clone(),
                    }),
                    _ => None,
                },
            }
        })
        .collect()
}

/// [`names`], checked against the answers of the stones' own query which
/// stone is talking: the order [`quiet`]'s cases take them in.
pub fn cases(romfs: &Romfs) -> Result<Vec<String>> {
    let names = names(romfs)?;
    check_cases(&names, &labels(romfs)?)?;
    Ok(names)
}

/// Each answer of the stone's query which stone is talking, as the stone's
/// AI labels it.
fn labels(romfs: &Romfs) -> Result<Vec<(i32, String)>> {
    let pack = ActorPack::load(romfs, actor::OBJ_GOSSIP_STONE_A_01)?;
    for rel in pack.files().iter().filter(|f| f.ends_with(".ainb")) {
        let data = pack.raw(rel).with_context(|| format!("no {rel}"))?;
        let file = File::parse(data).with_context(|| format!("reading {rel}"))?;
        let graph = file.graph().with_context(|| format!("reading {rel}"))?;
        let Some(query) = graph.nodes.iter().position(|n| n.name == WHICH.1.get()) else {
            continue;
        };
        let targets = |n: usize| -> Result<Vec<usize>> {
            Ok((file.children(n)?.into_iter())
                .filter_map(|(_, to)| usize::try_from(to).ok())
                .collect())
        };
        let mut out = Vec::new();
        for switch in targets(query)? {
            for answer in targets(switch)? {
                let node = &graph.nodes[answer];
                if node.name != field::EXECUTE_EVENT_SET_QUERY_VALUE.get() {
                    continue;
                }
                let (Some(ainb::Value::Int(value)), Some(label)) =
                    (node.value(field::VALUE), node.str(field::LABEL))
                else {
                    bail!("{rel} node {answer} answers no value and label");
                };
                out.push((*value, label.to_owned()));
            }
        }
        return Ok(out);
    }
    bail!("no stone AI answers {}", WHICH.1)
}

/// Fail unless `labels`, the query's answers, take the stones `names` in
/// turn from 0.
fn check_cases(names: &[String], labels: &[(i32, String)]) -> Result<()> {
    let mut named: Vec<(i32, &str)> = (labels.iter())
        .filter(|(_, l)| l.starts_with(STONE))
        .map(|(v, l)| (*v, l.as_str()))
        .collect();
    named.sort();
    ensure!(
        named.len() == names.len(),
        "the stones' query answers {} stones, not {}",
        named.len(),
        names.len()
    );
    for ((i, name), (value, label)) in (0..).zip(names).zip(named) {
        ensure!(
            (value, label) == (i, name.as_str()),
            "the stones' query answers {value} for {label}, not {i} for {name}"
        );
    }
    Ok(())
}

/// The call that starts a stone's read.
fn init(flow: &Flowchart) -> Result<u16> {
    let calls = flow.matching(|e| {
        matches!(e, EventKind::SubFlow { flowchart, entry_point, .. }
            if flowchart == INIT.0 && entry_point == INIT.1)
    });
    let first = calls.first().copied();
    first.with_context(|| format!("no call to {}::{}", INIT.0, INIT.1))
}

/// Reading a stone sets its [`read_flag`], then shows its line and nothing
/// else: no first-read talk, no closing rumor. `gate` is what the stone
/// asks Link for before it speaks. `cases` are the stones by the query's
/// answers ([`cases`]).
pub fn quiet(rewrites: &mut Rewrites, cases: &[String], gate: StoneHints) -> Result<()> {
    ensure!(gate.on(), "quiet is only for a seed whose stones speak");
    rewrites.edit(FLOW, |flow| {
        let init = init(flow)?;
        let read = flows::only(flow, READ)?;
        let which = which(flow, cases, read)?;
        // The line ends the read, whatever asked Link for it.
        flow.link(Link::Next(init), Some(which))?;
        flow.link(Link::Next(read), None)?;
        match gate {
            // The stone speaks as soon as he reads it.
            StoneHints::Always => flow.set_start(entry::TALK, Some(init))?,
            // The flow's own gate stands: its Mask of Truth query sends a
            // stone without the mask to Navi, and one wearing it to `init`.
            StoneHints::MaskTruth => {}
            // The flow's own pouch query, asking for the Echo Gem instead
            // of the mask, and going to `init` without its equip check.
            StoneHints::AgonyStone => {
                let asked = flows::only(flow, flows::IN_POUCH)?;
                flows::set(
                    flows::params_mut(&mut flow.events[asked as usize].kind),
                    flows::ACTOR,
                    flows::string(item::AGONY_STONE.get()),
                )?;
                flow.reroute(asked, EventKind::YES, init)?;
                flow.set_start(entry::TALK, Some(asked))?;
            }
            StoneHints::Off => unreachable!("checked by `on`"),
        }
        Ok(())
    })
}

/// Push the switch on which stone is talking: each of `cases` sets its
/// [`read_flag`], then goes to `read`. Any other answer goes there at once.
fn which(flow: &mut Flowchart, cases: &[String], read: u16) -> Result<u16> {
    let starter = (flow.actors.iter())
        .find(|a| a.name == WHICH.0.get())
        .cloned()
        .with_context(|| format!("{} has no {}", flow.name, WHICH.0))?;
    let mut arms = Vec::new();
    for i in 0..=STONES as u32 {
        let to = match cases.get(i as usize) {
            Some(name) => flows::set_true(flow, &read_flag(name), Some(read))?,
            None => read,
        };
        arms.push((i, to));
    }
    let (actor, query) = flow.query(&starter, WHICH.1);
    Ok(flow.push(EventKind::Switch {
        actor,
        query,
        params: vec![],
        cases: arms,
    }))
}

/// `hints` and `spoken` as the text's last pass, naming items as
/// `progressive` deals them. None without a hint.
pub fn last<'a>(
    hints: &'a [Hint],
    spoken: &'a [Dedicated],
    progressive: Lines,
) -> Option<text::Last<'a>> {
    if hints.is_empty() && spoken.is_empty() {
        return None;
    }
    let names = (hints.iter().filter_map(|h| h.item))
        .chain(spoken.iter().map(|h| h.item))
        .collect();
    let write = move |mut data: Vec<u8>, rel: &str, labels: &HashMap<ItemName, String>| {
        if !hints.is_empty() {
            data = language(&data, rel, hints, labels, progressive)?;
        }
        if !spoken.is_empty() {
            data = dedicated::spoken(&data, rel, spoken, labels)?;
        }
        Ok(data)
    };
    Some(text::Last {
        names,
        write: Box::new(write),
    })
}

/// The archive `data` (at `rel`) with every stone's line naming one of
/// `hints`. `labels` maps each item to its name's label, for one the game
/// has a word for ([`wordless`]).
pub(crate) fn language(
    data: &[u8],
    rel: &str,
    hints: &[Hint],
    labels: &HashMap<ItemName, String>,
    progressive: Lines,
) -> Result<Vec<u8>> {
    let sarc = Sarc::new(data).with_context(|| format!("reading {rel}"))?;
    let get = |path: &str| {
        sarc.get_data(path)
            .with_context(|| format!("{rel} has no {path}"))
    };
    let (pouch, areas) = (messages(get(ITEMS)?)?, messages(get(AREAS)?)?);
    let path = format!("{FILE}.msbt");
    let file = get(&path)?;
    let lines = messages(file)?;
    let stones = stones(&lines);
    ensure!(stones.len() == STONES, "{rel} has {} stones", stones.len());
    let mut msbt = Msbt::parse(file)?;
    for (stone, hint) in stones.iter().zip(hints.iter().cycle()) {
        let named = |a: &str| word(&areas, a).unwrap_or_else(|| pretty(a));
        let item = || {
            hint.item
                .map_or_else(String::new, |held| match wordless(&held, progressive) {
                    Some(name) => name.to_owned(),
                    None => (labels.get(&held))
                        .and_then(|l| word(&pouch, l))
                        .unwrap_or_else(|| pretty(&held)),
                })
        };
        let said = match (&hint.place, hint.kind) {
            (Place::Way(way), _) => {
                let [from, vanilla, to] = [&way.from, &way.vanilla, &way.to].map(|a| named(a));
                door::line(
                    rel,
                    (&way.from, &from),
                    (&way.vanilla, &vanilla),
                    (&way.to, &to),
                )
            }
            (Place::Area(a) | Place::Check { area: a, .. }, Kind::Barren) => {
                barren::line(rel, a, &named(a))
            }
            (Place::Check { area, name }, _) => {
                place_line(rel, (area, &named(area)), name, &item())
            }
            (Place::Area(a), _) => line(rel, &subject(rel, a, &named(a)), &item()),
            (Place::Words(words), _) => line(rel, words, &item()),
        };
        let parts = paged(&msbt, &said);
        msbt.set(stone, &parts)?;
    }
    replace_file(data, &path, &msbt.to_binary())
}

/// `item`'s name in English when the game has no word for it: an item of a
/// line `progressive` climbs goes by its line, since its level gives
/// whichever one Link lacks, and Ruto's Letter would read as a bottle.
fn wordless(item: &ItemName, progressive: Lines) -> Option<&'static str> {
    (progressive.label(item)).or_else(|| crate::names::misnamed(item))
}

/// `names`' word for `label`, when it has one.
fn word(names: &HashMap<String, String>, label: &str) -> Option<String> {
    names.get(label).filter(|n| !n.is_empty()).cloned()
}

/// Area `label`, named `name`, as a sentence's subject in English, with the
/// article its name takes, and its name alone otherwise.
pub(crate) fn subject(rel: &str, label: &str, name: &str) -> String {
    match (text::is_english(rel), name.strip_prefix("Inside ")) {
        (false, _) => name.to_owned(),
        (true, Some(rest)) => format!("inside {rest}"),
        (true, None) => format!("{}{name}", article(label)),
    }
}

/// A stone's line: a sentence in English, the two names alone otherwise.
fn line(rel: &str, area: &str, item: &str) -> String {
    match text::is_english(rel) {
        true => format!("They say that {area}\nhides {item}."),
        false => format!("{area}:\n{item}"),
    }
}

/// [`line`] for a check `name` inside `area` (its label and its name).
fn place_line(rel: &str, (label, area): (&str, &str), name: &str, item: &str) -> String {
    match text::is_english(rel) {
        true => format!(
            "They say that {name}\n{} hides {item}.",
            whereabouts(label, area)
        ),
        false => format!("{area}, {name}:\n{item}"),
    }
}

/// The most characters a stone's box holds on a line. Hints are mostly
/// Title Case names, wider than vanilla's prose: 64 of them ran past
/// the bubble live, and 50 keeps inside it (`research/hints.md`).
const WIDEST: usize = 50;
/// The lines a stone's box shows at once.
const PER_PAGE: usize = 2;
/// The tag vanilla stones turn the page with (a Lost Woods stone's three
/// pages, `research/hints.md`).
const PAGE: (u16, u16) = (0, 4);

/// Whether `text` shows whole on one page.
fn fits(text: &str) -> bool {
    !text.contains("\n\n") && text.lines().flat_map(wrapped).count() <= PER_PAGE
}

/// `text`'s lines wrapped to [`WIDEST`], [`PER_PAGE`] to a page, a page
/// break between pages. A line that fits keeps its one page. A blank line
/// ends the page early, so the sentence after it starts a page of its own.
pub(crate) fn paged(msbt: &Msbt, text: &str) -> Vec<Part> {
    let page = msbt.tag(PAGE.0, PAGE.1);
    let mut parts = Vec::new();
    for block in text.split("\n\n") {
        let lines: Vec<String> = block.lines().flat_map(wrapped).collect();
        for p in lines.chunks(PER_PAGE) {
            if !parts.is_empty() {
                parts.push(page.clone());
            }
            parts.push(Part::Text(p.join("\n")));
        }
    }
    parts
}

/// `line` broken at spaces into lines of at most [`WIDEST`] characters. A
/// word longer than that keeps a line of its own.
fn wrapped(line: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in line.split(' ') {
        match out.last_mut() {
            Some(last) if last.chars().count() + 1 + word.chars().count() <= WIDEST => {
                last.push(' ');
                last.push_str(word);
            }
            _ => out.push(word.to_owned()),
        }
    }
    out
}

/// The stones' labels, sorted.
fn stones(lines: &HashMap<String, String>) -> Vec<&str> {
    let mut out: Vec<&str> = lines
        .keys()
        .map(String::as_str)
        .filter(|l| l.starts_with(STONE) && !l.starts_with(RUMOR))
        .collect();
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::known::{area, item};

    #[test]
    fn a_stone_marks_itself_read_then_reads_its_line_and_nothing_else() {
        let Some(romfs) = dev_dump() else { return };
        let cases = cases(&romfs).unwrap();
        let mut rewrites = Rewrites::new(&romfs);
        quiet(&mut rewrites, &cases, StoneHints::Always).unwrap();
        let flow = ounce_formats::Flowchart::parse(&rewrites[&flows::rel(FLOW)])
            .unwrap()
            .unwrap();
        let init = flow.start(entry::TALK).unwrap();
        let read = flows::only(&flow, READ).unwrap();
        let which = flow.next(init).unwrap();
        assert_eq!(flows::only(&flow, WHICH).unwrap(), which);
        let EventKind::Switch { cases: arms, .. } = &flow.events[which as usize].kind else {
            panic!("no switch on the stone");
        };
        assert_eq!(arms.len(), STONES + 1);
        for (i, name) in cases.iter().enumerate() {
            let at = arms.iter().find(|a| a.0 == i as u32).unwrap().1;
            let params = flows::params_of(&flow.events[at as usize].kind).unwrap();
            assert!(
                flows::running(&flow, flows::SET_BOOL).contains(&at),
                "{name}"
            );
            assert_eq!(
                flows::param(params, flows::GAME_DATA),
                Some(&*read_flag(name))
            );
            assert_eq!(flow.next(at), Some(read), "{name}");
        }
        // The unnamed stones read their line alone.
        assert_eq!(arms.iter().find(|a| a.0 == STONES as u32).unwrap().1, read);
        assert_eq!(flow.next(read), None);
    }

    #[test]
    fn the_cases_follow_the_stones_own_query() {
        let Some(romfs) = dev_dump() else { return };
        let names = names(&romfs).unwrap();
        assert_eq!(cases(&romfs).unwrap(), names);
        let mut labels = labels(&romfs).unwrap();
        assert_eq!(labels.len(), STONES + 1, "{labels:?}");
        check_cases(&names, &labels).unwrap();
        let (a, b) = (labels[3].1.clone(), labels[4].1.clone());
        (labels[3].1, labels[4].1) = (b, a);
        assert!(check_cases(&names, &labels).is_err(), "a swapped pair");
    }

    #[test]
    fn a_case_order_unlike_the_names_fails() {
        let names: Vec<String> = (1..=3).map(|i| format!("GOSSIP_FAKE_0{i}")).collect();
        let label = |v: i32, l: &str| (v, l.to_owned());
        let ok = [
            label(0, "GOSSIP_FAKE_01"),
            label(1, "GOSSIP_FAKE_02"),
            label(2, "GOSSIP_FAKE_03"),
            label(3, "None"),
        ];
        check_cases(&names, &ok).unwrap();
        let shuffled = [ok[1].clone(), ok[0].clone(), ok[2].clone(), ok[3].clone()];
        let shuffled: Vec<_> = (0..).zip(shuffled).map(|(v, (_, l))| (v, l)).collect();
        assert!(check_cases(&names, &shuffled).is_err());
        assert!(check_cases(&names, &ok[..2]).is_err(), "a stone missing");
        assert!(check_cases(&names[..2], &ok).is_err(), "a stone unknown");
    }

    #[test]
    fn every_stone_names_a_hint_in_every_language() {
        let Some(romfs) = dev_dump() else { return };
        let hint = |place| Hint {
            kind: Kind::Item,
            place,
            item: Some(*item::HAMMER),
            hash: None,
        };
        let hints = [
            hint(Place::Area(area::KOKIRI_FOREST.to_string())),
            hint(Place::Words("Fake Pot 3 (Fake Player)".into())),
        ];
        let item = crate::names::name_label(&romfs, item::HAMMER).unwrap();
        let labels = HashMap::from([(*item::HAMMER, item.unwrap())]);
        let rels = text::archives(&romfs).unwrap();
        assert_eq!(rels.len(), 16);
        for rel in rels {
            let data = language(
                &romfs.read(&rel).unwrap(),
                &rel,
                &hints,
                &labels,
                Lines::default(),
            )
            .unwrap();
            let sarc = Sarc::new(&data).unwrap();
            let lines = messages(sarc.get_data(&format!("{FILE}.msbt")).unwrap()).unwrap();
            let read: Vec<&String> = stones(&lines).iter().map(|s| &lines[*s]).collect();
            // The stones take the hints in turn.
            assert!(read.iter().step_by(2).all(|l| *l == read[0]), "{rel}");
            assert!(
                read.iter().skip(1).step_by(2).all(|l| *l == read[1]),
                "{rel}"
            );
            assert!(
                read[1].starts_with("Fake Pot 3 (Fake Player)") || text::is_english(&rel),
                "{rel}"
            );
            if rel.contains("USen") {
                assert_eq!(
                    read[0],
                    "They say that Kokiri Forest\nhides Megaton Hammer."
                );
                assert_eq!(
                    read[1],
                    "They say that Fake Pot 3 (Fake Player)\nhides Megaton Hammer."
                );
            }
        }
    }

    #[test]
    fn a_stone_s_area_takes_its_article() {
        let en = "Mals/USen.Product.110.sarc.zs";
        let said = |label: &str, name| line(en, &subject(en, label, name), "Fake Bow");
        needs_names!();
        assert_eq!(
            said(area::KOKIRI_FOREST.get(), "Kokiri Forest"),
            "They say that Kokiri Forest\nhides Fake Bow."
        );
        assert_eq!(
            said(area::FIRE_TEMPLE.get(), "Fire Temple"),
            "They say that the Fire Temple\nhides Fake Bow."
        );
        assert_eq!(
            said(area::INSIDE_GANON_CASTLE.get(), "Inside Ganondorf's Castle"),
            "They say that inside Ganondorf's Castle\nhides Fake Bow."
        );
        let fr = "Mals/EUfr.Product.110.sarc.zs";
        assert_eq!(
            subject(fr, area::FIRE_TEMPLE.get(), "Temple du Feu"),
            "Temple du Feu"
        );
    }

    /// The game's own word for it is its bottle's, which any bottle bears.
    #[test]
    fn a_stone_tells_ruto_s_letter_from_a_bottle_in_every_language() {
        let Some(romfs) = dev_dump() else { return };
        let letter = item::BOTTLE_LETTER;
        let hints = [Hint {
            kind: Kind::Item,
            place: Place::Area(area::KOKIRI_FOREST.to_string()),
            item: Some(*letter),
            hash: None,
        }];
        let label = crate::names::name_label(&romfs, letter).unwrap();
        let labels = HashMap::from([(*letter, label.unwrap())]);
        for rel in text::archives(&romfs).unwrap() {
            let data = romfs.read(&rel).unwrap();
            let data = language(&data, &rel, &hints, &labels, Lines::default()).unwrap();
            let sarc = Sarc::new(&data).unwrap();
            let lines = messages(sarc.get_data(&format!("{FILE}.msbt")).unwrap()).unwrap();
            let said = &lines[stones(&lines)[0]];
            assert!(said.contains("Ruto's Letter"), "{rel}: {said}");
        }
    }

    #[test]
    fn a_stone_names_a_climbed_line_and_not_its_level() {
        let Some(romfs) = dev_dump() else { return };
        let bracelet = item::GAUNTLET_GORON;
        let hints = [Hint {
            kind: Kind::Item,
            place: Place::Area(area::KOKIRI_FOREST.to_string()),
            item: Some(*bracelet),
            hash: None,
        }];
        let label = crate::names::name_label(&romfs, bracelet).unwrap();
        let labels = HashMap::from([(*bracelet, label.unwrap())]);
        let rel = (text::archives(&romfs).unwrap().into_iter())
            .find(|r| r.contains("USen"))
            .unwrap();
        let read = |progressive| {
            let data = language(
                &romfs.read(&rel).unwrap(),
                &rel,
                &hints,
                &labels,
                progressive,
            )
            .unwrap();
            let sarc = Sarc::new(&data).unwrap();
            let lines = messages(sarc.get_data(&format!("{FILE}.msbt")).unwrap()).unwrap();
            lines[stones(&lines)[0]].clone()
        };
        let climbing = Lines {
            power_bracelet: true,
            ..Lines::climbing()
        };
        assert_eq!(
            read(climbing),
            "They say that Kokiri Forest\nhides Progressive Strength Upgrade."
        );
        let apart = Lines {
            progressive: false,
            ..climbing
        };
        assert_eq!(
            read(apart),
            "They say that Kokiri Forest\nhides Goron Bracelet."
        );
    }

    #[test]
    fn a_barren_stone_reads_its_area_and_nothing_else_in_every_language() {
        let Some(romfs) = dev_dump() else { return };
        let hints = [
            Hint {
                kind: Kind::Barren,
                place: Place::Area(area::FIRE_TEMPLE.to_string()),
                item: None,
                hash: None,
            },
            Hint {
                kind: Kind::Item,
                place: Place::Area(area::KOKIRI_FOREST.to_string()),
                item: Some(*item::HAMMER),
                hash: None,
            },
        ];
        let item = crate::names::name_label(&romfs, item::HAMMER).unwrap();
        let labels = HashMap::from([(*item::HAMMER, item.unwrap())]);
        for rel in text::archives(&romfs).unwrap() {
            let data = language(
                &romfs.read(&rel).unwrap(),
                &rel,
                &hints,
                &labels,
                Lines::default(),
            )
            .unwrap();
            let sarc = Sarc::new(&data).unwrap();
            let lines = messages(sarc.get_data(&format!("{FILE}.msbt")).unwrap()).unwrap();
            let read: Vec<&String> = stones(&lines).iter().map(|s| &lines[*s]).collect();
            let areas = messages(sarc.get_data(AREAS).unwrap()).unwrap();
            let fire = &areas[area::FIRE_TEMPLE.get()];
            match text::is_english(&rel) {
                true => assert_eq!(
                    read[0],
                    "They say that the Fire Temple\nhides nothing you need."
                ),
                false => assert_eq!(*read[0], format!("{fire}:\n-"), "{rel}"),
            }
            assert!(read.iter().step_by(2).all(|l| *l == read[0]), "{rel}");
            assert!(read[1].contains("Megaton Hammer") || !text::is_english(&rel));
        }
    }

    #[test]
    fn a_barren_hint_names_no_item_on_its_stone() {
        let names: Vec<String> = (1..=3).map(|i| format!("FakeStone_{i}")).collect();
        let hints = [
            Hint {
                kind: Kind::Barren,
                place: Place::Area("FakeLake".into()),
                item: None,
                hash: None,
            },
            Hint {
                kind: Kind::Item,
                place: Place::Area("FakeField".into()),
                item: Some(ItemName::of("Item_FakeHook")),
                hash: Some(7),
            },
        ];
        let stones = on_stones(
            &names,
            &hints,
            |a| format!("named {a}"),
            |i| format!("named {i}"),
        );
        let kinds: Vec<_> = stones.iter().map(|s| s.kind).collect();
        assert_eq!(kinds, [Kind::Barren, Kind::Item, Kind::Barren]);
        assert_eq!(stones[0].area, "FakeLake");
        assert_eq!(stones[0].area_name, "named FakeLake");
        assert!(stones[0].item.is_empty() && stones[0].item_name.is_empty());
        assert_eq!(stones[0].hash, None);
    }

    #[test]
    fn a_long_line_wraps_at_spaces() {
        let long = format!("They say that {} (FakePlayer)", "Fake Location ".repeat(6));
        let lines = wrapped(&long);
        assert!(
            lines.iter().all(|l| l.chars().count() <= WIDEST),
            "{lines:?}"
        );
        assert_eq!(lines.join(" "), long);
        assert_eq!(wrapped("hides Megaton Hammer."), ["hides Megaton Hammer."]);
    }

    #[test]
    fn a_stone_too_long_for_its_box_turns_the_page() {
        let Some(romfs) = dev_dump() else { return };
        let place = format!("{}(FakePlayer)", "Fake Location ".repeat(4));
        let hints = [Hint {
            kind: Kind::Item,
            place: Place::Words(place.clone()),
            item: Some(*item::HAMMER),
            hash: None,
        }];
        let item = crate::names::name_label(&romfs, item::HAMMER).unwrap();
        let labels = HashMap::from([(*item::HAMMER, item.unwrap())]);
        let rel = (text::archives(&romfs).unwrap().into_iter())
            .find(|r| r.contains("USen"))
            .unwrap();
        let data = language(
            &romfs.read(&rel).unwrap(),
            &rel,
            &hints,
            &labels,
            Lines::default(),
        )
        .unwrap();
        let sarc = Sarc::new(&data).unwrap();
        let msbt = Msbt::parse(sarc.get_data(&format!("{FILE}.msbt")).unwrap()).unwrap();
        let lines = messages(sarc.get_data(&format!("{FILE}.msbt")).unwrap()).unwrap();
        let parts = msbt.get(stones(&lines)[0]).unwrap().unwrap();
        let first = wrapped(&format!("They say that {place}"));
        assert_eq!(first.len(), PER_PAGE, "the place fills the first page");
        let first = first.join("\n");
        let hides = Part::Text("hides Megaton Hammer.".into());
        assert_eq!(parts, [Part::Text(first), msbt.tag(PAGE.0, PAGE.1), hides]);
    }

    #[test]
    fn a_blank_line_starts_a_page() {
        let Some(romfs) = dev_dump() else { return };
        let rel = (text::archives(&romfs).unwrap().into_iter())
            .find(|r| r.contains("USen"))
            .unwrap();
        let data = romfs.read(&rel).unwrap();
        let sarc = Sarc::new(&data).unwrap();
        let msbt = Msbt::parse(sarc.get_data(&format!("{FILE}.msbt")).unwrap()).unwrap();
        let page = msbt.tag(PAGE.0, PAGE.1);
        let text = |t: &str| Part::Text(t.into());
        assert_eq!(
            paged(
                &msbt,
                "\"One in the deep forest.\n\nThe Fake Medallion waits."
            ),
            [
                text("\"One in the deep forest."),
                page,
                text("The Fake Medallion waits.")
            ]
        );
        assert_eq!(paged(&msbt, "One.\nTwo."), [text("One.\nTwo.")]);
    }

    #[test]
    fn each_stone_names_its_hint_in_turn_and_repeats() {
        let names: Vec<String> = (1..=5).map(|i| format!("FakeStone_{i}")).collect();
        let hint = |place, item: &str, hash| Hint {
            kind: Kind::Item,
            place,
            item: Some(ItemName::of(item)),
            hash,
        };
        let hints = [
            hint(Place::Area("FakeField".into()), "Item_FakeHook", Some(7)),
            hint(
                Place::Words("Fake Pot 3 (Zelda)".into()),
                "Item_FakeBow",
                None,
            ),
        ];
        let named = |s: &str| format!("named {s}");
        let stones = on_stones(&names, &hints, named, |i| named(i));
        let got: Vec<_> = (stones.iter())
            .map(|s| {
                (
                    s.name.as_str(),
                    s.area_name.as_str(),
                    s.item_name.as_str(),
                    s.hash,
                )
            })
            .collect();
        let field = ("named FakeField", "named Item_FakeHook", Some(7));
        let pot = ("Fake Pot 3 (Zelda)", "named Item_FakeBow", None);
        let want: Vec<_> = (names.iter().zip([field, pot].iter().cycle()))
            .map(|(n, w)| (n.as_str(), w.0, w.1, w.2))
            .collect();
        assert_eq!(got, want);
        assert_eq!(stones[0].area, "FakeField");
        assert_eq!(stones[2].item, "Item_FakeHook");
        assert!(
            on_stones(&names, &[], named, |i| named(i)).is_empty(),
            "hints off"
        );
    }

    #[test]
    fn the_dump_names_every_stone() {
        let Some(romfs) = dev_dump() else { return };
        let names = names(&romfs).unwrap();
        assert_eq!(names.len(), STONES);
        assert!(names.is_sorted());
        assert!(names.iter().all(|n| n.starts_with(STONE)), "{names:?}");
    }

    #[test]
    fn the_gate_choice_asks_link_for_the_right_thing() {
        let Some(romfs) = dev_dump() else { return };
        let cases = cases(&romfs).unwrap();
        let read = |gate| {
            let mut rewrites = Rewrites::new(&romfs);
            quiet(&mut rewrites, &cases, gate).unwrap();
            ounce_formats::Flowchart::parse(&rewrites[&flows::rel(FLOW)])
                .unwrap()
                .unwrap()
        };
        let mask = item::ARMOR_CHILD_MASK_TRUTH.get();
        let gem = item::AGONY_STONE.get();
        // Always: the read starts at the stone, and asks for nothing.
        let flow = read(StoneHints::Always);
        assert_ne!(talk(&flow), flows::only(&flow, flows::IN_POUCH).unwrap());
        // The Mask of Truth: the flow's own gate stands, asking for the mask.
        let flow = read(StoneHints::MaskTruth);
        let asked = flows::only(&flow, flows::IN_POUCH).unwrap();
        assert_eq!(talk(&flow), asked);
        assert_eq!(asked_of(&flow, asked), mask);
        // The Echo Gem: the same gate, asking for the gem, and going
        // straight to the stone's line.
        let flow = read(StoneHints::AgonyStone);
        let asked = flows::only(&flow, flows::IN_POUCH).unwrap();
        assert_eq!(talk(&flow), asked);
        assert_eq!(asked_of(&flow, asked), gem);
        assert_eq!(
            flow.case(asked, EventKind::YES).unwrap(),
            init(&flow).unwrap()
        );
        let navi = flow.case(asked, EventKind::NO).unwrap();
        assert!(talked(&flow, navi), "no gem still gets {navi}, not a talk");
        // The read still ends at the stone's line.
        let read = flows::only(&flow, READ).unwrap();
        assert_eq!(
            flow.next(init(&flow).unwrap()),
            Some(flows::only(&flow, WHICH).unwrap())
        );
        assert_eq!(flow.next(read), None);
    }

    /// The event `flow`'s `Talk` entry starts at.
    fn talk(flow: &Flowchart) -> u16 {
        flow.start(entry::TALK).unwrap()
    }

    /// Whether event `at` is the call that talks instead, for a stone that
    /// gets no hint.
    fn talked(flow: &Flowchart, at: u16) -> bool {
        matches!(&flow.events[at as usize].kind, EventKind::SubFlow { flowchart, entry_point, .. }
            if flowchart == INIT.0 && entry_point != INIT.1)
    }

    /// What event `at`, a pouch query, asks Link for.
    fn asked_of(flow: &Flowchart, at: u16) -> &str {
        let params = flows::params_of(&flow.events[at as usize].kind).unwrap();
        flows::param(params, flows::ACTOR).unwrap()
    }
}
