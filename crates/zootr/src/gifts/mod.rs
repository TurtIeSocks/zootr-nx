//! Checks an NPC hands over in an event flow rather than a chest.

mod call;
mod cucco;
mod cutscene;
pub(crate) mod egg;
mod found;
mod granny;
mod kokiri_shop;
mod later;
mod lessons;
pub(crate) mod levels;
mod lines;
mod lookup;
mod pedestal;
mod pocket;
pub(crate) mod potion;
pub use potion::DONE as BOTTLE_TUTORIAL_DONE;
mod rewards;
mod rewrite;
mod rock_circle;
mod rolling;
mod sales;
mod table;
mod weeding;
mod windmill;
mod zora;

use sales::{
    BEAN_SELLER, BEAN_SELLER_SOLD, CARPET_BOMBCHUS, CARPET_MERCHANT, CARPET_SALE, CARPET_SOLD,
    MEDIGORON, MEDIGORON_SALE, MEDIGORON_SOLD, SIMPLE_SHOP,
};

pub use found::flags;
pub use later::scene_marks;
pub use lines::lines;
pub use lookup::*;
pub use pocket::{pinned, pocket};
pub use table::GIFTS;

pub use call::Call;
use call::*;
use cutscene::{cut, stay};
use later::{grant_after, silence_calls};
use pocket::grant_before_save;
use rewrite::*;
use sales::sell;

use std::collections::{BTreeSet, HashMap};

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{EventKind, Flowchart, Link, Params, Romfs, Value};

use crate::checks::{Drop, ItemCheck};
use crate::cutscenes::{played_flag, transition};
use crate::events::Flows;
use crate::flows::{
    self, ACTOR, FITS_POUCH, GAME_DATA, GRANT, IN_POUCH, IS_BOOL, Rewrites, SET_BOOL, is_local,
    only, param, params_mut, running, string,
};
use crate::grant::POUCH;
use crate::known::{Name, actor, field, flag, flow, item, scene};
use crate::prices::Asking;
use crate::settings::{
    BEANS_SHUFFLED, BEGGAR, CHESTS, DOOR_OPEN, DUNGEON_REWARDS, EARLY_GRANNY, FISHERMANS_HAT,
    HUNDRED_TOKENS, MASTER_SWORD, MERCHANTS, NPC_GIFTS, RUNNING_RACE, SONGS, TRADE_CHAIN,
};
use crate::{cows, dampe, grant, pickups, scrubs, shops, starting};

pub struct Gift {
    pub flow: &'static Name,
    /// Banc folder, for the spoiler.
    pub area: &'static Name,
    pub giver: &'static str,
    pub item: &'static Name,
    pub how: How,
    /// The setting that deals it, or none when it's always a check.
    pub setting: Option<&'static str>,
}

/// An edit to one flow.
type Edit = fn(&mut Flowchart) -> Result<()>;

/// Finds one event of a flow.
type Find = fn(&Flowchart) -> Result<u16>;

pub enum How {
    /// Rename the item in the grant and the "You got" window.
    InPlace,
    /// Replace the cutscene with a grant, then `then` if any, then its
    /// save changes.
    Cut { then: Option<&'static Name> },
    /// Rename the item in each call to `call` that names it, as
    /// `Flowchart::Entry`, or `::Entry` for one in the same flow, with `|`
    /// between calls when one gift goes through several. `found` is the
    /// Bool set once it's given, if the game sets one.
    Calls {
        call: &'static [Call],
        found: Option<&'static Name>,
    },
    /// For a cutscene that can't hold the grant: each call to `call` naming
    /// the item is emptied, and `caller`, the flow that starts the cutscene,
    /// grants the new item with its window right after the transition. A
    /// cutscene skip that swapped the transition for the scene's played flag
    /// gets the grant right after that instead, the vanilla item included,
    /// since the scene no longer plays.
    Later {
        call: &'static [Call],
        caller: &'static Name,
        found: &'static Name,
    },
    /// No grant in the vanilla game: `trade_chain` adds one, of the dealt
    /// item, to the giver's flow and to each flow in `also`, where the same
    /// giver stands in another place.
    Added { also: &'static [&'static Name] },
    /// The Master Sword pedestal (`pedestal`): the first pull's grant, or
    /// the swap's or the opening's once the door is open.
    Pedestal,
    /// A sale of one item. The call to `call` at `price` that sells `sold`
    /// sells the dealt item instead, and `gate` and `shop` edit the giver's
    /// flow and the shop flow around it, whichever the sale needs.
    Sale {
        call: &'static [Call],
        sold: &'static Name,
        price: i32,
        found: Option<&'static Name>,
        gate: Option<Edit>,
        shop: Edit,
    },
    /// No grant in the vanilla game: the seed adds one of the dealt item,
    /// once, before the event `at` finds (`rewards`). Given whenever dealt,
    /// its vanilla item too.
    Reward { at: Find },
    /// Granny's shop (`granny`): open from the start, her first sale the
    /// dealt item at Merchant Price with no bottle needed. Like every sale,
    /// edited whenever dealt, her own item too, since her shop is shut
    /// until then.
    Shop,
}

