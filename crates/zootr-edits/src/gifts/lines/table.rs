//! The lines naming a check's vanilla item, one row each.

use std::sync::LazyLock;

use crate::dampe;
use crate::holders::gifts::givers::{BEAN_SELLER, BIGGORON, HEART, cucco, granny, kokiri_shop};
use crate::holders::gifts::{GIFTS, Gift};
use crate::known::{ActorName, FlowName, ItemName, Name, actor, field, flow, item, scene};
use crate::scrubs;

/// Where a line's item comes from.
#[derive(Clone, Copy)]
pub(super) enum From {
    /// The gift saying it in its flow, by its flow and giver: a flow can
    /// hold several gifts (the galleries, bowling's three prizes).
    Gift {
        flow: &'static FlowName,
        giver: &'static str,
    },
    /// A check that isn't a gift, by its placement hash, its line said in
    /// `flow` before Link gets its item, or after (`after`).
    Check {
        flow: &'static FlowName,
        hash: u64,
        after: bool,
    },
}

impl From {
    /// The gift it names, if it's a gift's.
    pub(super) fn gift(self) -> Option<&'static Gift> {
        let From::Gift { flow, giver } = self else {
            return None;
        };
        GIFTS.iter().find(|g| g.flow == flow && g.giver == giver)
    }
}

/// A line naming an item.
pub(super) struct Named {
    pub from: From,
    /// Its message file.
    pub file: String,
    /// Its label.
    pub line: &'static str,
    /// The item whose name it holds. A line that holds no spelling of it
    /// names its one red run instead (`text::lines`).
    pub named: &'static ItemName,
    /// Whether the line stays while the check is dealt its own item.
    pub keeps: bool,
    /// Whether the dealt item's line takes the vanilla line's label, not a
    /// copy's: for a line only the dealt check says.
    pub in_place: bool,
}

/// The gift in `flow` that `giver` hands over.
fn gift(flow: &'static FlowName, giver: &'static str) -> From {
    From::Gift { flow, giver }
}

/// A line of the message file named for `speaker`.
fn own(from: From, speaker: &Name, line: &'static Name, named: &'static ItemName) -> Named {
    let file = format!("{}/{speaker}", field::EVENT_FLOW_MSG);
    Named {
        from,
        file,
        line: line.get(),
        named,
        keeps: true,
        in_place: false,
    }
}

/// A line of the gift's own giver, in the message file named for its flow.
fn giver(
    flow: &'static FlowName,
    giver: &'static str,
    line: &'static Name,
    named: &'static ItemName,
) -> Named {
    own(gift(flow, giver), flow, line, named)
}

/// One of the bean seller's lines naming his beans. Once his check is
/// dealt, its sale sells him out, so only it says them: each is named in
/// place, his choice too, which a talk names by its number.
fn bean_seller(line: &'static str) -> Named {
    let file = format!("{}/{BEAN_SELLER}", field::EVENT_FLOW_MSG);
    Named {
        from: gift(BEAN_SELLER.flow(), "Bean seller"),
        file,
        line,
        named: item::MAGIC_BEAN,
        keeps: true,
        in_place: true,
    }
}

/// One of Dampe's lines about his race's first prize.
fn dampe(line: &'static Name, after: bool) -> Named {
    let from = From::Check {
        flow: flow::MINI_GAME_DAMPE_RACE,
        hash: dampe::HOOKSHOT_CHEST.hash(),
        after,
    };
    own(from, actor::NPC_HYLIA_DAMPE_002, line, item::HOOKSHOT)
}

/// One of Anju's lines promising her check's bottle.
fn anju(line: &'static Name) -> Named {
    let from = gift(flow::MINIGAME_CATCH_CUCCO, "Anju");
    own(from, actor::NPC_HYLIA_049_CHILD, line, item::BOTTLE)
}

