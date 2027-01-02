//! How the sweep triggers each spot of a seed: the plan, with no game I/O.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use anyhow::{Context, Result};
use ounce_romfs::Romfs;

use super::wield::{self, Wield};
use landing::{around, away_from, clear_landing, gaps, neighbours, off_line};
use room::drain;
use zootr_derive::nav::kinds::{self, Act};
use zootr_edits::cows::{self, Cow};
use zootr_edits::cutscenes::Catalogue;
use zootr_edits::gifts::{self, GIFTS};
use zootr_edits::{fairies, fish, pickups, scrubs, shops};
use zootr_game::checks::CHEST;
use zootr_game::events::Flows;
use zootr_game::gamedata::GameData;
use zootr_game::known::{ActorName, AreaName, FlagName, ItemName, MapName, item};
use zootr_game::placed::{self, Placement, Pose};
use zootr_game::rsdb;
use zootr_game::warp::{self, Side};
use zootr_ids::steps;
use zootr_logic::holders::{signs, silver};
use zootr_seed::generate::Spot;

mod events;
mod fairy;
mod gated;
mod landing;
mod quest;
mod room;
mod shop;
pub(super) mod stand;
pub(super) mod swapped;

/// What `slot` holds, `load`ed into it the first time it's asked for.
fn lazy<T>(slot: &mut Option<T>, load: impl FnOnce() -> Result<T>) -> Result<&T> {
    let held: &T = match slot {
        Some(held) => held,
        None => slot.insert(load()?),
    };
    Ok(held)
}

/// A map's name, its poses, the pose of the placement looked for, and the
/// map's age.
type PlacedIn<'a> = (&'a MapName, &'a HashMap<u64, Pose>, &'a Pose, Option<bool>);

/// Where in `maps` the placement `hash` is: in a map of age `first`, else
/// of the other age, else of none.
fn placed_in(maps: &Maps, hash: u64, first: bool) -> Option<PlacedIn<'_>> {
    [Some(first), Some(!first), None]
        .into_iter()
        .find_map(|era| {
            let mut of_era = maps.iter().filter(|(map, _)| placed::era(map) == era);
            of_era.find_map(|(map, poses)| Some((map, poses, poses.get(&hash)?, era)))
        })
}

/// What `by` holds for `map` of `area`.
fn in_map<'a, T>(
    by: &'a HashMap<AreaName, Maps<Vec<T>>>,
    area: &AreaName,
    map: &MapName,
) -> &'a [T] {
    (by.get(area).and_then(|m| m.get(map))).map_or(&[], Vec::as_slice)
}

/// `(challenge, step)` quest steps, written as their save copies before
/// the teleport (`sweep::spot::presets`).
pub type Steps = Vec<(String, String)>;

/// GameData values held through the teleport's load, so the holder is there and
/// answers: the flag that raises a chest risen on a condition, like enemies
/// beaten, or the one that makes a Business Scrub a seller. `NAME` sets a
/// Bool true, `NAME=VALUE` sets any value (see [`preset`]).
///
/// [`preset`]: crate::dev::hold::preset
pub type Ready = Vec<String>;

/// How a holder Link can't just use is brought down: an enemy beaten, a
/// beehive shot off its roof, a boulder blown up, a butterfly lured.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Blow {
    /// By its Life at 0, which runs its own death.
    Life,
    /// By Link's sword, its Life brought down to one hit first: a sword's
    /// death can run what a Life at 0 doesn't.
    Sword,
    /// By a shot: it hangs out of a sword's reach and has no Life.
    Shot,
    /// By one of Link's bombs: a boulder.
    Bomb,
    /// By the Megaton Hammer: a red boulder, which stood through a bomb
    /// going off beside it (other machine, 2026-12-30).
    Hammer,
    /// By the gauntlets, which lift a heavy rock.
    Lift,
    /// By a Deku Stick held still near it, which it turns on: a butterfly.
    Stick,
}

impl Blow {
    /// The one that brings `holder` down, for a holder that needs one.
    fn on(holder: &str) -> Option<Self> {
        match () {
            _ if pickups::HIVES.places(holder) => Some(Blow::Shot),
            _ if pickups::BUTTERFLIES.places(holder) => Some(Blow::Stick),
            _ if pickups::BOULDERS.places(holder) => Some(Blow::Bomb),
            _ if pickups::RED_BOULDERS.places(holder) => Some(Blow::Hammer),
            _ if pickups::SILVER_ROCKS.places(holder) => Some(Blow::Lift),
            _ if pickups::GOLD_ROCKS.places(holder) => Some(Blow::Lift),
            _ => pickups::beaten(holder).then_some(Blow::Life),
        }
    }

    /// Whether what it brings down is a rock as big as Link.
    fn heavy(self) -> bool {
        matches!(self, Blow::Bomb | Blow::Hammer | Blow::Lift)
    }

