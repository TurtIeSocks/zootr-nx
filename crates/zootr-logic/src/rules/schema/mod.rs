//! JSON Schemas for the logic files, which Taplo and other TOML language
//! servers read to complete and check a file as it's typed (logic TOML
//! schemas spec). Keys come from the loader's own types, so a key the
//! loader refuses the schema refuses. Values come from the book and the
//! game's names. `zootr logic schema` writes them to
//! [`DIR`], committed, and `.taplo.toml` gives each file its own.
//!
//! The committed schemas match what this makes. Rewrite them with
//! `ZOOTR_LOGIC_SCHEMA=update cargo test -p zootr-logic --lib -- rules::schema`.

use std::path::Path;

use anyhow::{Context, Result};
use schemars::JsonSchema;
use schemars::generate::{SchemaGenerator, SchemaSettings};
use serde_json::{Map, Value, json};

use super::Book;
use super::files::{Ability, RuleFile};
use super::halves::HAND_TABLES;
use super::kinds::KindFile;
use super::rooms::key_rules::KeyFile;
use super::rooms::labels;
use super::rooms::spots::RawFile;
use super::rooms::tree::{KINDS, RawPlace};

#[cfg(test)]
mod holds;
#[cfg(test)]
mod valid;
pub(super) mod values;

/// The committed schemas' folder.
pub const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/schema");
/// The variable that rewrites them (`update`).
#[cfg(any(test, feature = "fixture"))]
const ENV: &str = "ZOOTR_LOGIC_SCHEMA";

/// A generator as every logic schema is made with: draft 7, the newest
/// Taplo reads.
pub fn generator() -> SchemaGenerator {
    SchemaSettings::draft07().into_generator()
}

/// `T`'s schema with its definitions, at the root.
pub fn root<T: JsonSchema>() -> Value {
    generator().into_root_schema_for::<T>().to_value()
}

/// A root schema for files of one kind, saying which.
pub fn titled(mut schema: Value, title: &str, files: &str) -> Value {
    let root = schema.as_object_mut().expect("a schema is an object");
    root.insert("title".into(), title.into());
    root.insert("description".into(), files.into());
    schema
}

/// One kind of the files under `areas/`, which the room layer and the
/// hand rules share: the tables of each it may hold, by the loader's own
/// lists. A table both read, `[[check]]`, holds either's entry.
fn standard(kind: &str) -> Value {
    let raw = root::<RawFile>();
    let rule = root::<RuleFile>();
    let mut rooms: Vec<&str> = (KINDS.iter())
        .find(|(k, _)| *k == kind)
        .map(|(_, t)| t.to_vec())
        .unwrap_or_default();
    // Only a spots file has the room's own keys at its top.
    if kind == "spots" {
        rooms.extend(["room", "hot", "hot-parts"]);
    }
    let mut hand: Vec<&str> = (HAND_TABLES.iter())
        .find(|(k, _)| *k == kind)
        .map(|(_, t)| t.to_vec())
        .unwrap_or_default();
    if kind == "checks" {
        hand.push("check");
    }
    let mut properties = Map::new();
    for (from, names) in [(&raw, &rooms), (&rule, &hand)] {
        for &name in names {
            let mut table = from["properties"][name].clone();
            assert!(!table.is_null(), "no table {name} to take");
            if let Some(first) = properties.remove(name) {
                let items = json!({ "anyOf": [first["items"], table["items"]] });
                table["items"] = items;
            }
            properties.insert(name.to_owned(), table);
        }
    }
    let mut definitions = raw["definitions"].as_object().cloned().unwrap_or_default();
    for (name, def) in rule["definitions"].as_object().into_iter().flatten() {
        let had = definitions.insert(name.clone(), def.clone());
        assert!(
            had.is_none_or(|h| h == *def),
            "two definitions named {name}"
        );
    }
    json!({
        "$schema": raw["$schema"],
        "type": "object",
        "properties": properties,
        "additionalProperties": false,
        "definitions": definitions,
    })
}

