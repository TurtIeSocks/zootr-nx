use std::collections::{BTreeSet, HashMap};

use ounce_formats::{Byml, BymlDoc, BymlMap, EventKind, Flowchart, Params, Value};
use ounce_romfs::{ModBuilder, Romfs, pack_path};
use roead::sarc::Sarc;

use super::flow::{ARG_FLAG, ARG_HELD, ARG_ITEM, MILK, by_name, calls, melodies, talker};
use super::*;
use crate::actors::{TABLE, Tables, actor_path, component, row};
use crate::checks::Dropped;
use crate::flows::{self, GAME_DATA, IS_BOOL, Rewrites, SET_BOOL, param, reachable};
use crate::game::dev_dump;
use crate::gifts::levels;
use crate::known::{ItemName, actor, entry, field, item};
use crate::rsdb;
use crate::song_events::target;
use crate::song_events::{EVENT_NAME, REPLACE};

/// The game's cows, or `None` without a dump.
fn cows() -> Option<(Romfs, Vec<Cow>)> {
    let romfs = dev_dump()?;
    let cows = find(&romfs).unwrap();
    Some((romfs, cows))
}

fn parse(data: &[u8]) -> Flowchart {
    Flowchart::parse(data).unwrap().unwrap()
}

fn drops(cows: &[Cow]) -> HashMap<u64, Dropped> {
    cows.iter()
        .map(|c| {
            (
                c.hash(),
                Dropped::from(ItemName::of(&format!("Item_Test_{:02}", c.index))),
            )
        })
        .collect()
}

fn argument(name: &str) -> Value {
    Value::Argument(name.into())
}

/// The actor and the action or query an event runs.
fn runs(flow: &Flowchart, e: u16) -> (&str, &str) {
    match &flow.events[e as usize].kind {
        EventKind::Action { actor, action, .. } => {
            let a = flow.actor_of(*actor);
            (&a.name, &a.actions[*action as usize])
        }
        EventKind::Switch { actor, query, .. } => {
            let a = flow.actor_of(*actor);
            (&a.name, &a.queries[*query as usize])
        }
        other => panic!("event {e} runs nothing: {other:?}"),
    }
}

#[test]
fn the_milk_entries_are_the_ones_asking_the_melody() {
    let Some(romfs) = dev_dump() else { return };
    let flow = flows::load(&romfs, FLOW).unwrap().unwrap();
    let asks = melodies(&flow);
    assert_eq!(asks.len(), 2);
    for at in asks {
        let by = MILK
            .iter()
            .filter(|m| reachable(&flow, m).unwrap().contains(&at));
        assert_eq!(by.count(), 1, "event {at}");
    }
}

#[test]
fn after_the_right_melody_the_milk_asks_the_bool_its_caller_passes() {
    let Some((romfs, cows)) = cows() else { return };
    let before = flows::load(&romfs, FLOW).unwrap().unwrap();
    let mut rewrites = Rewrites::new(&romfs);
    give_all(&mut rewrites, &cows, &drops(&cows), false);
    let flow = parse(&rewrites[&flows::rel(FLOW)]);
    assert_eq!(parse(&flow.to_bytes()), flow);
    let cases = |flow: &Flowchart, at: u16| match &flow.events[at as usize].kind {
        EventKind::Switch { cases, params, .. } => (cases.clone(), params.clone()),
        other => panic!("event {at} isn't a question: {other:?}"),
    };
    let next = |e: u16| match &flow.events[e as usize].kind {
        EventKind::Action { next, params, .. } => (*next, params.clone()),
        other => panic!("event {e} isn't an action: {other:?}"),
    };
    for at in melodies(&before) {
        let right = before.case(at, EventKind::YES).unwrap();
        let (now, _) = cases(&flow, at);
        let [(EventKind::YES, gate), (EventKind::NO, wrong)] = now[..] else {
            panic!("{now:?}")
        };
        assert_eq!(before.case(at, EventKind::NO).unwrap(), wrong);
        assert_eq!(runs(&flow, gate), flows::said(IS_BOOL));
        let (asked, params) = cases(&flow, gate);
        assert_eq!(flows::held(&params, GAME_DATA), Some(&argument(ARG_FLAG)));
        // Set: the milk as before.
        let [(EventKind::YES, set), (EventKind::NO, unset)] = asked[..] else {
            panic!("{asked:?}")
        };
        assert_eq!(set, right);
        // Unset: set it and its held Bool, then grant the item, then the get
        // window and the counter, then the end.
        let mut set_at = unset;
        for arg in [ARG_FLAG, ARG_HELD] {
            assert_eq!(runs(&flow, set_at), flows::said(SET_BOOL));
            let (after, params) = next(set_at);
            assert_eq!(flows::held(&params, GAME_DATA), Some(&argument(arg)));
            assert!(params.contains(&(field::VALUE.get().into(), Value::Bool(vec![true]))));
            set_at = after.unwrap();
        }
        let grant = set_at;
        assert_eq!(runs(&flow, grant), flows::said(flows::GRANT));
        let (mut line, params) = next(grant);
        assert_eq!(
            flows::held(&params, flows::ACTOR),
            Some(&argument(ARG_ITEM))
        );
        for id in crate::grant::GET_LINES.iter() {
            let (after, params) = next(line.unwrap());
            assert_eq!(param(&params, field::MESSAGE_ID), Some(id.as_str()));
            line = after;
        }
        let (end, params) = next(line.unwrap());
        assert_eq!(
            flows::held(&params, field::ACTOR_NAME),
            Some(&argument(ARG_ITEM))
        );
        assert_eq!(end, None);
    }
}