    /// Whether only a child or only an adult can deal it.
    fn child(self) -> Option<bool> {
        (self == Blow::Hammer).then_some(false)
    }
}

/// How a spot is made to give its item.
#[derive(Clone, Debug, PartialEq)]
pub enum Trigger {
    /// Warp near the holder, then use it as `zootr dev use` does.
    Open {
        map: MapName,
        at: [f32; 3],
        /// Where the holder stands, to find its placement by.
        face: [f32; 3],
        ready: Ready,
        /// Quest steps run through the quest system before the teleport:
        /// a boss's heart container reads the live quest, not its save
        /// copy (Mac, 2026-11-14: Morpha stayed with only the copy past
        /// the boss).
        steps: Steps,
        /// The event to play once landed, before the holder is used: the
        /// one that drains its water.
        first: Option<String>,
        /// Strike the holder, then take what it drops: a pot, or a tree.
        broken: bool,
        /// Beat the holder, then take what it drops: an enemy.
        beat: Option<Blow>,
        /// The items of the other breakables within a sword's swing of a
        /// broken holder, which its swing can break too.
        near: Vec<ItemName>,
        /// What Link wields first: Blue Fire on the red ice the holder is
        /// frozen in, the hammer on the pillar pinning its switch down.
        wield: Option<Wield>,
        /// Every side to use a broken holder from, best first, for when the
        /// planned one has no floor: the crater box's left lies over lava.
        sides: Vec<Side>,
        /// Where Link can stand round a heavy rock, clear of the rocks
        /// beside it, the clearest first.
        gaps: Vec<[f32; 3]>,
        /// The enemy placements beaten for real once landed, when beating
        /// them is all the holder's gate waits on.
        foes: Vec<u64>,
        /// The values that raise the holder, held back from `ready` while
        /// there are `foes`: written only when a kill doesn't take.
        latch: Ready,
    },
    /// Warp near, use the holder, the judge steers the talk.
    Talk {
        map: MapName,
        at: [f32; 3],
        face: [f32; 3],
        steps: Steps,
        ready: Ready,
        /// The button pressed once the talk ends, when the giver waits for
        /// one: d-pad Left takes the ocarina out for the Windmill Man.
        then: Option<&'static str>,
        /// An item the game gives Link before the talk: what the giver
        /// takes from him.
        give: Option<&'static ItemName>,
        /// Talked to across a counter from `at` as it is: the customer
        /// spot the keeper's placement links, or the side across from his
        /// shelves when that isn't his front. The Goron Shop's floor is off
        /// the navmesh, so a landing found on it stood Link behind the
        /// counter, inside the keeper (maintainer, 2026-11-14).
        counter: bool,
        /// Stopped first, when the giver rolls a track and talks only
        /// once stopped.
        halt: Option<Halt>,
    },
    /// Play this event with Link as starter, after these quest steps and
    /// with these values set.
    Play {
        map: Option<MapName>,
        event: String,
        steps: Steps,
        ready: Ready,
        /// An item the game gives Link before the event: what he trades.
        give: Option<&'static ItemName>,
        /// The song Link plays once the event takes the ocarina out, when
        /// it waits for one: a cow's Epona's Song.
        melody: Option<&'static ItemName>,
        /// Where Link steps in so the event's request actor starts it, as
        /// the game does: a sensor area of that actor. A scene that walks
        /// Link to marks the actor holds can't find them with Link as its
        /// starter, as a request by name makes him.
        at: Option<[f32; 3]>,
    },
    /// Not swept tonight, and why.
    Skip(String),
}

impl Trigger {
    /// The quest steps the spot needs: none for a skip.
    pub fn steps(&self) -> &[(String, String)] {
        match self {
            Trigger::Open { steps, .. }
            | Trigger::Talk { steps, .. }
            | Trigger::Play { steps, .. } => steps,
            Trigger::Skip(_) => &[],
        }
    }

    /// The item the game gives Link before the spot: a song to play, or
    /// what he shows or trades.
    pub fn given(&self) -> Option<&'static ItemName> {
        match self {
            Trigger::Play { melody, give, .. } => melody.or(*give),
            Trigger::Talk { give, .. } => *give,
            _ => None,
        }
    }

    /// The values held through the teleport's load: none for a skip.
    pub fn ready(&self) -> &[String] {
        match self {
            Trigger::Open { ready, .. }
            | Trigger::Talk { ready, .. }
            | Trigger::Play { ready, .. } => ready,
            Trigger::Skip(_) => &[],
        }
    }

    /// The enemies beaten before the spot, by placement.
    pub fn foes(&self) -> &[u64] {
        match self {
            Trigger::Open { foes, .. } => foes,
            _ => &[],
        }
    }

    /// Whether the holder gives by a drop, through no get window: one
    /// broken or beaten.
    pub fn drops(&self) -> bool {
        matches!(
            self,
            Trigger::Open { broken: true, .. } | Trigger::Open { beat: Some(_), .. }
        )
    }

    /// The map the spot is swept in: none for a skip, or an event played
    /// wherever Link stands.
    pub fn map(&self) -> Option<&MapName> {
        match self {
            Trigger::Open { map, .. } | Trigger::Talk { map, .. } => Some(map),
            Trigger::Play { map, .. } => map.as_ref(),
            Trigger::Skip(_) => None,
        }
    }
}