/// The schema of `prop` of the type `def`, the root's or a definition's,
/// which must be there.
fn field<'a>(schema: &'a mut Value, def: &str, prop: &str) -> &'a mut Value {
    let at = match schema["title"] == def {
        true => format!("/properties/{prop}"),
        false => format!("/definitions/{def}/properties/{prop}"),
    };
    (schema.pointer_mut(&at)).unwrap_or_else(|| panic!("the schema has no {def}.{prop}"))
}

/// `values` as the definition `name`, and `to` its reference, keeping
/// the description.
fn refer(schema: &mut Value, values: &Value, name: &str) -> impl Fn(&mut Value) + use<> {
    schema["definitions"][name] = values.clone();
    let name = name.to_owned();
    move |to: &mut Value| {
        let description = to.get("description").cloned();
        *to = json!({ "$ref": format!("#/definitions/{name}") });
        if let Some(d) = description {
            to["description"] = d;
        }
    }
}

/// Sets each `(definition, property)` in `at` to hold one of `values`.
fn hold(schema: &mut Value, name: &str, values: &Value, at: &[(&str, &str)]) {
    let set = refer(schema, values, name);
    for (def, prop) in at {
        set(field(schema, def, prop));
    }
}

/// Every `needs`, and the one named in `extra`, offering one word, an
/// expression still a plain string: JSON Schema can't read one.
fn needs(schema: &mut Value, words: &Value, extra: &[(&str, &str)]) {
    let one = json!({ "anyOf": [words, { "type": "string" }] });
    let set = refer(schema, &one, "needs");
    let defs: Vec<String> = (schema["definitions"].as_object().into_iter().flatten())
        .filter(|(_, d)| d["properties"].get("needs").is_some())
        .map(|(n, _)| n.clone())
        .collect();
    for def in defs {
        set(field(schema, &def, "needs"));
    }
    for (def, prop) in extra {
        set(field(schema, def, prop));
    }
}

/// A `[[check]]` by its shape: one naming a key only the room layer has
/// (`why`, `guess`, `part`, ...) is the room layer's, any other a hand
/// rule's, so an error lands on the field that's wrong rather than on
/// the entry. A moved place's check that takes its kind's need has no
/// `why`, and still stands in a part (hand-owned places spec, A1). Its
/// keys are both's, for completion.
fn split_by_why(schema: &mut Value) {
    let props = |def: &str| -> Map<String, Value> {
        (schema["definitions"][def]["properties"].as_object())
            .cloned()
            .unwrap_or_default()
    };
    let (room, rule) = (props("Check"), props("CheckRule"));
    assert!(room.contains_key("why"), "a room check has no why");
    let only_room: Vec<Value> = (room.keys())
        .filter(|k| !rule.contains_key(*k))
        .map(|k| json!({ "required": [k] }))
        .collect();
    let mut properties = rule;
    for (key, value) in room {
        properties.entry(key).or_insert(value);
    }
    schema["properties"]["check"]["items"] = json!({
        "type": "object",
        "properties": properties,
        "additionalProperties": false,
        "if": { "anyOf": only_room },
        "then": { "$ref": "#/definitions/Check" },
        "else": { "$ref": "#/definitions/CheckRule" },
    });
}

/// `schema` less the definitions nothing reaches from its root.
fn prune(mut schema: Value) -> Value {
    fn refs(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::Object(m) => {
                if let Some(Value::String(r)) = m.get("$ref") {
                    out.extend(r.strip_prefix("#/definitions/").map(String::from));
                }
                m.values().for_each(|v| refs(v, out));
            }
            Value::Array(a) => a.iter().for_each(|v| refs(v, out)),
            _ => {}
        }
    }
    let Some(Value::Object(defs)) = schema.as_object_mut().and_then(|m| m.remove("definitions"))
    else {
        return schema;
    };
    let mut todo = vec![];
    refs(&schema, &mut todo);
    let mut kept = Map::new();
    while let Some(name) = todo.pop() {
        if kept.contains_key(&name) {
            continue;
        }
        let def = defs
            .get(&name)
            .unwrap_or_else(|| panic!("no definition {name}"));
        refs(def, &mut todo);
        kept.insert(name, def.clone());
    }
    let mut sorted: Vec<(String, Value)> = kept.into_iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    if !sorted.is_empty() {
        schema["definitions"] = Value::Object(sorted.into_iter().collect());
    }
    schema
}

