//! The catch's gate: once Link has landed a fish, before the size talk,
//! each fish whose `Landed` Bool the hook set and whose `Got` isn't set
//! sets `Got`, gives its item and lets the fish go, as it wasn't a fish:
//! no size, no keep, no record. A fish already got (its plain copy) goes
//! on to the size talk as before.
//!
//! The hook sets `Landed` as the catch reads the fish's size, inside
//! `EventPlayerFishingCatch`, so by the size talk's call it's set. The
//! grant is inline, as the catch never binds `GetPouchContent`.

use std::collections::HashMap;

use anyhow::{Context, Result, ensure};
use ounce_formats::{EventKind, Flowchart};
use ounce_romfs::Romfs;

use super::{Fish, VANILLA};
use crate::checks::Drop;
use crate::flows::{self, Rewrites, string};
use crate::gifts::levels::Level;
use crate::known::{Name, flow};
use crate::{gifts, grant};

/// The pond's flow, the sub-entry its catch calls to talk the size, and
/// the one the size talk ends in when Link lets the fish go.
const FLOW: &Name = flow::MINI_GAME_FISHING;
const SIZE: &Name = flow::SET_FISH_SIZE;
const RELEASE: &Name = flow::RELEASE;

/// Gate the catch on every fish's Bools, granting its item from `drops`.
/// Ammo, and a line's item with progressive items on, give the step Link
/// needs.
pub fn give(
    romfs: &Romfs,
    rewrites: &mut Rewrites,
    fish: &[Fish],
    drops: &HashMap<u64, Drop>,
    level: Level,
) -> Result<()> {
    if fish.is_empty() {
        return Ok(());
    }
    let (template, pouch) = grant::Models::load(romfs)?;
    let inline = grant::Models::of(&template, &pouch);
    flows::edit(romfs, rewrites, FLOW, |flow| {
        gate(flow, &inline, fish, drops, level)
    })
}

/// Before the catch's call to the size talk, one check per fish: landed
/// and not got, set got, give its item and let it go.
fn gate(
    flow: &mut Flowchart,
    inline: &grant::Models,
    fish: &[Fish],
    drops: &HashMap<u64, Drop>,
    level: Level,
) -> Result<()> {
    let bools = flows::Bools::load(flow)?;
    let size = size_call(flow)?;
    let links = flow.links_to(size);
    ensure!(!links.is_empty(), "{FLOW} never reaches its {SIZE} call");
    let release = release_call(flow, size);
    let mut next = size;
    for f in fish.iter().rev() {
        let item = gifts::item_at(drops, f.hash, VANILLA);
        let grant = inline.push(flow, string(item), Some(release))?;
        let got = bools.once(flow, string(&f.got()), next, grant)?;
        level.chain(flow, item, grant)?;
        next = bools.ask(flow, string(&f.landed()), got, next)?;
    }
    links.into_iter().try_for_each(|l| flow.link(l, Some(next)))
}

/// A call to the let-go with the size talk's arguments, going on where
/// the size talk does.
fn release_call(flow: &mut Flowchart, size: u16) -> u16 {
    let EventKind::SubFlow {
        next,
        params,
        flowchart,
        ..
    } = flow.events[size as usize].kind.clone()
    else {
        unreachable!("size_call finds a sub-flow call")
    };
    flow.push(EventKind::SubFlow {
        next,
        params,
        flowchart,
        entry_point: RELEASE.to_string(),
    })
}

/// The catch's one call to the size talk.
fn size_call(flow: &Flowchart) -> Result<u16> {
    let mut calls = (0u16..).zip(&flow.events).filter(|(_, e)| {
        matches!(&e.kind, EventKind::SubFlow { flowchart, entry_point, .. }
            if flowchart.is_empty() && entry_point == SIZE)
    });
    let (at, _) = calls
        .next()
        .with_context(|| format!("{FLOW} never calls {SIZE}"))?;
    ensure!(calls.next().is_none(), "{FLOW} calls {SIZE} twice");
    Ok(at)
}