/// A spot with its trigger.
#[derive(Clone, Debug, PartialEq)]
pub struct Planned {
    pub spot: Spot,
    pub trigger: Trigger,
    /// The age the trigger needs: `None` for either.
    pub child: Option<bool>,
    /// The side of its holder Link lands on and uses it from first.
    pub side: Side,
}

impl Planned {
    /// The spot with an enemy beaten by Link's sword. Any other holder is
    /// used as it was.
    pub fn by_sword(mut self) -> Self {
        if let Trigger::Open {
            beat: Some(by @ Blow::Life),
            ..
        } = &mut self.trigger
        {
            *by = Blow::Sword;
        }
        self
    }
}

#[cfg(test)]
impl Planned {
    /// A spot with `trigger`, for any age, used from the front.
    pub(crate) fn with(trigger: Trigger) -> Self {
        Self {
            spot: Default::default(),
            trigger,
            child: None,
            side: Side::Front,
        }
    }

    /// A chest spot in `map`, for any age.
    pub(crate) fn open(map: &MapName) -> Self {
        Self::with(Trigger::Open {
            map: *map,
            at: Default::default(),
            face: Default::default(),
            ready: vec![],
            steps: vec![],
            first: None,
            broken: false,
            beat: None,
            near: vec![],
            wield: None,
            sides: vec![],
            gaps: vec![],
            foes: vec![],
            latch: vec![],
        })
    }
}

const NPC: &str = "Npc_";
/// How the sweep stops a giver who rolls a track: the Bool true while he
/// passes the one spot he can be stopped at, and the Bool a bomb hit there
/// sets, which stops him where he is (Mac, 2026-11-15).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Halt {
    /// His actor, to find his placement by.
    pub actor: &'static ActorName,
    pub passing: &'static FlagName,
    pub hit: &'static FlagName,
    /// True once he has come to rest.
    pub rests: &'static FlagName,
}

/// Where the placement named `label` stands in `map`.
fn anchor(romfs: &Romfs, map: &MapName, label: &str) -> Result<[f32; 3]> {
    let placed = placed::Map::open(romfs, map)?.placements();
    (placed.iter())
        .find(|p| p.label.as_deref() == Some(label))
        .map(|p| p.pose.at)
        .with_context(|| format!("nothing in {map} is named {label}"))
}

type Maps<T = HashMap<u64, Pose>> = BTreeMap<MapName, T>;
/// A gated holder's ready entries, the quest steps it waits on, and the
/// only age that opens it.
type Raise = (Ready, Steps, Option<bool>);

/// Plan every spot, in order.
pub fn plan(romfs: &Romfs, spots: &[Spot]) -> Result<Vec<Planned>> {
    let mut planner = Planner::new(romfs);
    let mut planned = planner.plan(spots)?;
    swapped::hold(&mut planned, romfs, planner.gamedata()?)?;
    Ok(planned)
}

/// Where each gift's giver stands, by check hash: its map and spot. A
/// gift no one stands for, as a song's or a boss's, has none.
pub fn givers(romfs: &Romfs) -> Result<HashMap<u64, (MapName, [f32; 3])>> {
    let mut planner = Planner::new(romfs);
    let mut found = HashMap::new();
    for gift in GIFTS.iter() {
        if let Some((map, pose)) = planner.standing(gift)? {
            found.insert(gift.hash(), (map, pose.at));
        }
    }
    Ok(found)
}

