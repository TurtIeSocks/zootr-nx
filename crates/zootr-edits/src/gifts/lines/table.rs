//! The lines naming a check's vanilla item, one row each.

use std::sync::LazyLock;

use oot_api::Check;

use crate::dampe;
use crate::holders::gifts::givers::{BEAN_SELLER, HEART, cucco, kokiri_shop};
use crate::holders::gifts::{Gift, by_hash};
use crate::known::{ActorName, FlowName, ItemName, Name, actor, field, flow, item, scene};
use crate::scrubs;

/// Where a line's item comes from.
#[derive(Clone, Copy)]
pub(super) enum Source {
    /// The gift saying it, by its check: a flow can hold several gifts (the
    /// galleries, bowling's three prizes).
    Gift(Check),
    /// A check that isn't a gift, by its placement hash, its line said in
    /// `flow` before Link gets its item, or after (`after`).
    Check {
        flow: &'static FlowName,
        hash: u64,
        after: bool,
    },
}

impl Source {
    /// The gift it names, if it's a gift's.
    pub(super) fn gift(self) -> Option<&'static Gift> {
        let Source::Gift(check) = self else {
            return None;
        };
        by_hash(check.hash())
    }
}

/// A line naming an item.
pub(super) struct Named {
    pub from: Source,
    /// Its message file.
    pub file: String,
    /// Its label.
    pub line: &'static str,
    /// The item whose name it holds. A line that holds no spelling of it
    /// names its one red run instead (`text::lines`).
    pub named: &'static ItemName,
    pub write: Write,
}

/// How a line is written once its check is dealt.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Write {
    /// As a copy, only while the check holds another item.
    Copy,
    /// As a copy even while the check holds its own item.
    CopyAlways,
    /// Under the line's own label: only the dealt check says it.
    InPlace,
}

/// A line of the message file named for `speaker`.
fn own(from: Source, speaker: &Name, line: &'static Name, named: &'static ItemName) -> Named {
    let file = format!("{}/{speaker}", field::EVENT_FLOW_MSG);
    Named {
        from,
        file,
        line: line.get(),
        named,
        write: Write::Copy,
    }
}

/// A line of the gift's own giver, in the message file named for its flow.
fn giver(
    check: Check,
    flow: &'static FlowName,
    line: &'static Name,
    named: &'static ItemName,
) -> Named {
    own(Source::Gift(check), flow, line, named)
}

/// One of the bean seller's lines naming his beans. Once his check is
/// dealt, its sale sells him out, so only it says them: each is named in
/// place, his choice too, which a talk names by its number.
fn bean_seller(line: &'static str) -> Named {
    let file = format!("{}/{BEAN_SELLER}", field::EVENT_FLOW_MSG);
    Named {
        from: Source::Gift(Check::ZRMagicBeanSalesman),
        file,
        line,
        named: item::MAGIC_BEAN,
        write: Write::InPlace,
    }
}

/// One of Dampe's lines about his race's first prize.
fn dampe(line: &'static Name, after: bool) -> Named {
    let from = Source::Check {
        flow: flow::MINI_GAME_DAMPE_RACE,
        hash: dampe::HOOKSHOT_CHEST.hash(),
        after,
    };
    own(from, actor::NPC_HYLIA_DAMPE_002, line, item::HOOKSHOT)
}

/// One of Anju's lines promising her check's bottle.
fn anju(line: &'static Name) -> Named {
    let from = Source::Gift(Check::KakAnjuAsChild);
    own(from, actor::NPC_HYLIA_049_CHILD, line, item::BOTTLE)
}

/// One of Anju's lines as adult offering her check, naming the pocket
/// cucco rather than the egg her check hands over.
fn anju_adult(line: &'static Name) -> Named {
    giver(
        Check::KakAnjuAsAdult,
        actor::NPC_HYLIA_049_ADULT.flow(),
        line,
        item::POCKET_CUCCO,
    )
}

