//! Gossip stone hints: each stone names where an item Link needs is. See
//! `docs/superpowers/specs/2026-11-12-hints-design.md`.

use std::collections::{BTreeSet, HashMap};

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::ainb::{self, Graph};
use ounce_formats::{
    ActorPack, EventKind, Flowchart, Link, Msbt, Part, Romfs, messages, replace_file,
};
use roead::sarc::Sarc;

use crate::flows::{self, Rewrites};
use crate::generate::{Spot, StoneHint};
use crate::known::{Name, actor, field, flow, item};
use crate::names::{AREAS, ITEMS, pretty};
use crate::rng::Rng;
use crate::settings::StoneHints;
use crate::text;

/// The stones' message file, without `.msbt`.
pub const FILE: &str = "EventFlowMsg/GossipStone";
const FLOW: &Name = flow::GOSSIP_STONE;
/// Every stone's line is labelled with its instance name, `GOSSIP_<AREA>_NN`.
const STONE: &str = "GOSSIP_";
/// The two lines a stone may add after its own, also `GOSSIP_` labels.
const RUMOR: &str = "GOSSIP_RumorCommon_";
pub const STONES: usize = 40;
/// The stone's own line, read by the placed actor's instance name.
const READ: (&Name, &Name) = (
    actor::NPC_EVENT_STARTER,
    flow::EVENT_TALK_WITH_INSTANCE_NAME_LABEL,
);
/// The call that turns Link to the stone before the reading.
const INIT: (&Name, &Name) = (flow::INIT_TALK, flow::INIT_TALK_GOSSIP_STONE);
/// The query which stone is talking: its place in [`names`]' order, or
/// [`STONES`] for a stone with no name.
const WHICH: (&Name, &Name) = (
    actor::NPC_EVENT_STARTER,
    flow::EVENT_QUERY_GOSSIP_STONE_CHECK_INSTANCE_NAME,
);

/// The Bool set once stone `name` is read in the game. A stone in both
/// ages' maps has one.
pub fn read_flag(name: &str) -> String {
    format!("ReadGossipStone.{name}")
}

/// One hint: an item and where it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Hint {
    pub place: Place,
    pub item: String,
    /// The hinted spot, when it's in this seed.
    pub hash: Option<u64>,
}

/// Where a hinted item is.
#[derive(Debug, Clone, PartialEq)]
pub enum Place {
    /// A Banc folder, named in each language.
    Area(String),
    /// Words written as they are: another Archipelago slot's check.
    Words(String),
}

/// Up to `STONES` hints, each a different spot holding an item in
/// `wanted` and not already named by a [`Dedicated`] hint in `named`,
/// picked by `seed`. Stones repeat them when there are fewer.
pub fn choose(
    spots: &[Spot],
    wanted: &BTreeSet<&str>,
    named: &BTreeSet<&str>,
    seed: u64,
) -> Vec<Hint> {
    let mut found: Vec<&Spot> = spots
        .iter()
        .filter(|s| wanted.contains(s.item.as_str()) && !named.contains(s.item.as_str()))
        .collect();
    found.sort_by_key(|s| s.hash);
    Rng::new(seed ^ u64::from_le_bytes(*b"gossip!!")).shuffle(&mut found);
    found.truncate(STONES);
    let hint = |s: &&Spot| Hint {
        place: Place::Area(s.area.clone()),
        item: s.item.clone(),
        hash: Some(s.hash),
    };
    found.iter().map(hint).collect()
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
    item: impl Fn(&str) -> String,
) -> Vec<StoneHint> {
    (names.iter().zip(hints.iter().cycle()))
        .map(|(name, hint)| {
            let (id, area_name) = match &hint.place {
                Place::Area(a) => (a.clone(), area(a)),
                Place::Words(words) => (words.clone(), words.clone()),
            };
            StoneHint {
                name: name.clone(),
                area: id,
                area_name,
                item: hint.item.clone(),
                item_name: item(&hint.item),
                hash: hint.hash,
            }
        })
        .collect()
}