/// What planning has read so far, each part when first asked for.
struct Planner<'a> {
    romfs: &'a Romfs,
    areas: HashMap<AreaName, Maps>,
    catalogue: Option<Catalogue>,
    /// Every event the game can start by name, with the flow file and
    /// entry point it runs: both empty for a scene that runs its own flow,
    /// like Sheik's at the Colossus.
    events: Option<BTreeMap<String, rsdb::Runs>>,
    /// The GameData values that raise each chest or enemy a graph gates, by
    /// placement hash.
    appear: Option<HashMap<u64, Raise>>,
    /// The actors each gated chest's graph reads, by placement hash: a
    /// switch a pillar may pin down. Filled with `appear` by
    /// [`Planner::appear`], which [`Planner::wield`] needs run first.
    drivers: HashMap<u64, Vec<ActorName>>,
    /// The enemy placements each gated chest waits on, when beating them
    /// is all it waits on, by placement hash. Filled with `appear` by
    /// [`Planner::appear`].
    foes: HashMap<u64, Vec<u64>>,
    cows: Option<Vec<Cow>>,
    /// The sensor areas that start each request actor's event.
    sensors: Option<HashMap<u64, Vec<u64>>>,
    /// Every chest spot, by placement hash, to keep a landing clear of.
    chests: BTreeSet<u64>,
    /// Every pot, crate and rock spot's item, by placement hash, to find
    /// the neighbours a swing at one can break.
    breakables: BTreeMap<u64, ItemName>,
    gamedata: Option<GameData>,
    flows: Option<Flows>,
    /// Where each red ice stands, by area, then map.
    ice: HashMap<AreaName, Maps<Vec<[f32; 3]>>>,
    /// Where each hammer pillar stands, by area, then map.
    pillars: HashMap<AreaName, Maps<Vec<[f32; 3]>>>,
    /// Where every pot, crate and rock stands, a check this seed or not, by
    /// area, then map: a swing breaks either kind.
    breaking: HashMap<AreaName, Maps<Vec<[f32; 3]>>>,
    /// Every placement of each map asked for, read once.
    placed: HashMap<MapName, Arc<[Placement]>>,
}

impl<'a> Planner<'a> {
    fn new(romfs: &'a Romfs) -> Self {
        Planner {
            romfs,
            areas: HashMap::new(),
            catalogue: None,
            events: None,
            appear: None,
            cows: None,
            sensors: None,
            chests: BTreeSet::new(),
            breakables: BTreeMap::new(),
            gamedata: None,
            flows: None,
            ice: HashMap::new(),
            pillars: HashMap::new(),
            breaking: HashMap::new(),
            placed: HashMap::new(),
            drivers: HashMap::new(),
            foes: HashMap::new(),
        }
    }
}

