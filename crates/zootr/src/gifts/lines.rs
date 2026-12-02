//! A giver's line naming his vanilla item, said before he hands over a dealt
//! one: a copy of the line names the dealt item instead.

use std::collections::HashMap;
use std::sync::LazyLock;

use anyhow::{Result, ensure};
use ounce_formats::{Event, EventKind, Flowchart, Params, Romfs};

use super::{GIFTS, Gift, How, NAME, granny, item_at, levels};
use crate::checks::Drop;
use crate::flows::{self, Rewrites, param, params_mut, string};
use crate::known::{Name, actor, field, flow, item};
use crate::text::Lines;
use crate::{progressive, scrubs};

type Named = (&'static Name, String, &'static Name, &'static Name, bool);

/// Each line, as its gift's flow, its message file, its label, the item
/// whose name it holds, and whether the gift keeps the line while dealt its
/// own item.
static NAMED: LazyLock<[Named; 3]> = LazyLock::new(|| {
    [
        (
            flow::SAGE_OF_FIRE,
            format!("{}/{}", field::EVENT_FLOW_MSG, flow::SAGE_OF_FIRE),
            field::TALK_0028_2,
            actor::OBJ_ARMOR_GORON,
            true,
        ),
        // The carpet merchant's thanks: "...were Bombchus!"
        (
            actor::NPC_HYLIA_044_ADULT,
            format!("{}/{}", field::EVENT_FLOW_MSG, actor::NPC_HYLIA_044_ADULT),
            field::TALK_03,
            item::BOMBCHU,
            true,
        ),
        // Granny's offer for her check: a scrub's priced line, its price
        // the tag her sale sets. None of her own lines names an item.
        (
            granny::GRANNY,
            scrubs::TEXT.clone(),
            scrubs::PRICED,
            scrubs::HEART,
            false,
        ),
    ]
});

/// The line Granny's offer says, which [`retalk`] points at the copy naming
/// her check's item.
pub(super) fn granny_offer() -> String {
    format!("{}:{}", *scrubs::TEXT, scrubs::PRICED)
}

const MESSAGE: &Name = field::MESSAGE_ID;
/// The line a sale says once paid, a param of its call.
const PAID: &Name = flow::PAYMENT_MESSAGE_ID;

/// A dealt gift's line: the gift, the line's file, label and named item,
/// and the item the gift gives.
struct Dealt<'a> {
    gift: &'static Gift,
    file: &'static str,
    line: &'static Name,
    named: &'static Name,
    item: &'a str,
}

/// Each dealt gift with a line.
fn dealt(drops: &HashMap<u64, Drop>) -> impl Iterator<Item = Dealt<'_>> {
    NAMED
        .iter()
        .filter_map(|&(flow, ref file, line, named, keeps)| {
            // Granny's flow holds her trade too: her offer is her shop's.
            let gift =
                (GIFTS.iter()).find(|g| g.flow == flow && (keeps || matches!(g.how, How::Shop)))?;
            let item = item_at(drops, gift.hash(), gift.item);
            let own = !keeps && drops.contains_key(&gift.hash());
            (item != gift.item || own).then_some(Dealt {
                gift,
                file: file.as_str(),
                line,
                named,
                item,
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
fn copy_of<'a>(message: &str, item: &str) -> Option<(&'a str, &'a Name)> {
    NAMED
        .iter()
        .map(|(_, file, line, ..)| (file.as_str(), *line))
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
    (0u16..)
        .zip(&flow.events)
        .filter(|(_, e)| match &e.kind {
            EventKind::Action { params, .. } => {
                param(params, MESSAGE).is_some_and(|m| copy_of(m, item).is_some())
            }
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
            let chained = levels::needs(d.gift, d.item, progressive);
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
    for d in dealt(drops) {
        flows::edit(romfs, rewrites, d.gift.flow, |f| {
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

    fn goron_gives(item: &str) -> HashMap<u64, Drop> {
        let gift = GIFTS.iter().find(|g| g.flow == NAMED[0].0).unwrap();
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
            &Flows::load(&romfs).unwrap(),
            &mut rewrites,
            drops,
            crate::progressive::Lines {
                progressive,
                ..Default::default()
            },
            &Default::default(),
            crate::prices::Asking::vanilla(),
        )
        .unwrap();
        let flow = match rewrites.get(&flows::rel(NAMED[0].0)) {
            Some(data) => Flowchart::parse(data).unwrap().unwrap(),
            None => flows::load(&romfs, NAMED[0].0).unwrap().unwrap(),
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
        let (file, line) = (&NAMED[0].1, NAMED[0].2);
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
        let (file, line) = (&NAMED[0].1, NAMED[0].2);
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
        let (flow, file, line, ..) = &NAMED[1];
        let (flow, line) = (*flow, *line);
        let gift = GIFTS.iter().find(|g| g.flow == flow).unwrap();
        let mut rewrites = Rewrites::default();
        let drops = HashMap::from([(gift.hash(), Drop::from("Item_A".to_owned()))]);
        super::super::give_all(
            &romfs,
            &Flows::load(&romfs).unwrap(),
            &mut rewrites,
            &drops,
            crate::progressive::Lines::default(),
            &Default::default(),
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
        assert!(said.contains(&format!("{}:{}", NAMED[0].1, NAMED[0].2)));
        assert!(lines(&HashMap::new(), crate::progressive::Lines::climbing()).is_empty());
    }
}
