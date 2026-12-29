//! Hearing a dedicated hint: each teller's lines set its read Bool, for the
//! tracker and the menu to show what it said.

use std::collections::BTreeSet;

use anyhow::Result;
use ounce_formats::Flowchart;

use super::super::read_flag;
use super::{Dedicated, Said};
use crate::flows::{self, Bools, Rewrites, string};
use crate::known::{FlowName, Name, flow};

/// The flow a flow with no Bool set of its own borrows one from, as the
/// signs' reads do.
const WOOD: &FlowName = flow::SIGNBOARD_WOOD;

/// The read Bool of each teller of `hints`, once.
pub fn flags(hints: &[Dedicated]) -> BTreeSet<String> {
    (hints.iter()).map(|h| read_flag(h.line.by.name)).collect()
}

/// Each line of `hints` sets its teller's read Bool, then goes on as it did.
/// It's set before the line, as a talk that asks Link something is read by
/// the event after it. Run once every line stands where it stays.
pub fn mark(rewrites: &mut Rewrites, hints: &[Dedicated]) -> Result<()> {
    if hints.is_empty() {
        return Ok(());
    }
    let wood = Bools::load(&rewrites.flow(WOOD)?)?;
    let mut done = BTreeSet::new();
    for hint in hints {
        let (file, label) = (hint.spec.file, hint.line.at.label());
        // Lines that share a label are one talk.
        if !done.insert((file.get(), label)) {
            continue;
        }
        let name = read_flag(hint.line.by.name);
        let (Said::In(of) | Said::At(of, _)) = hint.spec.said;
        rewrites.edit(of, |flow| {
            let bools = Bools::load(flow);
            let bools = bools.as_ref().unwrap_or(&wood);
            match hint.spec.said {
                Said::In(_) => {
                    for talk in talks(flow, file, label) {
                        let into = flow.links_to(talk);
                        let mark = bools.set(flow, string(&name), Some(talk))?;
                        flow.link_all(into, Some(mark))?;
                    }
                }
                Said::At(_, entry) => {
                    let first = flow.start(entry)?;
                    let mark = bools.set(flow, string(&name), Some(first))?;
                    flow.set_start(entry, Some(mark))?;
                }
            }
            Ok(())
        })?;
    }
    Ok(())
}

/// The talks of `flow` saying the line at `label` of message file `file`.
fn talks(flow: &Flowchart, file: &Name, label: &str) -> Vec<u16> {
    let line = format!("EventFlowMsg/{file}:{label}");
    flows::talking(flow, |id| id == line)
}

#[cfg(test)]
mod tests {
    use ounce_formats::Link;

    use super::super::{SPECS, tests::diary};
    use super::*;
    use crate::flows::{GAME_DATA, SET_BOOL};
    use crate::game::dev_dump;
    use crate::{altar, boss_doors, castle_sheik, mido, trial_doors};

    /// Every line there is, each with the diary's answer.
    fn every() -> Vec<Dedicated> {
        let (_, answered) = diary();
        let lines = SPECS
            .iter()
            .flat_map(|s| s.lines.iter().map(move |l| (s, l)));
        lines
            .map(|(spec, line)| Dedicated {
                spec,
                line,
                ..answered[0].clone()
            })
            .collect()
    }

    /// Whatever leads to a line sets its teller's Bool first, wherever its
    /// flow says it.
    #[test]
    fn every_line_is_heard_before_it_s_said() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new(&romfs);
        altar::ask(&mut rewrites).unwrap();
        mido::ask(&mut rewrites).unwrap();
        castle_sheik::ask(&mut rewrites).unwrap();
        trial_doors::ask(&mut rewrites).unwrap();
        boss_doors::ask(&mut rewrites).unwrap();
        let hints = every();
        mark(&mut rewrites, &hints).unwrap();
        for hint in &hints {
            let (file, label) = (hint.spec.file, hint.line.at.label());
            let (Said::In(of) | Said::At(of, _)) = hint.spec.said;
            let f = rewrites.flow(of).unwrap();
            let sets = flows::running_on(&f, SET_BOOL, GAME_DATA, &read_flag(hint.line.by.name));
            if let Said::At(_, entry) = hint.spec.said {
                assert!(sets.contains(&f.start(entry).unwrap()), "{file}:{label}");
                continue;
            }
            let said = talks(&f, file, label);
            assert!(!said.is_empty(), "{of} never says {file}:{label}");
            for link in said.iter().flat_map(|&at| f.links_to(at)) {
                let Link::Next(from) = link else {
                    panic!("{file}:{label} is said from {link:?}")
                };
                assert!(sets.contains(&from), "{file}:{label} is said from #{from}");
            }
        }
    }

    /// Lines sharing a label are one talk, so its Bool is set once.
    #[test]
    fn a_shared_line_is_marked_once() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new(&romfs);
        altar::ask(&mut rewrites).unwrap();
        let hints = every();
        mark(&mut rewrites, &hints).unwrap();
        let f = rewrites.flow(altar::FLOW).unwrap();
        for label in [altar::STONES, altar::MEDALLIONS] {
            let hint = (hints.iter()).find(|h| h.line.at.label() == label).unwrap();
            let sets = flows::running_on(&f, SET_BOOL, GAME_DATA, &read_flag(hint.line.by.name));
            assert_eq!(sets.len(), talks(&f, altar::FILE, label).len());
        }
    }

    #[test]
    fn a_seed_with_no_hint_touches_no_flow() {
        let mut rewrites = Rewrites::of([]);
        mark(&mut rewrites, &[]).unwrap();
        assert!(flags(&[]).is_empty());
    }
}
