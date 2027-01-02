//! Checks an NPC hands over in an event flow rather than a chest.

pub mod cucco;
mod cutscene;
mod display;
pub mod egg;
pub mod farewell;
mod found;
mod frogs;
mod granny;
mod held_up;
mod kokiri_shop;
mod later;
mod lessons;
pub mod levels;
mod lines;
mod lookup;
mod pedestal;
mod pocket;
pub mod potion;
pub use potion::DONE as BOTTLE_TUTORIAL_DONE;
mod rewards;
mod rewrite;
mod rock_circle;
mod rules;
mod sales;
mod weeding;
mod windmill;
mod zora;

pub use crate::holders::gifts::*;
pub use found::flags;
pub use later::scene_marks;
pub use lines::lines;
pub use lookup::*;
pub use rules::Rules;
pub(crate) use rules::biggoron_ready;

use cutscene::{cut, stay};
use later::{grant_after, silence_calls};
use pocket::{grant_before_save, moved_to};
use rewrite::*;
use sales::{SIMPLE_SHOP, sell};

use std::collections::{BTreeSet, HashMap};

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{EventKind, Flowchart, Link, Params, Value};
use ounce_romfs::Romfs;

use crate::checks::{Dropped, ItemCheck, item_at};
use crate::cutscenes::transition;
use crate::events::Flows;
use crate::flags::played_flag;
use crate::flows::{
    self, ACTOR, FITS_POUCH, GAME_DATA, GRANT, IN_POUCH, IS_BOOL, Rewrites, SET_BOOL, ask_bool,
    is_local, only, param, params_mut, running, set_true, set_true_after, string,
};
use crate::grant::POUCH;
use crate::holders::gifts::call::*;
use crate::holders::gifts::givers::BIGGORON;
#[cfg(test)]
use crate::holders::gifts::givers::HEART;
use crate::known::{
    EntryName, FlagName, FlowName, ItemName, Name, actor, entry, field, flag, flow, item, scene,
};
use crate::prices::Asking;
use crate::settings::{Setting, past_rauru};
use crate::{cows, pickups, scrubs, shops};

/// An edit to one flow.
type Edit = fn(&mut Flowchart) -> Result<()>;

/// The weeding Kokiri's flow (`weeding`).
pub(crate) const WEEDING: &FlowName = actor::NPC_KOKIRI_005_CHILD.flow();

/// The query for how long since a wait began. Case 0 is "long enough".
const ELAPSED: &EntryName = entry::EVENT_QUERY_CHECK_ELAPSED_TIME;

/// The flow every Great Fairy fountain's ocarina melody runs through.
const FOUNTAIN: &FlowName = flow::TRI_FORCE_POINT;

const FOUNTAIN_ENTRY: &EntryName = entry::SUB_PLAY_OCARINA_SEQUENCE_FAIRY_FOUNTAIN;

/// The Bool the game checks before any fountain but Din's opens.
const DIN_FIRE: &FlagName = flag::IS_GET_ITEM_DIN_FIRE;

/// The "You got" window.
const WINDOW: &EntryName = entry::DISPLAY_GET_BY_ACTOR_NAME;

/// An NPC's reward: the grant and its window.
const REWARD: &EntryName = entry::GET_POUCH_CONTENT_BY_ACTOR_NAME;

/// The param a pouch call names its item by.
const NAME: &Name = field::ACTOR_NAME;

/// The song lesson, which needs an ocarina.
const LESSON: &FlowName = scene::SY_OCARINA;

const ENTRY: &EntryName = entry::ENTRY_POINT0;

/// Windows in another flow that show a gift's item before it's given, as
/// the gift's flow, then the window's flow and call. Ruto shows the Zora
/// Sapphire in Jabu-Jabu, and the fountain scene grants it.
const FORETOLD: [(&FlowName, &FlowName, &[Call]); 1] = [(
    scene::ZORA_FOUNTAIN_0030,
    scene::INSIDE_JABU_JABU_0030,
    &[call(
        flow::GET_POUCH_CONTENT,
        entry::DISPLAY_RUTO_GET_BY_ACTOR_NAME,
    )],
)];

/// Lessons in another flow that teach a gift's song again, as the gift's
/// flow, then the lesson's. The lesson flow is emptied when the item changes.
const TAUGHT: [(&FlowName, &FlowName); 1] = [(scene::MELODY_GET_SUN_03, scene::MELODY_GET_SUN)];

