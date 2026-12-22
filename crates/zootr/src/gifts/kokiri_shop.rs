//! The Kokiri shopkeeper hands Link a Deku Shield whenever he talks to
//! him without one on, from the Deku Tree's Step02 until the Kokiri
//! Emerald or Zelda, and again each time after (`present_DekuSheld`).
//!
//! With NPC Gifts on he gives it exactly once instead, at any time (#909):
//! every talk asks the gift's own Bool first, the first gift gives the dealt
//! item and sets it, and the repeat gift is never reached.

use super::*;

pub(super) const FLOW: &Name = actor::NPC_KOKIRI_001_SHOP_CHILD;
/// The Bool set once the shopkeeper's gift is given.
pub(super) const GIVEN: &str = "Randomizer_KokiriShopGift";
/// The gift's grant, in both the first and the repeat gift.
pub(super) const CALL: [Call; 1] = [get(flow::GET_IN_EVENT_MASK)];

/// Give the shopkeeper's gift once, whatever the seed dealt there.
/// Runs before the gifts are dealt, which rename its grant and repoint
/// its line.
pub(super) fn once(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    flows::edit(romfs, rewrites, FLOW, given_once)
}

fn given_once(f: &mut Flowchart) -> Result<()> {
    let present = present(f)?;
    let EventKind::SubFlowSwitch { cases, .. } = &f.events[present as usize].kind else {
        unreachable!("present finds a sub-flow switch");
    };
    let cases = cases.clone();
    // The first gift: its line, the grant, then the vanilla Bool.
    let line = said(f, field::TALK_0100)?;
    let marked = sets(
        f,
        flag::HAVE_TALKED_NPC_KOKIRI_001_SHOP_CHILD_PRESENT_DEKU_SHIELD,
    )?;
    let EventKind::Action {
        next: Some(back), ..
    } = f.events[marked as usize].kind
    else {
        bail!("{} marks the gift and stops", f.name);
    };
    let EventKind::Return { code } = f.events[back as usize].kind else {
        bail!("{} marks the gift without returning", f.name);
    };
    let (given, not_given): (Vec<&(u32, u16)>, Vec<_>) =
        cases.iter().partition(|(c, _)| *c == code);
    let ([(_, given)], [(_, not_given)]) = (&given[..], &not_given[..]) else {
        bail!("{} returns from the gift other than two ways", f.name);
    };
    let (given, not_given) = (*given, *not_given);
    // Set the Bool, then go on as the talk does after a gift.
    let mark = set_true(f, GIVEN, Some(given))?;
    f.link(Link::Next(marked), Some(mark))?;
    // Every talk asks the Bool before the quest's: unset gives.
    let talked = sets(f, flag::NPC_KOKIRI_001_SHOP_CHILD_NAVI_HAS_TALKED)?;
    let EventKind::Action {
        next: Some(talk), ..
    } = f.events[talked as usize].kind
    else {
        bail!("{} ends its talk at Navi", f.name);
    };
    let ask = bool_switch(f, GIVEN, vec![(0, talk), (1, line)])?;
    let ask = f.push(ask);
    f.link(Link::Next(talked), Some(ask))?;
    // The repeat gift: never reached, the talk goes on as without a gift.
    let into: Vec<(u16, usize)> = (0u16..)
        .zip(&f.events)
        .flat_map(|(i, e)| match &e.kind {
            EventKind::Switch { cases, .. } | EventKind::SubFlowSwitch { cases, .. } => {
                (cases.iter().enumerate())
                    .filter(|(_, (_, to))| *to == present)
                    .map(|(n, _)| (i, n))
                    .collect()
            }
            _ => Vec::new(),
        })
        .collect();
    ensure!(!into.is_empty(), "{} never offers the gift", f.name);
    for (i, n) in into {
        f.link(Link::Branch(i, n), Some(not_given))?;
    }
    Ok(())
}

/// The call to `present_DekuSheld`, the vanilla gift.
fn present(f: &Flowchart) -> Result<u16> {
    let calls: Vec<u16> = (0u16..)
        .zip(&f.events)
        .filter(|(_, e)| {
            matches!(&e.kind, EventKind::SubFlowSwitch { flowchart, entry_point, .. }
                if flowchart.is_empty() && entry_point == flow::PRESENT_DEKU_SHELD.get())
        })
        .map(|(i, _)| i)
        .collect();
    match calls[..] {
        [one] => Ok(one),
        _ => bail!(
            "{} calls {} {} times",
            f.name,
            flow::PRESENT_DEKU_SHELD,
            calls.len()
        ),
    }
}

