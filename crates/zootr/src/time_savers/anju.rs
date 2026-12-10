//! Anju wants one cucco. Her pen's logic graph compares the cuccos inside
//! with a constant 7 and sets the all-in Bool on equal: the constant goes
//! to 1. Her flow counts the ones left from 7 for her lines, and asks
//! whether none is in yet against 7: both go to 1 too. With 2 or more in
//! the pen, neither the set nor the clear fires, so the Bool keeps its
//! true. A cucco that leaves un-counts at once, as in the game. Two
//! cuccos landing in one tick take the pen from 0 to 2 past the 1: the
//! Bool stays unset until one leaves and the pen holds 1 again. Her
//! English lines asking for all seven, and thanking for them, ask for one
//! and thank for one. She still says seven flew off.

use std::sync::LazyLock;

use anyhow::{Result, bail};
use ounce_formats::ainb::{File, Graph, Value};
use ounce_formats::{ModBuilder, Romfs};

use super::{SET_INT, revalue};
use crate::flows::{self, Rewrites};
use crate::graphs::logic;
use crate::known::{Name, actor, field, flag, flow, map};
use crate::text::{Copies, CopyLine, Says};

/// The game's count: every cucco in the pen.
const ALL: i32 = 7;
/// The count with the toggle on.
const ONE: i32 = 1;

/// Her count and her "none in yet" question start from one.
pub(super) fn flow(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    flows::edit(romfs, rewrites, flow::MINIGAME_CATCH_CUCCO, |f| {
        let left = flag::NPC_HYLIA_049_CHILD_HOW_MANY_CUCCOS;
        revalue(f, SET_INT, left, ALL, ONE)?;
        revalue(f, flows::IS_INT, left, ALL, ONE)
    })
}

/// Her message file.
static FILE: LazyLock<String> =
    LazyLock::new(|| format!("{}/{}", field::EVENT_FLOW_MSG, actor::NPC_HYLIA_049_CHILD));

/// Her lines about the seven, as runs of words `(old, new)`.
const REWORDED: [(&Name, &[(&str, &str)]); 3] = [
    // "If you bring back just one of my cuccos, I'll reward you with a
    // nice empty bottle!"
    (
        field::TALK_21,
        &[
            ("If you find and return all ", "If you bring back just "),
            ("seven", "one"),
            (
                " cuccos for me, I'll\nreward you with a nice ",
                " of my cuccos, I'll\nreward you with a nice ",
            ),
        ],
    ),
    // "...Think you could catch just one and bring it back here?"
    (
        field::TALK_21_1,
        &[(
            " Think you\ncould catch every last one of them and bring 'em\nback here?",
            " Think you could catch just one and bring it\nback here?",
        )],
    ),
    // "One of my darling cuccos is back!"
    (
        field::TALK_40,
        &[
            ("All ", ""),
            ("seven", "One"),
            (
                " of my darling cuccos are back! I was so\nworried about these feathery scamps!",
                " of my darling cuccos is back! I was so\nworried about these feathery scamps!",
            ),
        ],
    ),
];

/// Her lines asking for one cucco and thanking for one.
pub(super) fn captions() -> Copies<'static> {
    reworded(&REWORDED)
}

