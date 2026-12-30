//! A gift dealt a level of a progressive line gives the level Link needs,
//! as the hook does for a chest, and one dealt ammo gives it only once Link
//! has what fires it, as the chest swap does. Each grant of the item gets a
//! chain of pouch questions in front, highest first: the game's own way of
//! picking the archery quiver.

use zootr_content::notice::POPUP;

use super::*;
use crate::flows::Model;
use crate::gamedata::got_flag;
use crate::known::ItemName;
use crate::progressive::Lines;
use crate::{ammo, low};

/// The questions a chain asks.
pub struct Asks {
    /// Whether Link holds an item.
    pouch: Model,
    /// Whether a Bool is set: a supply's ([`low`]), which no pouch holds.
    bool: Model,
}

impl Asks {
    /// Push the question whether Link owns `pouch`: `yes` if he does, else
    /// `no`. Returns the question.
    fn ask(&self, flow: &mut Flowchart, pouch: &str, yes: u16, no: u16) -> Result<u16> {
        let (model, key, name) = match low::is_supply(pouch) {
            true => (&self.bool, GAME_DATA, got_flag(pouch)),
            false => (&self.pouch, field::ACTOR, pouch.to_owned()),
        };
        model.ask(flow, [(key, string(&name))], yes, no)
    }
}

/// The pouch question every chain asks, as the archery flow asks it, and
/// the Bool question as the first flow by name to ask one does.
pub fn model(flows: &Flows) -> Result<Asks> {
    let archery = flow::MINIGAME_HORSEBACK_ARCHERY;
    let chart = (flows.charts.get(archery.get())).with_context(|| format!("no {archery} flow"))?;
    let asking = (flows.charts.values()).filter(|c| !running(c, IS_BOOL).is_empty());
    let asking = asking.min_by_key(|c| &c.name);
    Ok(Asks {
        pouch: Model::first(chart, IN_POUCH)?,
        bool: Model::first(asking.context("no flow asks a Bool")?, IS_BOOL)?,
    })
}

/// The pouch question, and whether progressive items are on: what a holder
/// needs to give the step Link owns.
#[derive(Clone, Copy)]
pub struct Level<'a> {
    pub model: &'a Asks,
    pub lines: Lines,
}

impl Level<'_> {
    /// Put the pouch questions in front of the call `at` of `flow` giving
    /// `item`, if what it gives depends on what Link owns.
    pub(crate) fn chain(self, flow: &mut Flowchart, item: &ItemName, at: u16) -> Result<()> {
        match asks(item, self.lines) {
            true => by_level_at(flow, self.model, item, at, self.lines),
            false => Ok(()),
        }
    }
}

/// Whether what `item` gives depends on what Link owns: ammo without what
/// fires it, or a line's level with progressive items on.
pub(crate) fn asks(item: &ItemName, lines: Lines) -> bool {
    ammo::need(item, lines).is_some() || lines.climbs(item).is_some()
}

/// Whether `gift`, dealt `item`, needs a chain: ammo, or a level of a line
/// with progressive items on, unless the game already picks its level.
/// A sale's chain goes in front of its call into the shared shop flow,
/// which hands over the `ActorName` it's passed.
pub(super) fn needs(gift: &Gift, item: &ItemName, lines: Lines) -> bool {
    let picks = item == gift.item && picked(item).is_some();
    let level = lines.climbs(item).is_some() && !picks;
    level || ammo::need(item, lines).is_some()
}

/// Every item a chain for `item` can give, lowest first.
pub(crate) fn steps(
    item: &ItemName,
    lines: Lines,
) -> impl Iterator<Item = &'static ItemName> + use<> {
    let ladder = ladder(item, lines).map(|(l, _)| l).unwrap_or_default();
    ladder.into_iter().map(|(give, _)| give)
}

