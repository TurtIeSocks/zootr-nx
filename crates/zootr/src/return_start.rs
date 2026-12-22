//! Return to Start, shown to players as Warp (N64): from the System page, Link goes back to his age's
//! start, or to the entrance of the dungeon he's in. The hook picks where
//! from the table's starts ([`starts`]), then starts [`RETURN_EVENT`] in the
//! map change flow, which asks first ([`branch`]). Each age's start is the
//! seed's ([`Spawns`]): Link's house and the Temple of Time unless spawns
//! shuffle. A seed has it while its setting is on
//! ([`crate::settings::Setting::ReturnToStart`]), as every randomizer does.

use std::sync::LazyLock;

use anyhow::{Context, Result};
use ounce_formats::{EntryPoint, EventKind, Flowchart, Params, Value};
use ounce_romfs::Romfs;
use zootr_hook::starts::{self, Arrival, Doorway, From, StartSpec};
use zootr_hook::{ARG_ASK, ARG_WARP, RETURN_EVENT};

use crate::entrances::{DUNGEONS, Spawns, boss};
use crate::flows::{self, BANC_CHANGE, Model, Rewrites, events, set, switch};
use crate::known::{Name, field, flag, flow, map, scene};
use crate::logic::rooms_past_boss_door;
use crate::rsdb;
use crate::steps::{BANC, IS_BOOL, arg, when};
use crate::text::{Copies, CopyLine, Says};
use crate::world::Era;

/// Each age as the spoiler names it, in [`Era::BOTH`]'s order.
const AGES: [&str; 2] = ["Child", "Adult"];
/// Where the warp songs boot Link in, which a warp to a start does too.
#[cfg(test)]
const WARP_ARRIVE: &Name = scene::OCARINA_WARP_ARRIVE;
/// Where an exit boots Link in, as the dev teleport does.
const EXIT_ARRIVE: &Name = scene::SY_BANC_CHANGE_ARRIVE;
/// The maps with no arrival of their own: the tower's collapse and the
/// final battle. The warp is refused there.
const REFUSED: [&Name; 2] = [map::CRUMBLING_GANON_CASTLE, map::FINAL_BATTLE_FIELD];

/// The warp songs' flow, whose prompt and warp the event copies.
const OCARINA: &Name = scene::SY_OCARINA;
const TALK: (&Name, &Name) = (field::SYSTEM_TEXT_NPC, flow::EVENT_TALK);
const CHOICE: (&Name, &Name) = (field::GAME_SYSTEM_ACTOR, flow::EVENT_QUERY_TALK_CHOICE2);
/// The prompt's file, and its line and choices there.
pub(crate) static TEXT: LazyLock<String> =
    LazyLock::new(|| format!("EventFlowMsg/{}", OCARINA.get()));
const PROMPT: &str = "Rando_ReturnToStart";
/// Each start's prompt, naming where it goes, in [`starts`]' order: its
/// line's label, its message ID and what it says with vanilla spawns. The
/// ages' lines say the seed's starts ([`captions`]).
static PROMPTS: LazyLock<Vec<(String, String, String)>> = LazyLock::new(|| {
    let dungeon = |label: &str| {
        let the = if label.contains("'s ") { "" } else { "the " };
        format!("the entrance of {the}{label}")
    };
    let vanilla = Spawns::default();
    let ages = Era::BOTH.map(|era| vanilla.of(era).name.clone());
    let places = ages
        .into_iter()
        .chain(DUNGEONS.iter().map(|d| dungeon(d.label)));
    let prompt = |(i, place): (usize, String)| {
        let label = format!("{PROMPT}_{i:02}");
        let id = format!("{}:{label}", *TEXT);
        (label, id, says(&place))
    };
    places.enumerate().map(prompt).collect()
});

/// A prompt asking to go to `place`.
fn says(place: &str) -> String {
    format!("Return to {place}?")
}
/// Yes and No, as numbered lines the prompt's choices name, copied from the
/// file's own Warp and Cancel.
const YES: (i32, &str, &str) = (91, "Yes.", "0002");
const NO: (i32, &str, &str) = (92, "No.", "0001");
/// The System page's guide for the warp's button.
const GUIDE_TEXT: &str = "LayoutMsg/MenuOverlay_00";
pub(crate) const GUIDE: &str = "Guide_";
const LABEL: &str = "Warp (N64)";

