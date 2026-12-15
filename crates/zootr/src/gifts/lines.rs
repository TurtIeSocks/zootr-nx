//! A giver's line naming his vanilla item, said before he hands over a dealt
//! one: a copy of the line names the dealt item instead.

use std::collections::HashMap;
use std::sync::LazyLock;

use anyhow::{Result, ensure};
use ounce_formats::{Event, EventKind, Flowchart, Params, Romfs};

use super::{BEAN_SELLER, GIFTS, Gift, How, NAME, granny, item_at, levels};
use crate::checks::Drop;
use crate::flows::{self, Rewrites, param, params_mut, string};
use crate::known::{Name, actor, field, flow, item};
use crate::text::Lines;
use crate::{dampe, progressive, scrubs};

/// Where a line's item comes from.
#[derive(Clone, Copy)]
enum From {
    /// The gift whose flow says it.
    Gift(&'static Name),
    /// A check that isn't a gift, by its placement hash, its line said in
    /// `flow` before Link gets its item, or after (`after`).
    Check {
        flow: &'static Name,
        hash: u64,
        after: bool,
    },
}

/// A line naming an item.
struct Named {
    from: From,
    /// Its message file.
    file: String,
    /// Its label.
    line: &'static str,
    /// The item whose name it holds.
    named: &'static Name,
    /// Whether the line stays while the check is dealt its own item.
    keeps: bool,
    /// Whether the dealt item's line takes the vanilla line's label, not a
    /// copy's: for a line only the dealt check says.
    in_place: bool,
}

/// A line of `actor`'s own message file.
fn own(from: From, actor: &Name, line: &'static Name, named: &'static Name) -> Named {
    let file = format!("{}/{actor}", field::EVENT_FLOW_MSG);
    Named {
        from,
        file,
        line: line.get(),
        named,
        keeps: true,
        in_place: false,
    }
}

/// One of the bean seller's lines naming his beans. Once his check is
/// dealt, its sale sells him out, so only it says them: each is named in
/// place, his choice too, which a talk names by its number.
fn bean_seller(line: &'static str) -> Named {
    let file = format!("{}/{BEAN_SELLER}", field::EVENT_FLOW_MSG);
    Named {
        from: From::Gift(BEAN_SELLER),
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
        hash: dampe::HOOKSHOT_CHEST,
        after,
    };
    own(from, actor::NPC_HYLIA_DAMPE_002, line, item::HOOKSHOT)
}

/// One of Anju's lines promising her check's bottle.
fn anju(line: &'static Name) -> Named {
    let from = From::Gift(flow::MINIGAME_CATCH_CUCCO);
    own(from, actor::NPC_HYLIA_049_CHILD, line, item::BOTTLE)
}

/// One of Anju's lines as adult offering her check, naming the pocket
/// cucco rather than the egg her check hands over.
fn anju_adult(line: &'static Name) -> Named {
    let from = From::Gift(actor::NPC_HYLIA_049_ADULT);
    own(from, actor::NPC_HYLIA_049_ADULT, line, item::POCKET_CUCCO)
}

/// Each line naming its item.
static NAMED: LazyLock<[Named; 15]> = LazyLock::new(|| {
    let gift = |flow| From::Gift(flow);
    [
        own(
            gift(flow::SAGE_OF_FIRE),
            flow::SAGE_OF_FIRE,
            field::TALK_0028_2,
            actor::OBJ_ARMOR_GORON,
        ),
        // The carpet merchant's thanks: "...were Bombchus!"
        own(
            gift(actor::NPC_HYLIA_044_ADULT),
            actor::NPC_HYLIA_044_ADULT,
            field::TALK_03,
            item::BOMBCHU,
        ),
        // Granny's offer for her check: a scrub's priced line, its price
        // the tag her sale sets. None of her own lines names an item.
        Named {
            from: gift(granny::GRANNY),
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
        own(
            gift(super::kokiri_shop::FLOW),
            super::kokiri_shop::FLOW,
            field::TALK_0100,
            actor::OBJ_SHIELD_DEKU,
        ),
        // Anju, asking for help ("I'd be happy to reward you with an empty
        // bottle!"), turned down ("I wish I could offer more than an empty
        // bottle"), and taken up on it ("I'll reward you with a nice empty
        // bottle!").
        anju(field::TALK_12),
        anju(field::TALK_07),
        anju(field::TALK_21),
        // Anju as adult, offering her check: her first words on it ("It's
        // from a breed I call the pocket cucco!") and her asking Link to
        // look after it ("...this little pocket cucco for me?").
        anju_adult(field::TALK_50),
        anju_adult(field::TALK_52),
        // The bean seller's offer ("How about some magic beans?"), its
        // choice to hear more ("Magic beans?"), and his thanks once paid
        // ("Go ahead and try planting those magic beans!").
        bean_seller(field::TALK_00.get()),
        bean_seller(BEAN_CHOICE),
        bean_seller(field::TALK_12.get()),
    ]
});

/// The bean seller's choice to hear about his beans, by its number.
const BEAN_CHOICE: &str = "0000";

/// The line Granny's offer says, which [`retalk`] points at the copy naming
/// her check's item.
pub(super) fn granny_offer() -> String {
    format!("{}:{}", *scrubs::TEXT, scrubs::PRICED)
}

const MESSAGE: &Name = field::MESSAGE_ID;
/// The line a sale says once paid, a param of its call.
const PAID: &Name = flow::PAYMENT_MESSAGE_ID;

/// A dealt line: the flow saying it, the gift if it's a gift's, the line's
/// file, label and named item, the item dealt, and whether it's said after
/// Link gets it.
struct Dealt<'a> {
    flow: &'static Name,
    gift: Option<&'static Gift>,
    file: &'static str,
    line: &'static str,
    named: &'static Name,
    item: &'a str,
    after: bool,
    in_place: bool,
}

/// Each dealt line.
fn dealt(drops: &HashMap<u64, Drop>) -> impl Iterator<Item = Dealt<'_>> {
    NAMED.iter().filter_map(|n| {
        let (flow, hash, gift, vanilla, after) = match n.from {
            // Granny's flow holds her trade too: her offer is her shop's.
            From::Gift(flow) => {
                let gift = (GIFTS.iter())
                    .find(|g| g.flow == flow && (n.keeps || matches!(g.how, How::Shop)))?;
                (gift.flow, gift.hash(), Some(gift), gift.item, false)
            }
            From::Check { flow, hash, after } => (flow, hash, None, n.named, after),
        };
        // A minigame's chest drops ammo as its Red Rupee copy, which the
        // game's files lack: the line names the ammo, by level.
        let item = item_at(drops, hash, vanilla);
        let item = crate::ammo::copied(item).unwrap_or(item);
        let moved = !n.keeps && drops.contains_key(&hash);
        (item != vanilla || moved).then_some(Dealt {
            flow,
            gift,
            file: n.file.as_str(),
            line: n.line,
            named: n.named,
            item,
            after,
            in_place: n.in_place,
        })
    })
}