/// What `item` gives by what Link owns, lowest first, each a drop and the
/// pouch name owning it means, with how many steps past the highest owned a
/// grant gives. A line's level gives the next level. Ammo steps from
/// [`ammo::without`] through each supply Link can be low on to itself, once
/// per level of what fires it, and gives the highest step.
fn ladder(
    item: &ItemName,
    lines: Lines,
) -> Option<(Vec<(&'static ItemName, &'static str)>, usize)> {
    let Some((ammo, fires)) = ammo::need(item, lines) else {
        let level = |&(drop, pouch): &crate::progressive::Level| (drop, pouch.get());
        return lines.line(item).map(|l| (l.iter().map(level).collect(), 1));
    };
    let steps = ammo::pouches(fires, lines)
        .into_iter()
        .map(|pouch| (ammo, pouch.get()));
    Some((
        std::iter::once((ammo::without(lines), ammo::without(lines).get()))
            .chain(low::supplies(lines))
            .chain(steps)
            .collect(),
        0,
    ))
}

/// What a chain for `item` would give a Link who owns `owned`: the level
/// after the highest owned, or for ammo the highest step.
pub(crate) fn owned_level<'a>(
    item: &'a ItemName,
    owned: &BTreeSet<String>,
    lines: Lines,
) -> &'a ItemName {
    let Some((ladder, next)) = ladder(item, lines) else {
        return item;
    };
    let has = |(_, own): &(&ItemName, &str)| owned.contains(*own);
    let at = ladder.iter().rposition(has).map_or(0, |i| i + next);
    ladder[at.min(ladder.len() - 1)].0
}

/// Put a chain in front of each event of `flow` granting or showing `item`,
/// ammo or a level of a line. A grant of a level gives the one after the
/// highest Link owns, the top once he owns it. A grant of ammo, and a get
/// window shown after its own grant, name the highest step he owns.
/// With `only`, just the grants at those events. An event nothing leads to
/// never runs, and stays as it is.
pub(super) fn by_level(
    flow: &mut Flowchart,
    model: &Asks,
    item: &ItemName,
    only: Option<&[u16]>,
    lines: Lines,
) -> Result<()> {
    let (ladder, next) = ladder(item, lines).with_context(|| format!("{item} gives by nothing"))?;
    let mut named = events(flow, item);
    if let Some(only) = only {
        named.retain(|(at, _)| only.contains(at));
    }
    named.retain(|&(at, _)| led_to(flow, at));
    ensure!(!named.is_empty(), "{} never grants {item}", flow.name);
    // A line naming the item, said before the grant, names the same level.
    let talks = lines::talks(flow, item).into_iter();
    named.extend(talks.filter(|&at| led_to(flow, at)).map(|at| (at, 1)));
    for (at, after) in named {
        chain(
            flow,
            model,
            &ladder,
            at,
            after.min(next),
            item,
            renamed(item),
        )?;
    }
    Ok(())
}

/// Put a chain in front of the call `at` of `flow`, which gives `item`, so
/// it gives the level after the highest Link owns.
pub(crate) fn by_level_at(
    flow: &mut Flowchart,
    model: &Asks,
    item: &ItemName,
    at: u16,
    lines: Lines,
) -> Result<()> {
    by_level_with(flow, model, item, at, lines, renamed(item))
}

/// [`by_level_at`] for an event that shows `item` some other way than by
/// naming it to a grant: `name` has a copy of it show another level.
pub(super) fn by_level_with(
    flow: &mut Flowchart,
    model: &Asks,
    item: &ItemName,
    at: u16,
    lines: Lines,
    name: impl Fn(&mut Flowchart, u16, &ItemName) -> Result<()>,
) -> Result<()> {
    let (ladder, next) = ladder(item, lines).with_context(|| format!("{item} gives by nothing"))?;
    chain(flow, model, &ladder, at, next, item, name)
}

/// Put a chain in front of each talk of `flow` saying `says`, a line's copy
/// naming `item`, a check's that isn't a gift's. Said before Link gets it,
/// it names the level a grant gives him. Said after (`after`), it names the
/// highest he owns.
pub(super) fn talks_by_level(
    flow: &mut Flowchart,
    model: &Asks,
    item: &ItemName,
    says: &str,
    after: bool,
    lines: Lines,
) -> Result<()> {
    let (ladder, next) = ladder(item, lines).with_context(|| format!("{item} gives by nothing"))?;
    let talks = lines::saying(flow, says);
    ensure!(!talks.is_empty(), "{} never says {says}", flow.name);
    let past = if after { 0 } else { next.min(1) };
    for at in talks {
        // A skip can cut the line.
        if !led_to(flow, at) {
            continue;
        }
        chain(flow, model, &ladder, at, past, item, renamed(item))?;
    }
    Ok(())
}

