//! Granny's potion shop with Merchants on: her first sale is her check, at
//! Merchant Price, needing no bottle. Later sales are her Blue Potions, as
//! in the game. With Early Granny's Shop on, her talk goes straight to the
//! shop; off, it opens as in the game, once Fado takes the Odd Powder.
//!
//! Her talk never moves the trade chain (Fado moves the step that opens
//! her shop, and her trades run in their own show-item entries), so the
//! shop opening early stalls nothing. She loses only her trade hints.

use super::later::models;
use super::sales::{answer, cases_mut};
use super::*;

/// Her flow.
pub(super) const GRANNY: &Name = actor::NPC_HYLIA_053_ADULT;

/// The Bool her check's sale sets, so that it sells once.
pub(super) const SOLD: &str = "Randomizer_Granny";

/// What a Blue Potion costs.
pub(super) const PRICE: i32 = 100;

/// The shop's rupee count, which opens before her offer.
const SHOWN: (&Name, &Name) = (
    field::UI_SYSTEM_ACTOR,
    flow::EVENT_OPEN_NUM_DISPLAY_FOR_SHOP,
);
/// The rupee count settling after a sum is taken.
const WAIT_PAID: (&Name, &Name) = (field::UI_SYSTEM_ACTOR, flow::EVENT_WAIT_STABLE_NUM_DISPLAY);
/// Taking a GameData Int's rupees.
const PAY: (&Name, &Name) = (
    field::POUCH_SYSTEM_ACTOR,
    flow::EVENT_TRIGGER_ADD_GAME_DATA_INT_TO_RUPEE,
);
const SET_INT: (&Name, &Name) = (
    field::GAME_DATA_ACTOR,
    flow::EVENT_TRIGGER_SET_GAME_DATA_INT,
);
/// The price a shop line's tag shows, which her vanilla sale sets too.
const PRICE_INT: &Name = flag::SIMPLE_SHOP_PRICE;
/// Whether her first talk thanked Link for the mushroom already.
const THANKED: &Name = flag::KAKARIKO_VILLAGE_IS_AFTER_FIRST_TALK_MAKE_BLUE_POTION;

/// Put her check in front of her shop: until [`SOLD`] is set, she offers
/// `item` for `price` and sells it without a bottle. Returns the grant.
pub(super) fn open(
    flow: &mut Flowchart,
    flows: &Flows,
    item: &str,
    price: i32,
) -> Result<Vec<u16>> {
    let shown = flows::only(flow, SHOWN)?;
    let offer = next_of(flow, shown)?;
    let choice = next_of(flow, offer)?;
    let (has, no) = (answer(flow, choice, 0)?, answer(flow, choice, 1)?);
    let lack = answer(flow, has, 1)?;
    let sets_price = (flows::events(flow, SET_INT).into_iter())
        .find(|(_, p)| param(p, GAME_DATA) == Some(PRICE_INT))
        .map(|(i, _)| i)
        .with_context(|| format!("{} sets no {PRICE_INT}", flow.name))?;
    let bottled = next_of(flow, sets_price)?;
    let thanks = flows::successors(&flow.events[bottled as usize].kind);
    let thanks = thanks.first().copied();
    // Back to front: each event's next is pushed first.
    let sold = set_true(flow, SOLD, thanks)?;
    let grant = models(flows)?.push(flow, string(item), Some(sold))?;
    let paid = action(
        flow,
        WAIT_PAID,
        Some(grant),
        vec![(field::IS_WAIT_END.to_string(), Value::Bool(vec![true]))],
    )?;
    let pay = action(
        flow,
        PAY,
        Some(paid),
        vec![
            (field::IS_SIGN_INVERSE.to_string(), Value::Bool(vec![true])),
            (GAME_DATA.to_string(), string(PRICE_INT)),
        ],
    )?;
    let can_pay = copy(flow, has, |p| priced(p, price), vec![(0, pay), (1, lack)])?;
    let asks = copy(flow, choice, |_| Ok(()), vec![(0, can_pay), (1, no)])?;
    let says = copy_action(flow, offer, Some(asks), |p| {
        flows::set(p, MESSAGE, string(&lines::granny_offer()))?;
        // The scrub's line picks its buy and no as a scrub's talk does:
        // her own labels show its no first, and buying declines.
        flows::set(p, field::CHOICE_LABEL1, Value::Int(vec![1]))?;
        flows::set(p, field::CHOICE_LABEL2, Value::Int(vec![2]))
    })?;
    let set_price = copy_action(flow, sets_price, Some(says), |p| priced(p, price))?;
    let ask = bool_switch(flow, SOLD, vec![(0, offer), (1, set_price)])?;
    let ask = flow.push(ask);
    flow.link(Link::Next(shown), Some(ask))?;
    Ok(vec![grant])
}

/// Open her shop from the start: Early Granny's Shop.
pub(super) fn early(flow: &mut Flowchart) -> Result<()> {
    straight_to_the_shop(flow)?;
    unthanked(flow)
}

/// The param a talk names its line by.
const MESSAGE: &Name = field::MESSAGE_ID;