/// Scenes with a grant that a cutscene skip can cut, and the flow that starts
/// each: the skip swaps the transition for the scene's played flag, and the
/// grant is made right after it. Saria's gift is cut by the Saria skip,
/// Impa's lullaby by `cutscenes::IMPA`, the Great Deku Tree's death by
/// `cutscenes::DEKU_DEATH`, the rest by the rule in `cut`, which keeps
/// Sheik's Bolero, Minuet and Serenade: the sweep still starts those through
/// their callers.
const SKIPPED_IN: [(&Name, &Name); 19] = [
    (scene::MELODY_GET_ZELDA, flow::DOOR_OF_TIME),
    (scene::KOKIRI_0155, flow::GOTO_HYRULE_CASTLE),
    (scene::KOKIRI_0130, ESCAPE),
    (scene::GORON_0030, flow::GET_STONE_OF_FIRE),
    (scene::DEATH_MT_TRAIL_0025, ESCAPE),
    (scene::ZORA_FOUNTAIN_0030, ESCAPE),
    (scene::AWAKE_FOREST_GET, ESCAPE),
    (scene::AWAKE_FIRE_GET, ESCAPE),
    (scene::AWAKE_WATER_GET, ESCAPE),
    (scene::AWAKE_SHADOW_GET, ESCAPE),
    (scene::AWAKE_SPIRIT_GET, ESCAPE),
    (scene::SAGE_ROOM_0005, flow::DOOR_OF_TIME),
    (scene::MELODY_GET_FOREST, flow::SAGE_OF_FOREST),
    (scene::MELODY_GET_FIRE, flow::SAGE_OF_FIRE),
    (scene::MELODY_GET_WATER, flow::SAGE_OF_WATER),
    (scene::MELODY_GET_SHADOW, scene::SY_BANC_CHANGE_ARRIVE),
    (scene::MELODY_GET_SHINE, flow::ALL_SAGE),
    (scene::MELODY_GET_STORM, actor::NPC_HYLIA_009_ADULT),
    (scene::TIME_TEMPLE_0130, flow::ALL_SAGE),
];

/// The weeding Kokiri's flow (`weeding`).
pub(crate) const WEEDING: &Name = actor::NPC_KOKIRI_005_CHILD;

/// The flow every dungeon's boss warp leaves through.
const ESCAPE: &Name = scene::SY_BANC_CHANGE_ESCAPE_DUNGEON;

const HEART: &Name = actor::OBJ_HEART_PIECE;

/// Biggoron, who hands over the sword three days after the claim check.
const BIGGORON: &Name = actor::NPC_GORON_BIGGORON_ADULT;

/// The query for how long since a wait began. Case 0 is "long enough".
const ELAPSED: &Name = flow::EVENT_QUERY_CHECK_ELAPSED_TIME;

/// The flow every Great Fairy fountain's ocarina melody runs through.
const FOUNTAIN: &Name = flow::TRI_FORCE_POINT;

const FOUNTAIN_ENTRY: &Name = flow::SUB_PLAY_OCARINA_SEQUENCE_FAIRY_FOUNTAIN;

/// The Bool the game checks before any fountain but Din's opens.
const DIN_FIRE: &Name = flag::IS_GET_ITEM_DIN_FIRE;

/// Stands for the played flag of the gift's own scene, `HavePlayedEvent.`
/// then its flow, which the game's name tables don't list.
const SCENE_PLAYED: &Name = flag::HAVE_PLAYED_EVENT;

/// Rauru's scene, which the open Door of Time skips.
const RAURU: &Name = scene::SAGE_ROOM_0005;

/// The "You got" window.
const WINDOW: &Name = flow::DISPLAY_GET_BY_ACTOR_NAME;