/// Every start: each age's (`spawns`'), then each dungeon's entrance
/// inside, and the maps that refuse.
pub fn starts(spawns: &Spawns) -> Vec<StartSpec<'_>> {
    [seed_starts(spawns), fixed_starts()].concat()
}

/// The starts each seed writes in its table: each age's, which shuffled
/// spawns change.
pub fn seed_starts(spawns: &Spawns) -> Vec<StartSpec<'_>> {
    let from = [From::Child, From::Adult];
    (from.into_iter().zip(Era::BOTH).enumerate())
        .map(|(i, (from, era))| {
            let start = spawns.of(era);
            let to = Arrival {
                map: start.map.as_str(),
                spot: start.spot.as_str(),
                boot: start.boot().get(),
                ask: PROMPTS[i].1.as_str(),
                warp: start.warp,
            };
            StartSpec { from, to: Some(to) }
        })
        .collect()
}

/// The starts a seed's table holds, as the hook reads them: each age's,
/// and which dungeon's boss door leads to each boss's room
/// ([`crate::entrances::boss::led_from`]).
pub fn seed_bytes(spawns: &Spawns, doors: &[u8]) -> Vec<u8> {
    starts::bytes(&seed_starts(spawns), doors)
}

/// The starts the patch writes once, after the third far room's code: each
/// dungeon's way back and the maps that refuse, the same in every seed. The
/// dungeons come first, in [`DUNGEONS`]' order: the seed's doors count on it.
/// The table's room has none to spare for them.
pub fn fixed_starts() -> Vec<StartSpec<'static>> {
    let ages = AGES.len();
    let dungeons = DUNGEONS.iter().enumerate().map(|(i, d)| {
        let to = Arrival {
            map: d.node.get(),
            spot: d.inside.get(),
            boot: EXIT_ARRIVE.get(),
            ask: PROMPTS[ages + i].1.as_str(),
            warp: false,
        };
        let door = Doorway {
            rooms: rooms_past_boss_door(d.node),
            line: boss::line(i).unwrap_or_default(),
        };
        (From::Map(d.node.get(), door), Some(to))
    });
    let refused = REFUSED.map(|m| (From::Map(m.get(), Doorway::default()), None));
    (dungeons.chain(refused))
        .map(|(from, to)| StartSpec { from, to })
        .collect()
}

/// Where each age's Return to Start lands, for the spoiler.
pub fn spoiler(spawns: &Spawns) -> Vec<(String, String)> {
    (AGES.into_iter().zip(Era::BOTH))
        .map(|(age, era)| (age.into(), spawns.of(era).name.clone()))
        .collect()
}

/// Add [`RETURN_EVENT`] to the map change flow: the prompt, then on Yes a
/// warp-song map change when the hook passes `ZootrWarp`, else the flow's
/// own map change, both to the start the hook passes as the map change's
/// arguments. No ends the event. With the warp not `on`, only what the
/// rescue and the autosave run there, which every seed has.
pub fn branch(romfs: &Romfs, rewrites: &mut Rewrites, on: bool) -> Result<()> {
    let ocarina = flows::timeline(romfs, OCARINA)?;
    let models = Models::of(&ocarina)?;
    flows::edit(romfs, rewrites, BANC, |flow| {
        let go = land(flow, &models)?;
        crate::rescue::entries(flow, go, &models)?;
        crate::autosave::entry(flow)?;
        if on {
            ask(flow, &models, go)?;
            crate::start_card::entry(romfs, flow)?;
        }
        Ok(())
    })
}

/// [`branch`]'s event rows: the map change's own.
pub fn event(events: &mut rsdb::Events, on: bool) -> Result<()> {
    if on {
        events.copy(&arg(RETURN_EVENT), BANC)?;
        crate::start_card::event(events)?;
    }
    crate::rescue::events(events)?;
    crate::autosave::events(events)
}