/// The schemas of every logic file the rules read, by name,
/// their values from the logic built in. The player's limits and
/// arsenal are `zootr-derive`'s.
pub fn schemas() -> Result<Vec<(&'static str, Value)>> {
    let book = Book::load().context("the logic loads")?;
    let mut words = values::needs();
    words.extend(values::beans(&book));
    let words = words.schema();
    let checks = values::checks(&book).schema();
    let places = values::places(&book).schema();
    let mut out = vec![];

    let mut s = standard("checks");
    needs(&mut s, &words, &[]);
    hold(
        &mut s,
        "check",
        &checks,
        &[("Check", "hash"), ("CheckRule", "hash")],
    );
    let anywhere = values::copied(&book).schema();
    hold(&mut s, "place", &anywhere, &[("CheckRule", "place")]);
    split_by_why(&mut s);
    out.push(("checks", s, "A place's checks", standard_files("checks")));

    let mut s = standard("links");
    needs(&mut s, &words, &[]);
    let at = [
        ("ExitRule", "to"),
        ("RideRule", "from"),
        ("RideRule", "to"),
        ("PlaceRule", "place"),
    ];
    hold(&mut s, "place", &places, &at);
    hold(
        &mut s,
        "from",
        &values::froms(&book).schema(),
        &[("ExitRule", "from")],
    );
    hold(
        &mut s,
        "map",
        &values::bare_maps(&book).schema(),
        &[("RawRegion", "map")],
    );
    out.push(("links", s, "A place's links", standard_files("links")));

    let mut s = standard("flags");
    needs(&mut s, &words, &[]);
    hold(&mut s, "place", &places, &[("SourceRule", "place")]);
    let flag = json!({ "type": "string", "pattern": "^flag:#[0-9a-f]{8}$" });
    let item = json!({ "anyOf": [values::items().schema(), flag] });
    hold(&mut s, "item", &item, &[("SourceRule", "item")]);
    out.push(("flags", s, "A place's flags", standard_files("flags")));

    let s = standard("spots");
    out.push(("spots", s, "A place's spots", standard_files("spots")));

    let mut s = standard("actors");
    hold(&mut s, "check", &checks, &[("Knowledge", "check")]);
    out.push(("actors", s, "A place's actors", standard_files("actors")));

    let mut s = root::<KindFile>();
    needs(&mut s, &words, &[("Kind", "needs")]);
    hold(
        &mut s,
        "kind",
        &values::kinds(&book).schema(),
        &[("Kind", "hash")],
    );
    out.push((
        "kinds",
        s,
        "An actor group's kinds",
        "`actors/*.toml`".into(),
    ));

    let mut s = root::<RawPlace>();
    let set = refer(&mut s, &places, "map");
    set(field(&mut s, "RawPlace", "rooms"));
    set(&mut field(&mut s, "RawPlace", "maps")["additionalProperties"]);
    hold(&mut s, "check", &checks, &[("Check", "hash")]);
    out.push(("place", s, "A place", "`areas/*/place.toml`".into()));

    let mut s = root::<KeyFile>();
    needs(&mut s, &words, &[]);
    let files = "`areas/*/keys.toml` and `keys.derived.toml`".into();
    out.push(("keys", s, "A dungeon's small keys by part", files));

    let mut s = root::<labels::File>();
    hold(
        &mut s,
        "holder",
        &values::undealt(&book).schema(),
        &[("Holder", "hash")],
    );
    let files = "`non-checks.toml`".into();
    out.push(("non-checks", s, "The holders that are no check", files));

    let mut s = root::<std::collections::BTreeMap<String, Ability>>();
    needs(&mut s, &words, &[]);
    s["definitions"]["Ability"]["anyOf"][0] = json!({ "$ref": "#/definitions/needs" });
    out.push((
        "abilities",
        s,
        "The ability words",
        "`player/abilities.toml`".into(),
    ));

    let mut s = root::<crate::damage::attacks::Attacks>();
    needs(&mut s, &words, &[("Attack", "word"), ("Lift", "word")]);
    let files = format!("`{}`", crate::damage::attacks::FILE);
    out.push(("attacks", s, "Link's attacks", files));

    Ok((out.into_iter())
        .map(|(name, s, title, files)| (name, titled(prune(s), title, &files)))
        .collect())
}