/// The events of `flow` granting `item`, each with how many levels past
/// the highest owned it gives: 1 for a grant, 0 for a window alone. A window
/// that opens ahead of its grant, as Saria's does, is still 1.
fn events(flow: &Flowchart, item: &ItemName) -> Vec<(u16, usize)> {
    let grants = flows::running_on(flow, GRANT, ACTOR, item);
    let leads = |from, to| flows::reachable_from(flow, Some(from)).contains(&to);
    let ahead = |at| (grants.iter()).any(|&grant| leads(at, grant) && !leads(grant, at));
    let calls = (0u16..)
        .zip(&flow.events)
        .filter_map(|(i, e)| match &e.kind {
            EventKind::SubFlow { params, .. } if names_item(params, &[item]) => {
                Some((i, usize::from(!window_alone(&e.kind) || ahead(i))))
            }
            _ => None,
        });
    (grants.iter().map(|&i| (i, 1))).chain(calls).collect()
}

/// Whether an event only opens the "You got" window, granting nothing.
fn window_alone(kind: &EventKind) -> bool {
    matches!(kind, EventKind::SubFlow { flowchart, entry_point, .. }
        if flowchart == POUCH && entry_point == WINDOW)
}

/// Whether anything in `flow` leads to event `at`.
fn led_to(flow: &Flowchart, at: u16) -> bool {
    !flow.links_to(at).is_empty()
}

/// The counter an inline grant `at` opens on `item` once it's given.
fn counted(flow: &Flowchart, at: u16, item: &ItemName) -> Option<u16> {
    let grants = running(flow, GRANT);
    if !grants.contains(&at) {
        return None;
    }
    let counters = flows::running_on(flow, POPUP, field::ACTOR_NAME.get(), item);
    std::iter::successors(flow.next(at), |&e| flow.next(e))
        .take_while(|e| !grants.contains(e))
        .find(|e| counters.contains(e))
}

/// Send whatever led to event `at` through the pouch questions instead.
/// `at` itself stays as the lowest level's branch. `name` has an event name
/// another level than `item`. A grant's counter goes by what it gave.
fn chain(
    flow: &mut Flowchart,
    model: &Asks,
    line: &[(&ItemName, &str)],
    at: u16,
    after: usize,
    item: &ItemName,
    name: impl Fn(&mut Flowchart, u16, &ItemName) -> Result<()>,
) -> Result<()> {
    // Before the grant's copies are made: each goes on to what it does.
    if let Some(counter) = counted(flow, at, item) {
        chain(flow, model, line, counter, 0, item, renamed(item))?;
    }
    let links = flow.links_to(at);
    let top = line.len() - 1;
    let mut head = at;
    for (owned, &(_, pouch)) in line.iter().enumerate().skip(1 - after) {
        let give = (owned + after).min(top);
        let yes = match give {
            0 => at,
            _ => {
                let copy = flow.push(flow.events[at as usize].kind.clone());
                name(flow, copy, line[give].0)?;
                copy
            }
        };
        head = model.ask(flow, pouch, yes, head)?;
    }
    if item != line[0].0.get() {
        name(flow, at, line[0].0)?;
    }
    rewrite::relink(flow, at, links, head)
}

/// [`rename`] from `item`, for a [`chain`].
fn renamed(item: &ItemName) -> impl Fn(&mut Flowchart, u16, &ItemName) -> Result<()> {
    move |flow, at, to| rename(flow, at, item, to)
}

