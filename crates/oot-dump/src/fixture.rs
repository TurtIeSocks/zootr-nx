//! A made-up dump: two quests and three placements, one of them in both
//! ages' maps.

use nup_format::fixture::{Package, build};
use ounce_formats::{BymlDoc, Dicts, murmur3};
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

fn map<const N: usize>(fields: [(&str, Byml); N]) -> Byml {
    Byml::Map(fields.into_iter().map(|(k, v)| (k.into(), v)).collect())
}

fn text(s: &str) -> Byml {
    Byml::String(s.into())
}

fn enums(quests: &[(&str, &[&str])]) -> Byml {
    let entry = |(quest, steps): &(&str, &[&str])| {
        map([
            (
                "Hash",
                Byml::U32(murmur3(format!("{SAVED}{quest}").as_bytes())),
            ),
            (
                "RawValues",
                Byml::Array(steps.iter().map(|s| text(s)).collect()),
            ),
            (
                "Values",
                Byml::Array(
                    steps
                        .iter()
                        .map(|s| Byml::U32(murmur3(s.as_bytes())))
                        .collect(),
                ),
            ),
        ])
    };
    map([(
        "Data",
        map([("Enum", Byml::Array(quests.iter().map(entry).collect()))]),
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
    let rows = quests.iter().map(|(quest, _)| {
        map([(
            "__RowId",
            text(&format!("Work/Challenge/{quest}.game__Fake.gyml")),
        )])
    });
    let mut files = vec![
        ("romfs/Pack/ZsDic.pack.zs".to_owned(), raw.clone()),
        file(
            &dicts,
            "RSDB/Challenge.Product.111.rstbl.byml.zs",
            &doc(Byml::Array(rows.collect())),
        ),
        file(
            &dicts,
            "GameData/GameDataList.Product.110.byml.zs",
            &doc(enums(quests)),
        ),
    ];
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