/// One of a shooting gallery keeper's lines on his prize, in `keeper`'s
/// file.
fn gallery(
    check: Check,
    keeper: &ActorName,
    line: &'static Name,
    named: &'static ItemName,
) -> Named {
    own(Source::Gift(check), keeper, line, named)
}

/// One of the bowling alley keeper's lines on her `prize`.
fn bowling(prize: Check, line: &'static Name, named: &'static ItemName) -> Named {
    let from = Source::Gift(prize);
    own(from, actor::NPC_HYLIA_067_SHOP_CHILD, line, named)
}

/// Bowling's prizes: the Bombchus, the bomb bags and the Piece of Heart.
const BOWLING: [Check; 3] = [
    Check::MarketBombchuBowlingBombchus,
    Check::MarketBombchuBowlingFirstPrize,
    Check::MarketBombchuBowlingSecondPrize,
];

/// Each line naming its item.
pub(super) static NAMED: LazyLock<[Named; 38]> = LazyLock::new(|| {
    let [first, second, third] = BOWLING;
    [
        giver(
            Check::GCRollingGoronAsAdult,
            flow::SAGE_OF_FIRE,
            field::TALK_0028_2,
            item::OBJ_ARMOR_GORON,
        ),
        // The carpet merchant's thanks: "...were Bombchus!"
        giver(
            Check::WastelandBombchuSalesman,
            actor::NPC_HYLIA_044_ADULT.flow(),
            field::TALK_03,
            item::BOMBCHU,
        ),
        // Granny's offer for her check: a scrub's priced line, its price
        // the tag her sale sets. None of her own lines names an item.
        Named {
            from: Source::Gift(Check::KakGrannyBuyBluePotion),
            file: scrubs::TEXT.clone(),
            line: scrubs::PRICED.get(),
            named: HEART,
            write: Write::CopyAlways,
        },
        // Dampe, as the first race's chest rises ("I call it...the
        // Hookshot!"), talked to before it's opened ("The Hookshot's in
        // that treasure chest"), and on later visits ("how's the Hookshot
        // treatin' ya?").
        dampe(field::TALK_03, false),
        dampe(field::TALK_10, false),
        dampe(field::TALK_06, true),
        // The Kokiri shopkeeper's first gift: "You lost your Deku Shield?"
        giver(
            Check::KFShopkeeperGift,
            kokiri_shop::FLOW,
            field::TALK_0100,
            item::OBJ_SHIELD_DEKU,
        ),
        // Anju, asking for help ("I'd be happy to reward you with an empty
        // bottle!"), turned down ("I wish I could offer more than an empty
        // bottle"), and taken up on it ("I'll reward you with a nice empty
        // bottle!").
        anju(field::TALK_12),
        anju(field::TALK_07),
        anju(field::TALK_21),
        // Anju as adult, offering her check: her first words on it ("It's
        // from a breed I call the pocket cucco!"), her asking Link to look
        // after it ("...this little pocket cucco for me?"), and her offer
        // once turned down, its name broken across two rows.
        anju_adult(field::TALK_50),
        anju_adult(field::TALK_52),
        anju_adult(field::TALK_56),
        // The bean seller's offer ("How about some magic beans?"), its
        // choice to hear more ("Magic beans?"), and his thanks once paid
        // ("Go ahead and try planting those magic beans!").
        bean_seller(field::TALK_00.get()),
        bean_seller(BEAN_CHOICE),
        bean_seller(field::TALK_12.get()),
        // The Market keeper's prize, as he offers a game and once Link
        // owns a Slingshot: "a bigger Deku-seed bag".
        gallery(
            Check::MarketShootingGalleryReward,
            actor::NPC_HYLIA_019_SHOP_CHILD,
            field::TALK_04,
            item::BULLET_BAG_SMALL,
        ),
        gallery(
            Check::MarketShootingGalleryReward,
            actor::NPC_HYLIA_019_SHOP_CHILD,
            field::TALK_23,
            item::BULLET_BAG_SMALL,
        ),
        // The Kakariko keeper's: "a bigger quiver".
        gallery(
            Check::KakShootingGalleryReward,
            actor::NPC_HYLIA_019_SHOP_ADULT,
            field::TALK_04,
            item::QUIVER_SMALL,
        ),
        gallery(
            Check::KakShootingGalleryReward,
            actor::NPC_HYLIA_019_SHOP_ADULT,
            field::TALK_05,
            item::QUIVER_SMALL,
        ),
        // Bowling's prizes, each named by the bag or bundle its red words
        // spell: the Bombchus, the bomb bags by size, the Piece of Heart.
        bowling(first, field::TALK_36, item::BOMBCHU),
        bowling(first, field::TALK_37, item::BOMBCHU),
        bowling(first, field::TALK_73, item::BOMBCHU),
        bowling(second, field::TALK_06, item::BOMB_BAG_MEDIUM),
        bowling(second, field::TALK_22, item::BOMB_BAG_LARGE),
        bowling(second, field::TALK_31, item::BOMB_BAG_SMALL),
        bowling(second, field::TALK_74, item::BOMB_BAG_SMALL),
        bowling(third, field::TALK_05, HEART),
        bowling(third, field::TALK_30, HEART),
        bowling(third, field::TALK_72, HEART),
        // Horseback archery's second prize: "a larger quiver".
        own(
            Source::Gift(Check::GFHBA1400Points),
            actor::NPC_GERUDO_008,
            field::TALK_07_3,
            item::QUIVER_SMALL,
        ),
        // The frogs' insect game: "we'll give you a Piece of Heart!"
        giver(
            Check::ZRFrogsOcarinaGame,
            flow::MINI_GAME_FROG_TENORS,
            field::TALK_19,
            HEART,
        ),
        // Talon's cucco game: "a free refillable bottle". The bottle isn't
        // the milk's name: its red run is named.
        own(
            Source::Gift(Check::LLRTalonsChickens),
            actor::NPC_HYLIA_TALON_CHILD,
            field::TALK_30,
            cucco::MILK,
        ),
        // Each Great Fairy's word on the spell she gave.
        giver(
            Check::DMTGreatFairyReward,
            scene::FAIRY_FOUNTAIN_DIN,
            field::FAIRY_FOUNTAIN_DIN_0006_01,
            item::DIN_FIRE,
        ),
        giver(
            Check::ZFGreatFairyReward,
            scene::FAIRY_FOUNTAIN_FRORE,
            field::FAIRY_FOUNTAIN_FRORE_0004_01,
            item::FARORE_WIND,
        ),
        giver(
            Check::ColossusGreatFairyReward,
            scene::FAIRY_FOUNTAIN_NAYRU,
            field::FAIRY_FOUNTAIN_NAYRU_0004,
            item::NAYRU_LOVE,
        ),
        // Zelda: "Let me prepare a letter for you...", its red run named.
        giver(
            Check::HCZeldasLetter,
            scene::HRL_CASTLE_0050,
            field::HRL_CASTLE_0050_0042,
            item::ZELDA_LETTER,
        ),
        // Biggoron handing over his prescription. Its other red words name
        // the next trade.
        own(
            Source::Gift(Check::DMTTradeBrokenSword),
            actor::NPC_GORON_BIGGORON_ADULT,
            field::TALK_111,
            item::PRESCRIPTION,
        ),
    ]
});