/// Name `to` wherever event `at` names `from` as its item.
fn rename(flow: &mut Flowchart, at: u16, from: &ItemName, to: &ItemName) -> Result<()> {
    if param(params_mut(&mut flow.events[at as usize].kind), NAME) == Some(from.get()) {
        // A sale shows its item.
        sales::show(flow, at, to)?;
    }
    let kind = &mut flow.events[at as usize].kind;
    // A chest's flow passes its item on as `ContentName`, a cow's song as
    // our own argument.
    let calls = ITEM_PARAMS.into_iter().chain([field::CONTENT_NAME]);
    let keys: Vec<&str> = match kind {
        EventKind::Action { .. } => vec![ACTOR, field::ACTOR_NAME.get()],
        _ => (calls.map(|k| k.get()))
            .chain([crate::cows::ARG_ITEM])
            .collect(),
    };
    let params = params_mut(kind);
    for key in keys {
        if param(params, key) == Some(from) {
            flows::set(params, key, string(to))?;
        }
    }
    // A talk, or a sale's thanks, by a line naming it.
    lines::repoint(params, from, to)
}

#[cfg(test)]
pub(super) mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::gamedata::{Op, got_key};
    use crate::gifts::tests::*;
    use crate::known::item;

    #[test]
    fn an_owned_level_is_the_next_one_up_to_the_top() {
        needs_names!();
        let owned = |names: &[&ItemName]| names.iter().map(|n| n.to_string()).collect();
        let (hook, long) = (item::HOOKSHOT, item::LONGSHOT);
        assert_eq!(
            owned_level(hook, &owned(&[]), Lines::climbing()),
            hook.get()
        );
        assert_eq!(
            owned_level(hook, &owned(&[hook]), Lines::climbing()),
            long.get()
        );
        assert_eq!(
            owned_level(hook, &owned(&[long]), Lines::climbing()),
            long.get()
        );
        assert_eq!(
            owned_level(
                &ItemName::of("Item_FakeRupee"),
                &owned(&[hook]),
                Lines::climbing()
            ),
            "Item_FakeRupee"
        );
    }

    /// Each gift `pick` finds dealt `dealt`, with progressive items on, and
    /// the flow its grant ends up in.
    fn dealt(
        pick: impl Fn(&Gift) -> bool,
        dealt: &ItemName,
    ) -> Option<Vec<(&'static Gift, Flowchart)>> {
        let romfs = crate::game::dev_dump()?;
        let gifts: Vec<&Gift> = GIFTS.iter().filter(|g| pick(g)).collect();
        let drops = (gifts.iter())
            .map(|g| (g.hash(), Dropped::from(dealt)))
            .collect();
        let mut rewrites = Rewrites::new(&romfs);
        // Talon's grant is the trade chain's, which a seed adds first.
        crate::trade_chain::deal(&mut rewrites, &drops).unwrap();
        let rewrites = given_all(
            rewrites,
            &drops,
            crate::progressive::Lines::climbing(),
            crate::gifts::Rules::usual(&Default::default()),
        );
        let at = |g| moved_to(g, dealt, GrantAt::Scene).unwrap_or(g.flow.get());
        let written = |g| (g, written(&rewrites, at(g)));
        Some(gifts.into_iter().map(written).collect())
    }

    /// How many events of `flow` give `item`.
    pub(in crate::gifts) fn giving(flow: &Flowchart, item: &ItemName) -> usize {
        let gives = |&&(_, after): &&(u16, usize)| after == 1;
        events(flow, item).iter().filter(gives).count()
    }

    /// One gift of each `How` that chains.
    fn kinds(g: &Gift) -> bool {
        match g.how {
            How::Calls { .. } => g.giver == "King Zora",
            // The opening asks no pouch: `pocket::level` settles its level.
            How::Opening => false,
            _ => true,
        }
    }

    /// Each of [`kinds`] dealt `item` asks the pouch for `asks` and can
    /// give `gives`.
    fn asks_then_gives(item: &ItemName, asks: &ItemName, gives: &ItemName) {
        let Some(dealt) = dealt(kinds, item) else {
            return;
        };
        let asks = format!("Actor=\"{asks}\"");
        for (gift, flow) in dealt {
            let flow = flows::render(&flow);
            assert!(flow.contains(&*asks), "{} never asks {asks}", gift.giver);
            assert!(
                flow.contains(gives.get()),
                "{} never gives {gives}",
                gift.giver
            );
        }
    }

    #[test]
    fn a_gift_of_each_kind_gives_the_hookshot_or_the_longshot_by_the_pouch() {
        asks_then_gives(item::HOOKSHOT, item::HOOKSHOT, item::LONGSHOT);
    }

    /// Owning any item that turns magic on gives the jar.
    #[test]
    fn a_gift_dealt_a_magic_jar_gives_it_once_link_owns_any_magic() {
        needs_names!();
        let jar = crate::known::item::OBJ_MAGIC_JAR_SMALL;
        for apart in [false, true] {
            let lines = Lines {
                magic_apart: apart,
                ..Lines::default()
            };
            let none = BTreeSet::new();
            assert_eq!(owned_level(jar, &none, lines), ammo::without(lines).get());
            for giver in crate::ammo::givers(apart) {
                let owned = BTreeSet::from([giver.get().to_owned()]);
                assert_eq!(owned_level(jar, &owned, lines), jar.get(), "{giver}");
            }
        }
    }

    #[test]
    fn a_gift_of_each_kind_dealt_arrows_gives_a_red_rupee_without_the_bow() {
        let arrows = crate::known::item::T_BOX_ARROW_BUNDLE_SMALL;
        asks_then_gives(
            arrows,
            crate::known::item::WEAPON_RANGE_BOW,
            ammo::without(Lines::default()),
        );
    }

    /// Each sale's calls naming a level of the Hookshot's line, by the
    /// `ActorName` they sell, with what they show and the line said once
    /// paid. Granny's shop grants inline, with nothing on display.
    #[test]
    fn a_sale_shows_and_thanks_by_the_level_it_sells() {
        let sale = |g: &Gift| matches!(g.how, How::Sale { .. });
        let Some(dealt) = dealt(sale, item::HOOKSHOT) else {
            return;
        };
        let line = [item::HOOKSHOT, item::LONGSHOT];
        for (gift, flow) in dealt {
            let mut sold = BTreeSet::new();
            for e in &flow.events {
                let EventKind::SubFlow { params, .. } = &e.kind else {
                    continue;
                };
                let Some(item) = param(params, NAME).filter(|i| line.iter().any(|l| l == i)) else {
                    continue;
                };
                sold.insert(item.to_string());
                for (key, value) in params {
                    if let Value::ActorId { name, .. } = value
                        && key == super::super::sales::DISPLAY
                    {
                        assert_eq!(name, item, "{} shows {name}", gift.giver);
                    }
                }
                if let Some(paid) = param(params, field::PAYMENT_MESSAGE_ID)
                    && paid.contains("Talk_03")
                {
                    assert!(
                        paid.ends_with(&format!("_{item}")),
                        "{}: {paid}",
                        gift.giver
                    );
                }
            }
            let line: BTreeSet<_> = line.iter().map(|i| i.to_string()).collect();
            assert_eq!(sold, line, "{}", gift.giver);
        }
    }

    #[test]
    fn ammo_steps_from_the_rupee_through_every_level_that_fires_it() {
        needs_names!();
        let (bombs, next) = ladder(item::BOMB_BUNDLE_SMALL, Lines::default()).unwrap();
        let pouches: Vec<&str> = bombs.iter().map(|(_, p)| *p).collect();
        let bags = [
            item::BOMB_BAG_SMALL,
            item::BOMB_BAG_MEDIUM,
            item::BOMB_BAG_LARGE,
        ];
        assert_eq!(pouches[1..], bags.map(|b| b.get()));
        assert_eq!(
            (bombs[0].0, bombs[1].0, next),
            (ammo::without(Lines::default()), item::BOMB_BUNDLE_SMALL, 0)
        );
        assert_eq!(ladder(item::HOOKSHOT, Lines::default()).unwrap().1, 1);
    }

    #[test]
    fn no_level_is_granted_after_another() {
        // One gift a flow: two gifts of one scene each grant in turn.
        let mut one = HashMap::new();
        for g in &GIFTS {
            one.entry(g.flow).or_insert(g.hash());
        }
        let opening = |g: &Gift| matches!(g.how, How::Opening);
        let fits = |g: &Gift| one.get(g.flow) == Some(&g.hash()) && !opening(g);
        let Some(dealt) = dealt(fits, item::HOOKSHOT) else {
            return;
        };
        for (_, flow) in dealt {
            // A reward's sale loops back to it, where its once-guard, set by
            // then, passes the grant over.
            let guard = (0u16..).zip(&flow.events).find_map(|(i, e)| match &e.kind {
                EventKind::Switch { params, .. } => flows::param(params, flows::GAME_DATA)
                    .is_some_and(|n| n.starts_with("Rando_Gift_"))
                    .then_some(i),
                _ => None,
            });
            let grants: Vec<u16> = [item::HOOKSHOT, item::LONGSHOT]
                .iter()
                .flat_map(|i| events(&flow, i))
                .filter(|&(e, after)| after == 1 && !window_alone(&flow.events[e as usize].kind))
                .map(|(e, _)| e)
                .collect();
            for &g in &grants {
                let after = crate::flows::next_of(&flow.events[g as usize].kind).flatten();
                let reached = flows::reachable_avoiding(&flow, after, guard);
                let twice: Vec<_> = grants.iter().filter(|e| reached.contains(e)).collect();
                assert!(twice.is_empty(), "{}: #{g} then {twice:?}", flow.name);
            }
        }
    }

    #[test]
    fn a_gift_holding_its_flow_mates_level_chains_only_its_own_call() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let archery = |item: &ItemName| {
            let g = GIFTS
                .iter()
                .find(|g| g.flow == flow::MINIGAME_HORSEBACK_ARCHERY && g.item == item);
            g.unwrap()
        };
        let (quiver, heart) = (archery(item::QUIVER_MEDIUM), archery(HEART));
        let How::Calls { call, .. } = quiver.how else {
            panic!("the archery prizes are calls")
        };
        let before = flows::load(&romfs, quiver.flow).unwrap().unwrap();
        let at = |gift: &Gift| naming(&before, call, gift.item, &BTreeSet::new());
        let drops = HashMap::from([(heart.hash(), Dropped::from(item::QUIVER_MEDIUM))]);
        let rewrites = given_all(
            Rewrites::new(&romfs),
            &drops,
            crate::progressive::Lines::climbing(),
            crate::gifts::Rules::usual(&Default::default()),
        );
        let after = written(&rewrites, quiver.flow);
        let led = |flow: &Flowchart, gift: &Gift| {
            at(gift)
                .iter()
                .map(|&e| flow.links_to(e))
                .collect::<Vec<_>>()
        };
        // The heart prize asks the pouch first. The quiver prize, whose
        // level the game picks, is reached as it was.
        assert_ne!(led(&before, heart), led(&after, heart));
        assert_eq!(led(&before, quiver), led(&after, quiver));
    }

    #[test]
    fn two_bowling_prizes_dealt_a_bomb_bag_each_give_by_the_pouch() {
        let bowling =
            |g: &Gift| g.giver.starts_with("Bombchu bowling") && g.item != item::BOMB_BAG_MEDIUM;
        let Some(dealt) = dealt(bowling, item::BOMB_BAG_SMALL) else {
            return;
        };
        assert_eq!(dealt.len(), 2);
        // Both prizes are in one flow. Each has a chain of its own, giving
        // the top level to Link with the one before it and to Link with the
        // top. The third prize, left as it was, gives it once.
        let large = item::BOMB_BAG_LARGE;
        assert_eq!(giving(&dealt[0].1, large), 1 + 2 * 2);
    }

    /// The fountains' skip leaves the line naming the spell with nothing
    /// leading to it. What the skip leaves still gives by level.
    #[test]
    fn a_skipped_fountain_gives_by_level() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let fountains = crate::fountain::FOUNTAINS;
        let gifts: Vec<&Gift> = (GIFTS.iter())
            .filter(|g| fountains.contains(&g.flow))
            .collect();
        assert!(!gifts.is_empty());
        let small = item::BOMB_BAG_SMALL;
        let drops = (gifts.iter())
            .map(|g| (g.hash(), Dropped::from(small)))
            .collect();
        let mut rewrites = Rewrites::new(&romfs);
        crate::fountain::trim(&mut rewrites).unwrap();
        let rewrites = given_all(
            rewrites,
            &drops,
            Lines::climbing(),
            crate::gifts::Rules::usual(&Default::default()),
        );
        for gift in gifts {
            let flow = written(&rewrites, gift.flow.get());
            let top = giving(&flow, item::BOMB_BAG_LARGE);
            assert!(top > 0, "{} never gives the top level", gift.flow);
        }
    }

    /// Whether `program` is true for a Link who owns `owned`.
    fn holds(program: &[Op], owned: &BTreeSet<String>) -> bool {
        let is = |h| {
            let hash = |p: &String| got_key(p);
            owned.iter().any(|p| hash(p) == h)
        };
        let mut stack: Vec<bool> = Vec::new();
        for &op in program {
            let term = match op {
                Op::Bool(h) => is(h),
                Op::Not => !stack.pop().unwrap(),
                Op::And => stack.pop().unwrap() & stack.pop().unwrap(),
                Op::Or => stack.pop().unwrap() | stack.pop().unwrap(),
                op => panic!("{op:?} in a step"),
            };
            stack.push(term);
        }
        stack.pop().unwrap()
    }

    /// What a chest dropping `item`'s copy gives, by the hook.
    fn chest(item: &ItemName, owned: &BTreeSet<String>, lines: Lines) -> String {
        let keyed = [ammo::line(item, lines).unwrap(), low::line(lines).unwrap()];
        let copy = ammo::copy(item, lines).unwrap();
        let keyed: Vec<Vec<(&str, &str)>> = (keyed.iter())
            .map(|l| l.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect())
            .collect();
        let keyed: Vec<&[(&str, &str)]> = keyed.iter().map(Vec::as_slice).collect();
        let bytes = zootr_hook::encode(&zootr_hook::TableSpec {
            keyed: &keyed,
            ..Default::default()
        });
        let header = zootr_hook::Header::read(&bytes);
        let table = zootr_hook::Table::parse(&header, &bytes[zootr_hook::HEADER..]).unwrap();
        let (_, levels, _) = table.find(copy.as_bytes()).unwrap();
        let owns = |p: &[u8]| owned.iter().any(|o| o.as_bytes() == p);
        let given = zootr_hook::give(&table, levels, &owns).unwrap();
        String::from_utf8(given.to_vec()).unwrap()
    }

    /// A pot, a gift and a chest dealt the same ammo give the same thing,
    /// whatever Link is low on: the supply while he can't fire it, a
    /// rupee with him full on them all, and the ammo once he can.
    #[test]
    fn every_holder_gives_the_same_stand_in() {
        needs_names!();
        let lines = Lines::widest(false);
        let supplies: Vec<_> = low::supplies(lines).collect();
        for (item, fires) in ammo::NEEDS {
            let pouch = ammo::pouches(fires, lines)[0].to_string();
            let fired = [pouch, ammo::owns_exp(fires)];
            for low in [None].into_iter().chain((0..supplies.len()).map(Some)) {
                for fires in [false, true] {
                    let mut owned: BTreeSet<String> =
                        low.map(|i| supplies[i].1.to_owned()).into_iter().collect();
                    owned.extend(fired.iter().filter(|_| fires).cloned());
                    let want = match (fires, low) {
                        (true, _) => item.get(),
                        (false, Some(i)) => supplies[i].0.get(),
                        (false, None) => ammo::without(lines).get(),
                    };
                    let steps = crate::shows::steps(item, lines).unwrap();
                    let stands: Vec<_> = (steps.iter())
                        .filter(|(_, program)| holds(program, &owned))
                        .map(|(shows, _)| *shows)
                        .collect();
                    assert_eq!(stands, [want], "a pot of {item}");
                    let gift = owned_level(item, &owned, lines);
                    assert_eq!(gift, want, "a gift of {item}");
                    assert_eq!(chest(item, &owned, lines), want, "a chest of {item}");
                }
            }
        }
    }
}
