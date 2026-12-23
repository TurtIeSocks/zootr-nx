//! Checks the opening gives: Link's Pocket, which has no other giver, and
//! those whose scenes a new game's settings never let play. With the Door of
//! Time not Closed, Rauru's scene never plays, so the opening gives his
//! check, as Ship does. Met Zelda gives Zelda's letter, Impa's and Malon's
//! checks the same way, and Gerudo Fortress Freed the membership card's
//! while it isn't shuffled.

use std::collections::BTreeSet;

use super::givers::{CARD_SCENE, IMPA, MALON, RAURU, ZELDA};
use super::{GIFTS, Gift, How};
use crate::holders::carpenters;
use crate::known::{FlowName, ItemName};
use crate::settings::{Setting, Words, past_rauru};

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
pub fn pinned(on: &Words) -> Vec<(u64, &'static ItemName)> {
    let pin = |flow: &FlowName, setting: Setting| {
        let gift = GIFTS.iter().find(|g| g.flow == flow)?;
        on.has(setting).then(|| (gift.hash(), gift.item))
    };
    pin(ZELDA, Setting::MetZelda).into_iter().collect()
}

impl Gift {
    /// Whether the opening gives it in a new game with `on`. A pinned
    /// check's and Impa's are given dealt or not, as their scenes never
    /// play (Impa's holds the lullaby with Songs off). Malon's only when
    /// dealt, as Met Zelda leaves no need for the egg.
    pub fn pocket(&self, on: &Words) -> bool {
        let met = on.has(Setting::MetZelda);
        if matches!(self.how, How::Opening) {
            return self.dealt(on);
        }
        match self.flow {
            f if f == RAURU => past_rauru(on),
            f if f == ZELDA || f == IMPA => met,
            f if f == MALON => met && self.dealt(on),
            f if f == CARD_SCENE => carpenters::card_in_hand(on),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::{FlowName, item};
    use crate::settings::{At, DoorOfTime, DungeonRewards, GerudoFortress, LinksPocket};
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

    fn hash_of(flow: &FlowName) -> u64 {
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
        let letter = item::ZELDA_LETTER;
        assert_eq!(
            pinned(&on(&[At::On(Setting::MetZelda)])),
            [(hash_of(ZELDA), letter)]
        );
    }

    #[test]
    fn gerudo_fortress_freed_pockets_the_card_unless_the_gifts_are_shuffled() {
        let card = GIFTS.iter().find(|g| g.flow == CARD_SCENE).unwrap();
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
}