/// An NPC's reward: the grant and its window.
const REWARD: &Name = flow::GET_POUCH_CONTENT_BY_ACTOR_NAME;

/// The param a pouch call names its item by.
const NAME: &Name = flag::ACTOR_NAME;

/// What a Bool about an item's name starts with.
const IS_GET: &str = "IsGet.";

/// The song lesson, which needs an ocarina.
const LESSON: &Name = scene::SY_OCARINA;

const ENTRY: &Name = flag::ENTRY_POINT0;

impl Gift {
    /// A stable id that reads like a Banc hash, for plando and history.
    pub fn hash(&self) -> u64 {
        match self.how {
            How::Calls { call, .. } | How::Later { call, .. } | How::Sale { call, .. } => {
                crate::known::hash(&format!("{}{}{}", self.flow, said(call), self.item))
            }
            _ => crate::known::hash(self.flow),
        }
    }

    /// Whether a new game with `on` deals it: its setting is on, and it's
    /// not the 100-token reward with that one turned off.
    pub fn dealt(&self, on: &BTreeSet<String>) -> bool {
        self.setting.is_none_or(|s| on.contains(s))
            && !(self.is_hundred_tokens() && !on.contains(HUNDRED_TOKENS))
    }

    /// Whether it's the House of Skulltula's reward for all 100 tokens.
    fn is_hundred_tokens(&self) -> bool {
        self.flow == flow::GATHERING_TOKEN_GOLD && self.item == actor::OBJ_RUPEE_GOLD
    }

    /// The flow that starts its scene, when the grant can move there: a
    /// `Later` gift's caller, or the one a skip swaps a song's scene in.
    pub fn caller(&self) -> Option<&'static str> {
        match self.how {
            How::Later { caller, .. } => Some(caller.get()),
            How::Pedestal => Some(pedestal::caller()),
            _ => SKIPPED_IN
                .iter()
                .find(|s| s.0 == self.flow)
                .map(|s| s.1.get()),
        }
    }

    /// Whether its own grant can't run: the pedestal's with the door open,
    /// or a scene a cutscene skip cut.
    fn lost(&self, on: &BTreeSet<String>, rewrites: &Rewrites) -> Result<bool> {
        match self.how {
            How::Pedestal => Ok(on.contains(DOOR_OPEN)),
            _ => self.skipped(rewrites),
        }
    }

    /// Whether a cutscene skip already swapped its scene's transition in
    /// `rewrites`, so the scene never plays and its own grant is lost.
    fn skipped(&self, rewrites: &Rewrites) -> Result<bool> {
        let Some(caller) = self.caller() else {
            return Ok(false);
        };
        let Some(data) = rewrites.get(&flows::rel(caller)) else {
            return Ok(false);
        };
        let flow = flows::parse(caller, data)?;
        Ok(scene_marks(&flow, self.flow).0.is_empty())
    }

    /// The items its scene grants: the gift's own, and the one a cut
    /// `then` hands over after it.
    pub(crate) fn items(&self) -> Vec<&'static str> {
        let then = match self.how {
            How::Cut { then } => then,
            _ => None,
        };
        std::iter::once(self.item)
            .chain(then)
            .map(|n| n.get())
            .collect()
    }

    /// What its sale asks in the vanilla game, if it's a sale: what
    /// Vanilla merchant prices ask.
    pub fn vanilla_price(&self) -> Option<i32> {
        match self.how {
            How::Sale { price, .. } => Some(price),
            How::Shop => Some(granny::PRICE),
            _ => None,
        }
    }

    /// Whether it's a sale, which keeps selling what it sold.
    pub fn is_sale(&self) -> bool {
        self.vanilla_price().is_some()
    }
}

/// What the merchant check `hash` asks in the vanilla game, if it's one.
pub fn sale_price(hash: u64) -> Option<i32> {
    GIFTS.iter().find(|g| g.hash() == hash)?.vanilla_price()
}

/// Windows in another flow that show a gift's item before it's given, as
/// the gift's flow, then the window's flow and call. Ruto shows the Zora
/// Sapphire in Jabu-Jabu, and the fountain scene grants it.
const FORETOLD: [(&Name, &Name, &[Call]); 1] = [(
    scene::ZORA_FOUNTAIN_0030,
    scene::INSIDE_JABU_JABU_0030,
    &[call(
        flow::GET_POUCH_CONTENT,
        flow::DISPLAY_RUTO_GET_BY_ACTOR_NAME,
    )],
)];

