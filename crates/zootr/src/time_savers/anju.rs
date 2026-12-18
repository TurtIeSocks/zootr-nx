//! Anju wants fewer cuccos. Her pen's logic graph compares the cuccos
//! inside with a constant 7: equal sets the all-in Bool, fewer clears it.
//! The constant goes to the seed's count. Her flow counts the ones left
//! from 7 for her lines, and asks whether none is in yet against 7: both
//! go to the count too. With more than it in the pen, neither the set nor
//! the clear fires, so the Bool keeps its true. A cucco that leaves
//! un-counts at once, as in the game. Two cuccos landing in one tick can
//! take the pen past the count: the Bool stays unset until one leaves and
//! the pen holds the count again. Her English lines asking for all seven,
//! and thanking for them, ask and thank for as many as she wants. She
//! still says seven flew off.

use std::sync::LazyLock;

use anyhow::{Result, bail};
use ounce_formats::ainb::{File, Graph, Value};
use ounce_formats::{ModBuilder, Romfs};

use super::{SET_INT, revalue};
use crate::flows::{self, Rewrites};
use crate::graphs::logic;
use crate::known::{Name, actor, field, flag, flow, map};
use crate::text::{Copies, CopyLine, Says};

/// The game's count: every cucco of hers.
pub(crate) const ALL: i32 = 7;

/// Her count and her "none in yet" question start from `n`.
pub(super) fn flow(romfs: &Romfs, rewrites: &mut Rewrites, n: i32) -> Result<()> {
    flows::edit(romfs, rewrites, flow::MINIGAME_CATCH_CUCCO, |f| {
        let left = flag::NPC_HYLIA_049_CHILD_HOW_MANY_CUCCOS;
        revalue(f, SET_INT, left, ALL, n)?;
        revalue(f, flows::IS_INT, left, ALL, n)
    })
}

/// Her message file.
static FILE: LazyLock<String> =
    LazyLock::new(|| format!("{}/{}", field::EVENT_FLOW_MSG, actor::NPC_HYLIA_049_CHILD));

/// Runs of a line's words, as `(old, new)`.
type Runs = &'static [(&'static str, &'static str)];

/// Her lines about the seven: the offer, the second asking, the thanks.
const LINES: [&Name; 3] = [field::TALK_21, field::TALK_21_1, field::TALK_40];

/// The offer, "If you bring back just two of my cuccos, I'll reward you
/// with a nice empty bottle!", for the number `$n`.
macro_rules! offer {
    ($n:literal) => {
        &[
            ("If you find and return all ", "If you bring back just "),
            ("seven", $n),
            (
                " cuccos for me, I'll\nreward you with a nice ",
                " of my cuccos, I'll\nreward you with a nice ",
            ),
        ]
    };
}

/// The second asking, for the number `$n` and the word `$them` for it.
macro_rules! asking {
    ($n:literal, $them:literal) => {
        &[(
            " Think you\ncould catch every last one of them and bring 'em\nback here?",
            concat!(
                " Think you\ncould catch just ",
                $n,
                " and bring ",
                $them,
                " back here?"
            ),
        )]
    };
}

/// [`LINES`] for two cuccos or more, `$n` and as a sentence starts it.
macro_rules! several {
    ($n:literal, $start:literal) => {
        [
            offer!($n),
            asking!($n, "'em"),
            &[("All ", ""), ("seven", $start)],
        ]
    };
}

/// [`LINES`] by the cuccos she wants, from one to one short of [`ALL`].
const REWORDED: [[Runs; LINES.len()]; ALL as usize - 1] = [
    [
        offer!("one"),
        asking!("one", "it"),
        &[
            ("All ", ""),
            ("seven", "One"),
            (
                " of my darling cuccos are back! I was so\nworried about these feathery scamps!",
                " of my darling cuccos is back! I was so\nworried about these feathery scamps!",
            ),
        ],
    ],
    several!("two", "Two"),
    several!("three", "Three"),
    several!("four", "Four"),
    several!("five", "Five"),
    several!("six", "Six"),
];

/// Her lines asking for `n` cuccos and thanking for them.
pub(super) fn captions(n: i32) -> Copies<'static> {
    let runs = REWORDED[n as usize - 1];
    reworded(&std::array::from_fn::<_, 3, _>(|i| (LINES[i], runs[i])))
}

/// `lines` as her file's reworded lines, leaving out each whose label the
/// dump's names lack: 1.0.0's text has no Talk_21_1 to reword.
fn reworded(lines: &[(&Name, Runs)]) -> Copies<'static> {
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

/// Writes the pen's graph wanting `n` cuccos.
pub(super) fn write(romfs: &Romfs, builder: &mut ModBuilder, n: i32) -> Result<()> {
    let path = logic(map::MINI_GAME_CATCH_CUCCO_C69B);
    builder.write(&path, &wanting(&romfs.read(&path)?, n)?)
}

