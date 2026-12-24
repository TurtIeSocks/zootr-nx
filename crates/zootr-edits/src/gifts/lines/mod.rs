//! A giver's line naming his vanilla item, said before he hands over a dealt
//! one: a copy of the line names the dealt item instead.

mod table;

use std::collections::{BTreeMap, HashMap};

use anyhow::{Result, ensure};
use ounce_formats::{Event, EventKind, Flowchart, Params};
use ounce_romfs::Romfs;

use super::{Gift, How, NAME, item_at, later, levels};
use crate::checks::Drop;
use crate::flows::{self, Rewrites, param, params_mut, string};
use crate::known::{FlowName, ItemName, Name, field};
use crate::text::Lines;
use crate::{progressive, scrubs};
use table::{From, NAMED};

/// The line Granny's offer says, which [`retalk`] points at the copy naming
/// her check's item.
pub(super) fn granny_offer() -> String {
    format!("{}:{}", *scrubs::TEXT, scrubs::PRICED)
}

const MESSAGE: &Name = field::MESSAGE_ID;
/// The line a sale says once paid, a param of its call.
const PAID: &Name = field::PAYMENT_MESSAGE_ID;

/// A dealt line: the flow saying it, the gift if it's a gift's, the line's
/// file, label and named item, the item dealt, and whether it's said after
/// Link gets it.
struct Dealt<'a> {
    flow: &'static FlowName,
    gift: Option<&'static Gift>,
    file: &'static str,
    line: &'static str,
    named: &'static ItemName,
    item: &'a ItemName,
    /// What a sale saying it names in the game's flow.
    sold: &'static ItemName,
    after: bool,
    in_place: bool,
}

/// Each dealt line.
fn dealt(drops: &HashMap<u64, Drop>) -> impl Iterator<Item = Dealt<'_>> {
    NAMED.iter().filter_map(|n| {
        let (flow, hash, gift, vanilla, after) = match n.from {
            From::Gift { .. } => {
                let gift = n.from.gift()?;
                (gift.flow, gift.hash(), Some(gift), gift.item, false)
            }
            From::Check { flow, hash, after } => (flow, hash, None, n.named, after),
        };
        // A minigame's chest drops ammo as its Red Rupee copy, which the
        // game's files lack: the line names the ammo, by level.
        let item = item_at(drops, hash, vanilla);
        let item = crate::ammo::copied(item).unwrap_or(item);
        let moved = !n.keeps && drops.contains_key(&hash);
        let sold = match gift.map(|g| &g.how) {
            Some(How::Sale { sold, .. }) => sold,
            _ => vanilla,
        };
        (item != vanilla || moved).then_some(Dealt {
            flow,
            gift,
            file: n.file.as_str(),
            line: n.line,
            named: n.named,
            item,
            sold,
            after,
            in_place: n.in_place,
        })
    })
}

/// The label of `line`'s copy naming `item`.
fn label(line: &str, item: &ItemName) -> String {
    format!("{line}_{item}")
}

/// The full name of `line`'s copy in `file` naming `item`, as a talk says it.
fn copy(file: &str, line: &str, item: &ItemName) -> String {
    format!("{file}:{}", label(line, item))
}

/// The line copy naming `item` that `message` is, as its file and line.
fn copy_of<'a>(message: &str, item: &ItemName) -> Option<(&'a str, &'a str)> {
    let line_of = message.strip_suffix(item.get())?.strip_suffix('_')?;
    NAMED
        .iter()
        .map(|n| (n.file.as_str(), n.line))
        .find(|(file, line)| {
            let label = line_of.strip_prefix(file).and_then(|l| l.strip_prefix(':'));
            label == Some(line)
        })
}

