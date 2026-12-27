//! Biggoron's trade chain. Biggoron Keeps No Clock cuts its three
//! countdowns (the mushroom, the frog and the eye drops), and so does
//! `trade-chain`, where one run out would take a check's item. With
//! `trade-chain` on, each trade is a gift (`gifts::GIFTS`), and [`deal`]
//! and [`by_pouch`] make the chain work in any order. See
//! `docs/superpowers/specs/2026-11-17-trade-checks-design.md`.

use std::collections::HashMap;

use anyhow::{Context, Result};
use ounce_formats::ainb::File;
use ounce_formats::{Byml, EventKind, Flowchart, Link, Value, murmur3};

use crate::checks::Dropped;
use crate::checks::item_at;
use crate::flows::{self, Rewrites};
use crate::gamedata::{self, Op};
use crate::gifts::{GIFTS, How};
use crate::grant::Models;
use crate::graphs::{logic, node};
use crate::holders::gifts::givers::TALON_GAVE;
use crate::known::{
    ActorName, EntryName, FlagName, FlowName, ItemName, ModuleName, Name, actor, entry, field,
    flag, flow, item, module,
};
use crate::settings::{Setting, Words};

/// The flow holding the chain's shared entries, the countdowns among them.
const CHAIN: &FlowName = flow::SUB_EVENT_GET_SWORD_BIG_GORON;
/// The entries Grog, King Zora and the scientist call to start a countdown.
const TIMERS: [&EntryName; 3] = [
    entry::BIG_GORON_TIMER_STEP04,
    entry::BIG_GORON_TIMER_STEP09,
    entry::BIG_GORON_TIMER_STEP10,
];
/// Whether a countdown runs, read from the quest step and the item held,
/// not the timer. Warping, sleeping and changing age read it, and when
/// it's true Navi warns and the trade item is taken.
const COUNTING: &FlagName = flag::SUB_EVENT_GET_SWORD_BIG_GORON_TIMER_COUNTING_STEP;

/// Whether a new game with `on` runs no countdown.
pub fn untimed(on: &Words) -> bool {
    [Setting::BiggoronNoClock, Setting::TradeChain]
        .iter()
        .any(|&s| on.has(s))
}

/// Each countdown entry runs only the short wait after its timer setting,
/// then ends: no setting, no timer on screen, no start.
pub fn cut_timers(rewrites: &mut Rewrites) -> Result<()> {
    rewrites.edit(CHAIN, |flow| {
        for timer in TIMERS {
            let wait = wait_after(flow, Some(flow.start(timer)?))
                .with_context(|| format!("{timer} doesn't wait after its setting"))?;
            flow.set_start(timer, Some(wait))?;
            flow.link(Link::Next(wait), None)?;
        }
        Ok(())
    })
}

/// The wait right after event `setting`, reached from nowhere else.
fn wait_after(flow: &Flowchart, setting: Option<u16>) -> Option<u16> {
    let next = |e: u16| match &flow.events[e as usize].kind {
        EventKind::Action { next, .. } => *next,
        _ => None,
    };
    let wait = next(setting?)?;
    let is_wait = match &flow.events[wait as usize].kind {
        EventKind::Action { actor, action, .. } => {
            flow.actor_of(*actor).actions[*action as usize] == **entry::EVENT_WAIT
        }
        _ => false,
    };
    (is_wait && flow.links_to(wait).len() == 1).then_some(wait)
}

/// No countdown ever runs, so none can cost Link his trade item.
pub fn never_counting(root: &mut Byml) -> Result<()> {
    gamedata::never(root, COUNTING)
}

/// Anju, who hands over the Pocket Egg, then Cojiro once Talon is awake.
const ANJU: &ActorName = actor::NPC_HYLIA_049_ADULT;
/// The call every trade giver but four hands its item over through.
const HAND_OVER: (&FlowName, &EntryName) = (
    flow::NPC_COMMON,
    entry::NPC_COMMON_HAND_OVER_NPC_TO_PLAYER_NO_DISPLAY,
);
/// Talon in Kakariko, then at the ranch once Epona is won. Showing either
/// one the Pocket Cucco gives the Cojiro check, once.
const TALONS: [(&ActorName, &EntryName); 2] = [
    (
        actor::NPC_HYLIA_TALON_ADULT_KAKARIKO,
        flow::NPC_HYLIA_TALON_ADULT_SHOW_POCKET_CUCCO.entry(),
    ),
    (
        actor::NPC_HYLIA_TALON_ADULT,
        entry::NPC_HYLIA_TALON_ADULT_SHOW_POCKET_CUCCO_LON_LON,
    ),
];
/// Grog and Fado's spot in the Lost Woods, and who stands there.
const STUMP: &ModuleName = module::LOST_WOOD_ADULT_PREFAB_B5E7;
const GROG: &Name = field::NPC_HYLIA_017_ADULT_7D7E;
const FADO: &Name = field::NPC_KOKIRI_FADO_ADULT_7409;
const SKULL_KID: &Name = field::ENEMY_SKULL_KID_5A60;
/// A system actor the graph always creates and never deletes, so its
/// alive output is always true and its dead one always false.
const ALWAYS: &Name = field::SUPPLY_ITEM_RESET_SYSTEM_ACTOR_56CD;
/// Grog's Presence, negated, and Fado's: a step past Grog's.
const FADO_WAITS: &FlagName = flag::SUB_EVENT_GET_SWORD_BIG_GORON_IS_AFTER_STEP04_EXP;