/// The prompt's lines, each age's naming `spawns`' start, the System page's
/// guide and the card's words, in every language. With the warp not `on`,
/// the rescue's line alone.
pub fn captions(spawns: &Spawns, on: bool) -> Vec<Copies<'static>> {
    if !on {
        let new = vec![crate::rescue::caption()];
        return vec![Copies { file: &TEXT, new }];
    }
    let line = |label: String, source: &str, says: &str| CopyLine {
        label,
        sources: vec![source.into()],
        says: Says::Text(says.into()),
    };
    let choice = |(n, says, source): (i32, &str, &str)| line(format!("{n:04}"), source, says);
    vec![
        Copies {
            file: &TEXT,
            new: (PROMPTS.iter().enumerate())
                .map(|(i, (label, _, vanilla))| {
                    let says = match Era::BOTH.get(i) {
                        Some(&era) => self::says(&spawns.of(era).name),
                        None => vanilla.clone(),
                    };
                    line(label.clone(), "Talk_07", &says)
                })
                .chain([choice(YES), choice(NO), crate::rescue::caption()])
                .collect(),
        },
        Copies {
            file: GUIDE_TEXT,
            new: vec![line(format!("{GUIDE}Warp"), &format!("{GUIDE}Back"), LABEL)],
        },
        crate::start_card::captions(),
    ]
}

/// The warp songs' events the branch copies.
pub(crate) struct Models {
    talk: Model,
    /// A talk with no choice, waiting for A.
    pub(crate) plain: Model,
    choice: Model,
    warp: Model,
}

impl Models {
    pub(crate) fn of(ocarina: &Flowchart) -> Result<Self> {
        let asks = |(_, p): &(u16, &Params)| holds(p, field::CHOICE_NUMBER, Value::Int(vec![2]));
        let found = events(ocarina, TALK).into_iter().find(asks);
        let talk = found
            .with_context(|| format!("{OCARINA} asks no two-way choice"))?
            .0;
        let choice =
            switch(ocarina, CHOICE).with_context(|| format!("{OCARINA} reads no choice"))?;
        let items =
            |(_, p): &(u16, &Params)| holds(p, field::IS_ITEM_WARP, Value::Bool(vec![true]));
        let warp = events(ocarina, BANC_CHANGE).into_iter().find(items);
        let warp = warp.with_context(|| format!("{OCARINA} has no warp"))?.0;
        let plain = |(_, p): &(u16, &Params)| {
            holds(p, field::CHOICE_NUMBER, Value::Int(vec![0]))
                && holds(p, field::IS_WAIT_END, Value::Bool(vec![true]))
                && holds(p, field::IS_OVERRIDE_STYLE, Value::Bool(vec![false]))
        };
        let plain = events(ocarina, TALK).into_iter().find(plain);
        let plain = plain
            .with_context(|| format!("{OCARINA} has no plain talk"))?
            .0;
        Ok(Self {
            talk: flows::model(ocarina, TALK, talk)?,
            plain: flows::model(ocarina, TALK, plain)?,
            choice: flows::model(ocarina, CHOICE, choice)?,
            warp: flows::model(ocarina, BANC_CHANGE, warp)?,
        })
    }
}

/// Whether `params` sets `key` to `value`.
fn holds(params: &Params, key: &Name, value: Value) -> bool {
    params.iter().any(|(k, v)| k == key.get() && *v == value)
}

/// Add the map change to where the hook says, and return where it starts.
fn land(flow: &mut Flowchart, models: &Models) -> Result<u16> {
    let entry = (flow.entry_points.iter())
        .find(|e| e.name == flag::ENTRY_POINT0.get())
        .and_then(|e| e.main)
        .with_context(|| format!("{BANC} has no {}", flag::ENTRY_POINT0))?;
    let asks = switch(flow, IS_BOOL).with_context(|| format!("{BANC} never asks {IS_BOOL:?}"))?;
    let asks = flows::model(flow, IS_BOOL, asks)?;
    let mut params = models.warp.params.clone();
    for key in [
        field::NEXT_BANC,
        field::NEXT_START_POS,
        field::BOOT_EVENT_NAME,
    ] {
        set(&mut params, key, Value::Argument(key.to_string()))?;
    }
    let (actor, action) = flow.action(&models.warp.actor, models.warp.name);
    let warp = flow.push(EventKind::Action {
        next: None,
        actor,
        action,
        params,
    });
    when(flow, &asks, ARG_WARP, warp, entry)
}