/// `module`, the pen's graph, with its count at `n`.
fn wanting(module: &[u8], n: i32) -> Result<Vec<u8>> {
    let at = counter(&Graph::parse(module)?)?;
    let mut f = File::parse(module)?;
    f.set_input(at, field::INT_A.get(), &Value::Int(n))?;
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
    use crate::settings::{ANJU_CUCCOS, NewGame, Settings};

    /// A new game whose Anju wants `n`, as the setting reads.
    fn wants(n: i32) -> NewGame {
        let settings = Settings::from([(ANJU_CUCCOS.into(), n.into())]);
        NewGame::from_settings(&settings, &[]).unwrap()
    }

    /// The count's input of node `at`.
    fn count(g: &Graph, at: usize) -> &ounce_formats::ainb::Input {
        let inputs = g.nodes[at].inputs.iter();
        inputs
            .into_iter()
            .find(|i| i.name == field::INT_A.get())
            .unwrap()
    }

    #[test]
    fn the_pen_wants_the_count() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let vanilla = romfs.read(&logic(map::MINI_GAME_CATCH_CUCCO_C69B)).unwrap();
        let was = Graph::parse(&vanilla).unwrap();
        let at = counter(&was).unwrap();
        for n in 1..ALL {
            let bytes = wanting(&vanilla, n).unwrap();
            ounce_formats::ainb::check(&bytes).unwrap();
            let now = Graph::parse(&bytes).unwrap();
            assert_eq!(was.nodes.len(), now.nodes.len());
            assert_eq!(count(&now, at).value, Value::Int(n));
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
    }

    #[test]
    fn all_seven_writes_nothing() {
        assert_eq!(wants(ALL).anju_cuccos, None);
        assert_eq!(wants(3).anju_cuccos, Some(3));
        assert!(crate::time_savers::captions(&wants(ALL)).is_empty());
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut rewrites = Rewrites::default();
        crate::time_savers::flows(&romfs, &mut rewrites, &wants(ALL)).unwrap();
        assert!(rewrites.is_empty());
        crate::time_savers::flows(&romfs, &mut rewrites, &wants(3)).unwrap();
        let keys: Vec<&String> = rewrites.keys().collect();
        assert_eq!(keys, [&flows::rel(flow::MINIGAME_CATCH_CUCCO)]);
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
    fn with_the_count_in_she_counts_none_left_and_gives_the_check() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for n in 1..ALL {
            let flow = written(&romfs, &wants(n), flow::MINIGAME_CATCH_CUCCO);
            let (left, bottle, _) = held_in(&flow, n);
            assert_eq!((left, bottle.len()), (0, 1), "{n} wanted");
            // More in than the graph marks at: still the check.
            assert_eq!(held_in(&flow, ALL).1.len(), 1, "{n} wanted, all in");
        }
        let vanilla = flows::timeline(&romfs, flow::MINIGAME_CATCH_CUCCO).unwrap();
        assert_eq!(held_in(&vanilla, 1).0, 6, "the game's count");
        // The gift still finds its grant.
        let (_, bottle, fake) = held_in(&dealt(&romfs, &wants(3), "Anju"), 3);
        assert!(bottle.is_empty());
        assert_eq!(fake.len(), 1);
    }

    /// Her line `label` in the archive `rel` as a seed wanting `n` cuccos
    /// writes it, and as the game has it: its words and its tags.
    fn line(romfs: &ounce_formats::Romfs, rel: &str, label: &str, n: i32) -> [(String, usize); 2] {
        let data = romfs.read(rel).unwrap();
        let written = crate::text::copied(&data, rel, &captions(n)).unwrap();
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
    fn her_english_lines_ask_for_the_count_and_others_keep_theirs() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let archives = crate::text::archives(&romfs).unwrap();
        let english: Vec<&String> = archives
            .iter()
            .filter(|r| crate::text::is_english(r))
            .collect();
        assert!(!english.is_empty());
        let want = [
            (
                1,
                "just one of my cuccos, I'll\nreward you",
                "Think you\ncould catch just one and bring it back here?",
                "One of my darling cuccos is back!",
            ),
            (
                3,
                "just three of my cuccos, I'll\nreward you",
                "Think you\ncould catch just three and bring 'em back here?",
                "Three of my darling cuccos are back!",
            ),
        ];
        for (n, offer, asking, thanks) in want {
            for rel in &archives {
                let said = |label: &Name| line(&romfs, rel, label.get(), n);
                let [(asks, asks_tags), (was, was_tags)] = said(field::TALK_21);
                assert_eq!(asks_tags, was_tags, "{rel}: her voice and colors stay");
                if !english.contains(&rel) {
                    assert_eq!(asks, was, "{rel}");
                    continue;
                }
                assert!(asks.contains(offer), "{asks}");
                // 1.0.0's text has no second asking.
                let [(more, _), (had, _)] = said(field::TALK_21_1);
                assert!(had.is_empty() || more.ends_with(asking), "{more}");
                let [(thanked, _), _] = said(field::TALK_40);
                assert!(thanked.starts_with(thanks), "{thanked}");
                let [(flew, _), (was, _)] = said(field::TALK_19);
                assert_eq!(flew, was, "seven did fly off");
            }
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
        let runs: Runs = &[("seven", "one")];
        let copies = reworded(&[(&missing, runs), (field::TALK_21, runs)]);
        let labels: Vec<&str> = copies.new.iter().map(|l| l.label.as_str()).collect();
        assert_eq!(labels, [field::TALK_21.get()]);
    }
}
