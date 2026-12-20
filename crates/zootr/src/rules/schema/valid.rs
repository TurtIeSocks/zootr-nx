//! Every logic file holds to the committed schema `.taplo.toml` gives
//! it, as an editor reads them: no tool outside cargo, no dump.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{Value, json};

use super::super::data::BUILT_IN;

/// The repository's root, where `.taplo.toml` is.
const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
/// The data root, from the repository's.
const DATA: &str = "crates/zootr-logic/data/";

#[derive(Deserialize)]
struct Config {
    rule: Vec<Rule>,
}

#[derive(Deserialize)]
struct Rule {
    include: Vec<String>,
    schema: Option<Path>,
}

#[derive(Deserialize)]
struct Path {
    path: String,
}

/// Whether `path` matches the glob `pattern`: `*` within a folder's
/// name, `**` any folders.
fn glob(pattern: &str, path: &str) -> bool {
    fn part(p: &[u8], s: &[u8]) -> bool {
        match (p.first(), s.first()) {
            (None, None) => true,
            (Some(b'*'), _) => part(&p[1..], s) || (!s.is_empty() && part(p, &s[1..])),
            (Some(a), Some(b)) if a == b => part(&p[1..], &s[1..]),
            _ => false,
        }
    }
    fn parts(p: &[&str], s: &[&str]) -> bool {
        match (p.first(), s.first()) {
            (None, None) => true,
            (Some(&"**"), _) => parts(&p[1..], s) || (!s.is_empty() && parts(p, &s[1..])),
            (Some(a), Some(b)) => part(a.as_bytes(), b.as_bytes()) && parts(&p[1..], &s[1..]),
            _ => false,
        }
    }
    let p: Vec<&str> = pattern.split('/').collect();
    let s: Vec<&str> = path.split('/').collect();
    parts(&p, &s)
}

/// Each schema rule of `.taplo.toml`: its globs and its schema's path.
fn rules() -> Vec<(Vec<String>, String)> {
    let text = std::fs::read_to_string(format!("{ROOT}/.taplo.toml")).expect(".taplo.toml");
    let config: Config = toml::from_str(&text).expect(".taplo.toml reads");
    (config.rule.into_iter())
        .filter_map(|r| Some((r.include, r.schema?.path)))
        .collect()
}

fn validator(path: &str) -> jsonschema::Validator {
    let text = std::fs::read_to_string(format!("{ROOT}/{path}")).expect(path);
    let schema: Value = serde_json::from_str(&text).expect(path);
    jsonschema::draft7::new(&schema).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// What `validator` finds wrong in `value`, a line each.
fn errors(validator: &jsonschema::Validator, value: &Value) -> Vec<String> {
    (validator.iter_errors(value))
        .map(|e| format!("{}: {e}", e.instance_path()))
        .collect()
}

#[test]
fn every_logic_file_holds_to_its_schema() {
    let rules = rules();
    let mut validators = BTreeMap::new();
    let mut wrong = vec![];
    for (path, text) in BUILT_IN {
        let full = format!("{DATA}{path}");
        let schemas: Vec<&String> = (rules.iter())
            .filter(|(globs, _)| globs.iter().any(|g| glob(g, &full)))
            .map(|(_, schema)| schema)
            .collect();
        let [schema] = schemas[..] else {
            panic!("{full} has {} schemas in .taplo.toml", schemas.len());
        };
        let validator = (validators.entry(schema.clone())).or_insert_with(|| validator(schema));
        let value: Value = toml::from_str(text).unwrap_or_else(|e| panic!("{path}: {e}"));
        wrong.extend(
            errors(validator, &value)
                .into_iter()
                .map(|e| format!("{path} {e}")),
        );
    }
    assert!(validators.len() >= 11, "{:?}", validators.keys());
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong[..wrong.len().min(40)].join("\n")
    );
}

#[test]
fn a_wrong_key_or_value_is_refused() {
    let checks = validator("crates/zootr-logic/schema/checks.json");
    let text = std::fs::read_to_string(format!("{ROOT}/crates/zootr-logic/schema/checks.json"));
    let schema: Value = serde_json::from_str(&text.unwrap()).unwrap();
    let hash = schema["definitions"]["check"]["enum"][0].clone();
    let file = |check: Value| json!({ "check": [check] });
    let room = json!({ "hash": hash, "needs": "bow and child", "why": "x" });
    assert_eq!(errors(&checks, &file(room.clone())), Vec::<String>::new());
    let hand = json!({ "hash": hash, "needs": "bow", "place": "deku-tree", "era": "child" });
    assert_eq!(errors(&checks, &file(hand.clone())), Vec::<String>::new());
    // A moved place's check that takes its kind's need: no rule, a part.
    let kinds = json!({ "hash": hash, "part": "b", "guess": true });
    assert_eq!(errors(&checks, &file(kinds)), Vec::<String>::new());
    let mut stray = room.clone();
    stray["colour"] = "red".into();
    let mut mixed = room;
    mixed["era"] = "child".into();
    let mut era = hand.clone();
    era["era"] = "teen".into();
    let mut place = hand.clone();
    place["place"] = "fake-hill".into();
    let mut unknown = hand;
    unknown["hash"] = 1.into();
    for wrong in [stray, mixed, era, place, unknown] {
        assert!(!errors(&checks, &file(wrong.clone())).is_empty(), "{wrong}");
    }
    assert!(!errors(&checks, &json!({ "flag": [] })).is_empty());
}

#[test]
fn an_ability_is_a_rule_or_a_table_marking_it_a_root() {
    let abilities = validator("crates/zootr-logic/schema/abilities.json");
    let wrong = |entry: Value| errors(&abilities, &json!({ "fake-word": entry }));
    let rule = "jump or hover-boots";
    for right in [json!(rule), json!({ "needs": rule, "root": true })] {
        assert_eq!(wrong(right), Vec::<String>::new());
    }
    for bad in [
        json!({ "root": true }),
        json!({ "needs": rule, "rot": true }),
        json!({ "needs": rule, "root": "yes" }),
    ] {
        assert!(!wrong(bad.clone()).is_empty(), "{bad}");
    }
}

#[test]
fn a_glob_matches_as_taplo_does() {
    assert!(glob("a/**/checks.toml", "a/checks.toml"));
    assert!(glob("a/**/checks.toml", "a/b/c/checks.toml"));
    assert!(glob("a/*/place.toml", "a/b/place.toml"));
    assert!(!glob("a/*/place.toml", "a/b/c/place.toml"));
    assert!(glob("a/*.toml", "a/enemies.derived.toml"));
    assert!(!glob("a/**/checks.toml", "a/b/checks.derived.toml"));
}
