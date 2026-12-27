//! A trap's get window: "FOOL!" alone. The window shows its two lines as
//! two talks, so before each caption talk that follows the get line, the
//! seed asks whether the window names a trap and steps over the caption
//! if it does. That covers `GetPouchContent`'s default window and every
//! inline grant a setting copied into its own flow ([`crate::grant`]).

use anyhow::{Context, Result, ensure};
use ounce_formats::{EventKind, Flowchart, Link};

use crate::flows::{self, IS_STRING, Model, Rewrites, param};
use crate::grant::{self, GET_LINES, POUCH};
use crate::known::{FlagName, FlowName, ItemName, field, flag, flow};

/// A vanilla flow that asks [`IS_STRING`], to copy.
const ASKS: &FlowName = flow::DISPLAY_SHOP;
/// The item the get window names.
const NAMED: &FlagName = flag::UI_MESSAGE_TARGET_ACTOR_NAME;

/// The two calls the check copies.
struct Models {
    is_string: Model,
    wait: Model,
}

impl Models {
    fn load(romfs: &ounce_romfs::Romfs) -> Result<Self> {
        Ok(Self {
            is_string: Model::first(&flows::timeline(romfs, ASKS)?, IS_STRING)?,
            wait: grant::frame(&flows::timeline(romfs, POUCH)?)?,
        })
    }
}

/// The talk at `e`'s message, if it is one.
fn says(flow: &Flowchart, e: u16) -> Option<&str> {
    match &flow.events[e as usize].kind {
        EventKind::Action { params, .. } => param(params, field::MESSAGE_ID),
        _ => None,
    }
}

/// Each get line talk in `flow` whose next is the caption talk.
fn windows(flow: &Flowchart) -> Vec<(u16, u16)> {
    (0u16..)
        .zip(&flow.events)
        .filter_map(|(e, event)| match event.kind {
            EventKind::Action {
                next: Some(next), ..
            } if says(flow, e) == Some(&GET_LINES[0])
                && says(flow, next) == Some(&GET_LINES[1]) =>
            {
                Some((e, next))
            }
            _ => None,
        })
        .collect()
}

/// Between `line` and `caption`, one question per name in `traps`: a
/// trap's window waits a frame and goes on past the caption.
fn step_over(
    flow: &mut Flowchart,
    models: &Models,
    traps: &[ItemName],
    (line, caption): (u16, u16),
) -> Result<()> {
    let EventKind::Action { next: after, .. } = flow.events[caption as usize].kind else {
        unreachable!("windows finds actions");
    };
    let past = models.wait.push(flow, [], after)?;
    let traps = traps.iter().map(|trap| (trap.get(), past));
    let first = (models.is_string).match_string(flow, NAMED, traps, caption)?;
    flow.link(Link::Next(line), Some(first))
}

/// Step over the caption for `traps` in every get window the seed has:
/// `GetPouchContent`'s and each rewritten flow's inline grants.
pub fn one_page(rewrites: &mut Rewrites, traps: &[ItemName]) -> Result<()> {
    let romfs = rewrites.romfs();
    if traps.is_empty() {
        return Ok(());
    }
    let models = Models::load(romfs)?;
    let pouch = flows::rel(POUCH);
    if !rewrites.contains_key(&pouch) {
        rewrites.insert(pouch.clone(), romfs.read(&pouch)?);
    }
    let caption = GET_LINES[1].as_bytes();
    let mut default = false;
    for (rel, data) in rewrites.iter_mut() {
        if !data.windows(caption.len()).any(|w| w == caption) {
            continue;
        }
        let Some(mut flow) = Flowchart::parse(data).with_context(|| format!("parsing {rel}"))?
        else {
            continue;
        };
        let sites = windows(&flow);
        default |= *rel == pouch && !sites.is_empty();
        for site in &sites {
            step_over(&mut flow, &models, traps, *site)
                .with_context(|| format!("editing {rel}"))?;
        }
        if !sites.is_empty() {
            *data = flow.to_bytes();
        }
    }
    ensure!(default, "{pouch} has no get window to step over");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flows::string;
    use crate::game::dev_dump;
    use crate::known::entry;

    fn fake_traps() -> [ItemName; 2] {
        ["Item_FakeTrap1", "Item_FakeTrap2"].map(ItemName::of)
    }

    /// The messages `flow` shows from `start` when the window names `item`,
    /// answering each name question.
    fn shown(flow: &Flowchart, start: u16, item: &str) -> Vec<String> {
        let mut out = vec![];
        let mut at = Some(start);
        while let Some(e) = at {
            at = match &flow.events[e as usize].kind {
                EventKind::Action { next, .. } => {
                    out.extend(says(flow, e).map(str::to_owned));
                    *next
                }
                kind @ EventKind::Switch { params, .. } => {
                    kind.case(match param(params, field::VALUE) == Some(item) {
                        true => EventKind::YES,
                        false => EventKind::NO,
                    })
                }
                other => panic!("unexpected event {other:?}"),
            };
        }
        out
    }

    fn default_window(flow: &Flowchart) -> u16 {
        flow.start(entry::DEFAULT_GET_MESSAGE).unwrap()
    }

    #[test]
    fn a_trap_window_shows_one_page_and_others_two() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new(&romfs);
        one_page(&mut rewrites, &fake_traps()).unwrap();
        let flow = Flowchart::parse(&rewrites[&flows::rel(POUCH)])
            .unwrap()
            .unwrap();
        let start = default_window(&flow);
        for trap in fake_traps() {
            assert_eq!(shown(&flow, start, &trap), [GET_LINES[0].clone()]);
        }
        let both = GET_LINES.to_vec();
        assert_eq!(shown(&flow, start, "Item_FakeSword"), both);
    }

    #[test]
    fn an_inline_grant_shows_one_page_for_a_trap() {
        let Some(romfs) = dev_dump() else { return };
        let charts = crate::grant::Models::load(&romfs).unwrap();
        let mut flow = Flowchart::parse(&charts[1].to_bytes()).unwrap().unwrap();
        let inline = crate::grant::Models::of(charts.each_ref()).unwrap();
        let trap = fake_traps()[0];
        let grant = inline.push(&mut flow, string(trap.get()), None).unwrap();
        let mut rewrites = Rewrites::new(&romfs);
        rewrites.insert("Fake.bfevfl".to_owned(), flow.to_bytes());
        one_page(&mut rewrites, &fake_traps()).unwrap();
        let flow = Flowchart::parse(&rewrites["Fake.bfevfl"]).unwrap().unwrap();
        assert_eq!(shown(&flow, grant, &trap), [GET_LINES[0].clone()]);
        assert_eq!(shown(&flow, grant, "Item_FakeSword"), GET_LINES.to_vec());
    }

    /// With no default window found, a trap showed both pages and the
    /// seed still said it was done.
    #[test]
    fn a_get_flow_with_no_window_is_refused() {
        let Some(romfs) = dev_dump() else { return };
        let pouch = flows::rel(POUCH);
        let mut data = romfs.read(&pouch).unwrap();
        let caption = GET_LINES[1].as_bytes();
        let mut at = 0;
        while let Some(i) = data[at..].windows(caption.len()).position(|w| w == caption) {
            data[at + i + caption.len() - 1] ^= 1;
            at += i + caption.len();
        }
        let mut rewrites = Rewrites::new(&romfs);
        rewrites.insert(pouch, data);
        assert!(one_page(&mut rewrites, &fake_traps()).is_err());
    }

    #[test]
    fn no_traps_rewrites_nothing() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new(&romfs);
        one_page(&mut rewrites, &[]).unwrap();
        assert!(rewrites.is_empty());
    }
}
