//! Planning gifts and scenes: how each giver is talked to, played to or
//! won from, with the tables of what the sweep sets up first.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use anyhow::Result;
use oot_api::{Step, SubEventGetSwordBigGoron};
use ounce_formats::vec3::flat;

use super::quest::steps;
use super::room::unheard;
use super::{Halt, NPC, Planner, Ready, Trigger, anchor, lazy};
use zootr_edits::cutscenes::Catalogue;
use zootr_edits::gifts::{self, Gift, How};
use zootr_game::known::{
    ActorName, AreaName, FlagName, FlowName, ItemName, MapName, Name, actor, area, field, flag,
    flow, item, scene,
};
use zootr_game::placed::{self, Pose};
use zootr_game::warp::{self, Side};
use zootr_game::{flows, rsdb};
use zootr_ids::settings::DungeonRewards;
use zootr_logic::gates;
use zootr_logic::holders::gifts::givers::pedestal;

const SHEIK: &str = "Sheik";

/// Gifts the sweep leaves alone, by the start of their flow, and what kind
/// each is.
static OUT_OF_SCOPE: LazyLock<[(&str, &str); 9]> = LazyLock::new(|| {
    [
        (flow::MINI_GAME_FISHING, "fishing"),
        (flow::MINI_GAME_BOMBCHU_BOWLING, "bowling"),
        (flow::MINIGAME_HORSEBACK_ARCHERY, "archery"),
        ("MiniGame_", "minigame"),
        ("Minigame_", "minigame"),
        (
            actor::NPC_SKULL_KID_CHILD.trim_end_matches("_Child"),
            "minigame",
        ),
        (
            actor::NPC_HYLIA_DAMPE_001.trim_end_matches("_001"),
            "the dig",
        ),
        (flow::GATHERING_TOKEN_GOLD, "token reward"),
        ("Dm_", "cutscene"),
    ]
});

/// Givers who teach only once Link takes his ocarina out after their
/// talk, by the gift's caller or flow, with the giver and the button that
/// does it: the Windmill Man's Song of Storms (Mac, 2026-11-14). His flow
/// isn't an event, so asked by name nothing plays, and he stands in the
/// adult village only. Malon's song, asked by name, was refused, and
/// beside her at the ranch her talk loops until Link draws it (Mac,
/// 2026-11-17).
const DRAWN: [(&FlowName, &ActorName, &str); 2] = [
    (
        actor::NPC_HYLIA_009_ADULT.flow(),
        actor::NPC_HYLIA_009_ADULT,
        "Left",
    ),
    (
        scene::MELODY_GET_EPONA,
        actor::NPC_HYLIA_MALON_CHILD,
        "Left",
    ),
];

/// A challenge's end: flow, event, values, area.
type Won = (
    &'static FlowName,
    &'static FlowName,
    Vec<String>,
    Option<&'static AreaName>,
);

/// Gifts a challenge wins, as `(flow, event, values, area)`: the values a
/// won challenge leaves, set before the event the game plays as it ends,
/// and the area it ends in when that isn't the gift's own. The Lake
/// Scientist hands over his gift once Link has dived 9 deep, as long as he
/// hasn't yet (`HasDived` is the gift given, Mac, 2026-11-14). The running
/// man pays his first loss, at the Lost Woods bridge.
static WON: LazyLock<[Won; 2]> = LazyLock::new(|| {
    [
        (
            actor::NPC_HYLIA_045_CHILD.flow(),
            flow::NPC_HYLIA_045_CHILD_DIVING_CHALLENGE,
            vec![
                format!("{}=false", flag::NPC_HYLIA_045_HAS_DIVED),
                format!("{}=9", flag::NPC_HYLIA_045_DEPTH_OF_DIVING),
            ],
            None,
        ),
        (
            actor::NPC_HYLIA_RUNNING_MAN_ADULT.flow(),
            flow::SUB_EVENT_RUNNING_RACE_CLEAR,
            vec![format!(
                "{}=false",
                flag::HAVE_TALKED_SPECIAL_NPC_HYLIA_RUNNING_MAN_ADULT_RUNNING_RACE_CLEAR_EVENT32
            )],
            Some(area::KOKIRI_FOREST),
        ),
    ]
});