/// Add [`RETURN_EVENT`]: the prompt, then `go` on Yes.
fn ask(flow: &mut Flowchart, models: &Models, go: u16) -> Result<()> {
    // Case 0 is the first choice, Yes. No has no case, so it ends the event.
    let (actor, query) = flow.query(&models.choice.actor, models.choice.name);
    let choice = flow.push(EventKind::Switch {
        actor,
        query,
        params: models.choice.params.clone(),
        cases: vec![(0, go)],
    });
    let mut params = models.talk.params.clone();
    set(
        &mut params,
        field::MESSAGE_ID,
        Value::Argument(arg(ARG_ASK)),
    )?;
    set(&mut params, field::CHOICE_LABEL1, Value::Int(vec![YES.0]))?;
    set(&mut params, field::CHOICE_LABEL2, Value::Int(vec![NO.0]))?;
    let (actor, action) = flow.action(&models.talk.actor, models.talk.name);
    let talk = flow.push(EventKind::Action {
        next: Some(choice),
        actor,
        action,
        params,
    });
    flow.entry_points.push(EntryPoint {
        name: arg(RETURN_EVENT),
        main: Some(talk),
        vars: vec![],
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entrances::Role;
    use crate::game::dev_dump;
    use zootr_hook::starts::{bytes, find};

    /// The map change flow with the warp's entry.
    fn branched(romfs: &Romfs) -> Flowchart {
        let mut rewrites = Rewrites::new();
        branch(romfs, &mut rewrites, true).unwrap();
        let flow = Flowchart::parse(&rewrites[&flows::rel(BANC)])
            .unwrap()
            .unwrap();
        assert_eq!(Flowchart::parse(&flow.to_bytes()).unwrap().unwrap(), flow);
        flow
    }

    fn params(flow: &Flowchart, at: u16) -> &Params {
        flows::params_of(&flow.events[at as usize].kind).unwrap()
    }

    fn value<'a>(flow: &'a Flowchart, at: u16, key: &Name) -> &'a Value {
        &params(flow, at)
            .iter()
            .find(|(k, _)| k == key.get())
            .unwrap()
            .1
    }

    #[test]
    fn the_rescue_skips_the_prompt_then_tells_link_once_back() {
        let Some(romfs) = dev_dump() else { return };
        let flow = branched(&romfs);
        let entry = |name: &[u8]| {
            let e = flow.entry_points.iter().find(|e| e.name == arg(name));
            e.and_then(|e| e.main).unwrap()
        };
        let talk = entry(RETURN_EVENT);
        let EventKind::Action {
            next: Some(choice), ..
        } = flow.events[talk as usize].kind
        else {
            panic!("the prompt goes on to its choice")
        };
        let EventKind::Switch { ref cases, .. } = flow.events[choice as usize].kind else {
            panic!("the choice is a switch")
        };
        let [(0, go)] = cases[..] else {
            panic!("{cases:?}")
        };
        use zootr_hook::rescue::{EVENT, TOLD};
        assert_eq!(entry(EVENT), go, "the rescue starts at Yes");
        let told = entry(TOLD);
        assert_eq!(
            value(&flow, told, field::MESSAGE_ID),
            &flows::string(&format!("{}:Rando_Rescued", *TEXT))
        );
        assert_eq!(
            value(&flow, told, field::CHOICE_NUMBER),
            &Value::Int(vec![0])
        );
        assert_eq!(
            value(&flow, told, field::IS_WAIT_END),
            &Value::Bool(vec![true])
        );
        let EventKind::Action { next, .. } = flow.events[told as usize].kind else {
            panic!("the message is a talk")
        };
        assert_eq!(next, None, "the message ends the event");
    }

    #[test]
    fn the_warp_asks_then_lands_as_a_warp_song_or_through_the_map_change() {
        let Some(romfs) = dev_dump() else { return };
        let flow = branched(&romfs);
        let entry = |name: &str| {
            let e = flow.entry_points.iter().find(|e| e.name == name);
            e.and_then(|e| e.main).unwrap()
        };
        let talk = entry(&arg(RETURN_EVENT));
        assert_eq!(
            value(&flow, talk, field::MESSAGE_ID),
            &Value::Argument(arg(ARG_ASK)),
            "the hook names the prompt"
        );
        let EventKind::Action {
            next: Some(choice), ..
        } = flow.events[talk as usize].kind
        else {
            panic!("the prompt goes on to its choice")
        };
        let EventKind::Switch { ref cases, .. } = flow.events[choice as usize].kind else {
            panic!("the choice is a switch")
        };
        let [(0, go)] = cases[..] else {
            panic!("only Yes goes on: {cases:?}")
        };
        let EventKind::Switch { ref cases, .. } = flow.events[go as usize].kind else {
            panic!("Yes asks how to land")
        };
        assert_eq!(
            value(&flow, go, field::BOOL_VALUE),
            &Value::Argument(arg(ARG_WARP))
        );
        let [(0, warp), (1, exit)] = cases[..] else {
            panic!("{cases:?}")
        };
        assert_eq!(
            exit,
            entry(flag::ENTRY_POINT0.get()),
            "an exit lands as the map change does"
        );
        assert_eq!(
            value(&flow, warp, field::IS_ITEM_WARP),
            &Value::Bool(vec![true])
        );
        for key in [
            field::NEXT_BANC,
            field::NEXT_START_POS,
            field::BOOT_EVENT_NAME,
        ] {
            assert_eq!(value(&flow, warp, key), &Value::Argument(key.to_string()));
        }
    }

    /// Where Return to Start sends Link from `map` at an age, as the game
    /// reads it: the patch's fixed starts, then the seed's for `spawns`.
    fn lookup_in(
        spawns: &Spawns,
        map: &[u8],
        child: bool,
    ) -> Option<(&'static [u8], Arrival<'static, [u8]>)> {
        lookup_from(spawns, map, None, &[], child)
    }

    /// [`lookup_in`] with Link in a dungeon room, and the seed's `doors`.
    fn lookup_from(
        spawns: &Spawns,
        map: &[u8],
        link: Option<(u8, [f32; 3])>,
        doors: &[u8],
        child: bool,
    ) -> Option<(&'static [u8], Arrival<'static, [u8]>)> {
        let fixed = bytes(&fixed_starts(), &[]).leak();
        let seed = seed_bytes(spawns, doors).leak();
        find(fixed, seed, map, link, child)
    }

    /// [`lookup_in`] with vanilla spawns.
    fn lookup(map: &[u8], child: bool) -> Option<(&'static [u8], Arrival<'static, [u8]>)> {
        lookup_in(&Spawns::default(), map, child)
    }

    #[test]
    fn the_seed_writes_only_the_ages_starts() {
        let spawns = Spawns::default();
        assert_eq!(seed_starts(&spawns).len(), 2);
        let all = seed_starts(&spawns).len() + fixed_starts().len();
        assert_eq!(all, starts(&spawns).len());
    }

    #[test]
    fn each_age_warps_to_its_vanilla_start() {
        let (_, child) = lookup(map::HYRULE_FIELD_CHILD.get().as_bytes(), true).unwrap();
        assert_eq!(child.map, map::KOKIRI_FOREST_CHILD.get().as_bytes());
        assert_eq!(child.spot, field::RETURN_FROM_DREAM_WORLD.get().as_bytes());
        assert!(child.warp);
        let (_, adult) = lookup(map::HYRULE_FIELD_ADULT.get().as_bytes(), false).unwrap();
        let vanilla = Spawns::default().adult;
        assert_eq!(adult.map, vanilla.map.as_bytes());
        assert_eq!(adult.spot, vanilla.spot.as_bytes());
        assert_eq!(adult.boot, WARP_ARRIVE.get().as_bytes());
    }

    /// Made-up rolled starts: the child's an exit's arrival, the adult's a
    /// warp's.
    fn rolled() -> Spawns {
        let start = |map: &str, spot: &str, warp, name: &str| crate::entrances::Start {
            map: map.into(),
            spot: spot.into(),
            warp,
            name: name.into(),
        };
        Spawns {
            child: start("FakeLake_Child", "FakeShore", false, "Fake Lake"),
            adult: start("FakeHill_Adult", "FakePad", true, "Fake Hill"),
        }
    }

    #[test]
    fn each_age_warps_to_its_rolled_start_as_its_arrival_lands() {
        let spawns = rolled();
        let field = map::HYRULE_FIELD_CHILD.get().as_bytes();
        let (_, child) = lookup_in(&spawns, field, true).unwrap();
        assert_eq!(
            (child.map, child.spot),
            (&b"FakeLake_Child"[..], &b"FakeShore"[..])
        );
        assert_eq!(child.boot, EXIT_ARRIVE.get().as_bytes());
        assert!(!child.warp);
        let field = map::HYRULE_FIELD_ADULT.get().as_bytes();
        let (_, adult) = lookup_in(&spawns, field, false).unwrap();
        assert_eq!(
            (adult.map, adult.spot),
            (&b"FakeHill_Adult"[..], &b"FakePad"[..])
        );
        assert_eq!(adult.boot, WARP_ARRIVE.get().as_bytes());
        assert!(adult.warp);
        // A dungeon still goes to its own entrance.
        let deku = DUNGEONS[0].node.get().as_bytes();
        let (_, to) = lookup_in(&spawns, deku, true).unwrap();
        assert_eq!(to.map, deku);
    }

    #[test]
    fn each_age_prompt_names_the_seed_start() {
        let copies = &captions(&rolled(), true)[0];
        let says = |i: usize| {
            let line = copies.new.iter().find(|l| l.label == PROMPTS[i].0).unwrap();
            match &line.says {
                Says::Text(t) => t.clone(),
                _ => panic!("the prompt is plain text"),
            }
        };
        assert_eq!(says(0), "Return to Fake Lake?");
        assert_eq!(says(1), "Return to Fake Hill?");
        assert_eq!(says(2), "Return to the entrance of the Deku Tree?");
        let vanilla = &captions(&Spawns::default(), true)[0];
        let first = vanilla
            .new
            .iter()
            .find(|l| l.label == PROMPTS[0].0)
            .unwrap();
        assert!(matches!(&first.says, Says::Text(t) if t == "Return to Link's house?"));
    }

    #[test]
    fn every_dungeon_goes_to_its_own_entrance_at_either_age() {
        for d in &DUNGEONS {
            let map = d.node.get().as_bytes();
            for child in [true, false] {
                let (_, to) = lookup(map, child).unwrap();
                assert_eq!(
                    (to.map, to.spot),
                    (map, d.inside.get().as_bytes()),
                    "{}",
                    d.id
                );
                assert_eq!(to.boot, EXIT_ARRIVE.get().as_bytes());
                assert!(!to.warp);
            }
        }
    }

    /// The Deku Tree's boss door leads to King Dodongo, and his to Gohma.
    #[test]
    fn a_boss_room_goes_to_the_entrance_of_the_dungeon_link_came_from() {
        if dev_dump().is_none() {
            return;
        }
        let doors = [1, 0, 2, 3, 4, 5, 6, 7];
        for (d, dungeon) in DUNGEONS.iter().enumerate().take(doors.len()) {
            let map = dungeon.node.get().as_bytes();
            let from = |room, at| {
                let link = Some((room, at));
                let (asks, to) = lookup_from(&Spawns::default(), map, link, &doors, true).unwrap();
                (to.map, [asks, to.ask].concat())
            };
            // Where he lands on each side of the door.
            let [hall, inside] = [Role::Into(d), Role::OutOf(d)].map(boss::lands);
            let past = rooms_past_boss_door(dungeon.node);
            assert_eq!(from(0, hall).0, map, "{}", dungeon.id);
            assert_eq!(from(past[0], hall).0, map, "{}'s hallway", dungeon.id);
            for &room in past {
                let door = usize::from(doors[d]);
                let prompt = PROMPTS[AGES.len() + door].1.as_bytes().to_vec();
                let there = DUNGEONS[door].node.get().as_bytes();
                assert_eq!(from(room, inside), (there, prompt), "{}", dungeon.id);
            }
        }
    }

    #[test]
    fn each_prompt_names_where_it_goes_and_fits_a_request() {
        let says = |map: &Name, child| {
            let (asks, to) = lookup(map.get().as_bytes(), child).unwrap();
            let ask = [asks, to.ask].concat();
            let p = PROMPTS.iter().find(|p| p.1.as_bytes() == ask).unwrap();
            p.2.as_str()
        };
        assert_eq!(
            says(map::HYRULE_FIELD_CHILD, true),
            "Return to Link's house?"
        );
        assert_eq!(
            says(map::HYRULE_FIELD_ADULT, false),
            "Return to the Temple of Time?"
        );
        let [deku, dodongo] = [0, 1].map(|i| says(DUNGEONS[i].node, true));
        assert_eq!(deku, "Return to the entrance of the Deku Tree?");
        assert_eq!(dodongo, "Return to the entrance of Dodongo's Cavern?");
        for (_, id, _) in PROMPTS.iter() {
            assert!(id.len() < zootr_hook::NAME, "{id} fits the request's text");
        }
    }

    #[test]
    fn the_collapse_and_the_final_battle_refuse() {
        for m in REFUSED {
            assert_eq!(lookup(m.get().as_bytes(), false), None, "{m}");
        }
    }
}