/// The chain's flows for a seed with `trade-chain` on, before the gifts
/// rename what each giver hands over. Anju gives only the egg, Talon gives
/// the Cojiro check and takes the Pocket Cucco, and Grog and Fado stand at
/// the stump whatever the quest step.
pub fn deal(rewrites: &mut Rewrites, drops: &HashMap<u64, Dropped>) -> Result<()> {
    let romfs = rewrites.romfs();
    rewrites.edit(ANJU, skip_cojiro)?;
    let talon = GIFTS
        .iter()
        .find(|g| matches!(g.how, How::Added { .. }) && g.item == item::COJIRO_CUCCO)
        .context("no Talon gift")?;
    let given = item_at(drops, talon.hash(), talon.item);
    let charts = Models::load(romfs)?;
    let models = Models::of(charts.each_ref())?;
    for (flow, entry) in TALONS {
        rewrites.edit(flow, |f| give_once(f, &models, entry, given))?;
    }
    let rel = logic(STUMP);
    let patched = stump(romfs.read(&rel)?).with_context(|| rel.clone())?;
    rewrites.insert(rel, patched);
    Ok(())
}

/// Anju's Cojiro hand-over is skipped: what led to it goes on to what came
/// after it, so she still takes the Pocket Cucco if Link has it.
fn skip_cojiro(flow: &mut Flowchart) -> Result<()> {
    let calls = flow.matching(|e| match e {
        EventKind::SubFlow {
            flowchart,
            entry_point,
            params,
            ..
        } => {
            (flowchart.as_str(), entry_point.as_str()) == (HAND_OVER.0.get(), HAND_OVER.1.get())
                && params
                    .iter()
                    .any(|(_, v)| v.as_str() == Some(item::COJIRO_CUCCO))
        }
        _ => false,
    });
    let call = flows::one(flow, calls, "calls handing Cojiro over")?;
    flows::step_over(flow, call)
}

/// `entry` first asks whether [`TALON_GAVE`] is set. If not, it sets it,
/// takes the Pocket Cucco, grants `item` with its window, then runs on as
/// it did.
fn give_once(
    flow: &mut Flowchart,
    models: &Models,
    entry: &EntryName,
    item: &ItemName,
) -> Result<()> {
    let was = flow.start(entry)?;
    let granted = models.push(flow, flows::string(item), Some(was))?;
    let took = taking(flow, granted, item::POCKET_CUCCO)?;
    let bools = flows::Bools::load(flow)?;
    let asked = bools.once(flow, flows::string(TALON_GAVE), was, took)?;
    flow.set_start(entry, Some(asked))
}

/// A copy of `granted`, the grant just pushed, that takes one `item` away,
/// then runs `granted`.
fn taking(flow: &mut Flowchart, granted: u16, item: &ItemName) -> Result<u16> {
    let mut kind = flow.events[granted as usize].kind.clone();
    let params = flows::params_mut(&mut kind);
    flows::set(params, flows::ACTOR, flows::string(item))?;
    flows::set(params, flows::NUM, Value::Int(vec![-1]))?;
    kind.set_next(Some(granted));
    Ok(flow.push(kind))
}

/// The stump's graph creates Grog and Fado whatever the step, so their
/// Presence picks between them, and never the Skull Kid who'd stand there
/// with them.
fn stump(data: Vec<u8>) -> Result<Vec<u8>> {
    let mut f = File::parse(&data)?;
    let g = f.graph()?;
    let named = |class, name: &Name| node(&g, (class, field::INSTANCE_NAME), name);
    let always = named(field::ACTOR_LOGIC_SIMPLE_ACTOR, ALWAYS)?;
    let skull_kid = named(field::ACTOR_LOGIC_SIMPLE_ACTOR, SKULL_KID)?;
    let (grog, fado) = (
        named(field::ACTOR_LOGIC_NPC, GROG)?,
        named(field::ACTOR_LOGIC_NPC, FADO)?,
    );
    let create = field::LOGIC_CREATE;
    for (made, on) in [
        (grog, field::LOGIC_ALIVE),
        (fado, field::LOGIC_ALIVE),
        (skull_kid, field::DEAD),
    ] {
        let was = (g.nodes[made].input(create))
            .and_then(|i| i.sources.first())
            .context("made on a constant")?;
        f.swap_source(made, create, (was.node, &was.output), (always, on))?;
    }
    f.to_bytes()
}

