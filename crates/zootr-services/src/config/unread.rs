//! The parts of `config.json` this build can't read. Every build shares the
//! file, so a newer one can leave a choice, a tab or a target an older one
//! has no word for. Each is left out, the rest loads, and a save puts it
//! back as it was, as History keeps its entries ([`crate::history`]).

use std::sync::Once;

use serde_json::{Map, Value};

/// One part left out, and where it goes back.
#[derive(Debug, PartialEq)]
pub(super) struct Unread {
    /// The keys that lead to it.
    keys: Vec<String>,
    /// Its place in the list there, for one of a list.
    index: Option<usize>,
    value: Value,
}

/// `json` without what `reads` refuses, and the parts left out. None when
/// nothing of it reads.
pub(super) fn split(json: Value, reads: &dyn Fn(Value) -> bool) -> Option<(Value, Vec<Unread>)> {
    let mut unread = Vec::new();
    let kept = fit(json, &mut Vec::new(), reads, &mut unread)?;
    static SAID: Once = Once::new();
    if !unread.is_empty() {
        // The app loads the config many times a minute.
        SAID.call_once(|| {
            for part in &unread {
                let at = part.keys.join(".");
                log::warn!("keeping part of the config's {at}, which this build can't read");
            }
        });
    }
    Some((kept, unread))
}

/// What of `value`, found under `keys`, `reads` takes. The smallest part it
/// refuses goes to `unread`: a key of a map whose fields can all be missing,
/// one of a list, or all of `value`.
fn fit(
    value: Value,
    keys: &mut Vec<String>,
    reads: &dyn Fn(Value) -> bool,
    unread: &mut Vec<Unread>,
) -> Option<Value> {
    if reads(value.clone()) {
        return Some(value);
    }
    let had = unread.len();
    let fitted = match &value {
        Value::Array(list) => {
            let mut kept = Vec::new();
            for (n, one) in list.iter().enumerate() {
                match reads(vec![one.clone()].into()) {
                    true => kept.push(one.clone()),
                    false => unread.push(Unread {
                        keys: keys.clone(),
                        index: Some(n),
                        value: one.clone(),
                    }),
                }
            }
            Some(Value::Array(kept))
        }
        Value::Object(map) if reads(Map::new().into()) => {
            let mut kept = Map::new();
            for (key, one) in map {
                keys.push(key.clone());
                let alone = |v| reads(Map::from_iter([(key.clone(), v)]).into());
                if let Some(one) = fit(one.clone(), keys, &alone, unread) {
                    kept.insert(key.clone(), one);
                }
                keys.pop();
            }
            Some(Value::Object(kept))
        }
        _ => None,
    };
    let fitted = fitted.filter(|v| reads(v.clone()));
    if fitted.is_none() {
        unread.truncate(had);
        unread.push(Unread {
            keys: keys.clone(),
            index: None,
            value,
        });
    }
    fitted
}

/// Puts `unread` back in `after`, the config about to be saved. `before` is
/// what this build read: a part an edit gave a new value, or whose place it
/// removed, stays as the edit left it.
pub(super) fn restore(unread: Vec<Unread>, before: &Value, after: &mut Value) {
    let Value::Object(after) = after else { return };
    for part in unread {
        put(&part.keys, part.index, part.value, Some(before), after);
    }
}

/// Puts `value` where `keys` lead from `after`, at `index` of the list there.
fn put(
    keys: &[String],
    index: Option<usize>,
    value: Value,
    before: Option<&Value>,
    after: &mut Map<String, Value>,
) {
    let Some((key, rest)) = keys.split_first() else {
        return;
    };
    let was = before.and_then(|b| b.get(key));
    if !rest.is_empty() {
        match (was, after.get_mut(key)) {
            (_, Some(Value::Object(inner))) => put(rest, index, value, was, inner),
            (None, None) => {
                let mut inner = Map::new();
                put(rest, index, value, None, &mut inner);
                after.insert(key.clone(), inner.into());
            }
            _ => {}
        }
        return;
    }
    match (index, after.get_mut(key)) {
        (Some(n), Some(Value::Array(list))) => list.insert(n.min(list.len()), value),
        (Some(_), None) if was.is_none() => {
            after.insert(key.clone(), vec![value].into());
        }
        (None, now) if was == now.as_deref() => {
            after.insert(key.clone(), value);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::config::Config;

    fn tab(section: &str) -> serde_json::Value {
        json!({"section": section, "column": 1, "width": 6, "shown": true})
    }

    /// A config from a build with a season, a tracker tab, a target and a
    /// saved test this one has no word for.
    fn newer() -> serde_json::Value {
        json!({
            "season": "fake-monsoon",
            "game": "/fake/dump",
            "dev_tools": true,
            "tracker": {"sections": [
                tab("Songs"),
                tab("FakeSouls"),
                tab("Masks"),
            ]},
            "targets": [
                {"name": "a", "app": "/a", "mod_dir": "/m"},
                {"name": "b", "app": "/b", "mod_dir": "/n", "release": "fake-9.9"},
            ],
            "saved_tests": {"Fake": {"side": "fake-inside-out"}},
        })
    }

    fn saved(name: &str, edit: impl FnOnce(&mut Config)) -> serde_json::Value {
        let dir = crate::config::tests::scratch(name);
        let path = dir.join("config.json");
        std::fs::write(&path, newer().to_string()).unwrap();
        Config::edit_at(&path, |config| {
            edit(config);
            Ok(())
        })
        .unwrap();
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap()
    }

    #[test]
    fn a_part_this_build_cant_read_leaves_the_rest_loaded() {
        let config = Config::parse(newer().to_string().as_bytes()).unwrap();
        assert_eq!(config.game.as_deref(), Some("/fake/dump".as_ref()));
        assert_eq!(config.draft.season, Config::default().draft.season);
        assert_eq!(config.targets.len(), 1);
        let tabs = serde_json::to_value(&config.tracker).unwrap();
        assert_eq!(tabs["sections"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn a_save_puts_the_unread_parts_back_where_they_were() {
        let (saved, newer) = (saved("unread-back", |c| c.game_assets = true), newer());
        assert_eq!(saved["game_assets"], true);
        assert_eq!(saved["season"], newer["season"]);
        assert_eq!(saved["tracker"]["sections"][1]["section"], "FakeSouls");
        assert_eq!(saved["tracker"]["sections"].as_array().unwrap().len(), 3);
        assert_eq!(saved["targets"][1], newer["targets"][1]);
        assert_eq!(saved["saved_tests"]["Fake"]["side"], "fake-inside-out");
    }

    #[test]
    fn an_edit_wins_over_the_part_it_replaced() {
        let other = |c: &Config| {
            let mut json = serde_json::to_value(c).unwrap();
            json["season"] = "winter".into();
            serde_json::from_value(json).unwrap()
        };
        assert_eq!(saved("unread-edit", |c| *c = other(c))["season"], "winter");
    }

    #[test]
    fn a_file_that_isnt_json_still_fails() {
        assert!(Config::parse(b"{\"game\": ").is_err());
        assert!(Config::parse(b"[]").is_err());
    }
}