/// What a giver wants done before they pay, as the flags it leaves: Richard
/// at Link's heels for his owner, and two Kokiri's yard cut and rocks broken.
const DONE: [(&FlowName, &FlagName, bool); 4] = [
    (
        flow::SUB_EVENT_FIND_RICHARD,
        flag::SUB_EVENT_FIND_RICHARD_RANDOM_APPEAR_01,
        true,
    ),
    (
        flow::SUB_EVENT_FIND_RICHARD,
        flag::MARKET_NPC_HYLIA_052_CHILD_BRING_RICHARD,
        true,
    ),
    (
        actor::NPC_KOKIRI_005_CHILD.flow(),
        flag::KOKIRI_FOREST_NPC_KOKIRI_005_CHILD_TALK_01,
        true,
    ),
    (
        actor::NPC_KOKIRI_008_CHILD.flow(),
        flag::KOKIRI_FOREST_NPC_KOKIRI_008_CHILD_LIFT_ROCK_ALL_BROKEN,
        true,
    ),
];

/// A giver who hands over a gift at a sale, as `(flow, gift, values, item)`:
/// the gift's vanilla item, the values the last sale finds and the item it
/// takes.
type Sold = (
    &'static FlowName,
    &'static ItemName,
    Vec<String>,
    &'static ItemName,
);

/// Givers who hand over their gift at a sale. The Poe collector gives his
/// bottle at the sale that reaches 500 points and a Gold Rupee at the one
/// that reaches 1000, 100 a Big Poe, so the last sale finds 400, then 900.
static SOLD: LazyLock<[Sold; 3]> = LazyLock::new(|| {
    let poes = |points| vec![format!("{}={points}", flag::GHOST_SHOP_COUPON_NUM)];
    [
        (
            actor::NPC_HYLIA_048_BOTTLE_SHOP.flow(),
            item::BOTTLE,
            poes(400),
            item::BOTTLE_BIG_POE,
        ),
        (
            actor::NPC_HYLIA_048_BOTTLE_SHOP.flow(),
            item::OBJ_RUPEE_GOLD,
            poes(900),
            item::BOTTLE_BIG_POE,
        ),
        (
            actor::NPC_HYLIA_046_BOTTLE_SHOP_CHILD.flow(),
            item::OBJ_RUPEE_PURPLE,
            vec![],
            item::BOTTLE_FISH,
        ),
    ]
});

/// What Link shows for each trade of the chain, as `(gift, shown, step)`:
/// the gift's vanilla item, and the step whose event showing it starts. A
/// giver only talked to makes small talk (Granny, other machine,
/// 2026-12-29).
static SHOWN: [(&ItemName, &ItemName, Step); 9] = [
    (
        item::ODD_MUSHROOM,
        item::COJIRO_CUCCO,
        SubEventGetSwordBigGoron::Step03,
    ),
    (
        item::ODD_POWDER,
        item::ODD_MUSHROOM,
        SubEventGetSwordBigGoron::Step04,
    ),
    (
        item::POACHER_SAW,
        item::ODD_POWDER,
        SubEventGetSwordBigGoron::Step05,
    ),
    (
        item::BROKEN_SWORD,
        item::POACHER_SAW,
        SubEventGetSwordBigGoron::Step06,
    ),
    (
        item::PRESCRIPTION,
        item::BROKEN_SWORD,
        SubEventGetSwordBigGoron::Step07,
    ),
    (
        item::EYEBALL_FROG,
        item::PRESCRIPTION,
        SubEventGetSwordBigGoron::Step08,
    ),
    (
        item::EYE_DROP,
        item::EYEBALL_FROG,
        SubEventGetSwordBigGoron::Step09,
    ),
    (
        item::CLAIM_CHECK,
        item::EYE_DROP,
        SubEventGetSwordBigGoron::Step10,
    ),
    (
        item::SWORD_BIGGORON,
        item::CLAIM_CHECK,
        SubEventGetSwordBigGoron::Step11,
    ),
];