/// Flows a dealt gift would leave stuck, each with the edit that frees it.
/// The potion shop's bottle tutorial ends with its gift, so Link never
/// chases the bug with no bottle and its keeper never goes back to talking
/// about it (#911).
const UNSTUCK: [(&FlowName, Edit); 3] = [
    (egg::FLOW, egg::unhatched),
    (
        actor::NPC_HYLIA_048_BOTTLE_SHOP.flow(),
        sales::rewards_into_a_full_wallet,
    ),
    (givers::potion::FLOW, potion::ends_with_the_gift),
];

/// Write each gift whose item changed, and what the settings ask of the
/// rest (`rules`). With nothing on and nothing moved it writes nothing.
///
/// A song's scene is cut to its grant with Learning Songs skipped.
/// Otherwise it plays, without the lesson where its song moved
/// ([`lessons`]). With NPC Gifts on, the Kokiri shopkeeper gives once, and
/// the weeding and rock circle Kokiri pay until they're paid. In a
/// randomizer every Great Fairy opens in any order, since Din's Fire may
/// be anywhere.
pub fn give_all(
    flows: &Flows,
    rewrites: &mut Rewrites,
    drops: &HashMap<u64, Dropped>,
    lines: crate::progressive::Lines,
    rules: Rules,
    merchants: Asking,
) -> Result<()> {
    let on = rules.on;
    if on.has(Setting::NpcGifts) {
        kokiri_shop::once(rewrites)?;
    }
    let mut marks = found::Marks::default();
    // Chained once every gift is renamed: a chain names other levels, maybe
    // another gift's own item in the same flow.
    let mut by_level = BTreeSet::new();
    // The gifts by level whose grant moved out of the scene that speaks of
    // them.
    let mut apart = BTreeSet::new();
    // Each gift its scene holds up, and whether it's by level.
    let mut held_up = Vec::new();
    // The events each flow's gifts took so far, so a flow-mate dealt one's
    // item never renames or chains the other's.
    let mut taken: HashMap<&str, BTreeSet<u16>> = HashMap::new();
    for gift in &GIFTS {
        let item = item_at(drops, gift.hash(), gift.item);
        let pocket = gift.pocket(on);
        // A Vanilla+ game's own ammo prize is the game's to give: only a
        // randomizer's Link can win it with nothing to fire it.
        let own_ammo =
            item == gift.item && !rules.randomized && crate::ammo::need(item, lines).is_some();
        let leveled = levels::needs(gift, item, lines) && !own_ammo;
        let item = match pocket && leveled {
            true => pocket::level(rewrites, item, lines)?,
            false => item,
        };
        let mine = taken.entry(gift.flow.get()).or_default();
        if let Some(line) = picked(gift.item).filter(|_| item != gift.item) {
            rewrites.edit(gift.flow, |f| one_of(f, line, gift.item, mine))?;
        }
        let stuck = UNSTUCK.iter().filter(|_| item != gift.item);
        for (_, free) in stuck.filter(|u| u.0 == gift.flow) {
            rewrites.edit(gift.flow, free)?;
        }
        let placement = if pocket {
            GrantAt::Pocket
        } else if later::lost(gift, on, rewrites)? {
            GrantAt::Lost
        } else {
            GrantAt::Scene
        };
        let given = item != gift.item
            || (matches!(gift.how, How::Cut { .. }) && rules.skip_lessons)
            || ((gift.is_reward() || gift.is_pedestal()) && gift.dealt(on))
            || (gift.is_sale() && drops.contains_key(&gift.hash()))
            || placement != GrantAt::Scene;
        let took = match (given, &gift.how) {
            (true, _) => give(
                Cx { flows, rewrites },
                gift,
                item,
                mine,
                placement,
                rules,
                merchants.clone(),
            )
            .with_context(|| format!("{} giving {item}", gift.giver))?,
            (false, How::Calls { call, .. }) => {
                let flow = rewrites.flow(gift.flow)?;
                naming(&flow, call, item, mine)
            }
            _ => Vec::new(),
        };
        mine.extend(&took);
        // Her shop opens early only while her sale is a check.
        if matches!(gift.how, How::Shop) && given && on.has(Setting::EarlyGranny) {
            rewrites.edit(gift.flow, granny::early)?;
        }
        marks.mark(rewrites, gift, &took, on)?;
        // A sale that isn't a check this seed sells the game's own goods,
        // and its pouch question holds ammo without a bag like a full
        // pouch (the carpet merchant's Bombchus).
        let shop = gift.is_sale() && !drops.contains_key(&gift.hash());
        if leveled && !pocket && !shop {
            // The grant moved to the caller when its scene can't play.
            let at = given.then(|| moved_to(gift, item, placement)).flatten();
            if at.is_some() && placement == GrantAt::Scene {
                apart.insert(gift.hash());
            }
            // Talon's wake grants Weird Egg ✅ too, outside what Malon took.
            let only = (at.is_none() && !took.is_empty() && !is_weird_egg(gift)).then_some(took);
            by_level.insert((at.unwrap_or(gift.flow), item, only));
            if let How::Added { also } = gift.how {
                by_level.extend(also.iter().map(|flow| (flow.get(), item, None)));
            }
        }
        let shown = placement == GrantAt::Scene && held_up::holds_up(gift);
        if shown && (item != gift.item || leveled) {
            held_up.push((gift, item, leveled));
        }
        if item == gift.item {
            continue;
        }
        if gift.flow == zora::FLOW {
            zora::deal(rewrites, item)?;
        }
        if is_weird_egg(gift) && !pocket {
            egg::from_talon(flows, rewrites, item)?;
        }
        for (_, flow, call) in FORETOLD.iter().filter(|f| f.0 == gift.flow) {
            rewrites.edit(flow, |f| rename_calls(f, call, gift.item, item))?;
        }
        let taught = TAUGHT
            .iter()
            .filter(|t| t.0 == gift.flow && rules.skip_lessons);
        for (_, lesson) in taught {
            rewrites.edit(lesson, empty)?;
        }
    }
    if !rules.skip_lessons {
        lessons::settle(rewrites, drops, rules.randomized)?;
    }
    lines::retalk(rewrites, drops)?;
    let talks = lines::leveled(drops, &apart, lines);
    if !by_level.is_empty() || !talks.is_empty() {
        let model = levels::model(flows)?;
        for (flow, item, only) in by_level {
            rewrites
                .edit(flow, |f| {
                    levels::by_level(f, &model, item, only.as_deref(), lines)
                })
                .with_context(|| format!("{flow} giving {item} by level"))?;
        }
        for t in talks {
            rewrites
                .edit(t.flow, |f| {
                    levels::talks_by_level(f, &model, t.item, &t.says, t.after, lines)
                })
                .with_context(|| format!("{} naming {} by level", t.flow, t.item))?;
        }
    }
    for (gift, item, leveled) in held_up {
        let by = leveled.then(|| held_up::ByLevel::load(flows)).transpose()?;
        rewrites
            .edit(gift.flow, |f| {
                held_up::show(f, gift.item, item, by.as_ref(), lines)
            })
            .with_context(|| format!("{} holding up {item}", gift.flow))?;
        if gift.flow == farewell::GIVES && leveled {
            farewell::by_level(flows, rewrites, item, lines)?;
        }
    }
    pedestal::swords(rewrites, rules)?;
    if GIFTS
        .iter()
        .any(|g| g.is_pedestal() && item_at(drops, g.hash(), g.item) == g.item)
    {
        pedestal::shown(rewrites, flows)?;
    }
    if on.has(Setting::NpcGifts) {
        rules::paid_late(rewrites)?;
    }
    // The windmill man teaches only while Link holds the Song of Storms, so a
    // seed that put that song at another check leaves his check ungiven. With
    // the songs shuffled he asks his own scene's played flag instead.
    windmill::teach(rewrites, on)?;
    match rules.randomized {
        true => rewrites.edit(FOUNTAIN, ungated),
        false => Ok(()),
    }
}

