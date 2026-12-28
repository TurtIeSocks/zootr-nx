//! What Return to Start ([`crate::return_start`]) adds to the game: the event
//! the hook starts, which asks before it warps, its rows and its lines.

use anyhow::Result;
use ounce_formats::{EventKind, Flowchart, Value};
use zootr_hook::{ARG_ASK, ARG_DUNGEON, ARG_WARP, RETURN_EVENT};

use crate::blue_warps::{self, IS_CHILD};
use crate::entrances::{Spawns, Start};
use crate::flows::{self, Model, Rewrites};
use crate::known::{entry, field, scene};
use crate::ocarina::{Models, TEXT};
use crate::return_start::{PROMPTS, says};
use crate::rolled_warps::landing;
use crate::rsdb;
use crate::settings::NewGame;
use crate::start_card;
use crate::steps::{BANC, IS_BOOL, arg, when};
use crate::text::{Copies, CopyLine, GUIDE, HEADER_TEXT, Says};
use crate::world::Era;

/// Yes and No, as numbered lines the prompt's choices name, copied from the
/// file's own Warp and Cancel.
const YES: (i32, &str, &str) = (91, "Yes.", "0002");
const NO: (i32, &str, &str) = (92, "No.", "0001");
/// The numbered line of the choice a dungeon's prompt has between the two:
/// the age's own start.
const fn home(era: Era) -> i32 {
    match era {
        Era::Child => 93,
        Era::Adult => 94,
    }
}
/// The System page's guide for the warp's button.
const LABEL: &str = "Warp (N64)";

/// Add [`RETURN_EVENT`] to the map change flow: the prompt, then on Yes a
/// warp-song map change when the hook passes `ZootrWarp`, else the flow's
/// own map change, both to the start the hook passes as the map change's
/// arguments. No ends the event. In a dungeon (`ZootrDungeon`) a third
/// choice goes to the age's start, for a Link its entrance can't let out.
/// With no warp in `new_game`, only what the
/// rescue and the autosave run there, which every seed has.
pub fn branch(rewrites: &mut Rewrites, spawns: &Spawns, new_game: &NewGame) -> Result<()> {
    let romfs = rewrites.romfs();
    let ocarina = flows::timeline(romfs, scene::SY_OCARINA)?;
    let models = Models::of(&ocarina)?;
    let is_child = Model::first(&flows::timeline(romfs, blue_warps::FLOW)?, IS_CHILD)?;
    rewrites.edit(BANC, |flow| {
        let go = land(flow, &models)?;
        crate::rescue::entries(flow, go, &models)?;
        crate::autosave::entry(flow)?;
        if new_game.returns() {
            let pick = pick(flow, &models, go, spawns, &is_child)?;
            ask(flow, &models, go, pick)?;
            start_card::entries(romfs, flow, &start_card::cards(new_game))?;
        }
        Ok(())
    })
}

/// [`branch`]'s event rows: the map change's own.
pub fn event(events: &mut rsdb::Events, new_game: &NewGame) -> Result<()> {
    if new_game.returns() {
        events.copy(&arg(RETURN_EVENT), BANC)?;
        start_card::events(events, &start_card::cards(new_game))?;
    }
    crate::rescue::events(events)?;
    crate::autosave::events(events)
}

/// The prompt's lines, each age's naming `spawns`' start, the System page's guide
/// and the cards' words, in every language. With no warp in `new_game`, the
/// rescue's line alone.
pub fn captions(spawns: &Spawns, new_game: &NewGame) -> Vec<Copies<'static>> {
    if !new_game.returns() {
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
                .map(|(i, prompt)| {
                    let says = match Era::BOTH.get(i) {
                        Some(&era) => says(&spawns.of(era).name),
                        None => prompt.says.clone(),
                    };
                    line(prompt.label.clone(), "Talk_07", &says)
                })
                .chain(Era::BOTH.map(|era| {
                    let to = format!("To {}.", spawns.of(era).name);
                    choice((home(era), &to, YES.2))
                }))
                .chain([choice(YES), choice(NO), crate::rescue::caption()])
                .collect(),
        },
        Copies {
            file: HEADER_TEXT,
            new: vec![line(format!("{GUIDE}Warp"), &format!("{GUIDE}Back"), LABEL)],
        },
        start_card::captions(&start_card::cards(new_game)),
    ]
}