/// Lessons in another flow that teach a gift's song again, as the gift's
/// flow, then the lesson's. The lesson flow is emptied when the item changes.
const TAUGHT: [(&Name, &Name); 1] = [(scene::MELODY_GET_SUN_03, scene::MELODY_GET_SUN)];

/// Flows a dealt gift would leave stuck, each with the edit that frees it.
/// The potion shop's bottle tutorial ends with its gift, so Link never
/// chases the bug with no bottle and its keeper never goes back to talking
/// about it (#911).
const UNSTUCK: [(&Name, Edit); 3] = [
    (egg::FLOW, egg::unhatched),
    (
        actor::NPC_HYLIA_048_BOTTLE_SHOP,
        sales::rewards_into_a_full_wallet,
    ),
    (potion::FLOW, potion::ends_with_the_gift),
];

/// What a new game's settings ask of the gifts, beside the items dealt.
#[derive(Clone, Copy)]
pub struct Rules<'a> {
    /// The toggles that are on.
    pub on: &'a BTreeSet<String>,
    /// A randomizer, not a Vanilla+ game ([`crate::settings::randomized`]).
    pub randomized: bool,
    /// Learning Songs is skipped: each song's scene is cut to its grant.
    pub skip_lessons: bool,
}

impl<'a> Rules<'a> {
    pub fn of(new_game: &'a crate::settings::NewGame) -> Self {
        Self {
            on: &new_game.on,
            randomized: new_game.randomized,
            skip_lessons: new_game.skips.songs(),
        }
    }