/// The label of `line`'s copy naming `item`.
fn label(line: &str, item: &str) -> String {
    format!("{line}_{item}")
}

/// The full name of `line`'s copy in `file` naming `item`, as a talk says it.
fn copy(file: &str, line: &str, item: &str) -> String {
    format!("{file}:{}", label(line, item))
}

/// The line copy naming `item` that `message` is, as its file and line.
fn copy_of<'a>(message: &str, item: &str) -> Option<(&'a str, &'a str)> {
    NAMED
        .iter()
        .map(|n| (n.file.as_str(), n.line))
        .find(|(file, line)| message == copy(file, line, item))
}

/// Point a talk or a sale's paid line, a copy naming `from`, at the copy
/// naming `to`. A chain by level gives `to` instead.
pub(super) fn repoint(params: &mut Params, from: &str, to: &str) -> Result<()> {
    for key in [MESSAGE, PAID] {
        let named = param(params, key).and_then(|m| copy_of(m, from));
        if let Some((file, line)) = named {
            flows::set(params, key, string(&copy(file, line, to)))?;
        }
    }
    Ok(())
}

/// The talks of `flow` saying a line copy naming `item`. Each is said
/// before the grant, so a chain by level puts one in front of each too.
pub(super) fn talks(flow: &Flowchart, item: &str) -> Vec<u16> {
    talking(flow, |m| copy_of(m, item).is_some())
}