/// `lines` as her file's reworded lines, leaving out each whose label the
/// dump's names lack: 1.0.0's text has no Talk_21_1 to reword.
fn reworded(lines: &[(&Name, &'static [(&'static str, &'static str)])]) -> Copies<'static> {
    let line = |&(label, runs): &(&Name, _)| {
        let label = label.find()?;
        Some(CopyLine {
            label: label.into(),
            sources: vec![label.into()],
            says: Says::Reworded(runs),
        })
    };
    Copies {
        file: FILE.as_str(),
        new: lines.iter().filter_map(line).collect(),
    }
}

/// Writes the pen's graph wanting one cucco.
pub(super) fn write(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    let path = logic(map::MINI_GAME_CATCH_CUCCO_C69B);
    builder.write(&path, &one(&romfs.read(&path)?)?)
}

/// `module`, the pen's graph, with its count at one.
fn one(module: &[u8]) -> Result<Vec<u8>> {
    let at = counter(&Graph::parse(module)?)?;
    let mut f = File::parse(module)?;
    f.set_input(at, field::INT_A.get(), &Value::Int(ONE))?;
    f.to_bytes()
}

/// The pen's one comparison of a count with a constant [`ALL`].
fn counter(g: &Graph) -> Result<usize> {
    let all = |n: &ounce_formats::ainb::Node| {
        (n.inputs.iter()).any(|i| {
            i.name == field::INT_A.get() && i.sources.is_empty() && i.value == Value::Int(ALL)
        })
    };
    let found: Vec<usize> = (g.nodes.iter().enumerate())
        .filter(|(_, n)| n.name == field::OPERATE_COMPARE_INT.get() && all(n))
        .map(|(i, _)| i)
        .collect();
    match found[..] {
        [at] => Ok(at),
        _ => bail!(
            "the pen compares {} counts with {ALL}, not one",
            found.len()
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{FAKE, dealt, written};
    use super::super::walk::Walk;
    use super::*;
    use crate::known::item;
    use crate::settings::ANJU_ONE_CUCCO;

    /// The count's input of node `at`.
    fn count(g: &Graph, at: usize) -> &ounce_formats::ainb::Input {
        let inputs = g.nodes[at].inputs.iter();
        inputs
            .into_iter()
            .find(|i| i.name == field::INT_A.get())
            .unwrap()
    }

    #[test]
    fn the_pen_wants_one_cucco() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let vanilla = romfs.read(&logic(map::MINI_GAME_CATCH_CUCCO_C69B)).unwrap();
        let was = Graph::parse(&vanilla).unwrap();
        let at = counter(&was).unwrap();
        let bytes = one(&vanilla).unwrap();
        ounce_formats::ainb::check(&bytes).unwrap();
        let now = Graph::parse(&bytes).unwrap();
        assert_eq!(was.nodes.len(), now.nodes.len());
        assert_eq!(count(&now, at).value, Value::Int(ONE));
        assert!(count(&now, at).sources.is_empty());
        // The count of cuccos in the pen it compares with, as before.
        let other = |g: &Graph| {
            g.nodes[at]
                .inputs
                .iter()
                .find(|i| i.name != field::INT_A.get())
                .cloned()
        };
        assert_eq!(
            other(&was).map(|i| i.sources),
            other(&now).map(|i| i.sources)
        );
        assert!(counter(&now).is_err());
    }

    /// A pass through her talk with one cucco in the pen, which the graph
    /// marks all in when it wants one: the cuccos left, and what she gives.
    fn one_in(flow: &ounce_formats::Flowchart) -> (i32, Vec<u16>, Vec<u16>) {
        held_in(flow, 1)
    }

    /// A pass through her talk with `n` cuccos in the pen, marked all in.
    fn held_in(flow: &ounce_formats::Flowchart, n: i32) -> (i32, Vec<u16>, Vec<u16>) {
        let mut walk = Walk::new(flow);
        let pen = flag::MINI_GAME_CATCH_CUCCO_IN_FENCE_COUNT.get();
        walk.ints.insert(pen.into(), n);
        let all_in = flag::NPC_HYLIA_049_CHILD_CUCCO06_IS_IN_THE_CAGE.get();
        walk.bools.insert(all_in.into());
        walk.run(flow::READY_NPC_HYLIA_049_CAGE_TALK);
        let left = flag::NPC_HYLIA_049_CHILD_HOW_MANY_CUCCOS.get();
        (walk.ints[left], walk.given(item::BOTTLE), walk.given(FAKE))
    }

    #[test]
    fn with_one_cucco_in_she_counts_none_left_and_gives_the_check() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (left, bottle, _) = one_in(&written(
            &romfs,
            &[ANJU_ONE_CUCCO],
            flow::MINIGAME_CATCH_CUCCO,
        ));
        assert_eq!(left, 0);
        assert_eq!(bottle.len(), 1);
        // More than one in, past the 1 the graph marks at: still the check.
        let more = written(&romfs, &[ANJU_ONE_CUCCO], flow::MINIGAME_CATCH_CUCCO);
        assert_eq!(held_in(&more, 3).1.len(), 1, "three in");
        let (left, _, _) = one_in(&flows::timeline(&romfs, flow::MINIGAME_CATCH_CUCCO).unwrap());
        assert_eq!(left, 6, "the game's count");
        // The gift still finds its grant.
        let (_, bottle, fake) = one_in(&dealt(&romfs, &[ANJU_ONE_CUCCO], "Anju"));
        assert!(bottle.is_empty());
        assert_eq!(fake.len(), 1);
    }

    /// Her line `label` in the archive `rel` as a seed with the toggle on
    /// writes it, and as the game has it: its words and its tags.
    fn line(romfs: &ounce_formats::Romfs, rel: &str, label: &str) -> [(String, usize); 2] {
        let data = romfs.read(rel).unwrap();
        let written = crate::text::copied(&data, rel, &captions()).unwrap();
        let path = format!("{}.msbt", *FILE);
        let read = |data: &[u8]| {
            let sarc = roead::sarc::Sarc::new(data).unwrap();
            let msbt = ounce_formats::Msbt::parse(sarc.get_data(&path).unwrap()).unwrap();
            // A language without the line has nothing to keep.
            let parts = msbt.get(label).unwrap().unwrap_or_default();
            let words = (parts.iter()).filter_map(|p| match p {
                ounce_formats::Part::Text(t) => Some(t.as_str()),
                ounce_formats::Part::Tag(_) => None,
            });
            let tags = parts
                .iter()
                .filter(|p| matches!(p, ounce_formats::Part::Tag(_)));
            (words.collect(), tags.count())
        };
        [read(&written), read(&data)]
    }

    #[test]
    fn her_english_lines_ask_for_one_and_others_keep_theirs() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let archives = crate::text::archives(&romfs).unwrap();
        let english: Vec<&String> = archives
            .iter()
            .filter(|r| crate::text::is_english(r))
            .collect();
        assert!(!english.is_empty());
        for rel in &archives {
            let said = |label: &Name| line(&romfs, rel, label.get());
            let [(asks, asks_tags), (was, was_tags)] = said(field::TALK_21);
            assert_eq!(asks_tags, was_tags, "{rel}: her voice and colors stay");
            if !english.contains(&rel) {
                assert_eq!(asks, was, "{rel}");
                continue;
            }
            assert!(
                asks.contains("If you bring back just one of my cuccos, I'll\nreward you"),
                "{asks}"
            );
            // 1.0.0's text has no second asking.
            let [(more, _), (had, _)] = said(field::TALK_21_1);
            assert!(
                had.is_empty()
                    || more.ends_with("Think you could catch just one and bring it\nback here?"),
                "{more}"
            );
            let [(thanks, _), _] = said(field::TALK_40);
            assert!(
                thanks.starts_with("One of my darling cuccos is back!"),
                "{thanks}"
            );
            let [(flew, _), (was, _)] = said(field::TALK_19);
            assert_eq!(flew, was, "seven did fly off");
        }
    }

    #[test]
    fn a_line_the_dumps_names_lack_is_left_out() {
        if crate::game::dev_dump().is_none() {
            return;
        }
        // A hash no name of the game's has.
        let missing = Name(0x0123_4567_89ab_cdef);
        assert_eq!(missing.find(), None);
        let runs: &[(&str, &str)] = &[("seven", "one")];
        let copies = reworded(&[(&missing, runs), (field::TALK_21, runs)]);
        let labels: Vec<&str> = copies.new.iter().map(|l| l.label.as_str()).collect();
        assert_eq!(labels, [field::TALK_21.get()]);
    }
}