/// Point a talk or a sale's paid line, a copy naming `from`, at the copy
/// naming `to`. A chain by level gives `to` instead.
pub(super) fn repoint(params: &mut Params, from: &ItemName, to: &ItemName) -> Result<()> {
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
pub(super) fn talks(flow: &Flowchart, item: &ItemName) -> Vec<u16> {
    flows::talking(flow, |m| copy_of(m, item).is_some())
}

/// The talks of `flow` saying `line`.
pub(super) fn saying(flow: &Flowchart, line: &str) -> Vec<u16> {
    flows::talking(flow, |m| m == line)
}

/// The one talk in `flow` saying the line `label`, whatever file it's in.
pub(super) fn said(flow: &Flowchart, label: &Name) -> Result<u16> {
    let talks = flows::talking(flow, |id| id.rsplit(':').next() == Some(label.get()));
    flows::one(flow, talks, format_args!("talks saying {label}"))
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
            let mut items: Vec<&ItemName> = steps.collect();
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
    let mut by_flow: BTreeMap<&str, Vec<Dealt>> = BTreeMap::new();
    for d in dealt(drops).filter(|d| !d.in_place) {
        // A scene a skip never plays says nothing.
        if let Some(gift) = d.gift
            && later::skipped(gift, rewrites)?
        {
            continue;
        }
        by_flow.entry(d.flow.get()).or_default().push(d);
    }
    for (flow, lines) in by_flow {
        flows::edit(romfs, rewrites, flow, |f| {
            lines.iter().try_for_each(|d| swap(romfs, f, d))
        })?;
    }
    Ok(())
}

/// Point the talks and sales of `flow`, `d`'s, that say its line at the
/// copy naming its item.
fn swap(romfs: &Romfs, flow: &mut Flowchart, d: &Dealt) -> Result<()> {
    let from = format!("{}:{}", d.file, d.line);
    let says = sayers(flow, &from, d.item);
    if says.is_empty() {
        // A skip may have cut the line (a Great Fairy's word on her spell),
        // but the game's own flow has to say it.
        let vanilla = flows::current(romfs, &Rewrites::new(), d.flow)?;
        let said = !sayers(&vanilla, &from, d.sold).is_empty();
        ensure!(said, "{} never says {from}", d.flow);
    }
    let to = copy(d.file, d.line, d.item);
    for (at, key) in says {
        flows::set(params_mut(&mut flow.events[at].kind), key, string(&to))?;
    }
    Ok(())
}

/// A dealt check's line, said before Link gets its item or after
/// (`after`), that has to name a level of what it gives: its flow, the
/// item dealt and the line's copy naming it.
pub(super) struct Leveled<'a> {
    pub flow: &'static FlowName,
    pub item: &'a ItemName,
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

/// The events of `flow` saying `from`, each by the param saying it: a
/// talk, or a sale of `item` once paid. A sale of anything else keeps its
/// line.
fn sayers(flow: &Flowchart, from: &str, item: &ItemName) -> Vec<(usize, &'static Name)> {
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
    (flow.events.iter().enumerate())
        .filter_map(|(i, e)| says(e).map(|key| (i, key)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::table::Named;
    use super::*;
    use crate::dampe;
    use crate::events::Flows;
    use crate::game::dev_dump;
    use crate::gifts::GIFTS;
    use crate::known::{FlowName, actor, flow, item, scene};
    use crate::text::fixture::in_english;

    /// The flow of the gift saying `n`.
    fn gift_flow(n: &Named) -> &'static FlowName {
        let From::Gift { flow, .. } = n.from else {
            panic!("{} isn't a gift's", n.line);
        };
        flow
    }

    fn goron_gives(item: &ItemName) -> HashMap<u64, Drop> {
        let gift = (GIFTS.iter()).find(|g| g.flow == gift_flow(&NAMED[0]));
        let gift = gift.unwrap();
        HashMap::from([(gift.hash(), Drop::from(item))])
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
    fn a_line_the_games_flow_never_says_is_refused() {
        let Some(romfs) = dev_dump() else { return };
        let drops = goron_gives(item::HAMMER);
        let mut d = dealt(&drops).next().unwrap();
        d.line = "FakeLine";
        let mut flow = flows::current(&romfs, &Rewrites::new(), d.flow).unwrap();
        let err = swap(&romfs, &mut flow, &d).unwrap_err();
        assert!(err.to_string().contains("never says"), "{err}");
    }

    #[test]
    fn link_the_goron_says_the_dealt_item_s_line() {
        if dev_dump().is_none() {
            return;
        }
        let said = says(&goron_gives(item::OBJ_HEART_PIECE));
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
        let named: Vec<&ItemName> = written.iter().map(|(_, i)| *i).collect();
        assert_eq!(named, [item::HOOKSHOT, item::LONGSHOT]);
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
        let drops = HashMap::from([(gift.hash(), Drop::from(ItemName::of("Item_A")))]);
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
            paid.contains(&(item::SHOP_BOMBCHU_BUNDLE_01, &thanks)),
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
    fn race_after(item: &ItemName, progressive: bool) -> (HashMap<u64, Drop>, Flowchart) {
        let flow = flow::MINI_GAME_DAMPE_RACE;
        flow_after(flow, dampe::HOOKSHOT_CHEST.hash(), item, progressive)
    }

    /// `flow` after the gift pass, the check `hash` dealt `item`.
    pub(super) fn flow_after(
        flow: &FlowName,
        hash: u64,
        item: &ItemName,
        progressive: bool,
    ) -> (HashMap<u64, Drop>, Flowchart) {
        let romfs = dev_dump().unwrap();
        let drops = HashMap::from([(hash, Drop::from(item))]);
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
    pub(super) fn said_at(flow: &Flowchart, at: u16) -> &str {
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
            assert_eq!(l.new, [(label(l.like.0, item::HAMMER), item::HAMMER)]);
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
            let named: Vec<&ItemName> = l.new.iter().map(|(_, i)| *i).collect();
            assert_eq!(named, levels);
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
            let named: Vec<&ItemName> = l.new.iter().map(|(_, i)| *i).collect();
            assert!(!named.contains(&&copy), "{named:?}");
            assert!(
                named.contains(&crate::ammo::without(Default::default())),
                "{named:?}"
            );
            assert!(named.contains(&ammo), "{named:?}");
        }
    }

    /// Anju's flow after the gift pass, her check dealt `item`.
    fn anju_after(item: &ItemName) -> (HashMap<u64, Drop>, Flowchart) {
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
            let named = [(label(l.like.0, item::HAMMER), item::HAMMER)];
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
    fn anju_adult_after(item: &ItemName) -> (HashMap<u64, Drop>, Flowchart) {
        let flow = actor::NPC_HYLIA_049_ADULT.flow();
        let gift = GIFTS.iter().find(|g| g.flow == flow).unwrap();
        flow_after(flow, gift.hash(), item, false)
    }

    /// Anju's message file as adult.
    fn anjus_adult() -> String {
        format!("{}/{}", field::EVENT_FLOW_MSG, actor::NPC_HYLIA_049_ADULT)
    }

    /// Her offer lines as adult, by the talk saying each: her first words
    /// on the egg, her asking Link to look after it, and her offer once
    /// turned down.
    const ANJU_ADULT_OFFERS: [(u16, &Name); 3] = [
        (7, field::TALK_50),
        (10, field::TALK_52),
        (63, field::TALK_56),
    ];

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
            let named = [(label(l.like.0, item::HAMMER), item::HAMMER)];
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

    #[test]
    fn dampe_names_his_chest_s_item_in_english() {
        let Some(romfs) = dev_dump() else { return };
        let chest = dampe::HOOKSHOT_CHEST;
        let drops = HashMap::from([(chest.hash(), Drop::from(item::HAMMER))]);
        let lines = lines(&drops, Default::default());
        let line = in_english(&romfs, &[], &lines, lines[0].file);
        assert_eq!(lines.len(), 3);
        for l in &lines {
            let (new, old) = (line(&l.new[0].0), line(l.like.0));
            assert_eq!(
                new,
                old.replace("Hookshot", "Megaton Hammer"),
                "{}",
                l.like.0
            );
            assert_ne!(new, old);
        }
        let ten = format!("{}_{}", field::TALK_10, item::HAMMER);
        assert!(
            line(&ten).contains("The Megaton Hammer's in that"),
            "{}",
            line(&ten)
        );
    }

    /// Anju's promises in English, her check dealt the Hammer, wanting
    /// `cuccos` of hers or all: each line's words, and its copy's.
    fn anju_promises(cuccos: Option<i32>) -> Vec<(String, String)> {
        let romfs = dev_dump().unwrap();
        let flow = crate::known::flow::MINIGAME_CATCH_CUCCO;
        let anju = GIFTS.iter().find(|g| g.flow == flow);
        let hash = anju.unwrap().hash();
        let drops = HashMap::from([(hash, Drop::from(item::HAMMER))]);
        let lines = lines(&drops, Default::default());
        let copies = crate::time_savers::captions(&crate::settings::NewGame {
            anju_cuccos: cuccos,
            ..Default::default()
        });
        let file = format!("{}/{}", field::EVENT_FLOW_MSG, actor::NPC_HYLIA_049_CHILD);
        let line = in_english(&romfs, &copies, &lines, &file);
        let anju = lines.iter().filter(|l| l.file == file);
        anju.map(|l| (line(l.like.0), line(&l.new[0].0))).collect()
    }

    #[test]
    fn anju_promises_the_hammer_her_check_holds_in_english() {
        if dev_dump().is_none() {
            return;
        }
        let promises = anju_promises(None);
        assert_eq!(promises.len(), 3);
        for (old, new) in &promises {
            assert!(old.contains("empty bottle"), "{old}");
            assert_eq!(*new, old.replace("empty bottle", "Megaton Hammer"));
        }
        let (_, taken_up) = &promises[2];
        assert!(
            taken_up.contains(
                "If you find and return all seven cuccos for me, I'll\nreward you with a nice Megaton Hammer!"
            ),
            "{taken_up}"
        );
    }

    /// Her one cucco rewording and the dealt item's name both hold.
    #[test]
    fn anju_promises_the_hammer_for_one_cucco() {
        if dev_dump().is_none() {
            return;
        }
        let promises = anju_promises(Some(1));
        let (_, taken_up) = &promises[2];
        assert!(
            taken_up.contains(
                "If you bring back just one of my cuccos, I'll\nreward you with a nice Megaton Hammer!"
            ),
            "{taken_up}"
        );
    }

    /// Anju's offer as adult in English, her check dealt the Hammer: each
    /// line's words, and its copy's.
    fn anju_adult_offers() -> Vec<(String, String)> {
        let romfs = dev_dump().unwrap();
        let anju = GIFTS
            .iter()
            .find(|g| g.flow == actor::NPC_HYLIA_049_ADULT.flow());
        let hash = anju.unwrap().hash();
        let drops = HashMap::from([(hash, Drop::from(item::HAMMER))]);
        let lines = lines(&drops, Default::default());
        let file = format!("{}/{}", field::EVENT_FLOW_MSG, actor::NPC_HYLIA_049_ADULT);
        let line = in_english(&romfs, &[], &lines, &file);
        let anju = lines.iter().filter(|l| l.file == file);
        anju.map(|l| (line(l.like.0), line(&l.new[0].0))).collect()
    }

    #[test]
    fn anju_adult_offers_the_hammer_her_check_holds_in_english() {
        if dev_dump().is_none() {
            return;
        }
        let offers = anju_adult_offers();
        assert_eq!(offers.len(), 3);
        for (old, new) in &offers[..2] {
            assert!(old.contains("pocket cucco"), "{old}");
            assert_eq!(*new, old.replace("pocket cucco", "Megaton Hammer"));
        }
        // Her offer once turned down breaks the name across two rows, so
        // its red run is named.
        let (old, new) = &offers[2];
        let (at, to) = (old.find("pocket").unwrap(), old.find("cucco").unwrap());
        assert!(old[at..to].contains('\n'), "{old}");
        let named = format!("{}Megaton Hammer{}", &old[..at], &old[to + "cucco".len()..]);
        assert_eq!(*new, named);
    }

    /// The gift `giver`'s line `line` of `file` in English, and its copy,
    /// the gift dealt the Hammer.
    fn dealt_the_hammer(giver: &str, file: &Name, line: &Name) -> (String, String) {
        let romfs = dev_dump().unwrap();
        let gift = GIFTS.iter().find(|g| g.giver == giver);
        let drops = HashMap::from([(gift.unwrap().hash(), Drop::from(item::HAMMER))]);
        let lines = lines(&drops, Default::default());
        let file = format!("{}/{file}", field::EVENT_FLOW_MSG);
        let said = in_english(&romfs, &[], &lines, &file);
        (said(line), said(&format!("{line}_{}", item::HAMMER)))
    }

    /// Bowling's prizes, each line naming its prize by a spelling of its
    /// own: the second all in lower case, the third as written, the first
    /// in the plural.
    #[test]
    fn bowlings_prizes_name_the_hammer_in_english() {
        if dev_dump().is_none() {
            return;
        }
        let keeper = actor::NPC_HYLIA_067_SHOP_CHILD;
        for (prize, line, words) in [
            ("second", field::TALK_06, "bigger bomb bag"),
            ("third", field::TALK_05, "Piece of Heart"),
            ("first", field::TALK_37, "Bombchus"),
        ] {
            let giver = format!("Bombchu bowling: {prize} prize");
            let (old, new) = dealt_the_hammer(&giver, keeper, line);
            assert!(old.contains(words), "{old}");
            assert_eq!(new, old.replace(words, "Megaton Hammer"), "{line}");
        }
    }

    /// Zelda's letter isn't named by its own name, so the line's red run
    /// is, the space after it kept.
    #[test]
    fn zelda_names_the_hammer_by_her_lines_red_run() {
        if dev_dump().is_none() {
            return;
        }
        let (file, line) = (scene::HRL_CASTLE_0050, field::HRL_CASTLE_0050_0042);
        let (old, new) = dealt_the_hammer("Zelda's letter", file, line);
        assert_eq!(old.matches("letter ").count(), 1, "{old}");
        assert_eq!(new, old.replace("letter ", "Megaton Hammer "));
    }
}