/// The talks of `flow` saying `line`.
pub(super) fn saying(flow: &Flowchart, line: &str) -> Vec<u16> {
    talking(flow, |m| m == line)
}

/// The talks of `flow` whose line `says` picks.
fn talking(flow: &Flowchart, says: impl Fn(&str) -> bool) -> Vec<u16> {
    (0u16..)
        .zip(&flow.events)
        .filter(|(_, e)| match &e.kind {
            EventKind::Action { params, .. } => param(params, MESSAGE).is_some_and(&says),
            _ => false,
        })
        .map(|(i, _)| i)
        .collect()
}

/// The copies the dealt gifts' lines need, one message file each: one
/// naming each item the gift can give, every level of a chain by level.
pub fn lines(drops: &HashMap<u64, Drop>, progressive: progressive::Lines) -> Vec<Lines<'_>> {
    dealt(drops)
        .map(|d| {
            if d.in_place {
                return Lines {
                    file: d.file,
                    like: (d.line, d.named),
                    fallback: d.line,
                    new: vec![(d.line.to_owned(), d.item)],
                };
            }
            let chained = match d.gift {
                Some(gift) => levels::needs(gift, d.item, progressive),
                None => levels::asks(d.item, progressive),
            };
            let steps = chained
                .then(|| levels::steps(d.item, progressive))
                .into_iter()
                .flatten();
            let mut items: Vec<&str> = steps.collect();
            if !items.contains(&d.item) {
                items.push(d.item);
            }
            Lines {
                file: d.file,
                like: (d.line, d.named),
                // A language that can't name the item keeps the vanilla line.
                fallback: d.line,
                new: items.into_iter().map(|i| (label(d.line, i), i)).collect(),
            }
        })
        .collect()
}

/// Point every dealt gift's talk at its line's copy.
pub(super) fn retalk(
    romfs: &Romfs,
    rewrites: &mut Rewrites,
    drops: &HashMap<u64, Drop>,
) -> Result<()> {
    for d in dealt(drops).filter(|d| !d.in_place) {
        flows::edit(romfs, rewrites, d.flow, |f| {
            point(
                f,
                &format!("{}:{}", d.file, d.line),
                &copy(d.file, d.line, d.item),
                d.item,
            )
        })?;
    }
    Ok(())
}

/// A dealt check's line, said before Link gets its item or after
/// (`after`), that has to name a level of what it gives: its flow, the
/// item dealt and the line's copy naming it.
pub(super) struct Leveled<'a> {
    pub flow: &'static Name,
    pub item: &'a str,
    pub says: String,
    pub after: bool,
}

/// The dealt checks' lines whose item gives by what Link owns, each to be
/// put behind a chain of pouch questions. A gift's lines go with its grant.
pub(super) fn leveled(
    drops: &HashMap<u64, Drop>,
    progressive: progressive::Lines,
) -> Vec<Leveled<'_>> {
    dealt(drops)
        .filter(|d| d.gift.is_none() && levels::asks(d.item, progressive))
        .map(|d| Leveled {
            flow: d.flow,
            item: d.item,
            says: copy(d.file, d.line, d.item),
            after: d.after,
        })
        .collect()
}