/// A halted giver: flow, halt, values, link spot, his spot.
type Halted = (
    &'static FlowName,
    Halt,
    [String; 3],
    &'static Name,
    &'static Name,
);
/// Givers the sweep stops first, as `(flow, halt, values, link, giver)`:
/// the values that let him be stopped again and give again, and the `Name`s
/// of the anchors his gift stands Link and him at. Link talks from the
/// first: once stopped, the rolling Goron stands up facing it.
static HALTED: LazyLock<[Halted; 1]> = LazyLock::new(|| {
    [(
        actor::NPC_GORON_006_CHILD.flow(),
        Halt {
            actor: actor::NPC_GORON_006_CHILD,
            passing: flag::GORON_CITY_STOP_GORON006,
            hit: flag::GORON_CITY_BOMB_HITS_GORON006,
            rests: flag::GORON_CITY_GORON006_ARRIVAL_STATUS,
        },
        [
            format!("{}=false", flag::GORON_CITY_BOMB_HITS_GORON006),
            format!("{}=0", flag::GORON_CITY_GORON006_BOMB_HITS_WRONG_AREA),
            format!("{}=false", flag::GORON_CITY_GET_BOMB_BAG_FROM_GORON006),
        ],
        field::GORON_CITY_GET_BOMB_BAG_LINK_POSITION,
        field::GORON_CITY_GET_BOMB_BAG_GORON_POSITION,
    )]
});

/// The area a boss's reward scene stands in, when the game leaves his dungeon
/// for it. Played in Dodongo's Cavern, King Dodongo's put Link where Death
/// Mountain Trail would be, and he fell without end (other machine,
/// 2026-12-30).
const SCENES: [(&FlowName, &AreaName); 3] = [
    (scene::KOKIRI_0130, area::KOKIRI_FOREST),
    (scene::DEATH_MT_TRAIL_0025, area::DEATH_MOUNTAIN_TRAIL),
    (scene::ZORA_FOUNTAIN_0030, area::ZORA_FOUNTAIN),
];

/// The [`DRAWN`] row of `gift`, if it has one.
fn drawn(gift: &Gift) -> Option<&'static (&'static FlowName, &'static ActorName, &'static str)> {
    (DRAWN.iter()).find(|(by, ..)| gift.caller() == Some(by.get()) || gift.flow == *by)
}

/// Whether `item` from `giver` comes in a scene of its own: a song, or a
/// Great Fairy's gift.
fn plays_a_scene(item: &str, giver: &str) -> bool {
    item.starts_with(item::MELODY_FIRE_BOLERO.stem()) || giver.contains("Great Fairy")
}

