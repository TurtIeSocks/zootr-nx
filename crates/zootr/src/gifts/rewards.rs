//! Checks the game has no grant for: the seed adds one of the dealt item,
//! once, at the moment the vanilla game only thanks Link. The Beggar's
//! first pay for a bottled bug, fish or Blue Fire, the fishing pond
//! owner's thanks once his hat is back on, and each song the frogs hear
//! (`frogs`).

use super::later::models;
use super::rewrite::relink;
use super::*;

/// Where the Beggar's reward goes: right after his pay, the one event that
/// raises Link's rupees for a sale.
pub(super) fn after_pay(flow: &Flowchart) -> Result<u16> {
    let pay = only(
        flow,
        (
            actor::NPC_EVENT_STARTER,
            flow::EVENT_TRIGGER_INCREASE_RUPEE_BY_SELL,
        ),
    )?;
    match flow.events[pay as usize].kind {
        EventKind::Action {
            next: Some(next), ..
        } => Ok(next),
        _ => bail!("{}'s pay ends the talk", flow.name),
    }
}

/// Where the hat's reward goes: after the fork in which Link puts the hat
/// away and the owner puts it back on, so the get shows on empty hands.
pub(super) fn hat_back(flow: &Flowchart) -> Result<u16> {
    let worn: Vec<u16> = (running(flow, SET_BOOL).into_iter())
        .filter(|&e| match &flow.events[e as usize].kind {
            EventKind::Action { params, .. } => {
                param(params, GAME_DATA) == Some(flag::NPC_HYLIA_FISHMAN_TAKE_OFF_HAT.get())
            }
            _ => false,
        })
        .collect();
    let joins: Vec<u16> = (flow.events.iter())
        .filter_map(|e| match &e.kind {
            EventKind::Fork { branches, join } if branches.iter().any(|b| worn.contains(b)) => {
                Some(*join)
            }
            _ => None,
        })
        .collect();
    let [join] = joins[..] else {
        bail!(
            "{} puts the hat back on in {} forks",
            flow.name,
            joins.len()
        );
    };
    match flow.events[join as usize].kind {
        EventKind::Join { next: Some(next) } => Ok(next),
        _ => bail!("{}'s hat fork ends the talk", flow.name),
    }
}

/// Before event `at` finds, `item` once, as [`once`] gives it. Returns the
/// grant.
pub(super) fn reward(
    flow: &mut Flowchart,
    flows: &Flows,
    at: Find,
    item: &str,
    given: &str,
) -> Result<u16> {
    let at = at(flow)?;
    let callers = flow.links_to(at);
    let (first, grant) = once(flow, flows, at, item, given)?;
    relink(flow, at, callers, first)?;
    Ok(grant)
}

/// New events that go on to `then`: unless Bool `given` is set, set it and
/// grant `item` with its window. The first of them, which nothing runs yet,
/// and the grant.
pub(super) fn once(
    flow: &mut Flowchart,
    flows: &Flows,
    then: u16,
    item: &str,
    given: &str,
) -> Result<(u16, u16)> {
    let bools = flows::Bools::load(flow)?;
    let grant = models(flows)?.push(flow, string(item), Some(then))?;
    Ok((bools.once(flow, string(given), then, grant)?, grant))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gifts::tests::{grants, written};
    use crate::settings::Setting;

    /// Each reward, dealt the Hookshot, asks its own Bool on every way to
    /// its moment, and grants the Hookshot once. Its vanilla Purple Rupee
    /// is granted too, and a reward not dealt adds nothing.
    #[test]
    fn each_reward_grants_its_item_once_where_it_belongs() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = Flows::shared(&romfs).unwrap();
        for setting in [Setting::Beggar, Setting::FishermansHat] {
            let gift = GIFTS
                .iter()
                .find(|g| g.setting == Some(setting.word()))
                .unwrap();
            let How::Reward { at } = gift.how else {
                panic!("{} isn't a reward", gift.giver);
            };
            let before = flows::load(&romfs, gift.flow).unwrap().unwrap();
            let was = at(&before).unwrap();
            let given = gift.found().unwrap();
            assert!(given.starts_with("Rando_Gift_"), "{given}");
            let write = |item: &Name, on: &[Setting]| {
                let mut rewrites = Rewrites::default();
                let drops = HashMap::from([(gift.hash(), Drop::from(item.to_string()))]);
                let on: BTreeSet<String> = on.iter().map(|s| s.to_string()).collect();
                give_all(
                    &romfs,
                    &all,
                    &mut rewrites,
                    &drops,
                    crate::progressive::Lines::default(),
                    crate::gifts::Rules::usual(&on),
                    crate::prices::Asking::vanilla(),
                )
                .unwrap();
                rewrites
            };
            let rewrites = write(item::HOOKSHOT, &[setting]);
            let flow = written(&rewrites, gift.flow);
            let asks = (0u16..).zip(&flow.events).filter(|(_, e)| match &e.kind {
                EventKind::Switch { params, cases, .. } => {
                    param(params, GAME_DATA) == Some(given.as_str()) && cases.contains(&(0, was))
                }
                _ => false,
            });
            assert_eq!(asks.count(), 1, "{}", gift.giver);
            // Only the added events go on to the old moment.
            for link in flow.links_to(was) {
                let from = match link {
                    Link::Next(e) | Link::Branch(e, _) | Link::Join(e) => e,
                    Link::Entry(_) => panic!("{}: an entry skips the reward", gift.giver),
                };
                let added = usize::from(from) >= before.events.len();
                assert!(added, "{}: #{from} skips the reward", gift.giver);
            }
            assert_eq!(grants(&flow, item::HOOKSHOT.get()), 1, "{}", gift.giver);
            let vanilla = write(gift.item, &[setting]);
            let flow = written(&vanilla, gift.flow);
            assert_eq!(grants(&flow, gift.item.get()), 1, "{} vanilla", gift.giver);
            let off = write(gift.item, &[]);
            assert!(
                !off.contains_key(&flows::rel(gift.flow)),
                "{} off",
                gift.giver
            );
        }
    }
}