/// The bean seller's choice to hear about his beans, by its number.
const BEAN_CHOICE: &str = "0000";

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::rc::Rc;

    use super::super::tests::said_at;
    use super::super::{copy, lines, sayers};
    use super::*;
    use crate::checks::Dropped;
    use crate::flows::{self, Rewrites};
    use crate::game::dev_dump;
    use crate::gifts::tests::given_all;

    /// The gifts whose red words name their prize, beside the lines before.
    const RED: [Check; 13] = [
        Check::MarketShootingGalleryReward,
        Check::KakShootingGalleryReward,
        BOWLING[0],
        BOWLING[1],
        BOWLING[2],
        Check::GFHBA1400Points,
        Check::ZRFrogsOcarinaGame,
        Check::LLRTalonsChickens,
        Check::DMTGreatFairyReward,
        Check::ZFGreatFairyReward,
        Check::ColossusGreatFairyReward,
        Check::HCZeldasLetter,
        Check::DMTTradeBrokenSword,
    ];

    /// The gift behind `check`.
    fn given_by(check: Check) -> &'static Gift {
        by_hash(check.hash()).unwrap()
    }

    /// Whether row `n` is the gift behind `check`'s.
    fn of(n: &Named, check: Check) -> bool {
        matches!(n.from, Source::Gift(c) if c == check)
    }

    #[test]
    fn every_gifts_row_names_a_gift() {
        // A gift's hash spells out its flow's name.
        zootr_game::needs_names!();
        for n in NAMED.iter() {
            if let Source::Gift(check) = n.from {
                assert!(n.from.gift().is_some(), "{check:?} is no gift");
            }
        }
        for check in RED {
            assert!(NAMED.iter().any(|n| of(n, check)), "{check:?} has no row");
        }
    }

    /// Dealt the Hammer, each gift's talks saying its rows' lines say their
    /// copies naming it. Its flow-mates' lines stay: the galleries share a
    /// flow, and bowling's three prizes.
    #[test]
    fn each_gift_says_the_copies_naming_the_hammer() {
        let Some(romfs) = dev_dump() else { return };
        // As many at once as have a flow each.
        let mut rounds: Vec<Vec<Check>> = vec![];
        for check in RED {
            let flow = given_by(check).flow;
            let apart = |r: &&mut Vec<Check>| r.iter().all(|&c| given_by(c).flow != flow);
            match rounds.iter_mut().find(apart) {
                Some(round) => round.push(check),
                None => rounds.push(vec![check]),
            }
        }
        let dealt = rounds.iter().flat_map(|round| {
            let drops = round
                .iter()
                .map(|c| (c.hash(), Dropped::from(item::HAMMER)));
            let rewrites = Rc::new(given_all(
                Rewrites::new(&romfs),
                &drops.collect(),
                crate::progressive::Lines::default(),
                crate::gifts::Rules::usual(&Default::default()),
            ));
            round.iter().map(move |&c| (c, rewrites.clone()))
        });
        for (check, rewrites) in dealt {
            let gift = given_by(check);
            let flow = rewrites.flow(gift.flow).unwrap();
            let vanilla = flows::load(&romfs, gift.flow).unwrap().unwrap();
            let rows = NAMED
                .iter()
                .filter(|n| n.from.gift().is_some_and(|g| g.flow == gift.flow));
            for n in rows {
                let line = format!("{}:{}", n.file, n.line);
                let talks = sayers(&vanilla, &line, gift.item);
                assert!(!talks.is_empty(), "{check:?}: no talk says {}", n.line);
                let says = match of(n, check) {
                    true => copy(&n.file, n.line, item::HAMMER),
                    false => line,
                };
                for (at, _) in talks {
                    assert_eq!(said_at(&flow, at as u16), says, "{check:?} #{at}");
                }
            }
        }
    }

    /// Dealt their own items, the gifts' lines stay as they are.
    #[test]
    fn each_gift_keeps_its_lines_while_it_gives_its_own_item() {
        if dev_dump().is_none() {
            return;
        }
        for check in RED {
            let gift = given_by(check);
            let drops = HashMap::from([(gift.hash(), Dropped::from(gift.item))]);
            let lines = lines(&drops, crate::progressive::Lines::climbing());
            assert!(lines.is_empty(), "{check:?}: {}", lines.len());
        }
    }
}
