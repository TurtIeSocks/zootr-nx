//! Taking events out of a flow without breaking the ways through it.
//! Shared by the passes that cut what only shows a scene (`wrapper`,
//! `fountain`).

use anyhow::Result;
use ounce_formats::{EventKind, Flowchart, Link};

/// The events `kind` can run next.
pub(crate) fn after(kind: &EventKind) -> Vec<u16> {
    match kind {
        EventKind::Action { next, .. }
        | EventKind::SubFlow { next, .. }
        | EventKind::Join { next } => next.iter().copied().collect(),
        EventKind::Switch { cases, .. } | EventKind::SubFlowSwitch { cases, .. } => {
            cases.iter().map(|c| c.1).collect()
        }
        EventKind::Fork { join, branches } => branches.iter().copied().chain([*join]).collect(),
        EventKind::Return { .. } => Vec::new(),
    }
}

/// Takes `e` out of every way that runs it: what ran it runs what it ran.
/// A fork's branch left with nothing goes, and a fork left with no branch
/// is passed straight to what its join runs.
pub(crate) fn remove(f: &mut Flowchart, e: u16) -> Result<()> {
    match f.events[e as usize].kind {
        EventKind::Action { next, .. } | EventKind::SubFlow { next, .. } => bypass(f, e, next),
        _ => Ok(()),
    }
}

/// Every way into `e` runs `next` instead, as [`remove`] does: for a
/// switch whose cases all run the same thing, say.
pub(crate) fn bypass(f: &mut Flowchart, e: u16, next: Option<u16>) -> Result<()> {
    for link in f.links_to(e) {
        match (link, next) {
            (Link::Branch(fork, n), None)
                if matches!(f.events[fork as usize].kind, EventKind::Fork { .. }) =>
            {
                drop_branch(f, fork, n)?;
            }
            // A switch's case must run something: keep it.
            (Link::Branch(..), None) => {}
            _ => f.link(link, next)?,
        }
    }
    Ok(())
}

fn drop_branch(f: &mut Flowchart, fork: u16, n: usize) -> Result<()> {
    let EventKind::Fork { branches, join } = &mut f.events[fork as usize].kind else {
        unreachable!()
    };
    branches.remove(n);
    if !branches.is_empty() {
        return Ok(());
    }
    let join = *join;
    let EventKind::Join { next } = f.events[join as usize].kind else {
        anyhow::bail!("event {join} is no join");
    };
    bypass(f, fork, next)
}