/// The diary whose page describes the gravekeeper's keepsake.
const DIARY: &Name = flow::DIARY_HYLIA_DAMPE_ADULT;

/// One hint the game says itself: its setting, the item it names, the
/// message file and the labels it takes over, and our wording.
#[derive(Debug, PartialEq)]
pub struct Spec {
    /// Its setting id.
    pub id: &'static str,
    /// The items it names, in the order it names them.
    pub items: &'static [&'static Name],
    /// The message file it takes a line from, by its flow's name.
    pub file: &'static Name,
    /// The labels it takes over, in the order the scene reads them.
    pub labels: &'static [&'static str],
    /// Our English wording, `{item}` and `{area}` filled in.
    pub frame: &'static str,
}

/// Every dedicated hint, each beside its own setting.
pub const SPECS: &[Spec] = &[Spec {
    id: crate::settings::DAMPES_DIARY,
    items: &[item::HOOKSHOT],
    file: DIARY,
    labels: &["Talk_02"],
    frame: "Whoever reads this: the {item} I keep waits in {area}.\n--Dampé",
}];

/// A [`Spec`] with this seed's answer: the item it names, and where it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Dedicated {
    pub spec: &'static Spec,
    pub item: String,
    pub area: String,
    /// The spot holding it, when this seed has one.
    pub hash: Option<u64>,
}

/// Each dedicated hint whose setting is on, answered by `spots`. A hint
/// whose item isn't in this seed says nothing.
pub fn dedicated(spots: &[Spot], on: &BTreeSet<String>) -> Vec<Dedicated> {
    SPECS
        .iter()
        .filter(|s| on.contains(s.id))
        .filter_map(|s| answer(spots, s))
        .collect()
}

/// The spot holding one of `spec`'s items, as a [`Dedicated`].
fn answer(spots: &[Spot], spec: &'static Spec) -> Option<Dedicated> {
    let spot = (spec.items.iter())
        .filter_map(|i| spots.iter().find(|s| s.item == i.get()))
        .next()?;
    Some(Dedicated {
        spec,
        item: spot.item.clone(),
        area: spot.area.clone(),
        hash: Some(spot.hash),
    })
}

