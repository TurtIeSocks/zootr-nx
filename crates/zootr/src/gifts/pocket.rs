//! Checks the opening gives: Link's Pocket, which has no other giver, and
//! those whose scenes a new game's settings never let play. With the Door of
//! Time not Closed, Rauru's scene never plays, so the opening gives his
//! check, as Ship does. Met Zelda gives
//! Zelda's letter, Impa's and Malon's checks the same way, and Gerudo
//! Fortress Freed the membership card's while it isn't shuffled.

use super::*;
use crate::carpenters;
use crate::settings::{Setting, Words};

use later::models;

/// The checks a new game with `on` gives in its opening.
pub fn pocket(on: &Words) -> BTreeSet<u64> {
    GIFTS
        .iter()
        .filter(|g| g.pocket(on))
        .map(Gift::hash)
        .collect()
}

/// The checks a new game with `on` pins to their own item, by hash: the
/// story items its settings start Link with, so the pool holds no second.
pub fn pinned(on: &Words) -> Vec<(u64, &'static str)> {
    let pin = |flow: &Name, setting: Setting| {
        let gift = GIFTS.iter().find(|g| g.flow == flow)?;
        on.has(setting).then(|| (gift.hash(), gift.item.get()))
    };
    pin(ZELDA, Setting::MetZelda).into_iter().collect()
}

/// The scenes of Zelda's letter, Impa's lullaby, Malon's Weird Egg and the
/// Gerudo membership card.
const ZELDA: &Name = scene::HRL_CASTLE_0050;
const IMPA: &Name = scene::MELODY_GET_ZELDA;
const MALON: &Name = flow::GOTO_HYRULE_CASTLE;
const CARD: &Name = scene::GERUDO_0025;

impl Gift {
    /// Whether the opening gives it in a new game with `on`. A pinned
    /// check's and Impa's are given dealt or not, as their scenes never
    /// play (Impa's holds the lullaby with Songs off). Malon's only when
    /// dealt, as Met Zelda leaves no need for the egg.
    pub(super) fn pocket(&self, on: &Words) -> bool {
        let met = on.has(Setting::MetZelda);
        if matches!(self.how, How::Opening) {
            return self.dealt(on);
        }
        match self.flow {
            f if f == RAURU => past_rauru(on),
            f if f == ZELDA || f == IMPA => met,
            f if f == MALON => met && self.dealt(on),
            f if f == CARD => carpenters::card_in_hand(on),
            _ => false,
        }
    }

    /// Where its grant moves when its scene can't play or comes later: the
    /// opening for a pocketed one, else its caller.
    pub(super) fn moved_to(&self, placement: Placement) -> Option<&'static str> {
        match placement {
            Placement::Pocket => Some(crate::opening::OPENING.get()),
            Placement::Lost => self.caller(),
            Placement::Scene => (self.caller()).filter(|_| matches!(self.how, How::Later { .. })),
        }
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
    use crate::known::item;
    use crate::settings::{At, DoorOfTime, DungeonRewards, GerudoFortress, LinksPocket};
    use crate::vocab::Item;
    use oot_api::Check;

    fn on(ids: &[At]) -> Words {
        Words::of(ids.iter().copied())
    }

    fn rauru() -> &'static Gift {
        GIFTS.iter().find(|g| g.flow == RAURU).unwrap()
    }

    #[test]
    fn rauru_is_dealt_with_rewards_and_pocketed_with_the_door_open() {
        let rauru = rauru();
        assert!(rauru.dealt(&on(&[DungeonRewards::Anywhere.at()])));
        assert!(rauru.dealt(&on(&[DungeonRewards::Anywhere.at(), DoorOfTime::Open.at()])));
        assert!(rauru.dealt(&on(&[DungeonRewards::Bosses.at()])));
        assert!(!rauru.dealt(&on(&[DungeonRewards::Vanilla.at()])));
        assert!(!rauru.dealt(&on(&[])));
        for door in [
            DoorOfTime::Open.at(),
            crate::settings::DoorOfTime::Song.at(),
        ] {
            assert_eq!(pocket(&on(&[door])), [rauru.hash()].into());
        }
        assert_eq!(
            pocket(&on(&[DungeonRewards::Anywhere.at()])),
            BTreeSet::new()
        );
    }

    fn hash_of(flow: &Name) -> u64 {
        GIFTS.iter().find(|g| g.flow == flow).unwrap().hash()
    }

    #[test]
    fn met_zelda_pockets_her_letter_impa_and_the_dealt_malon() {
        let met = pocket(&on(&[At::On(Setting::MetZelda)]));
        assert_eq!(met, [ZELDA, IMPA].map(hash_of).into());
        let dealt = pocket(&on(&[
            At::On(Setting::MetZelda),
            At::On(Setting::NpcGifts),
            At::On(Setting::Songs),
        ]));
        let all = [ZELDA, IMPA, MALON].map(hash_of).into();
        assert_eq!(dealt, all);
        assert_eq!(
            pocket(&on(&[At::On(Setting::NpcGifts), At::On(Setting::Songs)])),
            BTreeSet::new()
        );
        let letter = item::ZELDA_LETTER.get();
        assert_eq!(
            pinned(&on(&[At::On(Setting::MetZelda)])),
            [(hash_of(ZELDA), letter)]
        );
    }

    #[test]
    fn gerudo_fortress_freed_pockets_the_card_unless_the_gifts_are_shuffled() {
        let card = GIFTS.iter().find(|g| g.flow == CARD).unwrap();
        let freed = on(&[GerudoFortress::Freed.at()]);
        assert_eq!(pocket(&freed), [card.hash()].into());
        let shuffled = on(&[GerudoFortress::Freed.at(), At::On(Setting::NpcGifts)]);
        assert!(pocket(&shuffled).is_empty() && !card.dealt(&shuffled));
        let fast = on(&[
            crate::settings::GerudoFortress::Fast.at(),
            At::On(Setting::NpcGifts),
        ]);
        assert!(pocket(&fast).is_empty() && card.dealt(&fast));
    }

    #[test]
    fn the_open_door_grants_rauru_s_item_before_the_opening_saves() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = Flows::shared(&romfs).unwrap();
        let opening = |ids: &[At], dealt: Option<&Name>| {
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
        let granted_before_save = |flow: &Flowchart, item: &Name| {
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

    #[test]
    fn link_s_pocket_is_dealt_and_given_at_every_pick() {
        let own = GIFTS
            .iter()
            .find(|g| matches!(g.how, How::Opening))
            .unwrap();
        for pick in [
            LinksPocket::StoneOrMedallion.at(),
            LinksPocket::Stone.at(),
            LinksPocket::Medallion.at(),
            LinksPocket::Anything.at(),
        ] {
            assert!(own.dealt(&on(&[pick])), "{pick}");
            assert_eq!(pocket(&on(&[pick])), [own.hash()].into(), "{pick}");
        }
        assert!(!own.dealt(&on(&[LinksPocket::Off.at()])));
        assert_eq!(pocket(&on(&[LinksPocket::Off.at()])), BTreeSet::new());
        assert_eq!(Check::LinksPocket, own.hash());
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
        let pouch = crate::inventory::Pouch::load(&romfs).unwrap();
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