/// Add the map change to where the hook says, and return where it starts.
fn land(flow: &mut Flowchart, models: &Models) -> Result<u16> {
    let entry = flow.start(entry::ENTRY_POINT0)?;
    let asks = Model::first(flow, IS_BOOL)?;
    let given = [
        field::NEXT_BANC,
        field::NEXT_START_POS,
        field::BOOT_EVENT_NAME,
    ]
    .map(|key| (key, Value::Argument(key.to_string())));
    let warp = models.warp.push(flow, given, None)?;
    when(flow, &asks, ARG_WARP, warp, entry)
}

/// Add [`RETURN_EVENT`]: a dungeon's prompt at `pick`, anywhere else the
/// one that has `go` on Yes.
fn ask(flow: &mut Flowchart, models: &Models, go: u16, pick: u16) -> Result<()> {
    let labels = [YES.0, NO.0];
    let plain = prompt(flow, models, models.choice.name, &labels, vec![go])?;
    let asks = Model::first(flow, IS_BOOL)?;
    let main = when(flow, &asks, ARG_DUNGEON, pick, plain)?;
    flow.add_entry(arg(RETURN_EVENT), main)
}

/// Add a dungeon's prompts, one an age: `go` on Yes, or the age's start of
/// `spawns`. Returns where they start.
fn pick(
    flow: &mut Flowchart,
    models: &Models,
    go: u16,
    spawns: &Spawns,
    is_child: &Model,
) -> Result<u16> {
    let mut asks = |era| {
        let to: &Start = spawns.of(era);
        let start = models.warp.push(flow, landing(to), None)?;
        let labels = [YES.0, home(era), NO.0];
        let query = entry::EVENT_QUERY_TALK_CHOICE3.get();
        prompt(flow, models, query, &labels, vec![go, start])
    };
    let (child, adult) = (asks(Era::Child)?, asks(Era::Adult)?);
    is_child.ask(flow, [], child, adult)
}