/// The one talk saying `label`.
fn said(f: &Flowchart, label: &Name) -> Result<u16> {
    let says = |p: &Params| {
        param(p, field::MESSAGE_ID).is_some_and(|m| m.rsplit(':').next() == Some(label.get()))
    };
    let talks: Vec<u16> = (0u16..)
        .zip(&f.events)
        .filter(|(_, e)| matches!(&e.kind, EventKind::Action { params, .. } if says(params)))
        .map(|(i, _)| i)
        .collect();
    match talks[..] {
        [one] => Ok(one),
        _ => bail!("{} says {label} {} times", f.name, talks.len()),
    }
}

/// The one event setting the Bool `name`.
fn sets(f: &Flowchart, name: &Name) -> Result<u16> {
    let at: Vec<u16> = (flows::events(f, SET_BOOL).into_iter())
        .filter(|(_, p)| param(p, GAME_DATA) == Some(name.get()))
        .map(|(i, _)| i)
        .collect();
    match at[..] {
        [one] => Ok(one),
        _ => bail!("{} sets {name} {} times", f.name, at.len()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::Flows;

    /// The shopkeeper's flow as `give_all` writes it with his gift dealt
    /// `item`, rendered, beside vanilla's.
    fn given(romfs: &Romfs, item: &str) -> (String, String) {
        let gift = GIFTS.iter().find(|g| g.flow == FLOW).unwrap();
        let drops = HashMap::from([(gift.hash(), Drop::from(item.to_owned()))]);
        let mut rewrites = Rewrites::default();
        give_all(
            romfs,
            &Flows::shared(romfs).unwrap(),
            &mut rewrites,
            &drops,
            crate::progressive::Lines::default(),
            crate::gifts::Rules::usual(&[Setting::NpcGifts.to_string()].into()),
            crate::prices::Asking::vanilla(),
        )
        .unwrap();
        let before = flows::load(romfs, FLOW).unwrap().unwrap();
        let after = Flowchart::parse(&rewrites[&flows::rel(FLOW)])
            .unwrap()
            .unwrap();
        (flows::render(&before), flows::render(&after))
    }

    /// The event of `rendered` numbered `n`.
    fn event(rendered: &str, n: &str) -> String {
        let at = format!("#{n} ");
        (rendered.lines().find(|l| l.starts_with(&at)))
            .unwrap_or_else(|| panic!("no {at}in {rendered}"))
            .into()
    }

    #[test]
    fn the_shopkeeper_gives_once_and_never_again() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (_, after) = given(&romfs, "Item_A");
        let asks: Vec<&str> = (after.lines())
            .filter(|l| l.contains(GIVEN) && l.contains("IsGameDataBool"))
            .collect();
        assert_eq!(asks.len(), 1, "{asks:#?}");
        let ask = asks[0];
        // Every talk asks the Bool right after Navi's: set goes on as
        // before, unset says the first gift's line.
        let navi = event(&after, "16");
        let at = ask.split(' ').next().unwrap();
        assert!(navi.ends_with(&format!(" -> {at}")), "{navi}");
        assert!(ask.ends_with("? 0:#9 1:#58"), "{ask}");
        // The first gift grants the dealt item, its line names it too.
        let grant = event(&after, "110");
        assert!(grant.contains("\"Item_A\""), "{grant}");
        let line = event(&after, "58");
        assert!(
            line.contains(&format!("{}_Item_A\"", field::TALK_0100)),
            "{line}"
        );
        // Its vanilla Bool, then ours, then the talk after a gift.
        let marked = event(&after, "60");
        let mark = marked.rsplit(" -> ").next().unwrap();
        let ours = event(&after, mark.trim_start_matches('#'));
        assert!(
            ours.contains(GIVEN) && ours.contains("Value=true"),
            "{ours}"
        );
        assert!(ours.ends_with(" -> #77"), "{ours}");
        // Nothing reaches the repeat gift: the step's question goes on as
        // without one.
        assert!(event(&after, "11").ends_with("? 0:#14 1:#64"));
        assert!(
            !after
                .lines()
                .any(|l| l.contains(" 0:#76") || l.contains(" 1:#76"))
        );
    }

    #[test]
    fn a_shuffled_shopkeeper_dealt_his_shield_gives_once() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (_, after) = given(&romfs, actor::OBJ_SHIELD_DEKU);
        assert!(after.contains(GIVEN));
        assert!(event(&after, "110").contains(&format!("\"{}\"", actor::OBJ_SHIELD_DEKU)));
    }

    #[test]
    fn the_shopkeepers_bool_comes_with_npc_gifts() {
        let on = |s: &[Setting]| s.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>();
        assert!(flags(&on(&[Setting::NpcGifts])).contains(&GIVEN.to_string()));
        assert!(!flags(&on(&[])).contains(&GIVEN.to_string()));
    }
}
