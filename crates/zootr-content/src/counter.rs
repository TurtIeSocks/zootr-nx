//! The ammo counter (the pickup window: an icon and a number over Link) on
//! every get of an item the pouch counts. The game opens it for a pickup off
//! the floor alone: a chest, a gift, a scrub and a shop only add the item.
//! The window leaves out whatever has no count, so no flow asks about the
//! item. Our own inline grants open it too ([`crate::grant::Models`]).

use anyhow::{Context, Result};
use ounce_formats::{Flowchart, Link, Value};

use crate::flows::{self, GRANT, Model, Rewrites, only, running};
use crate::grant::POUCH;
use crate::known::{FlowName, field, scene};
use crate::notice::POPUP;
use crate::steps::IS_BOOL;

/// The flow whose window call every other is a copy of.
pub const TEMPLATE: &FlowName = scene::SY_GET;
/// The gifts Link holds up. Most give through [`POUCH`], but the shops' and
/// the Gorons' grant the item themselves.
const GIFTS: &FlowName = scene::SY_GET_IN_EVENT;

/// The game's own window call, from [`TEMPLATE`].
pub struct Counter(Model);

impl Counter {
    pub fn of(template: &Flowchart) -> Result<Self> {
        Model::first(template, POPUP).map(Self)
    }

    /// Open it on `item`, a name or an argument, then go on to `next`.
    pub fn push(&self, flow: &mut Flowchart, item: Value, next: Option<u16>) -> Result<u16> {
        self.0.push(flow, [(field::ACTOR_NAME, item)], next)
    }
}

/// Open the counter right after each grant of [`POUCH`] and [`GIFTS`], so
/// its number has the item in it.
pub fn show(rewrites: &mut Rewrites) -> Result<()> {
    let counter = Counter::of(&flows::timeline(rewrites.romfs(), TEMPLATE)?)?;
    rewrites.edit(POUCH, |flow| {
        let grant = only(flow, GRANT)?;
        let (popup, after) = after(flow, grant, &counter)?;
        // A caller that opens the window itself (the Treasure Chest Game's
        // chest) says so by argument, and gets no second one.
        let shows = Value::Argument(field::IS_SHOW_NUM_DISPLAY.to_string());
        let asks = Model::first(flow, IS_BOOL)?;
        let head = asks.ask(flow, [(field::BOOL_VALUE, shows)], popup, after)?;
        flow.link(Link::Next(grant), Some(head))
    })?;
    rewrites.edit(GIFTS, |flow| {
        for grant in running(flow, GRANT) {
            after(flow, grant, &counter)?;
        }
        Ok(())
    })
}

/// Open `counter` after `grant`, on the item the flow was handed. Returns
/// its event and the one it goes on to.
fn after(flow: &mut Flowchart, grant: u16, counter: &Counter) -> Result<(u16, u16)> {
    let next = flow.next(grant).context("the get ends on its grant")?;
    let item = Value::Argument(field::ACTOR_NAME.to_string());
    let popup = counter.push(flow, item, Some(next))?;
    flow.link(Link::Next(grant), Some(popup))?;
    Ok((popup, next))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::Name;
    use ounce_formats::EventKind;

    /// `name` before and after [`show`].
    fn shown(name: &FlowName) -> Option<(Flowchart, Flowchart)> {
        let romfs = crate::game::dev_dump()?;
        let mut rewrites = Rewrites::new(&romfs);
        show(&mut rewrites).unwrap();
        let was = flows::timeline(&romfs, name).unwrap();
        Some((was, rewrites.flow(name).unwrap()))
    }

    fn reads(flow: &Flowchart, at: u16, key: &Name, from: &Name) {
        let held = flows::held_at(flow, at, key).unwrap();
        assert_eq!(*held, Value::Argument(from.to_string()));
    }

    #[test]
    fn a_get_shows_its_counter_unless_its_caller_does() {
        let Some((was, flow)) = shown(POUCH) else {
            return;
        };
        let grant = only(&was, GRANT).unwrap();
        let head = flow.next(grant).unwrap();
        let popup = only(&flow, POPUP).unwrap();
        assert_eq!(flow.case(head, EventKind::YES).unwrap(), popup);
        assert_eq!(flow.case(head, EventKind::NO).ok(), was.next(grant));
        assert_eq!(flow.next(popup), was.next(grant));
        reads(&flow, head, field::BOOL_VALUE, field::IS_SHOW_NUM_DISPLAY);
        reads(&flow, popup, field::ACTOR_NAME, field::ACTOR_NAME);
    }

    #[test]
    fn a_gift_that_grants_on_its_own_shows_the_counter() {
        let Some((was, flow)) = shown(GIFTS) else {
            return;
        };
        let grants = running(&was, GRANT);
        assert_eq!(running(&flow, POPUP).len(), grants.len());
        for grant in grants {
            let popup = flow.next(grant).unwrap();
            assert_eq!(flow.next(popup), was.next(grant));
            reads(&flow, popup, field::ACTOR_NAME, field::ACTOR_NAME);
            reads(&flow, grant, flows::ACTOR, field::ACTOR_NAME);
        }
    }
}