#[test]
fn every_cow_passes_its_own_bool_and_item_to_its_milk() {
    let Some((romfs, cows)) = cows() else { return };
    let mut rewrites = Rewrites::new(&romfs);
    give_all(&mut rewrites, &cows, &drops(&cows), false);
    let events = BymlDoc::parse(&romfs.read(&rsdb::path(rsdb::EVENTS)).unwrap()).unwrap();
    let (plain_flow, _) = target(&events, crate::known::flow::ANIMAL_COW_GIVE_MILK).unwrap();
    let mut flags = BTreeSet::new();
    for cow in &cows {
        let (name, entry) = match cow.plain() {
            true => (plain_flow.clone(), cow.event.clone()),
            false => target(&events, &cow.event).unwrap(),
        };
        let flow = parse(&rewrites[&flows::rel(&name)]);
        let item = format!("Item_Test_{:02}", cow.index);
        // Its own entry names its plain look, its gold copy's the copy.
        let looks = [
            (entry, cow.plain_look()),
            (cow.gold_event(), look::gold_look(cow).unwrap()),
        ];
        for (entry, look) in looks {
            let calls = milk_calls(&flow, &entry);
            assert!(!calls.is_empty(), "{entry} calls no milk");
            for params in calls {
                assert_eq!(
                    param(params, ARG_FLAG),
                    Some(cow.flag().as_str()),
                    "{entry}"
                );
                let held = look::held(cow);
                assert_eq!(param(params, ARG_HELD), Some(held.as_str()), "{entry}");
                assert_eq!(param(params, ARG_ITEM), Some(item.as_str()), "{entry}");
                assert_eq!(param(params, "Cow"), Some(look.as_str()), "{entry}");
                let actor = Value::ActorId {
                    name: look.clone(),
                    secondary: String::new(),
                };
                assert_eq!(flows::held(params, flows::ACTOR), Some(&actor), "{entry}");
                assert!(flow.actors.iter().any(|a| a.name == look), "{look}");
            }
        }
        assert!(flags.insert(cow.flag()), "{} shared", cow.flag());
    }
    assert_eq!(flags.len(), 8);
}