impl Planner<'_> {
    pub(super) fn gift(&mut self, gift: &Gift) -> Result<(Trigger, Option<bool>)> {
        if let Some(&(_, giver, button)) = drawn(gift) {
            return self.talk(gift, giver, Some(button));
        }
        let boss = gift.setting == Some(DungeonRewards::Anywhere.at());
        if boss || matches!(gift.how, How::Pedestal) || plays_a_scene(gift.item, gift.giver) {
            return self.play(gift);
        }
        if gift.flow == flow::SUB_EVENT_FIND_RICHARD {
            return self.talk(gift, actor::NPC_HYLIA_052_CHILD, None);
        }
        if let Some(&(_, shown, step)) = SHOWN.iter().find(|(of, ..)| *of == gift.item) {
            return self.shown(gift, shown, step);
        }
        let of = OUT_OF_SCOPE.iter().find(|(p, _)| gift.flow.starts_with(p));
        if let Some((_, kind)) = of {
            return Ok((Trigger::Skip(format!("out of scope: {kind}")), None));
        }
        if let Some((_, event, values, area)) = WON.iter().find(|(flow, ..)| *flow == gift.flow) {
            return self.won(gift, event, values, area.unwrap_or(gift.area));
        }
        if !gift.flow.starts_with(NPC) {
            let why = format!("no trigger: {} isn't an NPC", gift.flow);
            return Ok((Trigger::Skip(why), None));
        }
        self.talk(gift, gift.flow, None)
    }

    /// Beside `giver`, where the Banc folder of the gift's area places it,
    /// pressing `then` once the talk ends.
    pub(super) fn talk(
        &mut self,
        gift: &Gift,
        giver: &str,
        then: Option<&'static str>,
    ) -> Result<(Trigger, Option<bool>)> {
        let Some((map, pose)) = self.giver(giver, gift.area)? else {
            let why = format!("no trigger: {giver} isn't placed in {}", gift.area);
            return Ok((Trigger::Skip(why), None));
        };
        let child = placed::era(&map);
        // A giver there only past a quest step, as Malon at the ranch.
        let placed = self.placements(&map)?;
        let presence = placed
            .iter()
            .find(|p| p.name == giver)
            .and_then(|p| p.presence.clone());
        let mut steps = steps(gift);
        steps.extend(self.bring(presence.as_ref())?.0);
        let sold = (SOLD.iter()).find(|(flow, item, ..)| *flow == giver && *item == gift.item);
        let mut ready: Ready = sold.map_or(vec![], |s| s.2.iter().map(|v| v.to_string()).collect());
        let done = DONE.iter().filter(|(flow, ..)| *flow == gift.flow);
        ready.extend(done.map(|(_, flag, value)| format!("{flag}={value}")));
        let halted = HALTED.iter().find(|(flow, ..)| *flow == giver);
        let (at, face, halt) = match halted {
            Some((_, halt, values, link, him)) => {
                ready.extend(values.iter().map(|v| v.to_string()));
                let anchor = |label| anchor(self.romfs, &map, label);
                (anchor(link)?, anchor(him)?, Some(*halt))
            }
            None => (warp::landing(&pose, Side::Front), pose.at, None),
        };
        let trigger = Trigger::Talk {
            at,
            face,
            steps,
            ready,
            then,
            give: sold.map(|s| s.3),
            counter: false,
            halt,
            map,
        };
        Ok((trigger, child))
    }

    /// A trade: the event showing `shown` starts, played before the giver
    /// with `shown` in Link's hands.
    fn shown(
        &mut self,
        gift: &Gift,
        shown: &'static ItemName,
        step: Step,
    ) -> Result<(Trigger, Option<bool>)> {
        let Some((map, pose)) = self.standing(gift)? else {
            let why = format!("no trigger: {} isn't placed in {}", gift.giver, gift.area);
            return Ok((Trigger::Skip(why), None));
        };
        let (challenge, step) = zootr_ids::steps::named(step);
        let trigger = Trigger::Play {
            map: Some(map),
            event: format!("{challenge}_{step}"),
            steps: steps(gift),
            ready: vec![],
            give: Some(shown),
            melody: None,
            at: Some(warp::landing(&pose, Side::Front)),
        };
        Ok((trigger, placed::era(&map)))
    }

    /// The challenge's end, played beside the giver in `area` with `values`
    /// set.
    pub(super) fn won(
        &mut self,
        gift: &Gift,
        event: &str,
        values: &[String],
        area: &AreaName,
    ) -> Result<(Trigger, Option<bool>)> {
        let Some((map, pose)) = self.giver(gift.flow, area)? else {
            let why = format!("no trigger: {} isn't placed in {area}", gift.flow);
            return Ok((Trigger::Skip(why), None));
        };
        let child = placed::era(&map);
        let trigger = Trigger::Play {
            map: Some(map),
            event: event.into(),
            steps: steps(gift),
            ready: values.to_vec(),
            give: None,
            melody: None,
            at: Some(warp::landing(&pose, Side::Front)),
        };
        Ok((trigger, child))
    }

    /// Where `gift`'s giver stands in its area: the NPC [`DRAWN`] draws,
    /// the one its flow is named for, else the first its flow binds that
    /// the area places (Anju for her cuccos). Asked of any gift, planned
    /// or not.
    pub(super) fn standing(&mut self, gift: &Gift) -> Result<Option<(MapName, Pose)>> {
        // Whoever the opening binds stands for nothing it gives.
        if matches!(gift.how, How::Opening) {
            return Ok(None);
        }
        let drawn = drawn(gift).map(|&(_, giver, _)| giver.to_string());
        let flow = zootr_game::flows::load(self.romfs, gift.flow)
            .ok()
            .flatten();
        let bound = (flow.into_iter()).flat_map(|f| f.actors.into_iter().map(|a| a.name));
        let named = drawn
            .into_iter()
            .chain([gift.flow.to_string()])
            .chain(bound);
        for giver in named.filter(|n| n.starts_with(NPC)) {
            if let Some(found) = self.giver(&giver, gift.area)? {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }

    /// The map that places `giver` in `area`, and where.
    pub(super) fn giver(
        &mut self,
        giver: &str,
        area: &AreaName,
    ) -> Result<Option<(MapName, Pose)>> {
        let placed = placed::placements(self.romfs, giver)?;
        let maps = self.maps(area)?;
        let here = placed.into_iter().find(|(map, _)| maps.contains_key(map));
        Ok(here.map(|(map, p)| (map, p.pose)))
    }

    /// A song or a Great Fairy: the event that starts its scene.
    pub(super) fn play(&mut self, gift: &Gift) -> Result<(Trigger, Option<bool>)> {
        let Some(event) = self.event(gift)? else {
            let why = format!("no trigger: {} has no caller or event setting", gift.flow);
            return Ok((Trigger::Skip(why), None));
        };
        let scene = SCENES.iter().find(|(flow, _)| *flow == gift.flow);
        let area = scene.map_or(gift.area, |(_, area)| *area);
        let maps = self.maps(area)?;
        let has = |era| maps.keys().any(|m| placed::era(m) == Some(era));
        let child = match (gift.giver.starts_with(SHEIK), has(true), has(false)) {
            (true, _, _) => Some(false),
            (_, true, _) => Some(true),
            (_, false, true) => Some(false),
            _ => None,
        };
        let of_era = |era| maps.keys().find(|m| placed::era(m) == era);
        let map = of_era(child).or_else(|| of_era(None)).copied();
        let at = match &map {
            Some(map) => self.step_in(area, map, &event)?,
            None => None,
        };
        let trigger = Trigger::Play {
            map,
            ready: unheard(&event),
            event,
            steps: steps(gift),
            give: None,
            melody: None,
            at,
        };
        Ok((trigger, child))
    }

    /// Where in `map` of `area` Link steps in for `event` to start itself:
    /// the sensor area of its request actor nearest that actor.
    pub(super) fn step_in(
        &mut self,
        area: &AreaName,
        map: &MapName,
        event: &str,
    ) -> Result<Option<[f32; 3]>> {
        let Some(request) = placed::requested(self.romfs, event)?.remove(map) else {
            return Ok(None);
        };
        let Some(hash) = request.hash else {
            return Ok(None);
        };
        let sensors = lazy(&mut self.sensors, || gates::sensors(self.romfs))?;
        let areas = sensors.get(&hash).cloned().unwrap_or_default();
        let poses = &self.maps(area)?[map];
        let off = |at: &[f32; 3]| flat(*at, request.pose.at);
        let near = areas.iter().filter_map(|h| Some(poses.get(h)?.at));
        Ok(near.min_by(|a, b| off(a).total_cmp(&off(b))))
    }

    /// The event to play for `gift`: the flow its grant waits in, else the
    /// event that starts its scene in the flow a skip moves the grant to,
    /// else the one flow that starts only its scene, else the scene's own
    /// event.
    pub(super) fn event(&mut self, gift: &Gift) -> Result<Option<String>> {
        match gift.how {
            How::Later { caller, .. } => return Ok(Some(caller.to_string())),
            How::Pedestal => return Ok(Some(pedestal::PULL.to_string())),
            _ => {}
        }
        if let Some(event) = self.skipped_in(gift)? {
            return Ok(Some(event));
        }
        let all = &lazy(&mut self.catalogue, || Catalogue::load(self.romfs))?.0;
        let scene = all.iter().find(|c| c.name == gift.flow);
        let alone = |f: &&String| all.iter().filter(|c| c.flows.contains(*f)).count() == 1;
        let mut callers = scene.iter().flat_map(|c| &c.flows).filter(alone);
        if let (Some(only), None) = (callers.next(), callers.next()) {
            return Ok(Some(only.clone()));
        }
        Ok(self
            .events()?
            .contains_key(gift.flow.get())
            .then(|| gift.flow.to_string()))
    }

    /// The one event whose entry point, in the flow a cutscene skip moves
    /// `gift`'s grant to, starts its scene. Playing the scene alone grants
    /// what it always did: Sheik's Bolero, where the seed's grant was in
    /// the Fire sage's melody entry (the other machine, 2026-11-14).
    pub(super) fn skipped_in(&mut self, gift: &Gift) -> Result<Option<String>> {
        let Some(caller) = gift.caller() else {
            return Ok(None);
        };
        let Some(flow) = flows::load(self.romfs, caller)? else {
            return Ok(None);
        };
        let (plays, _) = gifts::scene_marks(&flow, gift.flow);
        let starts = |entry: &Option<String>| {
            entry.as_deref().is_some_and(|entry| {
                flows::reachable(&flow, entry)
                    .is_ok_and(|seen| plays.iter().any(|p| seen.contains(p)))
            })
        };
        let mut events = (self.events()?.iter())
            .filter(|(_, (f, entry))| f == caller && starts(entry))
            .map(|(name, _)| name);
        Ok(match (events.next(), events.next()) {
            (Some(only), None) => Some(only.clone()),
            _ => None,
        })
    }

    /// Every event the game can start by name, with its flow file and entry
    /// point.
    pub(super) fn events(&mut self) -> Result<&BTreeMap<String, rsdb::Runs>> {
        lazy(&mut self.events, || rsdb::events(self.romfs))
    }
}

#[cfg(test)]
mod tests {
    use super::super::Planned;
    use super::super::tests::{gift, planned, with_planner};
    use super::*;
    use crate::dev::hold::preset;
    use ounce_formats::vec3::dist;
    use zootr_edits::gifts::GIFTS;
    use zootr_game::known::{map, scene};

    /// The scene alone grants the vanilla song where a skip moved the grant
    /// to its caller.
    #[test]
    fn a_sheik_song_plays_the_event_its_skip_moves_the_grant_to() {
        let Some([p]) = planned([gift("Sheik in the Crater")]) else {
            return;
        };
        let Trigger::Play { event, at, .. } = p.trigger else {
            panic!("{:?}", p.trigger);
        };
        assert_eq!(event, flow::SAGE_OF_FIRE_MELODY_GET_FIRE);
        // The sensor area of its request actor, where his step starts it.
        let at = at.map(|[x, _, z]| (x.round(), z.round()));
        assert_eq!(at, Some((-5.0, -11.0)));
    }

    #[test]
    fn a_stones_scene_plays_in_the_map_it_stands_in() {
        let bosses = ["Queen Gohma", "King Dodongo", "Barinade"];
        let Some(planned) = planned(bosses.map(gift)) else {
            return;
        };
        let maps = [
            map::KOKIRI_FOREST_CHILD,
            map::DEATH_MOUNTAIN_TRAIL_CHILD,
            map::ZORA_FOUNTAIN_CHILD,
        ];
        for (p, map) in planned.iter().zip(maps) {
            assert_eq!(p.trigger.map(), Some(map), "{:?}", p.trigger);
        }
    }

    /// Granny only makes small talk until she's shown the mushroom.
    #[test]
    fn a_trade_plays_the_event_showing_its_item_starts() {
        let Some([p]) = planned([gift("Granny: Odd Mushroom")]) else {
            return;
        };
        let Trigger::Play { event, give, .. } = p.trigger else {
            panic!("{:?}", p.trigger);
        };
        assert_eq!(give, Some(item::ODD_MUSHROOM));
        let known = with_planner(|p| p.events().unwrap().contains_key(&event)).unwrap();
        assert!(known, "{event}");
    }

    /// The Colossus scene has no caller, so it's played itself.
    #[test]
    fn a_sheik_song_with_no_caller_plays_its_own_event() {
        let sheik = |at: &str| {
            let giver = format!("Sheik {at}");
            GIFTS.iter().find(|g| g.giver == giver).unwrap()
        };
        let Some([colossus, meadow]) = with_planner(|p| {
            ["at the Colossus", "in the Meadow"].map(|at| p.skipped_in(sheik(at)).unwrap())
        }) else {
            return;
        };
        assert_eq!(colossus, None);
        let meadow = meadow.unwrap();
        assert!(!meadow.starts_with("Dm_MelodyGet_"), "{meadow}");
        let own = with_planner(|p| p.event(sheik("at the Colossus")).unwrap());
        assert_eq!(own.unwrap().unwrap(), scene::MELODY_GET_SPILIT.get());
    }

    /// Every pull starts at the door's own event: only a seed with the door
    /// open gives in the swap after it.
    #[test]
    fn the_master_sword_a_boss_reward_and_the_race_play_their_own_event() {
        let spots = ["Master Sword pedestal", "Queen Gohma", "Running man's race"].map(gift);
        let Some(planned) = planned(spots) else {
            return;
        };
        let [sword, reward, race] = planned.map(|p| match p.trigger {
            Trigger::Play { event, ready, .. } => (event, ready),
            other => panic!("{other:?}"),
        });
        assert_eq!(sword.0, pedestal::PULL.get());
        assert_eq!(race.0, flow::SUB_EVENT_RUNNING_RACE_CLEAR.get());
        assert_eq!(race.1.len(), 1, "{:?}", race.1);
        for (event, _) in [sword, reward, race] {
            let known = with_planner(|p| p.events().unwrap().contains_key(&event)).unwrap();
            assert!(known, "{event}");
        }
    }

    #[test]
    fn the_beggar_is_sold_a_fish_and_richards_owner_finds_him_at_links_heels() {
        let Some([beggar, owner]) = planned(["Beggar", "Richard's Owner"].map(gift)) else {
            return;
        };
        let talk = |p: &Planned| match &p.trigger {
            Trigger::Talk { ready, give, .. } => (ready.clone(), *give),
            other => panic!("{other:?}"),
        };
        assert_eq!(talk(&beggar), (vec![], Some(item::BOTTLE_FISH)));
        let (ready, give) = talk(&owner);
        assert_eq!(give, None);
        assert!(ready.iter().all(|r| preset(r).1 == "true") && ready.len() == 2);
    }

    #[test]
    fn the_poe_collector_is_met_with_his_last_big_poe() {
        let sales = ["Poe collector", "Poe collector: 1000 points"];
        let Some(sales) = planned(sales.map(gift)) else {
            return;
        };
        for (p, points) in sales.iter().zip(["400", "900"]) {
            let Trigger::Talk {
                map, ready, give, ..
            } = &p.trigger
            else {
                panic!("{points}: {:?}", p.trigger);
            };
            assert_eq!(map, map::MARKET_ADULT);
            let set: Vec<_> = ready.iter().map(|e| preset(e)).collect();
            assert_eq!(set, [(flag::GHOST_SHOP_COUPON_NUM.get(), points)]);
            assert_eq!(*give, Some(item::BOTTLE_BIG_POE));
        }
    }

    #[test]
    fn the_rolling_goron_is_stopped_then_talked_to_from_his_gift_spot() {
        let Some([p]) = planned([gift("Rolling Goron")]) else {
            return;
        };
        let Trigger::Talk {
            map,
            at,
            face,
            ready,
            counter,
            halt,
            ..
        } = &p.trigger
        else {
            panic!("{:?}", p.trigger);
        };
        assert_eq!(map, map::GORON_CITY_CHILD);
        assert_eq!(halt.unwrap().hit, flag::GORON_CITY_BOMB_HITS_GORON006);
        assert!(!*counter, "Link walks into reach of him");
        // The anchors his bomb bag scene stands Link and him at.
        let near = |a: [f32; 3], b: [f32; 3]| dist(a, b) < 0.1;
        assert!(near(*at, [8.0, 109.6, -17.2]), "{at:?}");
        assert!(near(*face, [7.0, 109.6, -19.0]), "{face:?}");
        let set: Vec<_> = ready.iter().map(|e| preset(e)).collect();
        assert!(set.contains(&(flag::GORON_CITY_BOMB_HITS_GORON006, "false")));
    }

    #[test]
    fn the_lake_scientist_plays_his_dive_won_beside_him() {
        let Some([p]) = planned([gift("Lake Scientist")]) else {
            return;
        };
        let Trigger::Play {
            map,
            event,
            ready,
            at: Some([x, _, z]),
            ..
        } = &p.trigger
        else {
            panic!("{:?}", p.trigger);
        };
        assert_eq!(map.as_ref(), Some(map::HYRULE_FIELD_CHILD));
        assert_eq!(event, flow::NPC_HYLIA_045_CHILD_DIVING_CHALLENGE);
        assert_eq!(p.child, Some(true));
        // His placement is at (-174.5, 422.3): Link lands a step in front.
        assert!((x + 174.5).hypot(z - 422.3) < 2.0, "{x} {z}");
        let set: Vec<_> = ready.iter().map(|e| preset(e)).collect();
        assert_eq!(
            set,
            [
                (flag::NPC_HYLIA_045_HAS_DIVED.get(), "false"),
                (flag::NPC_HYLIA_045_DEPTH_OF_DIVING.get(), "9")
            ]
        );
    }

    #[test]
    fn malon_is_talked_to_at_the_ranch_then_the_ocarina_drawn() {
        let Some([p]) = planned([gift("Malon")]) else {
            return;
        };
        let Trigger::Talk {
            at: [x, _, z],
            steps,
            then,
            ..
        } = &p.trigger
        else {
            panic!("{:?}", p.trigger);
        };
        assert_eq!(*then, Some("Left"));
        // She comes to the ranch once the castle quest is past meeting her.
        assert!(
            steps.iter().any(|(q, _)| q == flow::GOTO_HYRULE_CASTLE),
            "{steps:?}"
        );
        // Her placement is at (-91.9, 245.4): Link lands a step in front.
        assert!((x + 91.9).hypot(z - 245.4) < 2.5, "{x} {z}");
    }

    #[test]
    fn the_windmill_man_is_talked_to_as_adult_then_the_ocarina_drawn() {
        let Some([storms]) = planned([gift("Windmill Man")]) else {
            return;
        };
        match &storms.trigger {
            Trigger::Talk { map, then, .. } => {
                assert_eq!(map, map::KAKARIKO_VILLAGE_ADULT);
                assert_eq!(*then, Some("Left"));
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(storms.child, Some(false));
    }
}