/// What files of a standard kind hold its schema: yours, derive's and
/// the drawn ones.
fn standard_files(kind: &str) -> String {
    format!("`areas/**/{kind}.toml`, `{kind}.derived.toml` and `{kind}.drawn.toml`")
}

/// A schema's text as committed.
pub fn text(schema: &Value) -> String {
    serde_json::to_string_pretty(schema).expect("a schema writes") + "\n"
}

/// The schema file of `name` in `dir`.
fn path(dir: &Path, name: &str) -> std::path::PathBuf {
    dir.join(format!("{name}.json"))
}

/// Writes each schema to `dir`.
pub fn write(dir: &Path, schemas: &[(&str, Value)]) -> Result<()> {
    std::fs::create_dir_all(dir).with_context(|| dir.display().to_string())?;
    for (name, schema) in schemas {
        let path = path(dir, name);
        std::fs::write(&path, text(schema)).with_context(|| path.display().to_string())?;
    }
    Ok(())
}

/// Fails unless each committed schema is what `schemas` says, after
/// rewriting them under `ZOOTR_LOGIC_SCHEMA=update`.
#[cfg(any(test, feature = "fixture"))]
pub fn assert_fresh(schemas: &[(&str, Value)]) {
    let dir = Path::new(DIR);
    if std::env::var(ENV).as_deref() == Ok("update") {
        write(dir, schemas).expect("the schemas written");
    }
    let stale: Vec<&str> = (schemas.iter())
        .filter(|(name, schema)| {
            std::fs::read_to_string(path(dir, name)).ok() != Some(text(schema))
        })
        .map(|(name, _)| *name)
        .collect();
    assert!(
        stale.is_empty(),
        "the committed logic schemas differ from what the logic makes: {}\n\
         Rewrite them: {ENV}=update cargo test -p zootr-logic --lib -- rules::schema \
         (and -p zootr-derive --lib -- nav::limits for limits and arsenal), or \
         run `zootr logic schema`.",
        stale.join(", ")
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_logic_schemas_are_fresh() {
        needs_names!();
        assert_fresh(&schemas().expect("the schemas are made"));
    }

    #[test]
    fn a_kind_takes_the_tables_its_files_hold() {
        let keys = |kind: &str| -> Vec<String> {
            let s = standard(kind);
            let mut k: Vec<String> = s["properties"]
                .as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect();
            k.sort();
            k
        };
        assert_eq!(keys("checks"), ["check"]);
        assert_eq!(
            keys("links"),
            ["alternative", "exit", "inside", "link", "region", "ride"]
        );
        assert_eq!(
            keys("flags"),
            ["bean", "flag", "keeper", "level", "rupee", "source"]
        );
        assert_eq!(
            keys("spots"),
            [
                "arrival",
                "exit",
                "floor",
                "grotto",
                "hot",
                "hot-parts",
                "part",
                "part-name",
                "room",
                "wall"
            ]
        );
        assert_eq!(keys("actors"), ["knowledge", "mapped", "pushable"]);
        // A check is the room layer's or a hand rule's, never a mix.
        let checks = standard("checks");
        assert_eq!(
            checks["properties"]["check"]["items"]["anyOf"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
    }

    #[test]
    fn a_definition_nothing_names_goes() {
        let s = json!({
            "properties": { "a": { "$ref": "#/definitions/A" } },
            "definitions": { "A": { "items": { "$ref": "#/definitions/B" } }, "B": {}, "C": {} },
        });
        let kept = prune(s);
        let names: Vec<&String> = kept["definitions"].as_object().unwrap().keys().collect();
        assert_eq!(names, ["A", "B"]);
    }
}