/// One of Anju's lines as adult offering her check, naming the pocket
/// cucco rather than the egg her check hands over.
fn anju_adult(line: &'static Name) -> Named {
    giver(
        actor::NPC_HYLIA_049_ADULT.flow(),
        "Anju as adult",
        line,
        item::POCKET_CUCCO,
    )
}

/// One of a shooting gallery keeper's lines on his prize, in `keeper`'s
/// file. Both galleries share one flow.
fn gallery(
    giver: &'static str,
    keeper: &ActorName,
    line: &'static Name,
    named: &'static ItemName,
) -> Named {
    own(gift(flow::MINI_GAME_HIT_TARGET, giver), keeper, line, named)
}

/// One of the bowling alley keeper's lines on her `prize`.
fn bowling(prize: &'static str, line: &'static Name, named: &'static ItemName) -> Named {
    let from = gift(flow::MINI_GAME_BOMBCHU_BOWLING, prize);
    own(from, actor::NPC_HYLIA_067_SHOP_CHILD, line, named)
}

/// Bowling's prizes, by giver.
const BOWLING: [&str; 3] = [
    "Bombchu bowling: first prize",
    "Bombchu bowling: second prize",
    "Bombchu bowling: third prize",
];

/// Each line naming its item.
pub(super) static NAMED: LazyLock<[Named; 38]> = LazyLock::new(|| {
    let [first, second, third] = BOWLING;
    [
        giver(
            flow::SAGE_OF_FIRE,
            "Link the Goron",
            field::TALK_0028_2,
            item::OBJ_ARMOR_GORON,
        ),
        // The carpet merchant's thanks: "...were Bombchus!"
        giver(
            actor::NPC_HYLIA_044_ADULT.flow(),
            "Carpet merchant",
            field::TALK_03,
            item::BOMBCHU,
        ),
        // Granny's offer for her check: a scrub's priced line, its price
        // the tag her sale sets. None of her own lines names an item.
        Named {
            from: gift(granny::GRANNY, "Granny"),
            file: scrubs::TEXT.clone(),
            line: scrubs::PRICED.get(),
            named: scrubs::HEART,
            keeps: false,
            in_place: false,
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
            kokiri_shop::FLOW,
            "Kokiri Shopkeeper",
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
            "Market shooting gallery",
            actor::NPC_HYLIA_019_SHOP_CHILD,
            field::TALK_04,
            item::BULLET_BAG_SMALL,
        ),
        gallery(
            "Market shooting gallery",
            actor::NPC_HYLIA_019_SHOP_CHILD,
            field::TALK_23,
            item::BULLET_BAG_SMALL,
        ),
        // The Kakariko keeper's: "a bigger quiver".
        gallery(
            "Kakariko shooting gallery",
            actor::NPC_HYLIA_019_SHOP_ADULT,
            field::TALK_04,
            item::QUIVER_SMALL,
        ),
        gallery(
            "Kakariko shooting gallery",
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
            gift(
                flow::MINIGAME_HORSEBACK_ARCHERY,
                "Horseback archery: quiver",
            ),
            actor::NPC_GERUDO_008,
            field::TALK_07_3,
            item::QUIVER_SMALL,
        ),
        // The frogs' insect game: "we'll give you a Piece of Heart!"
        giver(
            flow::MINI_GAME_FROG_TENORS,
            "Frogs' Ocarina Game",
            field::TALK_19,
            HEART,
        ),
        // Talon's cucco game: "a free refillable bottle". The bottle isn't
        // the milk's name: its red run is named.
        own(
            gift(cucco::FLOW, "Talon's cuccos"),
            actor::NPC_HYLIA_TALON_CHILD,
            field::TALK_30,
            cucco::MILK,
        ),
        // Each Great Fairy's word on the spell she gave.
        giver(
            scene::FAIRY_FOUNTAIN_DIN,
            "Great Fairy of Din",
            field::FAIRY_FOUNTAIN_DIN_0006_01,
            item::DIN_FIRE,
        ),
        giver(
            scene::FAIRY_FOUNTAIN_FRORE,
            "Great Fairy of Farore",
            field::FAIRY_FOUNTAIN_FRORE_0004_01,
            item::FARORE_WIND,
        ),
        giver(
            scene::FAIRY_FOUNTAIN_NAYRU,
            "Great Fairy of Nayru",
            field::FAIRY_FOUNTAIN_NAYRU_0004,
            item::NAYRU_LOVE,
        ),
        // Zelda: "Let me prepare a letter for you...", its red run named.
        giver(
            scene::HRL_CASTLE_0050,
            "Zelda's letter",
            field::HRL_CASTLE_0050_0042,
            item::ZELDA_LETTER,
        ),
        // Biggoron handing over his prescription. Its other red words name
        // the next trade.
        own(
            gift(BIGGORON.flow(), "Biggoron: Broken Sword"),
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

    use super::super::tests::{flow_after, said_at};
    use super::super::{copy, lines, sayers};
    use super::*;
    use crate::checks::Drop;
    use crate::flows;
    use crate::game::dev_dump;

    /// The gifts whose red words name their prize, beside the lines before.
    const RED: [&str; 13] = [
        "Market shooting gallery",
        "Kakariko shooting gallery",
        BOWLING[0],
        BOWLING[1],
        BOWLING[2],
        "Horseback archery: quiver",
        "Frogs' Ocarina Game",
        "Talon's cuccos",
        "Great Fairy of Din",
        "Great Fairy of Farore",
        "Great Fairy of Nayru",
        "Zelda's letter",
        "Biggoron: Broken Sword",
    ];

    /// The gift `giver` hands over.
    fn given_by(giver: &str) -> &'static Gift {
        GIFTS.iter().find(|g| g.giver == giver).unwrap()
    }

    /// Whether row `n` is the gift `giver`'s.
    fn of(n: &Named, giver: &str) -> bool {
        n.from.gift().is_some_and(|g| g.giver == giver)
    }

    #[test]
    fn every_gifts_row_names_a_gift() {
        for n in NAMED.iter() {
            if let From::Gift { giver, .. } = n.from {
                assert!(n.from.gift().is_some(), "no gift {giver}");
            }
        }
        for giver in RED {
            assert!(NAMED.iter().any(|n| of(n, giver)), "{giver} has no row");
        }
    }

    /// Dealt the Hammer, each gift's talks saying its rows' lines say their
    /// copies naming it. Its flow-mates' lines stay: the galleries share a
    /// flow, and bowling's three prizes.
    #[test]
    fn each_gift_says_the_copies_naming_the_hammer() {
        let Some(romfs) = dev_dump() else { return };
        for giver in RED {
            let gift = given_by(giver);
            let (_, flow) = flow_after(gift.flow, gift.hash(), item::HAMMER, false);
            let vanilla = flows::load(&romfs, gift.flow).unwrap().unwrap();
            let rows = NAMED
                .iter()
                .filter(|n| n.from.gift().is_some_and(|g| g.flow == gift.flow));
            for n in rows {
                let line = format!("{}:{}", n.file, n.line);
                let talks = sayers(&vanilla, &line, gift.item);
                assert!(!talks.is_empty(), "{giver}: no talk says {}", n.line);
                let says = match of(n, giver) {
                    true => copy(&n.file, n.line, item::HAMMER),
                    false => line,
                };
                for (at, _) in talks {
                    assert_eq!(said_at(&flow, at as u16), says, "{giver} #{at}");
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
        for giver in RED {
            let gift = given_by(giver);
            let drops = HashMap::from([(gift.hash(), Drop::from(gift.item.to_string()))]);
            let lines = lines(&drops, crate::progressive::Lines::climbing());
            assert!(lines.is_empty(), "{giver}: {}", lines.len());
        }
    }
}