#[test]
fn every_cow_s_talk_names_whoever_started_it() {
    let Some((romfs, cows)) = cows() else { return };
    let mut rewrites = Rewrites::new(&romfs);
    give_all(&mut rewrites, &cows, &drops(&cows), false);
    let starter = actor::NPC_EVENT_STARTER;
    let mut talks = 0;
    for cow in &cows {
        let pack = ounce_romfs::ActorPack::load(&romfs, cow.actor()).unwrap();
        let talk = crate::actors::event_in(&pack, field::EVENT_REQUEST_PARAM).unwrap();
        let events = BymlDoc::parse(&romfs.read(&rsdb::path(rsdb::EVENTS)).unwrap()).unwrap();
        let (name, entry) = target(&events, &talk).unwrap();
        let flow = parse(&rewrites[&flows::rel(&name)]);
        for e in reachable(&flow, &entry).unwrap() {
            let kind = &flow.events[e as usize].kind;
            if !calls(kind, &[entry::COW_TALK]) {
                continue;
            }
            let EventKind::SubFlow { params, .. } = kind else {
                unreachable!()
            };
            let [actor, by] = talker();
            assert_eq!(flows::held(params, actor), Some(&by_name(starter)));
            assert_eq!(param(params, by), Some(starter.get()));
            talks += 1;
        }
        assert!(flow.actors.iter().any(|a| a.name == *starter), "{name}");
    }
    assert_eq!(talks, cows.len());
    // Whoever the talk is given is who speaks.
    let flow = parse(&rewrites[&flows::rel(FLOW)]);
    let at = (flow.entry_points.iter()).position(|e| e.name == *entry::COW_TALK);
    let speaker = (flow.actors.iter()).find(|a| a.argument_entry == at.map(|i| i as u16));
    assert_eq!(speaker.unwrap().argument, talker()[0]);
}

/// The params of every milk call `entry` of `flow` reaches.
fn milk_calls<'a>(flow: &'a Flowchart, entry: &str) -> Vec<&'a Params> {
    (reachable(flow, entry).unwrap().into_iter())
        .filter_map(|e| match &flow.events[e as usize].kind {
            EventKind::SubFlow {
                entry_point,
                params,
                ..
            } if MILK.iter().any(|m| entry_point == m) => Some(params),
            _ => None,
        })
        .collect()
}

/// [`give`] with the pouch question, progressive items on or off.
fn give_all(
    rewrites: &mut Rewrites,
    cows: &[Cow],
    drops: &HashMap<u64, Dropped>,
    progressive: bool,
) {
    let model = levels::model(&crate::events::Flows::shared(rewrites.romfs()).unwrap()).unwrap();
    let level = levels::Level {
        model: &model,
        lines: crate::progressive::Lines {
            progressive,
            ..Default::default()
        },
    };
    give(rewrites, cows, drops, level).unwrap();
}

/// Every cow dealt `dealt` passes each of `passes` to its milk, by what
/// Link owns.
fn every_cow_dealt_passes(dealt: &ItemName, progressive: bool, passes: &[&str]) {
    let Some((romfs, cows)) = cows() else { return };
    let dealt = |c: &Cow| (c.hash(), Dropped::from(dealt));
    let drops: HashMap<u64, Dropped> = cows.iter().map(dealt).collect();
    let mut rewrites = Rewrites::new(&romfs);
    give_all(&mut rewrites, &cows, &drops, progressive);
    let events = BymlDoc::parse(&romfs.read(&rsdb::path(rsdb::EVENTS)).unwrap()).unwrap();
    let (plain_flow, _) = target(&events, crate::known::flow::ANIMAL_COW_GIVE_MILK).unwrap();
    for cow in &cows {
        let (name, entry) = match cow.plain() {
            true => (plain_flow.clone(), cow.event.clone()),
            false => target(&events, &cow.event).unwrap(),
        };
        let flow = parse(&rewrites[&flows::rel(&name)]);
        assert_eq!(parse(&flow.to_bytes()), flow);
        for entry in [entry, cow.gold_event()] {
            let passed: BTreeSet<_> = (milk_calls(&flow, &entry).into_iter())
                .inspect(|p| assert_eq!(param(p, ARG_FLAG), Some(cow.flag().as_str())))
                .map(|p| param(p, ARG_ITEM).unwrap().to_string())
                .collect();
            let passes = passes.iter().map(|i| i.to_string()).collect();
            assert_eq!(passed, passes, "{entry}");
        }
    }
}

#[test]
fn a_cow_dealt_a_line_item_passes_the_level_link_needs() {
    every_cow_dealt_passes(item::HOOKSHOT, true, &[item::HOOKSHOT, item::LONGSHOT]);
}

#[test]
fn a_cow_dealt_arrows_passes_a_red_rupee_until_link_has_the_bow() {
    let arrows = item::T_BOX_ARROW_BUNDLE_SMALL;
    every_cow_dealt_passes(
        arrows,
        false,
        &[crate::ammo::without(Default::default()), arrows],
    );
}

