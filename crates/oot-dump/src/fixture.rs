//! A made-up dump: two quests, three placements, one of them in both ages'
//! maps, and a few names of each kind.

use nup_format::fixture::{Package, build};
use ounce_formats::{Actor, BymlDoc, Dicts, EntryPoint, Flowchart, murmur3};
use roead::Endian;
use roead::byml::Byml;
use roead::sarc::SarcWriter;
use scratch::Scratch;

use crate::{SAVED, TITLE, UPDATE};

pub const QUESTS: [(&str, &[&str]); 2] = [
    (
        "Get_FakeStone",
        &["NotReady", "Ready", "Step01", "Complete"],
    ),
    (
        "SageOfFake",
        &["NotReady", "Ready", "Step01", "Step02", "Complete"],
    ),
];
/// Each map's file, and the placements in it.
pub const MAPS: [(&str, &[(u64, &str)]); 2] = [
    (
        "FakeHill_Adult_Static",
        &[(336, "Npc_Fake"), (12345678901234567890, "Obj_FakePot")],
    ),
    (
        "FakeHill_Child_Static",
        &[(335, "Enemy_FakeThief"), (336, "Npc_Fake")],
    ),
];

/// The rows of the item table and of the event table.
const ITEMS: [&str; 2] = ["Item_FakeBomb", "Obj_FakeShield"];
const EVENTS: [&str; 2] = ["Dm_FakeHill_0010", "Get_FakeStone"];
/// The actors with a pack. Two of them come out spelled alike.
const ACTORS: [&str; 5] = [
    "Item_FakeBomb",
    "Npc_Fake",
    "Dm_Npc_Fake",
    "Obj_FakeTwin",
    "ObjFakeTwin",
];
/// The entries of the saved data that are no quest's.
const FLAGS: [&str; 2] = ["FakeHill_IsOpen", "FakeHill_Unsaid"];

/// The flow [`ACTORS`]' person has: an entry point of its own name, another,
/// and what an event does.
fn flow() -> Vec<u8> {
    let point = |name: &str| EntryPoint {
        name: name.to_owned(),
        main: None,
        vars: Vec::new(),
    };
    let mut flow = Flowchart::empty("Npc_Fake");
    flow.entry_points = vec![point("Npc_Fake"), point("FakeTalk")];
    flow.actors.push(Actor {
        name: "EventSystemActor".to_owned(),
        secondary_name: String::new(),
        argument: String::new(),
        argument_entry: None,
        actions: vec!["EventActionFake".to_owned()],
        queries: Vec::new(),
        params: Vec::new(),
    });
    flow.to_bytes()
}

fn map<const N: usize>(fields: [(&str, Byml); N]) -> Byml {
    Byml::Map(fields.into_iter().map(|(k, v)| (k.into(), v)).collect())
}

fn text(s: &str) -> Byml {
    Byml::String(s.into())
}

fn enums(quests: &[(&str, &[&str])]) -> Byml {
    let entry = |(quest, steps): &(&str, &[&str])| {
        map([
            ("Hash", Byml::U32(murmur3(format!("{SAVED}{quest}")))),
            (
                "RawValues",
                Byml::Array(steps.iter().map(|s| text(s)).collect()),
            ),
            (
                "Values",
                Byml::Array(steps.iter().map(|s| Byml::U32(murmur3(s))).collect()),
            ),
        ])
    };
    let flag = |name: &&str| map([("Hash", Byml::U32(murmur3(name)))]);
    let kinds = [
        ("Bool", FLAGS.iter().map(flag).collect()),
        ("Enum", quests.iter().map(entry).collect()),
    ];
    map([(
        "Data",
        map(kinds.map(|(kind, all)| (kind, Byml::Array(all)))),
    )])
}

/// The made-up dump, as a package of `title` and `version`, in a file.
pub fn package(name: &str, title: u64, version: u32, quests: &[(&str, &[&str])]) -> Scratch {
    let mut dicts = SarcWriter::new(roead::Endian::Little);
    for dict in ["zs.zsdic", "bcett.byml.zsdic", "pack.zsdic", "bkprb.zsdic"] {
        dicts.add_file(dict, format!("a made-up dictionary, {dict}").into_bytes());
    }
    let raw = zstd::bulk::compress(&dicts.to_binary(), 1).unwrap();
    let dicts = Dicts::parse(&raw).unwrap();

    let doc = |root: Byml| {
        BymlDoc {
            root,
            endian: Endian::Little,
            version: 7,
        }
        .to_binary()
    };
    let rows = |folder: &str, names: &[&str]| {
        let row = |name: &&str| {
            let id = format!("Work/{folder}/{name}.game__Fake.gyml");
            map([("__RowId", text(&id))])
        };
        doc(Byml::Array(names.iter().map(row).collect()))
    };
    let named: Vec<&str> = quests.iter().map(|(quest, _)| *quest).collect();
    let mut files = vec![
        ("romfs/Pack/ZsDic.pack.zs".to_owned(), raw.clone()),
        file(
            &dicts,
            "RSDB/Challenge.Product.111.rstbl.byml.zs",
            &rows("Challenge", &named),
        ),
        file(
            &dicts,
            "RSDB/PouchActorInfo.Product.111.rstbl.byml.zs",
            &rows("Actor", &ITEMS),
        ),
        file(
            &dicts,
            "RSDB/EventSetting.Product.111.rstbl.byml.zs",
            &rows("Event", &EVENTS),
        ),
        file(&dicts, "Event/EventFlow/Npc_Fake.bfevfl.zs", &flow()),
        // The game keeps a table of its flows beside them.
        file(
            &dicts,
            "Event/EventFlow/FakeFiles.Product.110.byml.zs",
            &rows("Event", &["Npc_Fake"]),
        ),
        file(
            &dicts,
            "Logic/FakeHill_Set_12ab.logic.module.ainb",
            b"\0FakeHill_IsOpen\0FakeHill_IsClosed\0",
        ),
        file(
            &dicts,
            "GameData/GameDataList.Product.110.byml.zs",
            &doc(enums(quests)),
        ),
    ];
    for actor in ACTORS {
        files.push(file(&dicts, &format!("Pack/Actor/{actor}.pack.zs"), b"-"));
    }
    for (name, placed) in MAPS {
        let actor =
            |(hash, actor): &(u64, &str)| map([("Hash", Byml::U64(*hash)), ("Gyaml", text(actor))]);
        let root = map([("Actors", Byml::Array(placed.iter().map(actor).collect()))]);
        files.push(file(
            &dicts,
            &format!("Banc/FakeHill/{name}.bcett.byml.zs"),
            &doc(root),
        ));
    }
    let files: Vec<(&str, &[u8])> = files.iter().map(|(p, d)| (&**p, &**d)).collect();
    let kind = if title & 0x800 != 0 { 1 } else { 0 };
    let nup = build(&[Package {
        kind,
        version,
        title_id: title,
        files: &files,
    }]);
    let path = scratch::dir(name);
    std::fs::write(&path, nup).unwrap();
    path
}

fn file(dicts: &Dicts, rel: &str, data: &[u8]) -> (String, Vec<u8>) {
    (format!("romfs/{rel}"), dicts.compress(rel, data).unwrap())
}

/// The made-up 1.1.1 dump.
pub fn dump(name: &str) -> Scratch {
    package(name, TITLE | 0x800, UPDATE, &QUESTS)
}