/// Push the prompt the hook names with the choices `labels`, which `query`
/// reads, going on to `goes` by choice. The rest, No, end the event: they
/// have no case.
fn prompt(
    flow: &mut Flowchart,
    models: &Models,
    query: &str,
    labels: &[i32],
    goes: Vec<u16>,
) -> Result<u16> {
    let (actor, query) = flow.query(&models.choice.actor, query);
    let choice = flow.push(EventKind::Switch {
        actor,
        query,
        params: models.choice.params.clone(),
        cases: (0..).zip(goes).collect(),
    });
    let keys = [
        field::CHOICE_LABEL1,
        field::CHOICE_LABEL2,
        field::CHOICE_LABEL3,
    ];
    let int = |n| Value::Int(vec![n]);
    let sets = [
        (field::MESSAGE_ID, Value::Argument(arg(ARG_ASK))),
        (field::CHOICE_NUMBER, int(labels.len() as i32)),
    ];
    let labels = keys.into_iter().zip(labels.iter().map(|&n| int(n)));
    models
        .talk
        .push(flow, sets.into_iter().chain(labels), Some(choice))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entrances::fixture::rolled;
    use crate::game::dev_dump;
    use crate::known::Name;
    use crate::settings::{Setting, Words};
    use ounce_romfs::Romfs;

    fn warps() -> NewGame {
        NewGame {
            on: Words::of([Setting::ReturnToStart]),
            ..Default::default()
        }
    }

    /// The map change flow with the warp's entry.
    fn branched(romfs: &Romfs) -> Flowchart {
        let mut rewrites = Rewrites::new(romfs);
        branch(&mut rewrites, &Spawns::default(), &warps()).unwrap();
        let flow = Flowchart::parse(&rewrites[&flows::rel(BANC)])
            .unwrap()
            .unwrap();
        assert_eq!(Flowchart::parse(&flow.to_bytes()).unwrap().unwrap(), flow);
        flow
    }

    fn value<'a>(flow: &'a Flowchart, at: u16, key: &Name) -> &'a Value {
        flows::held_at(flow, at, key).unwrap()
    }

    #[test]
    fn the_rescue_skips_the_prompt_then_tells_link_once_back() {
        let Some(romfs) = dev_dump() else { return };
        let flow = branched(&romfs);
        let entry = |name: &[u8]| flow.start(&arg(name)).unwrap();
        let talk = flow.case(entry(RETURN_EVENT), EventKind::NO).unwrap();
        let EventKind::Action {
            next: Some(choice), ..
        } = flow.events[talk as usize].kind
        else {
            panic!("the prompt goes on to its choice")
        };
        let EventKind::Switch { ref cases, .. } = flow.events[choice as usize].kind else {
            panic!("the choice is a switch")
        };
        let [(EventKind::YES, go)] = cases[..] else {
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
        let next = flow.next(told);
        assert_eq!(next, None, "the message ends the event");
    }

    #[test]
    fn the_warp_asks_then_lands_as_a_warp_song_or_through_the_map_change() {
        let Some(romfs) = dev_dump() else { return };
        let flow = branched(&romfs);
        let entry = |name: &str| flow.start(name).unwrap();
        let talk = flow.case(entry(&arg(RETURN_EVENT)), EventKind::NO).unwrap();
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
        let [(EventKind::YES, go)] = cases[..] else {
            panic!("only Yes goes on: {cases:?}")
        };
        let EventKind::Switch { ref cases, .. } = flow.events[go as usize].kind else {
            panic!("Yes asks how to land")
        };
        assert_eq!(
            value(&flow, go, field::BOOL_VALUE),
            &Value::Argument(arg(ARG_WARP))
        );
        let [(EventKind::YES, warp), (EventKind::NO, exit)] = cases[..] else {
            panic!("{cases:?}")
        };
        assert_eq!(
            exit,
            entry(entry::ENTRY_POINT0.get()),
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

    /// Yes goes on as anywhere else, the second choice to the seed's start
    /// for the age Link is, and No, the third, ends the event.
    #[test]
    fn a_dungeons_prompt_offers_its_entrance_or_the_ages_start() {
        let Some(romfs) = dev_dump() else { return };
        let spawns = rolled();
        let mut rewrites = Rewrites::new(&romfs);
        branch(&mut rewrites, &spawns, &warps()).unwrap();
        let flow = rewrites.flow(BANC).unwrap();
        let start = flow.start(&arg(RETURN_EVENT)).unwrap();
        assert_eq!(
            value(&flow, start, field::BOOL_VALUE),
            &Value::Argument(arg(ARG_DUNGEON))
        );
        let yes = |at| flow.case(at, EventKind::YES).unwrap();
        let next = |at| flow.next(at).unwrap();
        let go = yes(next(flow.case(start, EventKind::NO).unwrap()));
        let ages = yes(start);
        for (era, case) in Era::BOTH.into_iter().zip([EventKind::YES, EventKind::NO]) {
            let talk = flow.case(ages, case).unwrap();
            let int = |key| value(&flow, talk, key).clone();
            assert_eq!(int(field::CHOICE_NUMBER), Value::Int(vec![3]));
            assert_eq!(int(field::CHOICE_LABEL2), Value::Int(vec![home(era)]));
            assert_eq!(int(field::CHOICE_LABEL3), Value::Int(vec![NO.0]));
            let choice = next(talk);
            assert_eq!(yes(choice), go, "{era:?}");
            let to = spawns.of(era);
            for (key, want) in landing(to) {
                assert_eq!(value(&flow, flow.case(choice, 1).unwrap(), key), &want);
            }
            assert!(flow.case(choice, 2).is_err(), "No ends it");
        }
    }

    #[test]
    fn each_age_prompt_names_the_seed_start() {
        let copies = &captions(&rolled(), &warps())[0];
        let says = |i: usize| {
            let line = (copies.new.iter())
                .find(|l| l.label == PROMPTS[i].label)
                .unwrap();
            match &line.says {
                Says::Text(t) => t.clone(),
                _ => panic!("the prompt is plain text"),
            }
        };
        assert_eq!(says(0), "Return to Fake Lake?");
        assert_eq!(says(1), "Return to Fake Hill?");
        assert_eq!(says(2), "Return to the entrance of the Deku Tree?");
        for (era, want) in Era::BOTH
            .into_iter()
            .zip(["To Fake Lake.", "To Fake Hill."])
        {
            let label = format!("{:04}", home(era));
            let line = copies.new.iter().find(|l| l.label == label).unwrap();
            assert!(matches!(&line.says, Says::Text(t) if t == want), "{label}");
        }
        let vanilla = &captions(&Spawns::default(), &warps())[0];
        let first = vanilla
            .new
            .iter()
            .find(|l| l.label == PROMPTS[0].label)
            .unwrap();
        assert!(matches!(&first.says, Says::Text(t) if t == "Return to Link's house?"));
    }
}