#[test]
fn no_cows_change_no_flow() {
    let Some(romfs) = dev_dump() else { return };
    let mut rewrites = Rewrites::new(&romfs);
    give_all(&mut rewrites, &[], &HashMap::new(), false);
    assert!(rewrites.is_empty());
}

#[test]
fn every_cow_stands_gold_and_a_plain_cow_s_twin_as_its_clone() {
    let Some((_, cows)) = cows() else { return };
    let fields = fields(&cows).unwrap();
    let mut want = Vec::new();
    for cow in &cows {
        for p in &cow.placements {
            want.push(format!(
                "{}.Gyaml={}",
                p.hash,
                look::gold_look(cow).unwrap()
            ));
            if cow.plain() {
                let twin = look::twin(p.hash);
                want.push(format!("{twin}.Gyaml={}", cow.clone_name()));
            }
        }
    }
    assert_eq!(fields, want);
    assert_eq!(flags(&cows).len(), 8);
    assert_eq!(held_flags(&cows).len(), 8);
}

#[test]
fn each_cow_placement_gets_a_twin_and_both_take_turns_by_its_bool() {
    let Some((romfs, cows)) = cows() else { return };
    let gd = crate::gamedata::GameData::load(&romfs).unwrap();
    let exps: HashMap<String, Vec<crate::gamedata::Op>> =
        exps(&cows, &gd).unwrap().into_iter().collect();
    let gate = |a: &Byml| crate::world::presence_of(a).unwrap();
    let mut twins = 0;
    for cow in &cows {
        for p in &cow.placements {
            let mut doc = BymlDoc::parse(&romfs.read(&p.file).unwrap()).unwrap();
            assert!(place(&mut doc.root, &cows).unwrap());
            let found = |hash| {
                (crate::checks::actors(&doc.root).unwrap().iter())
                    .find(|a| crate::checks::hash_of(a) == Some(hash))
                    .unwrap_or_else(|| panic!("no {hash}"))
                    .clone()
            };
            let (gold, twin) = (found(p.hash), found(look::twin(p.hash)));
            let (gold, twin) = (gate(&gold), gate(&twin));
            assert!(!gold.negated && !twin.negated);
            // Each stands by its own BoolExp, its placement's gate inside.
            let (gold, twin) = (&exps[&gold.flag], &exps[&twin.flag]);
            assert_eq!(gold.len(), twin.len() + 1, "only the gold one negates");
            if let Some(own) = &p.presence {
                let read = crate::gamedata::Op::read(&gd, &own.flag).unwrap();
                assert_eq!((gold[0], twin[0]), (read, read), "{own}");
            }
            twins += 1;
        }
    }
    assert_eq!(twins, 14);
}

/// A mod with `cows` written, in a scratch folder, and the tables it wrote.
fn built(romfs: &Romfs, cows: &[Cow], name: &str) -> (scratch::Scratch, Tables) {
    let dir = scratch::dir(name);
    let mut builder = ModBuilder::new(romfs, &dir).unwrap();
    let mut tables = Tables::load(romfs).unwrap();
    let mut events = rsdb::Events::load(romfs).unwrap();
    write(romfs, &mut builder, &mut tables, &mut events, cows).unwrap();
    tables.write(&mut builder).unwrap();
    events.write(&mut builder).unwrap();
    builder.finish().unwrap();
    (dir, tables)
}

/// File `path` of the pack in `sarc`, named `name`.
fn pack_param(sarc: &Sarc, name: &str, path: &str) -> BymlMap {
    let data = (sarc.get_data(path)).unwrap_or_else(|| panic!("{name} has no {path}"));
    Byml::from_binary(data).unwrap().as_map().unwrap().clone()
}

