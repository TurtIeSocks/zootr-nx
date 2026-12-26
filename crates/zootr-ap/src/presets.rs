//! The option sets rooms and bench runs generate with, from
//! `ap/bench/presets.toml`, and the player file each slot gets.

use std::collections::BTreeMap;

use anyhow::{Context, Result, bail};

use super::{CUSTOM, SETS};

/// What each slot starts with: the test seeds' items, by AP name.
const START: [&str; 5] = [
    "Kokiri Sword",
    "Deku Shield",
    "Progressive Slingshot",
    "Progressive Bomb Bag",
    "Progressive Ocarina",
];

const PRESETS: &str = include_str!("../../../ap/bench/presets.toml");

/// Each preset's options, by setting id.
pub fn presets() -> Result<BTreeMap<String, BTreeMap<String, toml::Value>>> {
    toml::from_str(PRESETS).context("ap/bench/presets.toml")
}

/// `name`'s options, as the slot YAML's lines under the game.
pub(super) fn options(name: &str) -> Result<Vec<String>> {
    let presets = presets()?;
    let preset =
        (presets.get(name)).with_context(|| format!("no preset {name}: {}", names(&presets)))?;
    preset
        .iter()
        .map(|(id, v)| {
            let value = match v {
                toml::Value::Boolean(b) => b.to_string(),
                toml::Value::Integer(n) => n.to_string(),
                // A goal is text, a choice's option a name.
                toml::Value::String(s) if CUSTOM.iter().any(|(_, g)| id == g.word()) => {
                    format!("{s:?}")
                }
                toml::Value::String(s) => super::option_name(s),
                // A set's keys are its settings' names in it.
                toml::Value::Array(ids) => {
                    let set = SETS.iter().find(|s| s.id == id);
                    let set = set.with_context(|| format!("no set {id}"))?;
                    let members = set.members();
                    let label = |v: &toml::Value| -> Result<String> {
                        let id = v.as_str().with_context(|| format!("{name}.{id}: ids"))?;
                        let def = members.iter().find(|d| d.id.word() == id);
                        let def = def.with_context(|| format!("no {id} in {}", set.id))?;
                        Ok(format!("{:?}", set.label_of(def)))
                    };
                    let labels: Vec<String> = ids.iter().map(label).collect::<Result<_>>()?;
                    format!("[{}]", labels.join(", "))
                }
                _ => bail!("{name}.{id}: a toggle, a choice, a number or a set"),
            };
            Ok(format!("{}: {value}", id.replace('-', "_")))
        })
        .collect()
}

fn names(presets: &BTreeMap<String, BTreeMap<String, toml::Value>>) -> String {
    presets.keys().cloned().collect::<Vec<_>>().join(", ")
}

/// One slot's player file.
pub(super) fn player_yaml(slot: &str, options: &[String]) -> String {
    let mut out = format!("name: {slot}\ngame: {}\n{}:\n", super::GAME, super::GAME);
    for line in options {
        out += &format!("  {line}\n");
    }
    out += "  start_inventory_from_pool:\n";
    for item in START {
        out += &format!("    {item}: 1\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_logic::goals::Goal;

    /// The exported options: id, and a choice's values, or a number's
    /// lowest and highest.
    fn exported() -> Vec<(String, Taken)> {
        let text = include_str!("../../../ap/znx/data/options.json");
        let json: Vec<serde_json::Value> = serde_json::from_str(text).unwrap();
        json.iter()
            .map(|e| {
                let values = e["options"].as_array().map(|o| {
                    o.iter()
                        .map(|v| v["id"].as_str().unwrap().to_owned())
                        .collect()
                });
                let taken = match (values, e["min"].as_i64()) {
                    _ if e["kind"] == "goal" => Taken::Text,
                    (Some(values), _) => Taken::Values(values),
                    (None, Some(min)) => Taken::Range(min, e["max"].as_i64().unwrap()),
                    (None, None) => Taken::Toggle,
                };
                (e["id"].as_str().unwrap().to_owned(), taken)
            })
            .collect()
    }

    /// What an exported option takes.
    enum Taken {
        Toggle,
        Values(Vec<String>),
        Range(i64, i64),
        Text,
    }

    #[test]
    fn each_preset_names_only_options_the_world_offers_at_values_it_takes() {
        let exported = exported();
        for (name, preset) in presets().unwrap() {
            for (id, value) in preset {
                let (_, values) = (exported.iter().find(|(e, _)| *e == id))
                    .unwrap_or_else(|| panic!("{name}.{id} isn't an AP option"));
                match (values, value) {
                    (Taken::Toggle, toml::Value::Boolean(_)) => {}
                    (Taken::Text, toml::Value::String(goal)) => {
                        Goal::parse(&goal).unwrap();
                    }
                    (Taken::Range(min, max), toml::Value::Integer(n)) => {
                        assert!(
                            (*min..=*max).contains(&n),
                            "{name}.{id} = {n}: past {min}..={max}"
                        )
                    }
                    (Taken::Values(vs), toml::Value::String(v)) => {
                        assert!(vs.contains(&v), "{name}.{id} = {v}: not one of {vs:?}")
                    }
                    (Taken::Values(vs), toml::Value::Array(items)) => {
                        for v in items.iter().map(|v| v.as_str().unwrap().to_owned()) {
                            assert!(vs.contains(&v), "{name}.{id} lists {v}: not one of {vs:?}")
                        }
                    }
                    (_, v) => panic!("{name}.{id} = {v}: the wrong kind"),
                }
            }
        }
    }

    #[test]
    fn all_on_names_every_option_the_world_offers() {
        let all = presets().unwrap().remove("all-on").unwrap();
        for (id, _) in exported() {
            assert!(all.contains_key(&id), "all-on leaves out {id}");
        }
    }

    #[test]
    fn a_player_file_holds_the_preset_and_the_test_start() {
        let yaml = player_yaml("Link", &options("defaults").unwrap());
        assert!(yaml.starts_with("name: Link\ngame: Ocarina of Time (znx)\n"));
        assert!(yaml.contains("\n  open_forest: open\n"));
        assert!(yaml.contains("\n  start_inventory_from_pool:\n    Kokiri Sword: 1\n"));
    }

    #[test]
    fn a_choice_s_option_goes_by_ap_s_spelling() {
        let lines = options("all-on").unwrap();
        assert!(lines.contains(&"rainbow_bridge: six_medallions".to_owned()));
    }

    #[test]
    fn a_set_goes_by_its_settings_labels() {
        let lines = options("all-on").unwrap();
        let line = r#"skipped_cutscenes: ["Skip the Intro", "Kokiri Forest"]"#;
        assert!(lines.contains(&line.to_owned()), "{lines:?}");
        let line = r#"no_lens_of_truth_in: ["Shadow Temple", "Bottom of the Well"]"#;
        assert!(lines.contains(&line.to_owned()), "{lines:?}");
    }

    #[test]
    fn an_unknown_preset_names_the_ones_there_are() {
        let err = options("everything").unwrap_err().to_string();
        assert_eq!(
            err,
            "no preset everything: adult, age-random, all-on, boss-rewards, defaults, hints, progressive-off, shop-prices"
        );
    }
}