/// Swap `from` for `to` in every event of `flow` saying it, at least one:
/// a talk, or a sale of `item` once paid. A sale of anything else keeps
/// its line.
fn point(flow: &mut Flowchart, from: &str, to: &str, item: &str) -> Result<()> {
    let mut pointed = 0;
    for event in &mut flow.events {
        let says = |e: &Event| match &e.kind {
            EventKind::Action { params, .. } => {
                (param(params, MESSAGE) == Some(from)).then_some(MESSAGE)
            }
            EventKind::SubFlow { params, .. } => {
                let sells = param(params, NAME) == Some(item);
                (sells && param(params, PAID) == Some(from)).then_some(PAID)
            }
            _ => None,
        };
        if let Some(key) = says(event) {
            flows::set(params_mut(&mut event.kind), key, string(to))?;
            pointed += 1;
        }
    }
    ensure!(pointed > 0, "{} never says {from}", flow.name);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::Flows;
    use crate::game::dev_dump;
    use crate::known::{actor, item};

    /// The flow of the gift saying `n`.
    fn gift_flow(n: &Named) -> &'static Name {
        let From::Gift(flow) = n.from else {
            panic!("{} isn't a gift's", n.line);
        };
        flow
    }

    fn goron_gives(item: &str) -> HashMap<u64, Drop> {
        let gift = (GIFTS.iter()).find(|g| g.flow == gift_flow(&NAMED[0]));
        let gift = gift.unwrap();
        HashMap::from([(gift.hash(), Drop::from(item.to_owned()))])
    }

    /// Every `MessageId` Link the Goron's flow says, after `drops`.
    fn says(drops: &HashMap<u64, Drop>) -> Vec<String> {
        says_with(drops, false)
    }

    /// [`says`], with progressive items on or off.
    fn says_with(drops: &HashMap<u64, Drop>, progressive: bool) -> Vec<String> {
        let romfs = dev_dump().unwrap();
        let mut rewrites = Rewrites::default();
        super::super::give_all(
            &romfs,
            &Flows::shared(&romfs).unwrap(),
            &mut rewrites,
            drops,
            crate::progressive::Lines {
                progressive,
                ..Default::default()
            },
            crate::gifts::Rules::usual(&Default::default()),
            crate::prices::Asking::vanilla(),
        )
        .unwrap();
        let flow = match rewrites.get(&flows::rel(gift_flow(&NAMED[0]))) {
            Some(data) => Flowchart::parse(data).unwrap().unwrap(),
            None => flows::load(&romfs, gift_flow(&NAMED[0])).unwrap().unwrap(),
        };
        flow.events
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Action { params, .. } => param(params, MESSAGE).map(str::to_owned),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn link_the_goron_says_the_dealt_item_s_line() {
        if dev_dump().is_none() {
            return;
        }
        let said = says(&goron_gives(actor::OBJ_HEART_PIECE));
        let (file, line) = (&NAMED[0].file, NAMED[0].line);
        assert!(
            said.contains(&format!("{file}:{line}_Obj_Heart_Piece")),
            "{said:?}"
        );
        assert!(!said.contains(&format!("{file}:{line}")), "{said:?}");
    }

    /// His line comes before his grant, so it names the level the grant
    /// gives, and a copy naming each level is written.
    #[test]
    fn link_the_goron_says_the_level_he_gives() {
        if dev_dump().is_none() {
            return;
        }
        let drops = goron_gives(item::HOOKSHOT);
        let said = says_with(&drops, true);
        let (file, line) = (&NAMED[0].file, NAMED[0].line);
        for level in [item::HOOKSHOT, item::LONGSHOT] {
            let copy = copy(file, line, level);
            assert!(said.contains(&copy), "{copy} not in {said:?}");
        }
        let written = &lines(&drops, crate::progressive::Lines::climbing())[0].new;
        let named: Vec<&str> = written.iter().map(|(_, i)| *i).collect();
        assert_eq!(named, [item::HOOKSHOT.get(), item::LONGSHOT.get()]);
    }

    #[test]
    fn the_carpet_merchant_thanks_by_the_dealt_item_only_for_his_first_sale() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let n = &NAMED[1];
        let (flow, file, line) = (gift_flow(n), &n.file, n.line);
        let gift = GIFTS.iter().find(|g| g.flow == flow).unwrap();
        let mut rewrites = Rewrites::default();
        let drops = HashMap::from([(gift.hash(), Drop::from("Item_A".to_owned()))]);
        super::super::give_all(
            &romfs,
            &Flows::shared(&romfs).unwrap(),
            &mut rewrites,
            &drops,
            crate::progressive::Lines::default(),
            crate::gifts::Rules::usual(&Default::default()),
            crate::prices::Asking::vanilla(),
        )
        .unwrap();
        let flow = Flowchart::parse(&rewrites[&flows::rel(flow)])
            .unwrap()
            .unwrap();
        let paid: Vec<_> = (flow.events.iter())
            .filter_map(|e| match &e.kind {
                EventKind::SubFlow { params, .. } => {
                    Some((param(params, NAME)?, param(params, PAID)?))
                }
                _ => None,
            })
            .collect();
        let thanks = format!("{file}:{line}");
        assert!(
            paid.contains(&("Item_A", &format!("{thanks}_Item_A"))),
            "{paid:?}"
        );
        assert!(
            paid.contains(&(actor::SHOP_BOMBCHU_BUNDLE_01, &thanks)),
            "{paid:?}"
        );
    }

    #[test]
    fn link_the_goron_keeps_his_line_when_he_gives_the_tunic() {
        if dev_dump().is_none() {
            return;
        }
        let said = says(&HashMap::new());
        assert!(said.contains(&format!("{}:{}", NAMED[0].file, NAMED[0].line)));
        assert!(lines(&HashMap::new(), crate::progressive::Lines::climbing()).is_empty());
    }

    /// Dampe's race flow after the gift pass, his Hookshot chest dealt
    /// `item`.
    fn race_after(item: &str, progressive: bool) -> (HashMap<u64, Drop>, Flowchart) {
        let flow = flow::MINI_GAME_DAMPE_RACE;
        flow_after(flow, dampe::HOOKSHOT_CHEST, item, progressive)
    }

    /// `flow` after the gift pass, the check `hash` dealt `item`.
    fn flow_after(
        flow: &Name,
        hash: u64,
        item: &str,
        progressive: bool,
    ) -> (HashMap<u64, Drop>, Flowchart) {
        let romfs = dev_dump().unwrap();
        let drops = HashMap::from([(hash, Drop::from(item.to_owned()))]);
        let mut rewrites = Rewrites::default();
        super::super::give_all(
            &romfs,
            &Flows::shared(&romfs).unwrap(),
            &mut rewrites,
            &drops,
            crate::progressive::Lines {
                progressive,
                ..Default::default()
            },
            crate::gifts::Rules::usual(&Default::default()),
            crate::prices::Asking::vanilla(),
        )
        .unwrap();
        let flow = flows::current(&romfs, &rewrites, flow).unwrap();
        (drops, flow)
    }

    /// What talk `at` of `flow` says.
    fn said_at(flow: &Flowchart, at: u16) -> &str {
        let EventKind::Action { params, .. } = &flow.events[at as usize].kind else {
            panic!("#{at} isn't a talk");
        };
        param(params, MESSAGE).unwrap()
    }

    /// Dampe's message file.
    fn dampes() -> String {
        format!("{}/{}", field::EVENT_FLOW_MSG, actor::NPC_HYLIA_DAMPE_002)
    }

    #[test]
    fn dampe_names_what_his_hookshot_chest_holds() {
        if dev_dump().is_none() {
            return;
        }
        let (drops, flow) = race_after(item::HAMMER, false);
        let file = dampes();
        // As the chest rises, before it's opened, and on later visits.
        for (at, line) in [
            (197, field::TALK_03),
            (199, field::TALK_10),
            (38, field::TALK_06),
        ] {
            assert_eq!(said_at(&flow, at), copy(&file, line, item::HAMMER), "#{at}");
        }
        // His advice for the way out still names the Hookshot.
        for (at, line) in [(254, field::TALK_05), (258, field::TALK_58)] {
            assert_eq!(said_at(&flow, at), format!("{file}:{line}"), "#{at}");
        }
        let lines = lines(&drops, crate::progressive::Lines::default());
        let dampe: Vec<_> = lines.iter().filter(|l| l.file == file).collect();
        assert_eq!(dampe.len(), 3);
        for l in dampe {
            assert_eq!(l.like.1, item::HOOKSHOT.get());
            assert_eq!(l.new, [(label(l.like.0, item::HAMMER), item::HAMMER.get())]);
        }
    }

    #[test]
    fn dampe_keeps_his_lines_while_his_chest_holds_the_hookshot() {
        if dev_dump().is_none() {
            return;
        }
        let (drops, flow) = race_after(item::HOOKSHOT, false);
        let romfs = dev_dump().unwrap();
        let vanilla = flows::load(&romfs, flow::MINI_GAME_DAMPE_RACE)
            .unwrap()
            .unwrap();
        assert_eq!(flow, vanilla);
        let lines = lines(&drops, crate::progressive::Lines::climbing());
        assert!(lines.iter().all(|l| l.file != dampes()));
    }

    /// Before Link opens the chest, Dampe names the level it gives; after,
    /// the level Link owns. A copy naming each level is written.
    #[test]
    fn dampe_names_the_level_his_chest_gives() {
        if dev_dump().is_none() {
            return;
        }
        let (drops, flow) = race_after(item::LONGSHOT, true);
        let file = dampes();
        let levels = [item::HOOKSHOT, item::LONGSHOT];
        for (at, line) in [
            (197, field::TALK_03),
            (199, field::TALK_10),
            (38, field::TALK_06),
        ] {
            // The talk itself names the lowest level, and a pouch question
            // in front of it picks a copy naming the next.
            assert_eq!(
                said_at(&flow, at),
                copy(&file, line, item::HOOKSHOT),
                "#{at}"
            );
            let copies: Vec<&str> = (0..flow.events.len() as u16)
                .filter(|&i| matches!(flow.events[i as usize].kind, EventKind::Action { .. }))
                .filter_map(|i| param(params_of(&flow, i), MESSAGE))
                .filter(|m| m.starts_with(&format!("{file}:{line}_")))
                .collect();
            for level in levels {
                assert!(
                    copies.contains(&copy(&file, line, level).as_str()),
                    "{copies:?}"
                );
            }
        }
        let lines = lines(&drops, crate::progressive::Lines::climbing());
        for l in lines.iter().filter(|l| l.file == file) {
            let named: Vec<&str> = l.new.iter().map(|(_, i)| *i).collect();
            assert_eq!(named, levels.map(|l| l.get()));
        }
    }

    /// His chest, a minigame's, drops ammo as its Red Rupee copy, which
    /// only the mod holds: his lines name the ammo by level, never the copy.
    #[test]
    fn dampe_names_the_ammo_his_chest_copy_gives() {
        if dev_dump().is_none() {
            return;
        }
        let ammo = item::BOMB_BUNDLE_SMALL;
        let progressive = crate::progressive::Lines::default();
        let copy = crate::ammo::copy(ammo, progressive).unwrap();
        let (drops, flow) = race_after(&copy, false);
        let file = dampes();
        // As the chest rises, a pouch question picks the copy naming the
        // ammo once Link owns what fires it.
        let rises = format!("{file}:{}_", field::TALK_03);
        let said: Vec<&str> = (0..flow.events.len() as u16)
            .filter(|&i| matches!(flow.events[i as usize].kind, EventKind::Action { .. }))
            .filter_map(|i| param(params_of(&flow, i), MESSAGE))
            .filter(|m| m.starts_with(&rises))
            .collect();
        assert!(
            said.contains(&super::copy(&file, field::TALK_03, ammo).as_str()),
            "{said:?}"
        );
        assert!(
            !said.contains(&super::copy(&file, field::TALK_03, &copy).as_str()),
            "{said:?}"
        );
        let lines = lines(&drops, progressive);
        let dampe: Vec<_> = lines.iter().filter(|l| l.file == file).collect();
        assert_eq!(dampe.len(), 3);
        for l in dampe {
            let named: Vec<&str> = l.new.iter().map(|(_, i)| *i).collect();
            assert!(!named.contains(&copy.as_str()), "{named:?}");
            assert!(named.contains(&crate::ammo::WITHOUT.get()), "{named:?}");
            assert!(named.contains(&ammo.get()), "{named:?}");
        }
    }

    /// Anju's flow after the gift pass, her check dealt `item`.
    fn anju_after(item: &str) -> (HashMap<u64, Drop>, Flowchart) {
        let flow = flow::MINIGAME_CATCH_CUCCO;
        let gift = GIFTS.iter().find(|g| g.flow == flow).unwrap();
        flow_after(flow, gift.hash(), item, false)
    }

    /// Anju's message file.
    fn anjus() -> String {
        format!("{}/{}", field::EVENT_FLOW_MSG, actor::NPC_HYLIA_049_CHILD)
    }

    /// Her lines promising the bottle, by the talk saying each: as she asks
    /// for help, as she's turned down, and as she's taken up on it.
    const ANJU_PROMISES: [(u16, &Name); 3] = [
        (28, field::TALK_12),
        (11, field::TALK_07),
        (4, field::TALK_21),
    ];

    #[test]
    fn anju_promises_what_her_check_holds() {
        if dev_dump().is_none() {
            return;
        }
        let (drops, flow) = anju_after(item::HAMMER);
        let file = anjus();
        for (at, line) in ANJU_PROMISES {
            let said = said_at(&flow, at);
            assert_eq!(said, copy(&file, line, item::HAMMER), "#{at}");
        }
        let lines = lines(&drops, crate::progressive::Lines::default());
        let anju: Vec<_> = lines.iter().filter(|l| l.file == file).collect();
        let labels: Vec<&str> = anju.iter().map(|l| l.like.0).collect();
        assert_eq!(labels, ANJU_PROMISES.map(|(_, l)| l.get()));
        for l in anju {
            assert_eq!(l.like.1, item::BOTTLE.get());
            let named = [(label(l.like.0, item::HAMMER), item::HAMMER.get())];
            assert_eq!(l.new, named);
        }
    }

    #[test]
    fn anju_keeps_her_promise_while_her_check_holds_the_bottle() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let (drops, flow) = anju_after(item::BOTTLE);
        let vanilla = flows::load(&romfs, flow::MINIGAME_CATCH_CUCCO);
        let vanilla = vanilla.unwrap().unwrap();
        for (at, _) in ANJU_PROMISES {
            assert_eq!(said_at(&flow, at), said_at(&vanilla, at), "#{at}");
        }
        let lines = lines(&drops, crate::progressive::Lines::default());
        assert!(lines.iter().all(|l| l.file != anjus()));
    }

    /// Anju's flow as adult after the gift pass, her check dealt `item`.
    fn anju_adult_after(item: &str) -> (HashMap<u64, Drop>, Flowchart) {
        let flow = actor::NPC_HYLIA_049_ADULT;
        let gift = GIFTS.iter().find(|g| g.flow == flow).unwrap();
        flow_after(flow, gift.hash(), item, false)
    }

    /// Anju's message file as adult.
    fn anjus_adult() -> String {
        format!("{}/{}", field::EVENT_FLOW_MSG, actor::NPC_HYLIA_049_ADULT)
    }

    /// Her offer lines as adult, by the talk saying each: her first words
    /// on the egg, and her asking Link to look after it.
    const ANJU_ADULT_OFFERS: [(u16, &Name); 2] = [(7, field::TALK_50), (10, field::TALK_52)];

    #[test]
    fn anju_adult_promises_what_her_check_holds() {
        if dev_dump().is_none() {
            return;
        }
        let (drops, flow) = anju_adult_after(item::HAMMER);
        let file = anjus_adult();
        for (at, line) in ANJU_ADULT_OFFERS {
            let said = said_at(&flow, at);
            assert_eq!(said, copy(&file, line, item::HAMMER), "#{at}");
        }
        let lines = lines(&drops, crate::progressive::Lines::default());
        let anju: Vec<_> = lines.iter().filter(|l| l.file == file).collect();
        let labels: Vec<&str> = anju.iter().map(|l| l.like.0).collect();
        assert_eq!(labels, ANJU_ADULT_OFFERS.map(|(_, l)| l.get()));
        for l in anju {
            assert_eq!(l.like.1, item::POCKET_CUCCO.get());
            let named = [(label(l.like.0, item::HAMMER), item::HAMMER.get())];
            assert_eq!(l.new, named);
        }
    }

    #[test]
    fn anju_adult_keeps_her_offer_while_her_check_holds_the_egg() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let (drops, flow) = anju_adult_after(item::POCKET_EGG);
        let vanilla = flows::load(&romfs, actor::NPC_HYLIA_049_ADULT);
        let vanilla = vanilla.unwrap().unwrap();
        for (at, _) in ANJU_ADULT_OFFERS {
            assert_eq!(said_at(&flow, at), said_at(&vanilla, at), "#{at}");
        }
        let lines = lines(&drops, crate::progressive::Lines::default());
        assert!(lines.iter().all(|l| l.file != anjus_adult()));
    }

    fn params_of(flow: &Flowchart, at: u16) -> &Params {
        match &flow.events[at as usize].kind {
            EventKind::Action { params, .. } => params,
            _ => unreachable!(),
        }
    }
}
