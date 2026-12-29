//! What the get window says: nothing for junk, and "FOOL!" alone for a trap.
//! The window shows its two lines as two talks, so before them the seed asks
//! whether the window names an item it's to say less for, and steps over
//! what it leaves out. That covers `GetPouchContent`'s default window and
//! every inline grant a setting copied into its own flow ([`crate::grant`]).

use anyhow::{Context, Result, ensure};
use ounce_formats::{EventKind, Flowchart, Link, Value};
use ounce_romfs::Romfs;

use crate::flows::{self, IS_STRING, Model, Rewrites, param};
use crate::grant::{self, GET_LINES, POUCH};
use crate::ice_traps::JUNK;
use crate::items::{self, Category, Item};
use crate::known::{FlagName, FlowName, ItemName, field, flag, flow, item};

/// A vanilla flow that asks [`IS_STRING`], to copy.
const ASKS: &FlowName = flow::DISPLAY_SHOP;
/// The item the get window names.
const NAMED: &FlagName = flag::UI_MESSAGE_TARGET_ACTOR_NAME;

/// How many frames Link holds junk up: with one, the item was gone before it
/// showed (played 2026-12-28).
const HOLD: i32 = 40;
/// How the name of an item that brings several of another reads.
const BUNDLE: &str = "Bundle";
/// How a menu slot's name starts, which no get ever names.
const SLOT: &str = "Pouch_";

/// Ammo by the piece, which the pouch files as an item.
const SINGLES: [&ItemName; 9] = [
    item::BOMB,
    item::OBJ_BOMB,
    item::BOMBCHU,
    item::OBJ_BOMBCHU,
    item::DEKU_NUT,
    item::OBJ_DEKU_NUT,
    item::DEKU_STICK,
    item::OBJ_DEKU_STICK,
    item::SHOP_DEKU_STICK,
];

/// Whether `item`'s get says nothing: it's [`JUNK`], or ammo the pouch
/// files as an item, by the piece or the bundle.
fn is_silent(item: &Item) -> bool {
    let name = item.item;
    let bundle = || item.category() == Category::Item && name.contains(BUNDLE);
    !name.starts_with(SLOT)
        && (JUNK.contains(&item.category()) || SINGLES.contains(&&name) || bundle())
}

/// Every item whose get says nothing in a randomizer.
pub fn silent(romfs: &Romfs) -> Result<Vec<ItemName>> {
    let all = items::scan(romfs)?;
    Ok((all.iter().filter(|i| is_silent(i)).map(|i| i.item)).collect())
}

/// The two calls the check copies.
struct Models {
    is_string: Model,
    /// A frame's wait.
    wait: Model,
    /// [`HOLD`]'s.
    hold: Model,
}