/// Her talk runs her shop, skipping the trade chain's lines.
fn straight_to_the_shop(flow: &mut Flowchart) -> Result<()> {
    let talk = (flow.entry_points.iter())
        .find(|e| e.name == **field::TALK)
        .and_then(|e| e.main)
        .with_context(|| format!("{} has no talk", flow.name))?;
    let [buy] = calls_to(flow, &[local(flow::BUY_BLUE_POTION)])[..] else {
        bail!("{} runs its shop other than once", flow.name);
    };
    flow.link(Link::Next(talk), Some(buy))
}

/// Her first talk skips thanking Link for a mushroom he may never have
/// brought.
fn unthanked(flow: &mut Flowchart) -> Result<()> {
    let asks = (flows::running(flow, IS_BOOL).into_iter()).find(|&i| {
        flows::params_of(&flow.events[i as usize].kind)
            .is_some_and(|p| param(p, GAME_DATA) == Some(THANKED))
    });
    let asks = asks.with_context(|| format!("{} never asks {THANKED}", flow.name))?;
    let thanks = answer(flow, asks, 1)?;
    let after = next_of(flow, thanks)?;
    cases_mut(flow, asks)
        .iter_mut()
        .filter(|c| c.0 == 1)
        .for_each(|c| c.1 = after);
    Ok(())
}

/// What the action at `at` runs next.
fn next_of(flow: &Flowchart, at: u16) -> Result<u16> {
    match &flow.events[at as usize].kind {
        EventKind::Action { next: Some(n), .. } | EventKind::SubFlow { next: Some(n), .. } => {
            Ok(*n)
        }
        _ => bail!("{} event {at} runs nothing next", flow.name),
    }
}

/// Set a price param, `Value`, to `price`.
fn priced(params: &mut Params, price: i32) -> Result<()> {
    flows::set(params, field::VALUE, Value::Int(vec![price]))
}

/// A new action `what` with `params`, then `next`.
fn action(
    flow: &mut Flowchart,
    (actor, name): (&Name, &Name),
    next: Option<u16>,
    params: Params,
) -> Result<u16> {
    let found = (flow.actors.iter())
        .find(|a| a.name == **actor && a.secondary_name.is_empty())
        .cloned()
        .with_context(|| format!("{} has no {actor}", flow.name))?;
    let (actor, action) = flow.action(&found, name);
    Ok(flow.push(EventKind::Action {
        next,
        actor,
        action,
        params,
    }))
}

/// A copy of the action at `at`, its params edited, then `next`.
fn copy_action(
    flow: &mut Flowchart,
    at: u16,
    next: Option<u16>,
    edit: impl FnOnce(&mut Params) -> Result<()>,
) -> Result<u16> {
    let mut kind = flow.events[at as usize].kind.clone();
    let EventKind::Action {
        next: n, params, ..
    } = &mut kind
    else {
        bail!("{} event {at} isn't an action", flow.name);
    };
    *n = next;
    edit(params)?;
    Ok(flow.push(kind))
}

/// A copy of the query at `at`, its params edited, with `cases`.
fn copy(
    flow: &mut Flowchart,
    at: u16,
    edit: impl FnOnce(&mut Params) -> Result<()>,
    cases: Vec<(u32, u16)>,
) -> Result<u16> {
    let mut kind = flow.events[at as usize].kind.clone();
    let EventKind::Switch {
        params, cases: c, ..
    } = &mut kind
    else {
        bail!("{} event {at} isn't a query", flow.name);
    };
    *c = cases;
    edit(params)?;
    Ok(flow.push(kind))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn granny_sells_her_check_once_without_a_bottle() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let flows = Flows::shared(&romfs).unwrap();
        let (before, after) = edited(&romfs, GRANNY, |f| {
            open(f, &flows, "Item_A", 20)?;
            early(f)
        });
        let new: Vec<&str> = after.lines().skip(before.lines().count()).collect();
        let joined = new.join("\n");
        // Her check: the price set and asked, the sum taken, the item
        // granted and her Bool set, and no bottle asked.
        assert_eq!(joined.matches("Value=20").count(), 2, "{joined}");
        assert!(joined.contains(SOLD), "{joined}");
        assert!(joined.contains("\"Item_A\""), "{joined}");
        assert!(joined.contains(&lines::granny_offer()), "{joined}");
        let labels = format!("{}=1 {}=2", field::CHOICE_LABEL1, field::CHOICE_LABEL2);
        let offer = new.iter().find(|l| l.contains(&lines::granny_offer()));
        assert!(offer.is_some_and(|l| l.contains(&labels)), "{joined}");
        // Changed in place: her talk runs the shop, her first talk skips
        // the mushroom's thanks, and the shop asks her Bool. The vanilla
        // sale is left as it was.
        let changed = changed(&before, &after);
        assert_eq!(changed.len(), 4, "{changed:#?}");
        assert!(changed[1].1.ends_with("-> #21"), "{changed:#?}");
        assert!(changed[2].1.ends_with("1:#115"), "{changed:#?}");
    }

    /// Off, her talk keeps its vanilla gate: only the shop asks her Bool.
    #[test]
    fn without_early_granny_her_talk_keeps_its_gate() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let flows = Flows::shared(&romfs).unwrap();
        let (before, after) = edited(&romfs, GRANNY, |f| {
            open(f, &flows, "Item_A", 20).map(|_| ())
        });
        let changed = changed(&before, &after);
        assert_eq!(changed.len(), 1, "{changed:#?}");
    }
}