/// The items a dedicated hint already named, which no stone names again.
pub fn named(hints: &[Dedicated]) -> BTreeSet<&str> {
    hints.iter().map(|h| h.item.as_str()).collect()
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
        let graph = Graph::parse(data).with_context(|| format!("reading {rel}"))?;
        let Some(query) = graph.nodes.iter().position(|n| n.name == WHICH.1.get()) else {
            continue;
        };
        let file = ainb::File::parse(data)?;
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

/// Reading a stone sets its [`read_flag`], then shows its line and nothing
/// else: no first-read talk, no closing rumor. `gate` is what the stone
/// asks Link for before it speaks. `cases` are the stones by the query's
/// answers ([`cases`]).
pub fn quiet(
    romfs: &Romfs,
    rewrites: &mut Rewrites,
    cases: &[String],
    gate: StoneHints,
) -> Result<()> {
    ensure!(gate.on(), "quiet is only for a seed whose stones speak");
    flows::edit(romfs, rewrites, FLOW, |flow| {
        let init = (0u16..)
            .zip(&flow.events)
            .find(|(_, e)| {
                matches!(&e.kind, EventKind::SubFlow { flowchart, entry_point, .. }
                    if flowchart == INIT.0 && entry_point == INIT.1)
            })
            .map(|(i, _)| i)
            .with_context(|| format!("no call to {}::{}", INIT.0, INIT.1))?;
        let read = flows::only(flow, READ)?;
        let which = which(flow, cases, read)?;
        let talk = (flow.entry_points.iter())
            .position(|ep| ep.name == "Talk")
            .context("no Talk entry")?;
        // The line ends the read, whatever asked Link for it.
        flow.link(Link::Next(init), Some(which))?;
        flow.link(Link::Next(read), None)?;
        match gate {
            // The stone speaks as soon as he reads it.
            StoneHints::Always => flow.link(Link::Entry(talk), Some(init))?,
            // The flow's own gate stands: its Mask of Truth query sends a
            // stone without the mask to Navi, and one wearing it to `init`.
            StoneHints::MaskTruth => {}
            // The flow's own pouch query, asking for the Echo Gem instead
            // of the mask, and going to `init` without its equip check.
            StoneHints::AgonyStone => {
                let asked = flows::only(flow, flows::IN_POUCH)?;
                let EventKind::Switch { cases: arms, .. } = &flow.events[asked as usize].kind
                else {
                    bail!("{} event {asked} isn't a query", flow.name);
                };
                let Some(yes) = (arms.iter()).position(|(answer, _)| *answer == 0) else {
                    bail!(
                        "{} event {asked} has no answer for a gem in the pouch",
                        flow.name
                    );
                };
                flows::set(
                    flows::params_mut(&mut flow.events[asked as usize].kind),
                    flows::ACTOR,
                    flows::string(item::AGONY_STONE.get()),
                )?;
                flow.link(Link::Branch(asked, yes), Some(init))?;
                flow.link(Link::Entry(talk), Some(asked))?;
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

/// The archive `data` (at `rel`) with every stone's line naming one of
/// `hints`. `labels` maps each item to its name's label.
pub(crate) fn language(
    data: &[u8],
    rel: &str,
    hints: &[Hint],
    labels: &HashMap<&str, String>,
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
        let area = match &hint.place {
            Place::Area(a) => word(&areas, a).unwrap_or_else(|| pretty(a)),
            Place::Words(words) => words.clone(),
        };
        let item = (labels.get(hint.item.as_str()))
            .and_then(|l| word(&pouch, l))
            .unwrap_or_else(|| pretty(&hint.item));
        let parts = paged(&msbt, &line(rel, &area, &item));
        msbt.set(stone, &parts)?;
    }
    replace_file(data, &path, &msbt.to_binary())
}

/// The archive `data` (at `rel`) with each dedicated hint's vanilla line
/// replaced by this seed's answer, in the frame its language gets. `labels`
/// maps each item to its name's label.
pub(crate) fn spoken(
    data: &[u8],
    rel: &str,
    hints: &[Dedicated],
    labels: &HashMap<&str, String>,
) -> Result<Vec<u8>> {
    let (pouch, areas) = worded(data, rel)?;
    let mut data = data.to_vec();
    for hint in hints {
        let path = message(hint.spec.file);
        let file = {
            let sarc = Sarc::new(&data).with_context(|| format!("reading {rel}"))?;
            (sarc.get_data(&path))
                .with_context(|| format!("{rel} has no {path}"))?
                .to_vec()
        };
        let mut msbt = Msbt::parse(&file)?;
        let area = word(&areas, &hint.area).unwrap_or_else(|| pretty(&hint.area));
        let item = (labels.get(hint.item.as_str()))
            .and_then(|l| word(&pouch, l))
            .unwrap_or_else(|| pretty(&hint.item));
        let line = voiced(hint.spec, &item, &area, text::is_english(rel));
        for label in hint.spec.labels {
            msbt.set(label, &paged(&msbt, &line))?;
        }
        data = replace_file(&data, &path, &msbt.to_binary())?;
    }
    Ok(data)
}

/// A dedicated hint's message file, in an archive.
fn message(file: &Name) -> String {
    format!("EventFlowMsg/{file}.msbt")
}

/// The line a dedicated hint reads: our frame filled in for an English
/// archive, and the two names alone everywhere else.
fn voiced(spec: &Spec, item: &str, area: &str, english: bool) -> String {
    match english {
        true => spec.frame.replace("{item}", item).replace("{area}", area),
        false => format!("{item}:\n{area}"),
    }
}

/// The archive's item names and area names, each by its label.
fn worded(data: &[u8], rel: &str) -> Result<(HashMap<String, String>, HashMap<String, String>)> {
    let sarc = Sarc::new(data).with_context(|| format!("reading {rel}"))?;
    let get = |path: &str| {
        sarc.get_data(path)
            .with_context(|| format!("{rel} has no {path}"))
    };
    Ok((messages(get(ITEMS)?)?, messages(get(AREAS)?)?))
}

/// `names`' word for `label`, when it has one.
fn word(names: &HashMap<String, String>, label: &str) -> Option<String> {
    names.get(label).filter(|n| !n.is_empty()).cloned()
}

/// A stone's line: a sentence in English, the two names alone otherwise.
fn line(rel: &str, area: &str, item: &str) -> String {
    match text::is_english(rel) {
        true => format!("They say that {area}\nhides {item}."),
        false => format!("{area}:\n{item}"),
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

/// `text`'s lines wrapped to [`WIDEST`], [`PER_PAGE`] to a page, a page
/// break between pages. A line that fits keeps its one page.
fn paged(msbt: &Msbt, text: &str) -> Vec<Part> {
    let lines: Vec<String> = text.lines().flat_map(wrapped).collect();
    let pages = lines.chunks(PER_PAGE).map(|p| Part::Text(p.join("\n")));
    let page = msbt.tag(PAGE.0, PAGE.1);
    let mut parts = Vec::new();
    for p in pages {
        if !parts.is_empty() {
            parts.push(page.clone());
        }
        parts.push(p);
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
    use crate::known::{flag, item};

    #[test]
    fn a_stone_marks_itself_read_then_reads_its_line_and_nothing_else() {
        let Some(romfs) = dev_dump() else { return };
        let cases = cases(&romfs).unwrap();
        let mut rewrites = Rewrites::new();
        quiet(&romfs, &mut rewrites, &cases, StoneHints::Always).unwrap();
        let flow = ounce_formats::Flowchart::parse(&rewrites[&flows::rel(FLOW)])
            .unwrap()
            .unwrap();
        let talk = flow.entry_points.iter().find(|ep| ep.name == "Talk");
        let init = talk.unwrap().main.unwrap();
        let next = |e: u16| match &flow.events[e as usize].kind {
            EventKind::SubFlow { next, .. } | EventKind::Action { next, .. } => *next,
            kind => panic!("{kind:?} has no next"),
        };
        let read = flows::only(&flow, READ).unwrap();
        let which = next(init).unwrap();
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
            assert_eq!(next(at), Some(read), "{name}");
        }
        // The unnamed stones read their line alone.
        assert_eq!(arms.iter().find(|a| a.0 == STONES as u32).unwrap().1, read);
        assert_eq!(next(read), None);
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
            place,
            item: item::HAMMER.to_string(),
            hash: None,
        };
        let hints = [
            hint(Place::Area(flag::KOKIRI_FOREST.to_string())),
            hint(Place::Words("Fake Pot 3 (Fake Player)".into())),
        ];
        let item = crate::names::name_label(&romfs, item::HAMMER).unwrap();
        let labels = HashMap::from([(item::HAMMER.get(), item.unwrap())]);
        let rels = text::archives(&romfs).unwrap();
        assert_eq!(rels.len(), 16);
        for rel in rels {
            let data = language(&romfs.read(&rel).unwrap(), &rel, &hints, &labels).unwrap();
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
            place: Place::Words(place.clone()),
            item: item::HAMMER.to_string(),
            hash: None,
        }];
        let item = crate::names::name_label(&romfs, item::HAMMER).unwrap();
        let labels = HashMap::from([(item::HAMMER.get(), item.unwrap())]);
        let rel = (text::archives(&romfs).unwrap().into_iter())
            .find(|r| r.contains("USen"))
            .unwrap();
        let data = language(&romfs.read(&rel).unwrap(), &rel, &hints, &labels).unwrap();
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
    fn each_stone_names_its_hint_in_turn_and_repeats() {
        let names: Vec<String> = (1..=5).map(|i| format!("FakeStone_{i}")).collect();
        let hint = |place, item: &str, hash| Hint {
            place,
            item: item.into(),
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
        let stones = on_stones(&names, &hints, named, named);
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
        assert!(on_stones(&names, &[], named, named).is_empty(), "hints off");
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
    fn hints_name_wanted_items_only_and_follow_the_seed() {
        needs_names!();
        let spot = |hash: u64, item: &str| Spot {
            hash,
            area: format!("Area{hash}"),
            item: item.into(),
            ..Default::default()
        };
        let spots: Vec<Spot> = (0..60)
            .map(|h| spot(h, if h % 2 == 0 { item::HOOKSHOT } else { "Item_A" }))
            .collect();
        let wanted = BTreeSet::from([item::HOOKSHOT.get()]);
        let none: BTreeSet<&str> = BTreeSet::new();
        let hints = choose(&spots, &wanted, &none, 7);
        assert_eq!(hints.len(), 30);
        assert!(hints.iter().all(|h| h.item == item::HOOKSHOT));
        assert!(hints.iter().all(|h| h.hash.is_some_and(|h| h % 2 == 0)));
        assert_eq!(hints, choose(&spots, &wanted, &none, 7));
        assert_ne!(hints, choose(&spots, &wanted, &none, 8));
        // An item a dedicated hint already named stays off the stones.
        let named = BTreeSet::from([item::HOOKSHOT.get()]);
        assert!(choose(&spots, &wanted, &named, 7).is_empty());
    }

    /// A seed with the Hookshot in Kokiri Forest, and its diary hint.
    fn diary() -> (Vec<Spot>, Vec<Dedicated>) {
        let spots = vec![Spot {
            hash: 7,
            area: flag::KOKIRI_FOREST.to_string(),
            item: item::HOOKSHOT.to_string(),
            ..Default::default()
        }];
        let on = BTreeSet::from([crate::settings::DAMPES_DIARY.to_owned()]);
        (spots.clone(), dedicated(&spots, &on))
    }

    #[test]
    fn the_diary_hint_follows_the_hookshot_and_its_own_setting() {
        needs_names!();
        let (spots, answered) = diary();
        assert_eq!(answered.len(), 1);
        assert_eq!(answered[0].item, item::HOOKSHOT.get());
        assert_eq!(answered[0].area, flag::KOKIRI_FOREST.get());
        assert_eq!(answered[0].hash, Some(7));
        assert_eq!(named(&answered), BTreeSet::from([item::HOOKSHOT.get()]));
        // Off, it says nothing.
        assert!(dedicated(&spots, &BTreeSet::new()).is_empty());
        // And with the Hookshot out of the pool, its setting says nothing.
        let none = Spot {
            item: item::HAMMER.to_string(),
            ..spots[0].clone()
        };
        let on = BTreeSet::from([crate::settings::DAMPES_DIARY.to_owned()]);
        assert!(dedicated(&[none], &on).is_empty());
    }

    #[test]
    fn the_diary_frame_names_the_item_and_where_it_is() {
        let spec = &SPECS[0];
        assert_eq!(
            voiced(spec, "Hookshot", "Kokiri Forest", true),
            "Whoever reads this: the Hookshot I keep waits in Kokiri Forest.\n--Dampé"
        );
        assert_eq!(
            voiced(spec, "Hookshot", "Kokiri Forest", false),
            "Hookshot:\nKokiri Forest"
        );
    }

    #[test]
    fn every_dedicated_hint_takes_over_a_line_the_dump_has() {
        let Some(romfs) = dev_dump() else { return };
        for rel in text::archives(&romfs).unwrap() {
            let data = romfs.read(&rel).unwrap();
            let sarc = Sarc::new(&data).unwrap();
            for spec in SPECS {
                let path = message(spec.file);
                let Ok(msbt) = Msbt::parse(sarc.get_data(&path).unwrap()) else {
                    panic!("{rel} has no readable {path}");
                };
                for label in spec.labels {
                    assert!(msbt.get(label).unwrap().is_some(), "{rel} has no {label}");
                }
            }
        }
    }

    #[test]
    fn the_diary_names_where_this_seeds_hookshot_is() {
        let Some(romfs) = dev_dump() else { return };
        let (_, answered) = diary();
        let name = crate::names::name_label(&romfs, item::HOOKSHOT.get()).unwrap();
        let labels = HashMap::from([(item::HOOKSHOT.get(), name.unwrap())]);
        let want = voiced(&SPECS[0], "Hookshot", "Kokiri Forest", true);
        for rel in text::archives(&romfs).unwrap() {
            let data = romfs.read(&rel).unwrap();
            let label = SPECS[0].labels[0];
            let before = said(&data, DIARY, label);
            let after = said(
                &spoken(&data, &rel, &answered, &labels).unwrap(),
                DIARY,
                label,
            );
            assert_ne!(after, before, "{rel}");
            if text::is_english(&rel) {
                let flat = |s: &str| s.replace(['\n', ' '], "");
                assert_eq!(flat(&after), flat(&want), "{after}");
            } else {
                assert!(after.contains('\n'), "{after}");
            }
        }
    }

    #[test]
    fn no_dedicated_hint_leaves_the_page_as_the_game_wrote_it() {
        let Some(romfs) = dev_dump() else { return };
        let rel = (text::archives(&romfs).unwrap().into_iter())
            .find(|r| r.contains("USen"))
            .unwrap();
        let data = romfs.read(&rel).unwrap();
        assert_eq!(spoken(&data, &rel, &[], &HashMap::new()).unwrap(), data);
    }

    #[test]
    fn the_gate_choice_asks_link_for_the_right_thing() {
        let Some(romfs) = dev_dump() else { return };
        let cases = cases(&romfs).unwrap();
        let read = |gate| {
            let mut rewrites = Rewrites::new();
            quiet(&romfs, &mut rewrites, &cases, gate).unwrap();
            ounce_formats::Flowchart::parse(&rewrites[&flows::rel(FLOW)])
                .unwrap()
                .unwrap()
        };
        let mask = actor::ARMOR_CHILD_MASK_TRUTH.get();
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
        let EventKind::Switch { cases: arms, .. } = &flow.events[asked as usize].kind else {
            panic!("no query on the pouch");
        };
        assert_eq!(arms.iter().find(|(a, _)| *a == 0).unwrap().1, init(&flow));
        let navi = arms.iter().find(|(a, _)| *a == 1).unwrap().1;
        assert!(talked(&flow, navi), "no gem still gets {navi}, not a talk");
        // The read still ends at the stone's line.
        let read = flows::only(&flow, READ).unwrap();
        assert_eq!(
            next(&flow, init(&flow)),
            Some(flows::only(&flow, WHICH).unwrap())
        );
        assert_eq!(next(&flow, read), None);
    }

    /// The event `flow`'s `Talk` entry starts at.
    fn talk(flow: &Flowchart) -> u16 {
        (flow.entry_points.iter())
            .find(|ep| ep.name == "Talk")
            .unwrap()
            .main
            .unwrap()
    }

    /// The call that starts a stone's read.
    fn init(flow: &Flowchart) -> u16 {
        (0u16..)
            .zip(&flow.events)
            .find(|(_, e)| {
                matches!(&e.kind, EventKind::SubFlow { flowchart, entry_point, .. }
                    if flowchart == INIT.0 && entry_point == INIT.1)
            })
            .map(|(i, _)| i)
            .unwrap()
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

    /// What event `at` goes to next.
    fn next(flow: &Flowchart, at: u16) -> Option<u16> {
        match &flow.events[at as usize].kind {
            EventKind::SubFlow { next, .. } | EventKind::Action { next, .. } => *next,
            kind => panic!("{kind:?} has no next"),
        }
    }

    /// The text a label holds in the archive `data`, at message file `file`.
    fn said(data: &[u8], file: &Name, label: &str) -> String {
        let sarc = Sarc::new(data).unwrap();
        let path = message(file);
        let msbt = Msbt::parse(sarc.get_data(&path).unwrap()).unwrap();
        let parts = msbt.get(label).unwrap().unwrap();
        (parts.iter())
            .filter_map(|p| match p {
                Part::Text(t) => Some(t.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}