/// Where a gift's grant is made this seed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum GrantAt {
    /// In its own scene, which plays.
    Scene,
    /// Its scene never plays: the grant moves to its caller.
    Lost,
    /// It has no scene, or one that never plays: the opening gives it.
    Pocket,
}

/// What every gift is written from and into.
struct Cx<'a, 'r> {
    flows: &'a Flows,
    rewrites: &'a mut Rewrites<'r>,
}

/// Rewrite `gift` to give `item`, leaving alone the events of its flow
/// another gift has `taken`. Returns the events of its flow that give it.
fn give(
    cx: Cx,
    gift: &Gift,
    item: &ItemName,
    taken: &BTreeSet<u16>,
    placement: GrantAt,
    rules: Rules,
    merchants: Asking,
) -> Result<Vec<u16>> {
    let Cx { flows, rewrites } = cx;
    let romfs = rewrites.romfs();
    let kept = gift.found();
    let found = || kept.as_deref().context("no Bool");
    let mut back = None;
    let mut took = Vec::new();
    // A scene that never plays has nothing to cut or silence.
    if placement == GrantAt::Scene {
        rewrites.edit(gift.flow, |flow| match gift.how {
            How::InPlace => in_place(flow, item),
            How::Cut { then } if rules.skip_lessons => {
                cut(flow, flows, gift.item, item, then).map(|(b, given)| {
                    back = b;
                    took = vec![given];
                })
            }
            // The scene plays, and its own grant hands the item over: Zelda's
            // with a window of its own, beside her song's grant.
            How::Cut { then: Some(_) } => in_place(flow, item),
            How::Cut { then: None } => {
                rename_untaken(flow, &[POUCH_GRANT], gift.item, item, taken).map(|t| took = t)
            }
            How::Calls { call, .. } => {
                rename_untaken(flow, call, gift.item, item, taken).map(|t| took = t)
            }
            How::Later { call, .. } => silence_calls(flow, call, gift.item),
            How::Added { .. } | How::Opening => Ok(()),
            How::Reward { by } => {
                rewards::reward(flow, flows, by, item, found()?).map(|g| took = vec![g])
            }
            How::Frogs { song } => {
                frogs::thank(flow, flows, song, item, found()?).map(|g| took = vec![g])
            }
            How::Pedestal => {
                pedestal::in_draw(romfs, flow, item).map(|g| took = g.into_iter().collect())
            }
            How::Sale {
                call,
                sold,
                price,
                by,
                ..
            } => {
                sell(flow, call, sold, price, item)?;
                let (gate, _) = sales::around(by);
                gate.map_or(Ok(()), |g| g(flow))?;
                let to = merchants.of(gift.hash(), price);
                sales::reprice(flow, by, item, price, to, kept.as_deref())
            }
            How::Shop => granny::open(
                flow,
                flows,
                item,
                merchants.of(gift.hash(), givers::granny::PRICE),
            )
            .map(|t| took = t),
        })?;
        match gift.how {
            How::Sale { by, .. } => rewrites.edit(SIMPLE_SHOP, sales::around(by).1)?,
            How::Pedestal if item != gift.item => {
                rewrites.edit(pedestal::RAISED, pedestal::untold)?
            }
            _ => {}
        }
    }
    if let Some(to) = moved_to(gift, item, placement) {
        rewrites.edit(to, |f| match (gift.is_pedestal(), placement) {
            (true, GrantAt::Scene) => pedestal::in_wake(romfs, f, flows, item),
            (true, _) => pedestal::in_swap(romfs, f, flows, item),
            (false, GrantAt::Pocket) => grant_before_save(f, flows, item),
            (false, _) => grant_after(f, flows, gift.flow, item),
        })?;
    }
    if let Some((callee, entry)) = back {
        rewrites.edit(&callee, |f| stay(f, &entry))?;
    }
    Ok(took)
}