/// Fado waits at the stump while Link holds the Odd Powder and not Cojiro,
/// Grog the rest of the time: each stands there while Link holds his item.
pub fn by_pouch(root: &mut Byml) -> Result<()> {
    let stock = |item: &Name| murmur3(gamedata::stock_flag(item));
    let powder_alone = [
        Op::IntIs(stock(item::COJIRO_CUCCO), 0),
        Op::IntAbove(stock(item::ODD_POWDER), 0),
        Op::And,
    ];
    gamedata::rewrite(root, FADO_WAITS, &powder_alone)
}

#[cfg(test)]
mod tests {
    use oot_api::SubEventGetSwordBigGoron;
    use ounce_formats::ainb::Graph;

    use super::*;
    use crate::flows::{IS_BOOL, SET_BOOL};
    use crate::game::dev_dump;
    use crate::gamedata::GameData;
    use ounce_romfs::Romfs;

    /// Every event an entry runs, by action name.
    fn runs(flow: &Flowchart, entry: &EntryName) -> Vec<String> {
        let reached = flows::reachable(flow, entry).unwrap();
        (reached.into_iter())
            .filter_map(|e| match &flow.events[e as usize].kind {
                EventKind::Action { actor, action, .. } => {
                    Some(flow.actor_of(*actor).actions[*action as usize].clone())
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn no_countdown_starts() {
        let Some(romfs) = dev_dump() else { return };
        let before = flows::load(&romfs, CHAIN).unwrap().unwrap();
        let mut rewrites = Rewrites::new(&romfs);
        cut_timers(&mut rewrites).unwrap();
        let after = Flowchart::parse(&rewrites[&flows::rel(CHAIN)])
            .unwrap()
            .unwrap();
        for timer in TIMERS {
            let ran = runs(&before, timer);
            assert!(ran.iter().any(|a| a.contains("Timer")), "{timer}: {ran:?}");
            assert_eq!(
                runs(&after, timer),
                [entry::EVENT_WAIT.to_string()],
                "{timer}"
            );
        }
    }

    /// The chain's rewrites with `item` dealt at Talon.
    fn dealt<'a>(romfs: &'a Romfs, item: &ItemName) -> Rewrites<'a> {
        let talon = GIFTS.iter().find(|g| matches!(g.how, How::Added { .. }));
        let drops = HashMap::from([(talon.unwrap().hash(), Dropped::from(item))]);
        let mut rewrites = Rewrites::new(romfs);
        deal(&mut rewrites, &drops).unwrap();
        rewrites
    }

    fn written(rewrites: &Rewrites, name: &str) -> Flowchart {
        Flowchart::parse(&rewrites[&flows::rel(name)])
            .unwrap()
            .unwrap()
    }

    /// Whether `flow` can reach a hand-over of Cojiro from any entry.
    fn hands_over_cojiro(flow: &Flowchart) -> bool {
        let rendered = flows::render(flow);
        let lines: Vec<&str> = (rendered.lines()).filter(|l| l.starts_with('#')).collect();
        (flow.entry_points.iter()).any(|e| {
            let reached = flows::reachable(flow, &e.name).unwrap();
            reached.into_iter().any(|i| {
                let line = lines[i as usize];
                line.contains(HAND_OVER.1.get()) && line.contains(item::COJIRO_CUCCO.get())
            })
        })
    }

    #[test]
    fn anju_hands_over_only_the_egg() {
        let Some(romfs) = dev_dump() else { return };
        let before = flows::load(&romfs, ANJU).unwrap().unwrap();
        assert!(hands_over_cojiro(&before));
        let after = written(&dealt(&romfs, &ItemName::of("Item_A")), ANJU);
        assert!(!hands_over_cojiro(&after));
    }

    /// Event `e`'s action and params, when it's an action or a query.
    fn said(flow: &Flowchart, e: u16) -> (String, String) {
        match &flow.events[e as usize].kind {
            EventKind::Action {
                actor,
                action,
                params,
                ..
            } => {
                let a = flow.actor_of(*actor);
                (a.actions[*action as usize].clone(), flows::params(params))
            }
            EventKind::Switch {
                actor,
                query,
                params,
                ..
            } => {
                let a = flow.actor_of(*actor);
                (a.queries[*query as usize].clone(), flows::params(params))
            }
            _ => panic!("event {e} is neither"),
        }
    }

    #[test]
    fn either_talon_gives_his_check_once_and_takes_the_cucco() {
        let Some(romfs) = dev_dump() else { return };
        let rewrites = dealt(&romfs, &ItemName::of("Item_A"));
        for (name, entry) in TALONS {
            let before = flows::load(&romfs, name).unwrap().unwrap();
            let was = before.start(entry).unwrap();
            let flow = written(&rewrites, name);
            let asked = flow.start(entry).unwrap();
            let (query, params) = said(&flow, asked);
            assert_eq!(query, IS_BOOL.1.get(), "{name}");
            assert!(params.contains(TALON_GAVE), "{name}: {params}");
            let gave = flow.case(asked, EventKind::YES).unwrap();
            assert_eq!(gave, was, "{name}: set runs on as before");
            let set = flow.case(asked, EventKind::NO).unwrap();
            let (action, params) = said(&flow, set);
            assert_eq!(action, SET_BOOL.1.get());
            assert!(params.contains(TALON_GAVE) && params.contains("Value=true"));
            let took = flow.next(set).unwrap();
            let (action, params) = said(&flow, took);
            assert_eq!(action, flows::GRANT.1.get());
            assert!(
                params.contains(item::POCKET_CUCCO.get()) && params.contains("Num=-1"),
                "{params}"
            );
            let granted = flow.next(took).unwrap();
            let (action, params) = said(&flow, granted);
            assert_eq!(action, flows::GRANT.1.get());
            assert!(params.contains(r#"Actor="Item_A""#), "{params}");
            let mut at = flow.next(granted);
            for _ in crate::grant::GET_LINES.iter() {
                at = flow.next(at.unwrap());
            }
            let counter = said(&flow, at.unwrap());
            assert!(counter.1.contains(r#"ActorName="Item_A""#), "{counter:?}");
            let back = flow.next(at.unwrap());
            assert_eq!(back, Some(was), "{name}: the window, then as before");
        }
    }

    #[test]
    fn the_stump_creates_grog_and_fado_and_never_its_skull_kid() {
        let Some(romfs) = dev_dump() else { return };
        let rewrites = dealt(&romfs, item::COJIRO_CUCCO);
        let bytes = &rewrites[&logic(STUMP)];
        ounce_formats::ainb::check(bytes).unwrap();
        let graph = Graph::parse(bytes).unwrap();
        let named = |class, name: &Name| node(&graph, (class, field::INSTANCE_NAME), name).unwrap();
        let always = named(field::ACTOR_LOGIC_SIMPLE_ACTOR, ALWAYS);
        let create = |n: usize| {
            let input = graph.nodes[n].input(field::LOGIC_CREATE).unwrap();
            let [link] = &input.sources[..] else {
                panic!("node {n} creates by {} links", input.sources.len())
            };
            (link.node, link.output.clone())
        };
        let alive = (always, field::LOGIC_ALIVE.to_string());
        assert_eq!(create(named(field::ACTOR_LOGIC_NPC, GROG)), alive);
        assert_eq!(create(named(field::ACTOR_LOGIC_NPC, FADO)), alive);
        let dead = (always, field::DEAD.to_string());
        assert_eq!(
            create(named(field::ACTOR_LOGIC_SIMPLE_ACTOR, SKULL_KID)),
            dead
        );
        // The always-there actor is created on a constant and never deleted.
        let input = |name: &Name| graph.nodes[always].input(name).unwrap().sources.len();
        assert_eq!(
            (input(field::LOGIC_CREATE), input(field::LOGIC_DELETE)),
            (0, 0)
        );
    }

    #[test]
    fn fado_waits_while_link_holds_the_powder_and_not_cojiro() {
        let Some(romfs) = dev_dump() else { return };
        let waits = |gd: &GameData| gd.expr(FADO_WAITS).unwrap().unwrap();
        let vanilla = waits(&GameData::load(&romfs).unwrap());
        assert!(vanilla.contains(SubEventGetSwordBigGoron::Step04.name()));
        let cojiro = gamedata::stock_flag(item::COJIRO_CUCCO);
        let powder = gamedata::stock_flag(item::ODD_POWDER);
        let mut gd = GameData::edited(&romfs, by_pouch).unwrap();
        gd.learn(&cojiro);
        gd.learn(&powder);
        assert_eq!(waits(&gd), format!("{cojiro} == 0 && {powder} > 0"));
    }

    #[test]
    fn nothing_reads_a_countdown_as_running() {
        let Some(romfs) = dev_dump() else { return };
        let counts = |gd: &GameData| gd.expr(COUNTING).unwrap().unwrap();
        let before = counts(&GameData::load(&romfs).unwrap());
        let running = format!("== {}", SubEventGetSwordBigGoron::Step04.name());
        assert!(before.contains(&running), "{before}");
        let gd = GameData::edited(&romfs, never_counting).unwrap();
        assert_eq!(counts(&gd), format!("({before}) && !({before})"));
    }
}