impl Models {
    fn load(romfs: &Romfs) -> Result<Self> {
        let wait = grant::frame(&flows::timeline(romfs, POUCH)?)?;
        let mut hold = wait.clone();
        flows::set(&mut hold.params, field::FRAMES, Value::Int(vec![HOLD]))?;
        Ok(Self {
            is_string: Model::first(&flows::timeline(romfs, ASKS)?, IS_STRING)?,
            wait,
            hold,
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

/// What follows the window's `caption`.
fn after(flow: &Flowchart, caption: u16) -> Option<u16> {
    flows::next_of(&flow.events[caption as usize].kind).flatten()
}

/// Between `line` and `caption`, one question per name in `traps`: a
/// trap's window waits a frame and goes on past the caption.
fn skip_caption(
    flow: &mut Flowchart,
    models: &Models,
    traps: &[ItemName],
    (line, caption): (u16, u16),
) -> Result<()> {
    let past = models.wait.push(flow, [], after(flow, caption))?;
    let traps = traps.iter().map(|trap| (trap.get(), past));
    let first = (models.is_string).match_string(flow, NAMED, traps, caption)?;
    flow.link(Link::Next(line), Some(first))
}

/// In the place of `line`, so all that led to it leads here, one question
/// per name in `junk`: its window goes on past both lines. `line` itself
/// moves behind the questions.
fn skip_both(
    flow: &mut Flowchart,
    models: &Models,
    junk: &[ItemName],
    (line, caption): (u16, u16),
) -> Result<()> {
    // Only the get flow has Link hold the item up: a grant made inline shows
    // its text alone.
    let held = match flow.name == POUCH.get() {
        true => &models.hold,
        false => &models.wait,
    };
    let past = held.push(flow, [], after(flow, caption))?;
    let moved = u16::try_from(flow.events.len())?;
    flow.events.push(flow.events[line as usize].clone());
    let junk = junk.iter().map(|item| (item.get(), past));
    let first = (models.is_string).match_string(flow, NAMED, junk, moved)?;
    // A grant right before the window names its item a frame late: asked at
    // once, a cow's rupee answered for the item got before it.
    let named = models.wait.push(flow, [], Some(first))?;
    flow.events[line as usize] = flow.events[named as usize].clone();
    Ok(())
}

/// Step over the caption for `traps` in every get window the seed has.
pub fn one_page(rewrites: &mut Rewrites, traps: &[ItemName]) -> Result<()> {
    each_window(rewrites, traps, skip_caption)
}

/// Step over both lines for `junk` in every get window the seed has. Before
/// [`one_page`], which finds the lines where this moves them.
pub fn no_page(rewrites: &mut Rewrites, junk: &[ItemName]) -> Result<()> {
    each_window(rewrites, junk, skip_both)
}

/// Steps over some of a window, given as its two lines, for the names given.
type Skip = fn(&mut Flowchart, &Models, &[ItemName], (u16, u16)) -> Result<()>;

/// Run `skip` for `names` on `GetPouchContent`'s window and each rewritten
/// flow's inline grants.
fn each_window(rewrites: &mut Rewrites, names: &[ItemName], skip: Skip) -> Result<()> {
    let romfs = rewrites.romfs();
    if names.is_empty() {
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
            skip(&mut flow, &models, names, *site).with_context(|| format!("editing {rel}"))?;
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

    fn fake_junk() -> [ItemName; 3] {
        ["Item_FakeJunk1", "Item_FakeJunk2", "Item_FakeJunk3"].map(ItemName::of)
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
    fn a_junk_window_shows_nothing_and_a_trap_s_still_one_page() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new(&romfs);
        no_page(&mut rewrites, &fake_junk()).unwrap();
        one_page(&mut rewrites, &fake_traps()).unwrap();
        let flow = Flowchart::parse(&rewrites[&flows::rel(POUCH)])
            .unwrap()
            .unwrap();
        let start = default_window(&flow);
        for junk in fake_junk() {
            assert!(shown(&flow, start, &junk).is_empty());
        }
        for trap in fake_traps() {
            assert_eq!(shown(&flow, start, &trap), [GET_LINES[0].clone()]);
        }
        assert_eq!(shown(&flow, start, "Item_FakeSword"), GET_LINES.to_vec());
    }

    #[test]
    fn what_a_get_is_silent_for() {
        let Some(romfs) = dev_dump() else { return };
        let silent = |item: &ItemName| is_silent(&items::get(&romfs, item).unwrap().unwrap());
        for junk in [
            item::T_BOX_RUPEE_GREEN,
            item::OBJ_HEART,
            item::T_BOX_DEKU_NUT_BUNDLE,
            item::BOMBCHU_BUNDLE_SMALL,
        ]
        .into_iter()
        .chain(SINGLES)
        {
            assert!(silent(junk), "{junk}");
        }
        for kept in [item::OBJ_HEART_PIECE, item::HOOKSHOT, item::BOTTLE] {
            assert!(!silent(kept), "{kept}");
        }
    }

    #[test]
    fn an_inline_grant_shows_one_page_for_a_trap_and_none_for_junk() {
        let Some(romfs) = dev_dump() else { return };
        let charts = crate::grant::Models::load(&romfs).unwrap();
        let mut flow = Flowchart::parse(&charts[1].to_bytes()).unwrap().unwrap();
        let inline = crate::grant::Models::of(charts.each_ref()).unwrap();
        let trap = fake_traps()[0];
        let grant = inline.push(&mut flow, string(trap.get()), None).unwrap();
        let mut rewrites = Rewrites::new(&romfs);
        rewrites.insert("Fake.bfevfl".to_owned(), flow.to_bytes());
        no_page(&mut rewrites, &fake_junk()).unwrap();
        one_page(&mut rewrites, &fake_traps()).unwrap();
        let flow = Flowchart::parse(&rewrites["Fake.bfevfl"]).unwrap().unwrap();
        assert_eq!(shown(&flow, grant, &trap), [GET_LINES[0].clone()]);
        assert!(shown(&flow, grant, &fake_junk()[0]).is_empty());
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
