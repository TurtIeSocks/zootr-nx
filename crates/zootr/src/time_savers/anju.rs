//! Anju wants one cucco. Her pen's logic graph compares the cuccos inside
//! with a constant 7 and sets the all-in Bool on equal: the constant goes
//! to 1. Her flow counts the ones left from 7 for her lines, and asks
//! whether none is in yet against 7: both go to 1 too. With 2 or more in
//! the pen, neither the set nor the clear fires, so the Bool keeps its
//! true. A cucco that leaves un-counts at once, as in the game.

use anyhow::{Result, bail};
use ounce_formats::ainb::{File, Graph, Value};
use ounce_formats::{ModBuilder, Romfs};

use super::{SET_INT, revalue};
use crate::flows::{self, Rewrites};
use crate::graphs::logic;
use crate::known::{field, flag, flow, map};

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
        let mut walk = Walk::new(flow);
        let pen = flag::MINI_GAME_CATCH_CUCCO_IN_FENCE_COUNT.get();
        walk.ints.insert(pen.into(), 1);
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
        let (left, _, _) = one_in(&flows::timeline(&romfs, flow::MINIGAME_CATCH_CUCCO).unwrap());
        assert_eq!(left, 6, "the game's count");
        // The gift still finds its grant.
        let (_, bottle, fake) = one_in(&dealt(&romfs, &[ANJU_ONE_CUCCO], "Anju"));
        assert!(bottle.is_empty());
        assert_eq!(fake.len(), 1);
    }
}