    /// A randomizer's with Learning Songs skipped, as most seeds are.
    #[cfg(test)]
    pub(crate) fn usual(on: &'a BTreeSet<String>) -> Self {
        Self {
            on,
            randomized: true,
            skip_lessons: true,
        }
    }
}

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
    romfs: &Romfs,
    flows: &Flows,
    rewrites: &mut Rewrites,
    drops: &HashMap<u64, Drop>,
    lines: crate::progressive::Lines,
    rules: Rules,
    merchants: Asking,
) -> Result<()> {
    let on = rules.on;
    if on.contains(NPC_GIFTS) {
        kokiri_shop::once(romfs, rewrites)?;
    }
    let mut marks = found::Marks::default();
    // Chained once every gift is renamed: a chain names other levels, maybe
    // another gift's own item in the same flow.
    let mut by_level = BTreeSet::new();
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
            true => pocket::level(romfs, rewrites, item, lines)?,
            false => item,
        };
        let mine = taken.entry(gift.flow.get()).or_default();
        if let Some(line) = picked(gift.item).filter(|_| item != gift.item) {
            flows::edit(romfs, rewrites, gift.flow, |f| {
                one_of(f, line, gift.item, mine)
            })?;
        }
        let stuck = UNSTUCK.iter().filter(|_| item != gift.item);
        for (_, free) in stuck.filter(|u| u.0 == gift.flow) {
            flows::edit(romfs, rewrites, gift.flow, free)?;
        }
        let placement = if pocket {
            Placement::Pocket
        } else if gift.lost(on, rewrites)? {
            Placement::Lost
        } else {
            Placement::Scene
        };
        let given = item != gift.item
            || (matches!(gift.how, How::Cut { .. }) && rules.skip_lessons)
            || (matches!(gift.how, How::Reward { .. }) && gift.dealt(on))
            || (gift.is_sale() && drops.contains_key(&gift.hash()))
            || placement != Placement::Scene;
        let took = match (given, &gift.how) {
            (true, _) => give(
                romfs,
                flows,
                rewrites,
                gift,
                item,
                mine,
                placement,
                rules,
                merchants.clone(),
            )
            .with_context(|| format!("{} giving {item}", gift.giver))?,
            (false, How::Calls { call, .. }) => {
                let flow = flows::current(romfs, rewrites, gift.flow)?;
                naming(&flow, call, item, mine)
            }
            _ => Vec::new(),
        };
        mine.extend(&took);
        // Her shop opens early only while her sale is a check.
        if matches!(gift.how, How::Shop) && given && on.contains(EARLY_GRANNY) {
            flows::edit(romfs, rewrites, gift.flow, granny::early)?;
        }
        marks.mark(romfs, rewrites, gift, &took, on)?;
        // A sale that isn't a check this seed sells the game's own goods,
        // and its pouch question holds ammo without a bag like a full
        // pouch (the carpet merchant's Bombchus).
        let shop = gift.is_sale() && !drops.contains_key(&gift.hash());
        if leveled && !pocket && !shop {
            // The grant moved to the caller when its scene can't play.
            let at = given.then(|| gift.moved_to(placement)).flatten();
            // Talon's wake grants Weird Egg ✅ too, outside what Malon took.
            let only = (at.is_none() && !took.is_empty() && !egg::is(gift)).then_some(took);
            by_level.insert((at.unwrap_or(gift.flow), item, only));
            if let How::Added { also } = gift.how {
                by_level.extend(also.iter().map(|flow| (flow.get(), item, None)));
            }
        }
        if item == gift.item {
            continue;
        }
        if gift.flow == zora::FLOW {
            zora::deal(romfs, rewrites, item)?;
        }
        if egg::is(gift) && !pocket {
            egg::from_talon(romfs, flows, rewrites, item)?;
        }
        for (_, flow, call) in FORETOLD.iter().filter(|f| f.0 == gift.flow) {
            flows::edit(romfs, rewrites, flow, |f| {
                rename_calls(f, call, gift.item, item)
            })?;
        }
        let taught = TAUGHT
            .iter()
            .filter(|t| t.0 == gift.flow && rules.skip_lessons);
        for (_, lesson) in taught {
            flows::edit(romfs, rewrites, lesson, empty)?;
        }
    }
    if !rules.skip_lessons {
        lessons::settle(romfs, rewrites, drops, rules.randomized)?;
    }
    lines::retalk(romfs, rewrites, drops)?;
    let talks = lines::leveled(drops, lines);
    if !by_level.is_empty() || !talks.is_empty() {
        let model = levels::model(flows)?;
        for (flow, item, only) in by_level {
            flows::edit(romfs, rewrites, flow, |f| {
                levels::by_level(f, &model, item, only.as_deref(), lines)
            })
            .with_context(|| format!("{flow} giving {item} by level"))?;
        }
        for t in talks {
            flows::edit(romfs, rewrites, t.flow, |f| {
                levels::talks_by_level(f, &model, t.item, &t.says, t.after, lines)
            })
            .with_context(|| format!("{} naming {} by level", t.flow, t.item))?;
        }
    }
    pedestal::swords(romfs, rewrites, on)?;
    if on.contains(NPC_GIFTS) {
        paid_late(romfs, rewrites)?;
    }
    // The windmill man teaches only while Link holds the Song of Storms, so a
    // seed that put that song at another check leaves his check ungiven. With
    // the songs shuffled he asks his own scene's played flag instead.
    windmill::teach(romfs, rewrites, on)?;
    match rules.randomized {
        true => flows::edit(romfs, rewrites, FOUNTAIN, ungated),
        false => Ok(()),
    }
}

/// The weeding and rock circle Kokiri pay until they're paid, however far
/// the story is.
fn paid_late(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    let paid = |flow: &Name| {
        (GIFTS.iter().find(|g| g.flow == flow))
            .and_then(Gift::found)
            .with_context(|| format!("{flow} pays no Bool"))
    };
    let weeding = paid(WEEDING)?;
    flows::edit(romfs, rewrites, WEEDING, |f| {
        weeding::offered_until_paid(f, &weeding)
    })?;
    let circle = paid(rock_circle::FLOW)?;
    flows::edit(romfs, rewrites, rock_circle::FLOW, |f| {
        rock_circle::paid_once_cleared(f, &circle)
    })
}

/// Biggoron hands his sword over without the three days' wait.
pub(crate) fn biggoron_ready(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    flows::edit(romfs, rewrites, BIGGORON, waited)
}

/// Where a gift's grant is made this seed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Placement {
    /// In its own scene, which plays.
    Scene,
    /// Its scene never plays: the grant moves to its caller.
    Lost,
    /// Its scene never plays: the opening gives it, as Link's Pocket.
    Pocket,
}