#[test]
fn each_plain_cow_gets_a_pack_rows_and_an_event_of_its_own() {
    let Some((romfs, cows)) = cows() else { return };
    let (dir, tables) = built(&romfs, &cows, "zootr-cows");
    let read = |rel: &str| crate::game::read_built(&romfs, &dir, rel);
    let events = BymlDoc::parse(&read(&rsdb::path(rsdb::EVENTS))).unwrap();
    let template = row(&events, crate::known::flow::ANIMAL_COW_GIVE_MILK).unwrap();
    let analyzed = BymlDoc::parse(&read(&rsdb::path(rsdb::ANALYZED))).unwrap();
    let mut info = row(&analyzed, crate::known::flow::ANIMAL_COW_GIVE_MILK).unwrap();
    let mut names = BTreeSet::new();
    for cow in cows.iter().filter(|c| c.plain()) {
        let name = cow.clone_name();
        assert!(names.insert(name.clone()));
        row(&tables.actor, &name).unwrap();
        row(&tables.game, &name).unwrap();
        // Its event: the plain one's, running its own entry.
        let own = row(&events, &cow.event).unwrap();
        assert_eq!(
            own.get(field::ENTRY_POINT_NAME.get()),
            Some(&Byml::String(cow.event.as_str().into()))
        );
        assert_eq!(
            own.get(field::FLOWCHART_FILE_NAME.get()),
            template.get(field::FLOWCHART_FILE_NAME.get())
        );
        // The game knows it ahead, as it knows the plain one.
        info.insert(rsdb::ROW_ID.into(), Byml::String(cow.event.as_str().into()));
        assert_eq!(row(&analyzed, &cow.event).unwrap(), info);
        // Its pack names that event through its own table.
        let rel = ounce_romfs::pack_file(&name);
        let sarc = Sarc::new(read(&rel)).unwrap();
        let param = |path: &str| pack_param(&sarc, &name, path);
        let actor = param(&actor_path(&name));
        let table = pack_path(&component(&actor, TABLE).unwrap());
        assert!(table.contains(&name), "{table}");
        let replace = pack_path(&component(&param(&table), REPLACE).unwrap());
        assert!(replace.contains(&name), "{replace}");
        let event = param(&replace)[&**EVENT_NAME]
            .as_string()
            .unwrap()
            .to_string();
        assert!(event.contains(&format!("/{}.", cow.event)), "{event}");
        // And keeps the plain actor beside it.
        param(&actor_path(PLAIN));
    }
    assert_eq!(names.len(), 5);
}

#[test]
fn each_cow_gets_a_gold_copy_showing_the_marked_cow_and_running_its_own_event() {
    let Some((romfs, cows)) = cows() else { return };
    let (dir, tables) = built(&romfs, &cows, "zootr-cows-gold");
    let read = |rel: &str| crate::game::read_built(&romfs, &dir, rel);
    let events = BymlDoc::parse(&read(&rsdb::path(rsdb::EVENTS))).unwrap();
    let (project, fmdb) = crate::marks::cow().unwrap();
    let mut names = BTreeSet::new();
    for cow in &cows {
        let name = look::gold_look(cow).unwrap();
        assert!(names.insert(name.clone()));
        // Its row shows the marked cow.
        let shown = row(&tables.actor, &name).unwrap();
        assert_eq!(
            shown[field::FMDB_NAME.get()],
            Byml::String(fmdb.as_str().into())
        );
        // Its event runs its own entry, in its own look's flow.
        let gold = cow.gold_event();
        let own = row(&events, &gold).unwrap();
        assert_eq!(
            own[field::ENTRY_POINT_NAME.get()],
            Byml::String(gold.as_str().into())
        );
        let like = row(&events, &cow.event).unwrap();
        let file = field::FLOWCHART_FILE_NAME.get();
        assert_eq!(own.get(file), like.get(file), "{gold}");
        // Its pack names that event and the marked model.
        let sarc = Sarc::new(read(&ounce_romfs::pack_file(&name))).unwrap();
        let param = |path: &str| pack_param(&sarc, &name, path);
        let actor = param(&actor_path(&name));
        let info = param(&pack_path(
            &component(&actor, crate::actors::MODEL).unwrap(),
        ));
        assert_eq!(
            info[field::FMDB_NAME.get()],
            Byml::String(fmdb.as_str().into())
        );
        let model = &info[field::MODEL_PROJECT_NAME.get()];
        assert_eq!(model, &Byml::String(project.as_str().into()));
        let table = pack_path(&component(&actor, TABLE).unwrap());
        let replace = pack_path(&component(&param(&table), REPLACE).unwrap());
        let event = param(&replace)[&**EVENT_NAME]
            .as_string()
            .unwrap()
            .to_string();
        assert!(event.contains(&format!("/{gold}.")), "{event}");
    }
    assert_eq!(names.len(), 8);
}
