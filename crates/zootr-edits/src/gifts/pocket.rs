//! How the opening gives the checks it holds (`holders::gifts::pocket` says
//! which).

use super::*;

use later::models;

/// Where `gift`'s grant moves when its scene can't play or comes later: the
/// opening for a pocketed one, else its caller.
pub(super) fn moved_to(gift: &Gift, placement: Placement) -> Option<&'static str> {
    match placement {
        Placement::Pocket => Some(crate::opening::OPENING.get()),
        Placement::Lost => gift.caller(),
        Placement::Scene => (gift.caller()).filter(|_| matches!(gift.how, How::Later { .. })),
    }
}

/// The level of `item` a pocketed check gives: the opening can't ask the pouch
/// right after its own grants (it still reads them as missing), so the
/// level comes from what the opening grants before it.
pub(super) fn level<'a>(
    romfs: &Romfs,
    rewrites: &Rewrites,
    item: &'a str,
    lines: crate::progressive::Lines,
) -> Result<&'a str> {
    let opening = flows::current(romfs, rewrites, crate::opening::OPENING)?;
    let owned = (flows::running(&opening, GRANT).into_iter())
        .filter_map(|at| match &opening.events[at as usize].kind {
            EventKind::Action { params, .. } => param(params, ACTOR).map(str::to_owned),
            _ => None,
        })
        .collect();
    Ok(levels::owned_level(item, &owned, lines))
}