/// Rewrite `gift` to give `item`, leaving alone the events of its flow
/// another gift has `taken`. Returns the events of its flow that give it.
#[allow(clippy::too_many_arguments)]
fn give(
    romfs: &Romfs,
    flows: &Flows,
    rewrites: &mut Rewrites,
    gift: &Gift,
    item: &str,
    taken: &BTreeSet<u16>,
    placement: Placement,
    rules: Rules,
    merchants: Asking,
) -> Result<Vec<u16>> {
    let kept = gift.found();
    let mut back = None;
    let mut took = Vec::new();
    // A scene that never plays has nothing to cut or silence.
    if placement == Placement::Scene {
        flows::edit(romfs, rewrites, gift.flow, |flow| match gift.how {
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
            How::Added { .. } => Ok(()),
            How::Reward { at } => {
                rewards::reward(flow, flows, at, item, kept.as_deref().context("no Bool")?)
            }
            How::Pedestal => pedestal::in_draw(romfs, flow, flows, item).map(|g| took = vec![g]),
            How::Sale {
                call,
                sold,
                price,
                gate,
                ..
            } => {
                sell(flow, call, sold, price, item)?;
                gate.map_or(Ok(()), |g| g(flow))?;
                let to = merchants.of(gift.hash(), price);
                sales::reprice(flow, item, price, to, kept.as_deref())
            }
            How::Shop => granny::open(flow, flows, item, merchants.of(gift.hash(), granny::PRICE))
                .map(|t| took = t),
        })?;
        if let How::Sale { shop, .. } = gift.how {
            flows::edit(romfs, rewrites, SIMPLE_SHOP, shop)?;
        }
    }
    if let Some(to) = gift.moved_to(placement) {
        flows::edit(romfs, rewrites, to, |f| {
            match (gift.is_pedestal(), placement == Placement::Pocket) {
                (true, _) => pedestal::in_swap(romfs, f, flows, item),
                (false, true) => grant_before_save(f, flows, item),
                (false, false) => grant_after(f, flows, gift.flow, item),
            }
        })?;
    }
    if let Some((callee, entry)) = back {
        flows::edit(romfs, rewrites, &callee, |f| stay(f, &entry))?;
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
mod tests {
    use super::*;

    use crate::known::{field, flow, scene};

    /// Sheik's songs whose scene the rule keeps: each calls `AllSage`, which
    /// the event that plays it doesn't bind, so it plays with its own grant.
    pub(super) const UNBOUND: [&Name; 3] = [
        scene::MELODY_GET_FOREST,
        scene::MELODY_GET_FIRE,
        scene::MELODY_GET_WATER,
    ];

    /// Each event the entry point runs, rendered, following `next`.
    pub(super) fn chain(flow: &Flowchart) -> Vec<String> {
        let lines: Vec<String> = flows::render(flow).lines().map(str::to_owned).collect();
        let entry = flow.entry_points.iter().find(|e| e.name == ENTRY).unwrap();
        let mut out = Vec::new();
        let mut at = entry.main;
        while let Some(e) = at {
            let line = lines
                .iter()
                .find(|l| l.starts_with(&format!("#{e} ")))
                .unwrap();
            out.push(line.split_once(' ').unwrap().1.to_owned());
            at = match &flow.events[e as usize].kind {
                EventKind::Action { next, .. } | EventKind::SubFlow { next, .. } => *next,
                _ => None,
            };
        }
        out
    }

    pub(super) fn strip(line: &str) -> &str {
        line.rsplit_once(" -> ").map_or(line, |(l, _)| l)
    }

    #[test]
    fn a_gift_may_take_what_a_gift_of_its_own_flow_gives() {
        needs_names!();
        let at = GIFTS
            .iter()
            .position(|g| g.flow == flow::MINIGAME_HORSEBACK_ARCHERY && g.item == HEART);
        let heart = &checks()[at.unwrap()];
        assert!(crate::narrowing::allowed(heart, item::QUIVER_MEDIUM, true));
        assert!(crate::narrowing::allowed(heart, item::QUIVER_MEDIUM, false));
    }

    #[test]
    fn the_hundred_token_reward_needs_its_own_setting_too() {
        let house: Vec<&Gift> = GIFTS
            .iter()
            .filter(|g| g.flow == flow::GATHERING_TOKEN_GOLD)
            .collect();
        assert_eq!(house.iter().filter(|g| g.is_hundred_tokens()).count(), 1);
        let dealt = |ids: &[&str]| {
            let on = ids.iter().map(|&i| i.to_owned()).collect();
            house.iter().filter(|g| g.dealt(&on)).count()
        };
        assert_eq!(dealt(&[NPC_GIFTS, HUNDRED_TOKENS]), house.len());
        assert_eq!(dealt(&[NPC_GIFTS]), house.len() - 1);
        assert_eq!(dealt(&[HUNDRED_TOKENS]), 0);
        let defaults = crate::settings::toggles_on(&Default::default());
        assert!(!defaults.contains(HUNDRED_TOKENS));
    }

    #[test]
    pub(super) fn no_placed_actor_shares_a_gift_hash() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let hashes: std::collections::BTreeSet<u64> = GIFTS.iter().map(Gift::hash).collect();
        assert_eq!(hashes.len(), GIFTS.len());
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
        let entry = flow.entry_points.iter().find(|e| e.name == entry);
        let mut stack: Vec<u16> = entry.unwrap().main.into_iter().collect();
        let mut out = Vec::new();
        while let Some(i) = stack.pop() {
            if out.contains(&i) {
                continue;
            }
            out.push(i);
            let after: Vec<u16> = match &flow.events[i as usize].kind {
                EventKind::Action { next, .. }
                | EventKind::SubFlow { next, .. }
                | EventKind::Join { next } => next.iter().copied().collect(),
                EventKind::Switch { cases, .. } | EventKind::SubFlowSwitch { cases, .. } => {
                    cases.iter().map(|c| c.1).collect()
                }
                EventKind::Fork { join, branches } => {
                    branches.iter().chain([join]).copied().collect()
                }
                EventKind::Return { .. } => vec![],
            };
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
            field::GAME_DATA_ACTOR,
            flow::EVENT_TRIGGER_SET_GAME_DATA_BOOL
        )) && line.contains(&sets(scene))
    }

    /// The fade-in a moved grant opens with, a copy of the castle flow's own.
    pub(super) const FADE: &str =
        "UISystemActor.EventEventFadeIn(Length=1 IsWaitEnd=true IsNoPlayAnime=false Color=0)";

    /// The grant, then the get window's two lines.
    pub(super) fn granted(item: &str) -> Vec<String> {
        let talk = |id: &str| {
            format!(
                r#"{}.{}({}=true {}=true {}=0 {}="" {}=false {}=false {}=0 {}=0 {}=0 {}=0 {}=0 {}=0 {}=0 {}=false {}=false {}=false {}=false {}=false {}=true {}=4 {}="{id}" {}=0)"#,
                field::SYSTEM_TEXT_NPC,
                flow::EVENT_TALK,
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
            .collect()
    }

    pub(super) const GRANT_PREFIX: &str = "PouchSystemActor.EventTriggerAddOrRemovePouchContent(";

    pub(super) fn granting(item: &str) -> String {
        format!(
            r#"{}.{}(Num=1 {}=false {}=true Actor="{item}" {}=false)"#,
            field::POUCH_SYSTEM_ACTOR,
            flow::EVENT_TRIGGER_ADD_OR_REMOVE_POUCH_CONTENT,
            field::IS_EQUIP_D_IRECT,
            field::IS_SET_MESSAGE_TARGET_ACTOR_NAME,
            field::IS_GET_EVENT
        )
    }

    pub(super) fn skip_all() -> crate::cutscenes::Skips {
        crate::cutscenes::Skips {
            intro: true,
            saria: true,
            owl: true,
            great_deku: true,
            arrivals: true,
            areas: crate::cutscenes::AREAS.iter().map(|a| a.0).collect(),
        }
    }

    /// What `skips` and the gifts write, with `dealt` for `item` placed at
    /// the gift whose scene is `flow`.
    pub(super) fn seed(
        romfs: &Romfs,
        skips: &crate::cutscenes::Skips,
        dealt: Option<(&Name, &Name)>,
    ) -> (Rewrites, Vec<String>) {
        let all = Flows::shared(romfs).unwrap();
        let (mut rewrites, flags) = crate::cutscenes::skip(romfs, &all, skips).unwrap();
        let drops: HashMap<u64, Drop> = dealt
            .into_iter()
            .map(|(flow, item)| {
                let gift = GIFTS.iter().find(|g| g.flow == flow).unwrap();
                let drop = Drop {
                    item: item.to_string(),
                    swap: None,
                };
                (gift.hash(), drop)
            })
            .collect();
        give_all(
            romfs,
            &all,
            &mut rewrites,
            &drops,
            crate::progressive::Lines::default(),
            crate::gifts::Rules::usual(&Default::default()),
            crate::prices::Asking::vanilla(),
        )
        .unwrap();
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

    /// `flow` as `give_all` writes it with each gift dealt its item.
    fn dealt_flow(romfs: &Romfs, all: &Flows, deal: &[(&Gift, String)]) -> String {
        let drops = (deal.iter())
            .map(|(g, item)| (g.hash(), Drop::from(item.clone())))
            .collect();
        let mut rewrites = Rewrites::default();
        give_all(
            romfs,
            all,
            &mut rewrites,
            &drops,
            crate::progressive::Lines::default(),
            crate::gifts::Rules::usual(&Default::default()),
            crate::prices::Asking::vanilla(),
        )
        .unwrap();
        flows::render(&written(&rewrites, deal[0].0.flow))
    }

    #[test]
    fn gifts_of_one_flow_hold_each_others_items() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = Flows::shared(&romfs).unwrap();
        let mut wrong = Vec::new();
        for gifts in shared() {
            // Each gift a flow-mate's item, where that's another item. An
            // item that asks the pouch (Bombchus waiting on the bomb bag)
            // gets a chain in front of its grant, which a made-up item
            // never does, so it can't mark where the grant belongs.
            let next = |i: usize| gifts[(i + 1) % gifts.len()].item.to_string();
            let lines = crate::progressive::Lines::default();
            let held: Vec<(usize, &Gift)> = (gifts.iter().copied().enumerate())
                .filter(|&(i, g)| next(i) != **g.item && !levels::asks(&next(i), lines))
                .collect();
            if held.is_empty() {
                continue;
            }
            // Made-up items clash with nothing, so they mark where each
            // gift's grant belongs.
            let fake = |i: usize| format!("Item_Fake{i:02}");
            let marked: Vec<_> = held.iter().map(|&(i, g)| (g, fake(i))).collect();
            let traded: Vec<_> = held.iter().map(|&(i, g)| (g, next(i))).collect();
            let mut want = dealt_flow(&romfs, &all, &marked);
            for &(i, _) in &held {
                want = want.replace(&fake(i), &next(i));
            }
            if dealt_flow(&romfs, &all, &traded) != want {
                wrong.push(gifts[0].flow.to_string());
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
        let race = (GIFTS.iter())
            .find(|g| g.flow == actor::NPC_HYLIA_RUNNING_MAN_ADULT)
            .unwrap();
        let on = |ids: &[&str]| ids.iter().map(|&i| i.to_owned()).collect();
        assert!(race.dealt(&on(&[RUNNING_RACE])));
        assert!(!race.dealt(&on(&[NPC_GIFTS])));
        let all = Flows::shared(&romfs).unwrap();
        let before = flows::render(&flows::load(&romfs, race.flow).unwrap().unwrap());
        let after = dealt_flow(&romfs, &all, &[(race, "Item_Fake00".into())]);
        let changed = changed(&before, &after);
        let actor = |item: &str| format!("\"{item}\"");
        assert_eq!(changed.len(), 1, "{changed:?}");
        let (was, now) = changed[0];
        assert!(was.contains(&actor(actor::OBJ_RUPEE_PURPLE)), "{was}");
        assert!(now.contains(&actor("Item_Fake00")), "{now}");
        assert!(after.contains(&actor(actor::OBJ_RUPEE_RED)));
    }

    // The gifts' half of the Vanilla+ rule: a change to a gift comes from a
    // setting, a moved item or a randomizer, never from being a seed.
    #[test]
    fn with_nothing_on_and_nothing_moved_every_gift_is_the_games_own() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = Flows::shared(&romfs).unwrap();
        let game = crate::settings::NewGame::default();
        let mut rewrites = Rewrites::default();
        give_all(
            &romfs,
            &all,
            &mut rewrites,
            &HashMap::new(),
            Default::default(),
            Rules::of(&game),
            crate::prices::Asking::vanilla(),
        )
        .unwrap();
        // Bonooru's grant sets a Bool for the tracker, which Link never sees.
        assert_eq!(
            rewrites.keys().collect::<Vec<_>>(),
            [&flows::rel(actor::NPC_BONOORU)]
        );
    }

    pub(super) fn written(rewrites: &Rewrites, flow: &str) -> Flowchart {
        let bytes = &rewrites[&flows::rel(flow)];
        Flowchart::parse(bytes).unwrap().unwrap()
    }

    /// How many times `flow` grants `item` through the reward call.
    pub(super) fn grants(flow: &Flowchart, item: &str) -> usize {
        flows::render(flow).matches(&granting(item)).count()
    }
}