#[cfg(test)]
/// A flow before and after `f`, rendered, as the game would read it.
pub(super) fn edited(
    romfs: &Romfs,
    name: &str,
    f: impl FnOnce(&mut Flowchart) -> Result<()>,
) -> (String, String) {
    let mut flow = flows::load(romfs, name).unwrap().unwrap();
    let before = flows::render(&flow);
    f(&mut flow).unwrap();
    let after = Flowchart::parse(&flow.to_bytes()).unwrap().unwrap();
    (before, flows::render(&after))
}

#[cfg(test)]
/// The lines of `after` that differ from `before` at the same place.
pub(super) fn changed<'a>(before: &'a str, after: &'a str) -> Vec<(&'a str, &'a str)> {
    before
        .lines()
        .zip(after.lines())
        .filter(|(a, b)| a != b)
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    use crate::grant;
    use crate::known::{ItemName, field, scene};

    /// Sheik's songs whose scene the rule keeps: each calls `AllSage`, which
    /// the event that plays it doesn't bind, so it plays with its own grant.
    pub(super) const UNBOUND: [&FlowName; 3] = [
        scene::MELODY_GET_FOREST,
        scene::MELODY_GET_FIRE,
        scene::MELODY_GET_WATER,
    ];

    /// `before`, with every gift then given its drop at vanilla prices.
    pub(crate) fn given_all<'a>(
        mut before: Rewrites<'a>,
        drops: &HashMap<u64, Dropped>,
        lines: crate::progressive::Lines,
        rules: Rules,
    ) -> Rewrites<'a> {
        let flows = Flows::shared(before.romfs()).unwrap();
        let asking = crate::prices::Asking::vanilla();
        give_all(&flows, &mut before, drops, lines, rules, asking).unwrap();
        before
    }

    /// Each event the entry point runs, rendered, following `next`.
    pub(super) fn chain(flow: &Flowchart) -> Vec<String> {
        let lines: Vec<String> = flows::render(flow).lines().map(str::to_owned).collect();
        let mut out = Vec::new();
        let mut at = flow.entry(ENTRY).unwrap().main;
        while let Some(e) = at {
            let line = lines
                .iter()
                .find(|l| l.starts_with(&format!("#{e} ")))
                .unwrap();
            out.push(line.split_once(' ').unwrap().1.to_owned());
            at = crate::flows::next_of(&flow.events[e as usize].kind).flatten();
        }
        out
    }

    pub(super) fn strip(line: &str) -> &str {
        line.rsplit_once(" -> ").map_or(line, |(l, _)| l)
    }

    #[test]
    pub(super) fn no_placed_actor_shares_a_gift_hash() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let hashes: std::collections::BTreeSet<u64> = GIFTS.iter().map(Gift::hash).collect();
        let checks = crate::checks::scan(&romfs).unwrap();
        assert!(checks.iter().all(|c| !hashes.contains(&c.hash)));
    }

    #[test]
    pub(super) fn no_cutscene_skip_steps_over_a_gift() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let catalogue = crate::cutscenes::Catalogue::load(&romfs).unwrap();
        let every = skip_all();
        let picked = catalogue.picked(&every);
        assert!(!picked.is_empty());
        // Zelda's letter and Impa's lullaby are swapped for their played
        // flags, and their grants move to where the flags are set.
        for gift in &GIFTS {
            let moved = gift.caller().is_some();
            assert!(
                moved || picked.iter().all(|c| c.name != gift.flow),
                "{}",
                gift.flow
            );
        }
    }

    /// Every event `entry` can reach, in the order it runs them: each
    /// event, then what follows it, a fork's branches before its join.
    pub(super) fn reach(flow: &Flowchart, entry: &str) -> Vec<u16> {
        let mut stack = Vec::from_iter(flow.entry(entry).unwrap().main);
        let mut out = Vec::new();
        while let Some(i) = stack.pop() {
            if out.contains(&i) {
                continue;
            }
            out.push(i);
            let after: Vec<u16> = flow.events[i as usize].kind.after().collect();
            stack.extend(after.into_iter().rev());
        }
        out
    }

    /// Each of `flow`'s events, rendered without its number or its next.
    pub(super) fn shown(flow: &Flowchart) -> Vec<String> {
        flows::render(flow)
            .lines()
            .filter(|l| l.starts_with('#'))
            .map(|l| strip(l.split_once(' ').unwrap().1).to_owned())
            .collect()
    }

    /// `reach`, rendered, one line per event without its next.
    pub(super) fn run(flow: &Flowchart, entry: &str) -> Vec<String> {
        let lines = shown(flow);
        reach(flow, entry)
            .into_iter()
            .map(|i| lines[i as usize].clone())
            .collect()
    }

    /// `flow`'s event `e`, rendered without its number or its next.
    pub(super) fn event(flow: &Flowchart, e: u16) -> String {
        let line = flows::render(flow)
            .lines()
            .find(|l| l.starts_with(&format!("#{e} ")))
            .unwrap()
            .to_owned();
        strip(line.split_once(' ').unwrap().1).to_owned()
    }

    pub(super) fn sets(scene: &str) -> String {
        format!(
            r#"{}="{}" Index=-1 Value=true"#,
            field::GAME_DATA_NAME,
            played_flag(scene)
        )
    }

    pub(super) fn is_set(line: &str, scene: &str) -> bool {
        line.starts_with(&format!(
            "{}.{}",
            actor::GAME_DATA_ACTOR,
            entry::EVENT_TRIGGER_SET_GAME_DATA_BOOL
        )) && line.contains(&sets(scene))
    }

    /// The fade-in a moved grant opens with, a copy of the castle flow's own.
    pub(super) const FADE: &str =
        "UISystemActor.EventEventFadeIn(Length=1 IsWaitEnd=true IsNoPlayAnime=false Color=0)";

    /// The grant, then the get window's two lines and the counter.
    pub(super) fn granted(item: &ItemName) -> Vec<String> {
        let talk = |id: &str| {
            format!(
                r#"{}.{}({}=true {}=true {}=0 {}="" {}=false {}=false {}=0 {}=0 {}=0 {}=0 {}=0 {}=0 {}=0 {}=false {}=false {}=false {}=false {}=false {}=true {}=4 {}="{id}" {}=0)"#,
                actor::SYSTEM_TEXT_NPC,
                entry::EVENT_TALK,
                field::IS_WAIT_END,
                field::IS_CLOSE_DIALOG,
                field::END_DIALOG_OPTION,
                field::AS_NAME,
                field::IS_ANIME_DRIVEN,
                field::IS_PLAY_AS_ALL_SLOT,
                field::CHOICE_NUMBER,
                field::CHOICE_LABEL1,
                field::CHOICE_LABEL2,
                field::CHOICE_LABEL3,
                field::CHOICE_LABEL4,
                field::CHOICE_DEFAULT_NO,
                field::CHOICE_CANCEL_NO,
                field::IS_NOT_BECOME_SPEAKER,
                field::CHANGE_MSTXT_FOR_ACTOR,
                field::IS_ANONYMOUS,
                field::NOT_PLAY_LIP_SYNC_ANIM,
                field::IS_NOT_OPEN_IF_SKIPED_MOST_RECENT,
                field::IS_OVERRIDE_STYLE,
                field::OVERRIDE_STYLE,
                field::MESSAGE_ID,
                field::MAINTAIN_PERFORMANCE_STATE
            )
        };
        [granting(item)]
            .into_iter()
            .chain(grant::GET_LINES.iter().map(|l| talk(l)))
            .chain([counted(item)])
            .collect()
    }

    /// The counter's window, opened on `item`.
    fn counted(item: &ItemName) -> String {
        format!(
            r#"{}.{}({}="{item}")"#,
            actor::UI_SYSTEM_ACTOR,
            entry::EVENT_TRIGGER_REQUEST_OPEN_PICK_UP_WINDOW,
            field::ACTOR_NAME
        )
    }

    pub(super) const GRANT_PREFIX: &str = "PouchSystemActor.EventTriggerAddOrRemovePouchContent(";

    pub(super) fn granting(item: &ItemName) -> String {
        format!(
            r#"{}.{}(Num=1 {}=false {}=true Actor="{item}" {}=false)"#,
            actor::POUCH_SYSTEM_ACTOR,
            entry::EVENT_TRIGGER_ADD_OR_REMOVE_POUCH_CONTENT,
            field::IS_EQUIP_D_IRECT,
            field::IS_SET_MESSAGE_TARGET_ACTOR_NAME,
            field::IS_GET_EVENT
        )
    }

    pub(super) fn skip_all() -> crate::settings::Skips {
        crate::settings::Skips::every()
    }

    /// What `skips` and the gifts write, each of `dealt` an item placed at
    /// the gift whose scene is the flow beside it.
    pub(super) fn seed<'a, 'r>(
        romfs: &'r Romfs,
        skips: &crate::settings::Skips,
        dealt: impl IntoIterator<Item = (&'a FlowName, &'a ItemName)>,
    ) -> (Rewrites<'r>, Vec<String>) {
        let all = Flows::shared(romfs).unwrap();
        let (rewrites, flags) = crate::cutscenes::skip(romfs, &all, skips).unwrap();
        let drops: HashMap<u64, Dropped> = dealt
            .into_iter()
            .map(|(flow, item)| {
                let gift = first_of(flow).unwrap();
                let drop = Dropped {
                    item: *item,
                    swap: None,
                };
                (gift.hash(), drop)
            })
            .collect();
        let rewrites = given_all(
            rewrites,
            &drops,
            crate::progressive::Lines::default(),
            crate::gifts::Rules::usual(&Default::default()),
        );
        (rewrites, flags)
    }

    /// Each flow holding several gifts, with them in table order.
    fn shared() -> Vec<Vec<&'static Gift>> {
        let mut by_flow: Vec<Vec<&Gift>> = Vec::new();
        for gift in &GIFTS {
            match by_flow.iter_mut().find(|f| f[0].flow == gift.flow) {
                Some(flow) => flow.push(gift),
                None => by_flow.push(vec![gift]),
            }
        }
        by_flow.retain(|f| f.len() > 1);
        by_flow
    }

    /// Every flow `give_all` writes with each gift dealt its item.
    fn dealt<'a>(romfs: &'a Romfs, deal: &[(&Gift, ItemName)]) -> Rewrites<'a> {
        let drops = (deal.iter())
            .map(|(g, item)| (g.hash(), Dropped::from(item)))
            .collect();
        given_all(
            Rewrites::new(romfs),
            &drops,
            crate::progressive::Lines::default(),
            crate::gifts::Rules::usual(&Default::default()),
        )
    }

    #[test]
    fn gifts_of_one_flow_hold_each_others_items() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        // Made-up items clash with nothing, so they mark where each gift's
        // grant belongs.
        let fake = |i: usize| ItemName::of(&format!("Item_Fake{i:02}"));
        let lines = crate::progressive::Lines::default();
        // Each gift a flow-mate's item, where that's another item. An item
        // that asks the pouch (Bombchus waiting on the bomb bag) gets a chain
        // in front of its grant, which a made-up item never does, so it can't
        // mark where the grant belongs.
        let held: Vec<(usize, &Gift, &ItemName)> = (shared().iter())
            .flat_map(|gifts| {
                let next = gifts.iter().cycle().skip(1).map(|g| g.item);
                (gifts.iter().copied().zip(next).enumerate()).map(|(i, (g, next))| (i, g, next))
            })
            .filter(|&(_, g, next)| next != g.item && !levels::asks(next, lines))
            .collect();
        let marked: Vec<_> = held.iter().map(|&(i, g, _)| (g, fake(i))).collect();
        let traded: Vec<_> = held.iter().map(|&(_, g, next)| (g, *next)).collect();
        let (marked, traded) = (dealt(&romfs, &marked), dealt(&romfs, &traded));
        let mut wrong = Vec::new();
        for mates in held.chunk_by(|a, b| a.1.flow == b.1.flow) {
            let flow = mates[0].1.flow;
            let mut want = flows::render(&written(&marked, flow));
            for &(i, _, next) in mates {
                want = want.replace(fake(i).get(), next);
            }
            if flows::render(&written(&traded, flow)) != want {
                wrong.push(flow.to_string());
            }
        }
        assert!(
            wrong.is_empty(),
            "a gift renamed a flow-mate's grant: {wrong:?}"
        );
    }

    #[test]
    fn the_race_deals_its_first_win_and_leaves_the_repeat_rupee() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let race = first_of(actor::NPC_HYLIA_RUNNING_MAN_ADULT.flow()).unwrap();
        let on = |ids: &[Setting]| ids.iter().map(|i| i.to_string()).collect();
        assert!(race.dealt(&on(&[Setting::RunningRace])));
        assert!(!race.dealt(&on(&[Setting::NpcGifts])));
        let before = flows::render(&flows::load(&romfs, race.flow).unwrap().unwrap());
        let after = dealt(&romfs, &[(race, ItemName::of("Item_Fake00"))]);
        let after = flows::render(&written(&after, race.flow));
        let changed = changed(&before, &after);
        let actor = |item: &ItemName| format!("\"{item}\"");
        assert_eq!(changed.len(), 1, "{changed:?}");
        let (was, now) = changed[0];
        assert!(was.contains(&actor(item::OBJ_RUPEE_PURPLE)), "{was}");
        assert!(now.contains(&actor(&ItemName::of("Item_Fake00"))), "{now}");
        assert!(after.contains(&actor(item::OBJ_RUPEE_RED)));
    }

    pub(super) fn written(rewrites: &Rewrites, flow: &str) -> Flowchart {
        let bytes = &rewrites[&flows::rel(flow)];
        Flowchart::parse(bytes).unwrap().unwrap()
    }

    /// How many times `flow` grants `item` through the reward call.
    pub(super) fn grants(flow: &Flowchart, item: &ItemName) -> usize {
        flows::render(flow).matches(&granting(item)).count()
    }
}