/// Grant `item` in the opening just before its autosave, then show the get
/// window. Fails when nothing leads to the autosave, as the grant would
/// never be reached.
pub(super) fn grant_before_save(flow: &mut Flowchart, flows: &Flows, item: &str) -> Result<()> {
    let save = only(flow, crate::opening::AUTOSAVE)?;
    let callers = flow.links_to(save);
    let first = models(flows)?.push(flow, string(item), Some(save))?;
    relink(flow, save, callers, first)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gifts::tests::written;
    use crate::grant;
    use crate::holders::gifts::givers::{IMPA, MALON, RAURU, ZELDA};
    use crate::known::{FlowName, ItemName, item};
    use crate::settings::{At, DoorOfTime, DungeonRewards, LinksPocket, Words};
    use crate::vocab::Item;
    use oot_api::Check;

    fn on(ids: &[At]) -> Words {
        Words::of(ids.iter().copied())
    }

    fn hash_of(flow: &FlowName) -> u64 {
        GIFTS.iter().find(|g| g.flow == flow).unwrap().hash()
    }

    fn rauru() -> &'static Gift {
        GIFTS.iter().find(|g| g.flow == RAURU).unwrap()
    }

    #[test]
    fn the_open_door_grants_rauru_s_item_before_the_opening_saves() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = Flows::shared(&romfs).unwrap();
        let opening = |ids: &[At], dealt: Option<&ItemName>| {
            let drops = (dealt.into_iter())
                .map(|i| (rauru().hash(), Drop::from(i.to_string())))
                .collect();
            let mut rewrites = Rewrites::default();
            give_all(
                &romfs,
                &all,
                &mut rewrites,
                &drops,
                crate::progressive::Lines::default(),
                crate::gifts::Rules::usual(&on(ids)),
                crate::prices::Asking::vanilla(),
            )
            .unwrap();
            let rel = flows::rel(crate::opening::OPENING);
            rewrites
                .contains_key(&rel)
                .then(|| written(&rewrites, crate::opening::OPENING))
        };
        // The grant's window, then the autosave.
        let granted_before_save = |flow: &Flowchart, item: &ItemName| {
            let save = only(flow, crate::opening::AUTOSAVE).unwrap();
            let render = flows::render(flow);
            let window = &grant::GET_LINES[1];
            render.contains(item.get())
                && render.contains(window.as_str())
                && flow.links_to(save).iter().any(|l| match *l {
                    Link::Next(at) => match &flow.events[at as usize].kind {
                        EventKind::Action { params, .. } => {
                            param(params, field::MESSAGE_ID) == Some(window.as_str())
                        }
                        _ => false,
                    },
                    _ => false,
                })
        };
        let dealt = opening(
            &[DungeonRewards::Anywhere.at(), DoorOfTime::Open.at()],
            Some(item::HOOKSHOT),
        )
        .unwrap();
        assert!(granted_before_save(&dealt, item::HOOKSHOT));
        assert!(!flows::render(&dealt).contains(item::MEDAL_LIGHT.get()));
        let undealt = opening(&[DoorOfTime::Open.at()], None).unwrap();
        assert!(granted_before_save(&undealt, item::MEDAL_LIGHT));
        let closed = opening(&[DungeonRewards::Anywhere.at()], Some(item::HOOKSHOT));
        assert!(closed.is_none_or(|f| !flows::render(&f).contains(item::HOOKSHOT.get())));
    }

    /// With the Door of Time open too, both windows play in turn, and the
    /// pocket's level counts what Rauru's check gave.
    #[test]
    fn link_s_pocket_is_granted_after_rauru_s_check() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = Flows::shared(&romfs).unwrap();
        let hook = || Drop::from(item::HOOKSHOT.to_string());
        let drops = [
            (rauru().hash(), hook()),
            (Check::LinksPocket.hash(), hook()),
        ]
        .into();
        let mut rewrites = Rewrites::default();
        give_all(
            &romfs,
            &all,
            &mut rewrites,
            &drops,
            crate::progressive::Lines::climbing(),
            crate::gifts::Rules::usual(&on(&[
                DungeonRewards::Anywhere.at(),
                DoorOfTime::Open.at(),
                LinksPocket::Anything.at(),
            ])),
            crate::prices::Asking::vanilla(),
        )
        .unwrap();
        let opening = written(&rewrites, crate::opening::OPENING);
        let granted: Vec<String> = (flows::running(&opening, GRANT).into_iter())
            .filter_map(|at| match &opening.events[at as usize].kind {
                EventKind::Action { params, .. } => param(params, ACTOR).map(str::to_owned),
                _ => None,
            })
            .filter(|i| [item::HOOKSHOT.get(), item::LONGSHOT.get()].contains(&i.as_str()))
            .collect();
        assert_eq!(granted.len(), 2, "{granted:?}");
        assert!(granted.contains(&item::LONGSHOT.to_string()), "{granted:?}");
    }

    #[test]
    fn met_zelda_grants_the_items_at_impa_s_and_malon_s_checks_before_the_save() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = Flows::shared(&romfs).unwrap();
        let drops = [
            (hash_of(IMPA), Drop::from(item::HOOKSHOT.to_string())),
            (hash_of(MALON), Drop::from(item::RANGE_BOW.to_string())),
            (hash_of(ZELDA), Drop::from(item::ZELDA_LETTER.to_string())),
        ]
        .into();
        let mut rewrites = Rewrites::default();
        let on = on(&[
            At::On(Setting::MetZelda),
            At::On(Setting::NpcGifts),
            At::On(Setting::Songs),
        ]);
        let lines = crate::progressive::Lines::default();
        give_all(
            &romfs,
            &all,
            &mut rewrites,
            &drops,
            lines,
            crate::gifts::Rules::usual(&on),
            crate::prices::Asking::vanilla(),
        )
        .unwrap();
        let opening = flows::render(&written(&rewrites, crate::opening::OPENING));
        for got in [item::HOOKSHOT, item::RANGE_BOW, item::ZELDA_LETTER] {
            assert!(opening.contains(got.get()), "{got}");
        }
        assert!(!opening.contains(item::WEIRD_EGG.get()));
        // With Songs off, Impa's check grants its own lullaby.
        let mut rewrites = Rewrites::default();
        let drops = [(hash_of(ZELDA), Drop::from(item::ZELDA_LETTER.to_string()))].into();
        let met = Words::of([Setting::MetZelda]);
        give_all(
            &romfs,
            &all,
            &mut rewrites,
            &drops,
            lines,
            crate::gifts::Rules::usual(&met),
            crate::prices::Asking::vanilla(),
        )
        .unwrap();
        let opening = flows::render(&written(&rewrites, crate::opening::OPENING));
        assert!(opening.contains(item::MELODY_ZELDA_LULLABY.get()));
    }

    #[test]
    fn a_progressive_pocket_counts_the_start_grants() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = Flows::shared(&romfs).unwrap();
        let mut rewrites = Rewrites::default();
        let start = crate::starting::Start::of(&[Item::Hookshot]);
        let pouch = crate::pouch::Pouch::load(&romfs).unwrap();
        crate::opening::grant(&romfs, &mut rewrites, &start.grants(&pouch)).unwrap();
        let drops = [(rauru().hash(), Drop::from(item::HOOKSHOT.to_string()))].into();
        let on = on(&[DungeonRewards::Anywhere.at(), DoorOfTime::Open.at()]);
        give_all(
            &romfs,
            &all,
            &mut rewrites,
            &drops,
            crate::progressive::Lines::climbing(),
            crate::gifts::Rules::usual(&on),
            crate::prices::Asking::vanilla(),
        )
        .unwrap();
        let render = flows::render(&written(&rewrites, crate::opening::OPENING));
        assert_eq!(render.matches(item::LONGSHOT.get()).count(), 1);
        assert!(!render.contains("EventQueryIsExistInPouch"));
    }

    /// The opening's grant is refused, not left where nothing reaches it,
    /// when no event leads to the autosave.
    #[test]
    fn a_grant_nothing_leads_to_is_refused() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = Flows::shared(&romfs).unwrap();
        let mut flow = flows::load(&romfs, crate::opening::OPENING)
            .unwrap()
            .unwrap();
        let save = only(&flow, crate::opening::AUTOSAVE).unwrap();
        // Away from the autosave, as a branch can't end the flow.
        let elsewhere = u16::from(save == 0);
        for link in flow.links_to(save) {
            flow.link(link, Some(elsewhere)).unwrap();
        }
        let refused = grant_before_save(&mut flow, &all, item::HOOKSHOT.get()).unwrap_err();
        assert!(refused.to_string().contains("never reaches"), "{refused}");
    }
}
