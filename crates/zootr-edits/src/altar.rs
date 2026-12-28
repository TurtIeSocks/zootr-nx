//! The Temple of Time's altar reads a line of its own to each age, for the
//! Altar Hint to add its pages to: the stones' to child Link, the medallions'
//! to adult Link. Each starts as a copy of the game's one line, so an altar
//! with no page to add reads as it always did.

use std::sync::LazyLock;

use anyhow::{Result, ensure};
use ounce_formats::Flowchart;

use crate::blue_warps::{self, IS_CHILD};
use crate::flows::{self, Model, Rewrites, string};
use crate::known::{ActorName, EntryName, FlowName, Name, actor, entry, field, flow};
use crate::text::{Copies, CopyLine, Says};

/// The line child Link reads, which the stones' hints add to.
pub const STONES: &str = "Rando_AltarStones";
/// The line adult Link reads, which the medallions' hints add to.
pub const MEDALLIONS: &str = "Rando_AltarMedallions";
/// The game's line for both ages.
const SOURCE: &Name = field::TEMPLE_OF_TIME_000;

/// The message file they're in, the signs' own.
pub const FILE: &FlowName = flow::SIGNBOARD_WOOD;
static TEXT: LazyLock<String> = LazyLock::new(|| format!("EventFlowMsg/{FILE}"));

/// The flow that reads it.
pub const FLOW: &FlowName = flow::DOOR_OF_TIME;
const READ: (&ActorName, &EntryName) = (actor::SIGN_BOARD_EVENT_STARTER, entry::EVENT_TALK);

/// Each read of the altar asks Link's age and says that age's line. Before
/// the signs, whose altar runs a copy of this.
pub fn ask(rewrites: &mut Rewrites) -> Result<()> {
    let warps = flows::timeline(rewrites.romfs(), blue_warps::FLOW)?;
    let is_child = Model::first(&warps, IS_CHILD)?;
    rewrites.edit(FLOW, |f| split(f, &is_child))
}

fn split(f: &mut Flowchart, is_child: &Model) -> Result<()> {
    let reads = flows::running_on(f, READ, field::MESSAGE_ID, &message(SOURCE.get()));
    ensure!(!reads.is_empty(), "nothing in {FLOW} reads the altar");
    for child in reads {
        let into = f.links_to(child);
        let adult = f.push(f.events[child as usize].kind.clone());
        for (at, label) in [(child, STONES), (adult, MEDALLIONS)] {
            let params = flows::params_mut(&mut f.events[at as usize].kind);
            flows::set(params, field::MESSAGE_ID, string(&message(label)))?;
        }
        let asks = is_child.ask(f, [], child, adult)?;
        f.link_all(into, Some(asks))?;
    }
    Ok(())
}

/// How a flow names the line at `label`.
fn message(label: &str) -> String {
    format!("{}:{label}", *TEXT)
}

/// Both lines, as the game's until a hint adds to them.
pub fn captions() -> Copies<'static> {
    let line = |label: &str| CopyLine {
        label: label.into(),
        sources: vec![SOURCE.to_string()],
        says: Says::Source,
    };
    Copies {
        file: &TEXT,
        new: [STONES, MEDALLIONS].map(line).into(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use ounce_formats::Link;

    use super::*;
    use crate::game::dev_dump;

    /// Every way to the altar's read goes by Link's age, to that age's line
    /// alone, and on as the game's read did.
    #[test]
    fn each_age_reads_its_own_line() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new(&romfs);
        let reads = |f: &Flowchart, label: &str| {
            flows::running_on(f, READ, field::MESSAGE_ID, &message(label))
        };
        let nexts = |f: &Flowchart, label: &str| -> BTreeSet<Option<u16>> {
            reads(f, label).into_iter().map(|at| f.next(at)).collect()
        };
        let game = rewrites.flow(FLOW).unwrap();
        ask(&mut rewrites).unwrap();
        let f = rewrites.flow(FLOW).unwrap();
        assert!(reads(&f, SOURCE.get()).is_empty());
        for (case, label) in [(0, STONES), (1, MEDALLIONS)] {
            assert_eq!(nexts(&f, label), nexts(&game, SOURCE.get()), "{label}");
            for at in reads(&f, label) {
                let links = f.links_to(at);
                assert!(!links.is_empty(), "nothing reads {label}");
                for link in links {
                    let Link::Branch(ask, i) = link else {
                        panic!("{label} is read by {link:?}")
                    };
                    assert_eq!(i, case, "{label}");
                    assert!(flows::running(&f, IS_CHILD).contains(&ask));
                }
            }
        }
    }
}