impl Planner<'_> {
    /// Plan every spot of a seed, in order.
    fn plan(&mut self, spots: &[Spot]) -> Result<Vec<Planned>> {
        self.chests = (spots.iter())
            .filter(|s| s.holder.starts_with(CHEST))
            .map(|s| s.hash)
            .collect();
        self.breakables = (spots.iter())
            .filter(|s| pickups::broken(&s.holder))
            .map(|s| (s.hash, ItemName::of(&s.item)))
            .collect();
        spots.iter().map(|s| self.spot(s)).collect()
    }

    /// Every placement of `map`.
    fn placements(&mut self, map: &MapName) -> Result<Arc<[Placement]>> {
        if let Some(placed) = self.placed.get(map) {
            return Ok(placed.clone());
        }
        let placed: Arc<[Placement]> = placed::Map::open(self.romfs, map)?.placements().into();
        self.placed.insert(*map, placed.clone());
        Ok(placed)
    }

    fn spot(&mut self, spot: &Spot) -> Result<Planned> {
        let gift = gifts::by_hash(spot.hash);
        // Only a placed holder lands on a side of its own.
        let front = |(trigger, child): (Trigger, Option<bool>)| (trigger, child, Side::Front);
        let (trigger, child, side) = match gift {
            Some(gift) => front(self.gift(gift)?),
            None if cows::is_holder(&spot.holder) => front(self.cow(spot)?),
            None if spot.holder.starts_with(CHEST)
                || spot.holder.starts_with(scrubs::HOLDER)
                || signs::is_holder(&spot.holder)
                || pickups::within_reach(&spot.holder)
                || Blow::on(&spot.holder).is_some()
                || fish::is_holder(&spot.holder)
                // Ruto's bottle on the lake bed: a dive onto it takes it.
                || spot.holder == **item::OBJ_BOTTLE_LETTER =>
            {
                self.placed(spot)?
            }
            None if fairies::is_holder(&spot.holder) => self.fairy(spot)?,
            None if shops::is_holder(&spot.holder) => front(self.shop(spot)?),
            None => {
                let why = format!("out of scope: {}", spot.holder);
                (Trigger::Skip(why), None, Side::Front)
            }
        };
        Ok(Planned {
            spot: spot.clone(),
            trigger,
            child: child.or(spot.child),
            side,
        })
    }

    /// The poses of every map in `area`.
    fn maps(&mut self, area: &AreaName) -> Result<&Maps> {
        if !self.areas.contains_key(area) {
            let mut maps = placed::poses_in(self.romfs, area)?;
            // A silver rupee's check is a copy the seed adds at its spot.
            for (map, rupee, copy) in silver::spots(self.romfs)? {
                if let Some(poses) = maps.get_mut(map)
                    && let Some(&pose) = poses.get(&rupee)
                {
                    poses.insert(copy, pose);
                }
            }
            self.areas.insert(*area, maps);
            let ice = placed::spots_in(self.romfs, area, &kinds::RED_ICE)?;
            self.ice.insert(*area, ice);
            let pillars = placed::spots_in(self.romfs, area, &[wield::PILLAR])?;
            self.pillars.insert(*area, pillars);
            let breaking = placed::spots_where(self.romfs, area, |p| pickups::broken(&p.name))?;
            self.breaking.insert(*area, breaking);
        }
        Ok(&self.areas[area])
    }

    /// A chest, a scrub, a pot or a pickup lying out: beside the actor with
    /// the spot's hash, in the child map before the adult one, or the map of
    /// the only age its gate opens for or that can bring it down. And the
    /// side to land on: a broken
    /// holder is struck from the one that keeps its neighbours behind Link.
    fn placed(&mut self, spot: &Spot) -> Result<(Trigger, Option<bool>, Side)> {
        let (raise, steps, age) = self.appear(spot.hash)?;
        let beat = Blow::on(&spot.holder);
        let age = age.or(beat.and_then(Blow::child));
        let raise = [self.leaving(&raise)?, raise].concat();
        let foes = self.foes.get(&spot.hash).cloned().unwrap_or_default();
        let (raise, latch) = if foes.is_empty() {
            (raise, vec![])
        } else {
            (vec![], raise)
        };
        // Not `maps`' own return: it would hold `self` across `wield`.
        let area = AreaName::of(&spot.area);
        self.maps(&area)?;
        let found = placed_in(&self.areas[&area], spot.hash, age.unwrap_or(true));
        let scrub = spot.holder.starts_with(scrubs::HOLDER);
        Ok(match found {
            None => {
                let kind = kinds::word(&spot.holder).unwrap_or(&spot.holder);
                let why = format!("{kind} not found in {area}");
                (Trigger::Skip(why), None, Side::Front)
            }
            Some((map, poses, pose, era)) => {
                let others: Vec<_> = (self.chests.iter())
                    .filter(|&&h| h != spot.hash)
                    .filter_map(|h| Some(poses.get(h)?.at))
                    .collect();
                let pose = &warp::facing(&spot.holder, pose);
                let act = kinds::kind_of(&spot.holder).and_then(|k| k.act);
                let at = match act {
                    // Where its run-up starts: from beside the trunk, Link
                    // walked round it and rolled past (other machine,
                    // 2026-12-29).
                    Some(Act::Shake { stand, .. }) => warp::landing_at(pose, Side::Front, stand),
                    _ => clear_landing(pose, &others),
                };
                let (map, face) = (*map, pose.at);
                let wield = self.wield(spot, &map, face)?;
                let broken = pickups::struck(&spot.holder);
                let near = if broken {
                    neighbours(spot.hash, face, poses, &self.breakables)
                } else {
                    vec![]
                };
                // Every breakable near, not only this seed's: the crater
                // box's roll broke the Gold Skulltula box beside it, its
                // drop no check, 33 times (other machine, 2026-11-17).
                let breaking = in_map(&self.breaking, &area, &map);
                let near_at = around(face, breaking);
                let sides = match act {
                    Some(Act::Break { by, .. }) if by == kinds::ROLL => off_line(pose, &near_at),
                    Some(Act::Shake { .. }) => off_line(pose, &near_at),
                    _ if broken => away_from(pose, &near_at),
                    _ => vec![],
                };
                let gaps = match beat.is_some_and(Blow::heavy) {
                    true => {
                        let placed = self.placements(&map)?;
                        let rocks = (placed.iter())
                            .filter(|p| Blow::on(&p.name).is_some_and(Blow::heavy))
                            .map(|p| p.pose.at);
                        gaps(face, rocks)
                    }
                    false => vec![],
                };
                let side = sides.first().copied().unwrap_or_default();
                let trigger = if scrub {
                    Trigger::Talk {
                        ready: self.sellers(&map, spot.hash)?,
                        map,
                        at,
                        face,
                        steps: vec![],
                        then: None,
                        give: None,
                        counter: false,
                        halt: None,
                    }
                } else {
                    Trigger::Open {
                        ready: [raise, self.waits(&map, spot, beat)?].concat(),
                        steps,
                        first: drain(&map),
                        map,
                        at,
                        face,
                        broken,
                        beat,
                        near,
                        wield,
                        sides,
                        gaps,
                        foes,
                        latch,
                    }
                };
                (trigger, era.or(age), side)
            }
        })
    }

    /// GameData, with every quest's saved step named.
    fn gamedata(&mut self) -> Result<&GameData> {
        lazy(&mut self.gamedata, || {
            let mut gamedata = GameData::load(self.romfs)?;
            steps::learn(self.romfs, &mut gamedata)?;
            Ok(gamedata)
        })
    }

    /// A cow: the event Epona's Song runs at it, in the map of the
    /// placement its check is keyed by.
    fn cow(&mut self, spot: &Spot) -> Result<(Trigger, Option<bool>)> {
        let all = lazy(&mut self.cows, || cows::find(self.romfs))?;
        let Some(cow) = all.iter().find(|c| c.hash() == spot.hash) else {
            return Ok((Trigger::Skip(format!("no cow {}", spot.hash)), None));
        };
        let map = MapName::of(placed::map_of(&cow.check().file));
        let child = placed::era(&map);
        let event = cow.event.clone();
        let trigger = Trigger::Play {
            map: Some(map),
            event,
            steps: vec![],
            ready: vec![],
            give: None,
            melody: Some(cows::MELODY),
            at: None,
        };
        Ok((trigger, child))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use oot_api::Check;
    use zootr_game::known::{actor, area, field, flag, map};

    use super::*;

    /// `spots` planned as all a seed deals.
    pub(super) fn planned<const N: usize>(spots: [Spot; N]) -> Option<[Planned; N]> {
        with_planner(|p| p.plan(&spots).unwrap().try_into().unwrap())
    }

    /// What `ask` makes of one planner for every test: it reads the dump's
    /// gates, flows and events once.
    pub(super) fn with_planner<T>(ask: impl FnOnce(&mut Planner) -> T) -> Option<T> {
        static PLANNER: Mutex<Option<Planner>> = Mutex::new(None);
        let romfs = zootr_game::game::dev_dump()?;
        let mut planner = PLANNER.lock().unwrap();
        let planner = planner.get_or_insert_with(|| Planner::new(Box::leak(Box::new(romfs))));
        Some(ask(planner))
    }

    /// `check`, held by a `holder` placed in `area`.
    pub(super) fn held(check: Check, holder: &str, area: &str) -> Spot {
        Spot {
            hash: check.hash(),
            area: area.into(),
            holder: holder.into(),
            ..Default::default()
        }
    }

    pub(super) fn chest(check: Check, area: &str) -> Spot {
        held(check, actor::OBJ_T_BOX_A_01, area)
    }

    /// Where everything stands in `map` of `area`.
    fn poses(area: &AreaName, map: &MapName) -> HashMap<u64, Pose> {
        let romfs = zootr_game::game::dev_dump().unwrap();
        placed::poses_in(&romfs, area).unwrap().remove(map).unwrap()
    }

    /// What `giver` gives: a gift is planned by its hash alone.
    pub(super) fn gift(giver: &str) -> Spot {
        let gift = GIFTS.iter().find(|g| g.giver == giver).unwrap();
        Spot {
            hash: gift.hash(),
            ..Default::default()
        }
    }

    #[test]
    fn the_mirror_shield_chest_is_opened_by_an_adult_on_its_latch() {
        let Some([p]) = planned([chest(
            Check::SpiritTempleMirrorShieldChest,
            area::DESERT_COLOSSUS,
        )]) else {
            return;
        };
        let Trigger::Open { ready, map, .. } = &p.trigger else {
            panic!("{:?}", p.trigger);
        };
        assert_eq!(ready, &[flag::DESERT_COLOSSUS_TBOX_ON]);
        assert!(map.ends_with(zootr_game::placed::ADULT), "{map}");
        assert_eq!(p.child, Some(false));
    }

    #[test]
    fn dampes_race_chests_rise_on_the_prize_the_race_left() {
        // Both stand on one spot, and the prize enum picks which rises.
        let chests = [
            Check::GraveyardDampeRaceHookshotChest,
            Check::GraveyardDampeRaceHeartPieceChest,
        ];
        let Some(chests) = planned(chests.map(|c| chest(c, area::GRAVEYARD))) else {
            return;
        };
        let prizes = [field::APPEAR_HOOK_SHOT, field::APPEAR_HEART_PIECE];
        for (p, prize) in chests.iter().zip(prizes) {
            let state = format!("{}={prize}", flag::MINIGAME_DAMPE_RACE_TREASURE_BOX_STATE);
            let raced = flag::MINI_GAME_DAMPE_RACE_IS_APPEAR_TREASURE_BOX;
            let ready = p.trigger.ready();
            assert!(ready.contains(&state), "{ready:?}");
            assert!(ready.iter().any(|r| r == raced), "{ready:?}");
        }
    }

    #[test]
    fn a_cow_plays_its_own_song_event_in_its_map() {
        let cow = held(
            Check::KakImpasHouseCow,
            cows::HOLDER,
            area::KAKARIKO_VILLAGE,
        );
        let Some([p]) = planned([cow]) else { return };
        let Trigger::Play {
            map,
            event,
            steps,
            melody,
            ..
        } = &p.trigger
        else {
            panic!("{:?}", p.trigger);
        };
        assert_eq!(map.as_ref(), Some(map::KAKARIKO_VILLAGE_CHILD));
        assert_eq!(p.child, Some(true));
        assert_eq!((event.is_empty(), steps.len()), (false, 0));
        assert_eq!(*melody, Some(cows::MELODY));
    }

    #[test]
    fn a_spot_of_an_unknown_holder_is_skipped() {
        let nowhere = |holder: &str| Spot {
            hash: 1,
            ..held(Check::LinksPocket, holder, area::KOKIRI_FOREST)
        };
        let spots = [nowhere("Nobody"), nowhere(actor::OBJ_T_BOX_A_01)];
        let Some(spots) = planned(spots) else { return };
        let why = [
            "out of scope: Nobody".to_owned(),
            format!("chest not found in {}", area::KOKIRI_FOREST),
        ];
        assert_eq!(spots.map(|p| p.trigger), why.map(Trigger::Skip));
    }

    #[test]
    fn a_pot_and_a_tree_are_struck_and_a_heart_piece_taken() {
        let Some(spots) = planned([
            held(
                Check::KFNearKnowItAllHouseChildPot1,
                actor::OBJ_POT_A_01,
                area::KOKIRI_FOREST,
            ),
            held(
                Check::HFStoneBridgeChildTree,
                actor::OBJ_TREE_A_01,
                area::HYRULE_FIELD,
            ),
            held(
                Check::DMCWallFreestandingPoH,
                item::OBJ_HEART_PIECE,
                area::DEATH_MOUNTAIN_CRATER,
            ),
        ]) else {
            return;
        };
        let broken = spots.map(|p| match p.trigger {
            Trigger::Open { broken, .. } => broken,
            other => panic!("{other:?}"),
        });
        assert_eq!(broken, [true, true, false]);
    }

    /// By its whole name: a tablet or a guide post says no "Sign".
    #[test]
    fn a_sign_of_any_name_is_read() {
        let sign = |check, holder: &ActorName| held(check, holder, area::KOKIRI_FOREST);
        let Some(spots) = planned([
            sign(
                Check::KFMidosHouseChildSign,
                actor::OBJ_KOKIRI_MESSAGE_BOARD_A_02,
            ),
            sign(
                Check::KFNearMidosHouseChildSign2,
                actor::OBJ_GUIDE_POST_A_02,
            ),
        ]) else {
            return;
        };
        for p in spots {
            assert!(
                matches!(p.trigger, Trigger::Open { broken: false, .. }),
                "{:?}",
                p.trigger
            );
            assert!(kinds::kind_of(&p.spot.holder).is_some_and(|k| k.act.is_some()));
        }
    }

    #[test]
    fn an_enemy_is_beaten_and_only_an_enemy_by_the_sword() {
        let Some([skulltula, wolfos, pot]) = planned([
            held(
                Check::GraveyardGSWall,
                actor::ENEMY_SKULLTULA_GOLD,
                area::GRAVEYARD,
            ),
            held(
                Check::SFMGateChildWolfos,
                actor::ENEMY_WOLFOS,
                area::SACRED_FOREST_MEADOW,
            ),
            held(
                Check::KFNearKnowItAllHouseChildPot1,
                actor::OBJ_POT_A_01,
                area::KOKIRI_FOREST,
            ),
        ]) else {
            return;
        };
        let beat = |p: &Planned| match &p.trigger {
            Trigger::Open { beat, broken, .. } => (*beat, *broken),
            other => panic!("{other:?}"),
        };
        assert_eq!(beat(&skulltula), (Some(Blow::Life), false));
        assert_eq!(beat(&wolfos), (Some(Blow::Life), false));
        assert_eq!(beat(&pot), (None, true));
        assert_eq!(wolfos.child, Some(true));
        assert!(skulltula.trigger.drops() && pot.trigger.drops());
        assert_eq!(beat(&wolfos.by_sword()), (Some(Blow::Sword), false));
        assert_eq!(beat(&pot.by_sword()), (None, true));
    }

    #[test]
    fn a_beehive_is_shot_and_never_fought_with_the_sword() {
        let Some([hive]) = planned([held(
            Check::KakSkulltulaHouseGrottoAdultBeehive3,
            actor::OBJ_KOKIRI_BEEHIVE_A_01,
            area::KAKARIKO_VILLAGE,
        )]) else {
            return;
        };
        for hive in [hive.clone(), hive.by_sword()] {
            assert!(hive.trigger.drops());
            let Trigger::Open { beat, .. } = hive.trigger else {
                panic!("{:?}", hive.trigger)
            };
            assert_eq!(beat, Some(Blow::Shot));
        }
    }

    #[test]
    fn a_silver_rupee_is_found_where_its_rupee_stands() {
        let Some([p]) = planned([held(
            Check::SpiritTempleSilverRupeeHallSilverRupee3,
            actor::OBJ_RUPEE_TOKEN_SILVER,
            area::SPIRIT_TEMPLE,
        )]) else {
            return;
        };
        let Trigger::Open { map, face, .. } = &p.trigger else {
            panic!("{:?}", p.trigger);
        };
        let romfs = zootr_game::game::dev_dump().unwrap();
        let (_, rupee, _) = (silver::spots(&romfs).unwrap().into_iter())
            .find(|(.., copy)| *copy == p.spot.hash)
            .unwrap();
        assert_eq!(*face, poses(area::SPIRIT_TEMPLE, map)[&rupee].at);
    }

    #[test]
    fn each_rock_is_brought_down_by_what_moves_it() {
        for (rock, by) in [
            (actor::OBJ_BROKEN_ROCK_A_01, Blow::Bomb),
            (actor::OBJ_GORON_BROKEN_ROCK_A_01, Blow::Bomb),
            (actor::OBJ_BROKEN_ROCK_A_02, Blow::Hammer),
            (actor::OBJ_LIFT_ROCK_B_01, Blow::Lift),
            (actor::OBJ_LIFT_ROCK_C_01, Blow::Lift),
        ] {
            let Some(name) = rock.find() else { return };
            assert_eq!(Blow::on(name), Some(by), "{name}");
        }
        for wall in pickups::WALLS.actors {
            let Some(name) = wall.find() else { return };
            assert_eq!(Blow::on(name), None, "{name} can't be lifted");
        }
        assert_eq!(Blow::Hammer.child(), Some(false), "only an adult swings it");
        assert_eq!(Blow::Bomb.child(), None);
    }

    #[test]
    fn a_pot_beside_pots_is_struck_from_a_side_that_leaves_them_unswung_at() {
        // Gerudo Valley's pot, with a pot 1.6 m off to its one side and
        // another 2.4 m off to its other: its sword swing broke both.
        let at = |check, item: &str| Spot {
            item: item.into(),
            ..held(check, actor::OBJ_POT_A_05, area::GERUDO_VALLEY)
        };
        let spots = [
            at(Check::GVStormsGrottoAdultPot2, "Item_A"),
            at(Check::GVStormsGrottoAdultPot1, "Item_B"),
            at(Check::GVStormsGrottoAdultPot3, "Item_C"),
        ];
        let Some([struck, ..]) = planned(spots.clone()) else {
            return;
        };
        let Trigger::Open { near, map, .. } = &struck.trigger else {
            panic!("{:?}", struck.trigger);
        };
        assert_eq!(near, &["Item_B", "Item_C"], "nearest first");
        let poses = poses(area::GERUDO_VALLEY, map);
        let [pot, left, right] = [0, 1, 2].map(|i| &poses[&spots[i].hash]);
        // From the side it lands on, neither lies past the holder from Link.
        let facing = warp::facing(&spots[0].holder, pot);
        let link = warp::landing_at(&facing, struck.side, 1.0);
        for n in [left, right] {
            let (to_pot, past) = ([pot.at[0] - link[0], pot.at[2] - link[2]], n.at);
            let ahead = to_pot[0] * (past[0] - pot.at[0]) + to_pot[1] * (past[2] - pot.at[2]);
            let side = struck.side;
            assert!(ahead <= 0.1, "{past:?} is in the swing from {side:?}");
        }
        // Planned alone, its neighbours no checks, they still break.
        let [first, ..] = spots;
        let [alone] = planned([first]).unwrap();
        assert_eq!(alone.side, struck.side);
        assert!(matches!(&alone.trigger, Trigger::Open { near, .. } if near.is_empty()));
    }

    #[test]
    fn a_box_is_rolled_at_from_a_side_off_the_line_of_a_box_that_is_no_check() {
        // The crater's box, and 1.9 m off the box a Gold Skulltula hides in.
        let Some([p]) = planned([held(
            Check::DMCNearDMTCrate2,
            actor::OBJ_BROKEN_BOX_A_01,
            area::DEATH_MOUNTAIN_CRATER,
        )]) else {
            return;
        };
        let Trigger::Open { map, sides, .. } = &p.trigger else {
            panic!("{:?}", p.trigger);
        };
        // Its left lies over lava: the right comes next, the box's line last.
        assert_eq!(sides, &[Side::Left, Side::Right, Side::Front, Side::Back]);
        let pose = &poses(area::DEATH_MOUNTAIN_CRATER, map)[&p.spot.hash];
        let held = warp::facing(&p.spot.holder, pose);
        let link = warp::landing_at(&held, p.side, 1.0);
        // Off the roll's line by more than a box: its run-up starts 1.4 m
        // out, so behind Link is as bad as past the box.
        let skulltula = [-2.9, 128.2, 48.7];
        let (dx, dz) = (held.at[0] - link[0], held.at[2] - link[2]);
        let (sx, sz) = (skulltula[0] - held.at[0], skulltula[2] - held.at[2]);
        let off = (dx * sz - dz * sx).abs() / dx.hypot(dz);
        assert!(off >= 1.0, "{off} m off the roll from {:?}", p.side);
    }
}
