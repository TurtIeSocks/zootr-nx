//! The options as the world exposes them.

use serde_json::{Value, json};

use super::super::{
    JOINT, OPTIONS, SETS, SPLIT, ap_forces, default_of, described, offered, option_name, plays_as,
    rolls, turns_on, waits_on,
};
use zootr_ids::settings::{Kind, Setting, SettingDef, def, value_word, was_toggle};

/// Each exposed option as AP builds it.
pub(super) fn options() -> Value {
    let rows = OPTIONS.iter().map(|&id| {
        let d = def(id);
        let mut row = json!({
            "id": d.id, "label": d.label, "description": described(d.id, d.description),
            "default": default_of(d),
        });
        row["kind"] = match &d.kind {
            Kind::Toggle { .. } => {
                let forces: Vec<Setting> = turns_on(d.id).collect();
                if !forces.is_empty() {
                    row["forces"] = json!(forces);
                }
                "toggle"
            }
            Kind::Choice { .. } => {
                row["options"] = offered(d.id, &d.kind)
                    .map(|o| {
                        let mut row = json!({
                            "id": o.id, "name": option_name(&o.id),
                            "label": o.label, "forces": ap_forces(d.id, &o.id, &o.forces),
                        });
                        let on = waits_on(d.id, &o.id);
                        if !on.is_empty() {
                            let words = on.iter().map(|(id, pick)| value_word(*id, pick));
                            row["waits"] = json!({
                                "on": words.collect::<Vec<_>>(), "plays": plays_as(&d.kind),
                            });
                        }
                        if let Some(among) = rolls(d.id, &o.id) {
                            row["rolls"] = json!(among);
                        }
                        // The world rolls each part, as `ap::SPLIT` says.
                        if let Some((.., parts, among)) = SPLIT.iter().find(|s| s.0.is(d.id, &o.id))
                        {
                            row["parts"] = json!({ "count": parts, "among": among });
                        }
                        row
                    })
                    .collect();
                "choice"
            }
            Kind::Number { min, max, step, .. } => {
                row["min"] = json!(min);
                row["max"] = json!(max);
                row["step"] = json!(step);
                "number"
            }
            Kind::Inventory { .. } => "inventory",
            Kind::Goal { .. } => "goal",
        }
        .into();
        // A YAML from when this choice was a toggle still says true or false.
        if let (Some(on), Some(off)) = (was_toggle(d.id, true), was_toggle(d.id, false)) {
            row["toggle"] = json!({ "true": option_name(on), "false": option_name(off) });
        }
        // The group of options whose combinations the world's tests run.
        if let Some(group) = JOINT.iter().position(|g| g.contains(&d.id)) {
            row["joint"] = group.into();
        }
        row
    });
    let sets = SETS.iter().map(|set| {
        let members = set.members();
        let on = |d: &&&SettingDef| matches!(d.kind, Kind::Toggle { default: true });
        json!({
            "id": set.id, "label": set.label, "kind": "set",
            "description": set.description,
            "options": (members.iter())
                .map(|d| json!({ "id": d.id, "label": set.label_of(d) }))
                .collect::<Vec<_>>(),
            "default": members.iter().filter(on).map(|d| &d.id).collect::<Vec<_>>(),
        })
    });
    Value::Array(rows.chain(sets).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_ids::settings::{Skip, favorites::COMFORTS};

    /// An Archipelago game has no favorite to turn the comfort toggles on.
    /// Return to Start is no option there: every randomizer has it.
    #[test]
    fn the_comfort_toggles_start_on() {
        let options = options();
        for id in COMFORTS
            .into_iter()
            .filter(|id| *id != Setting::ReturnToStart)
        {
            let mut rows = options.as_array().unwrap().iter();
            let row = rows.find(|o| o["id"] == id.word());
            assert_eq!(row.map(|r| &r["default"]), Some(&true.into()), "{id}");
        }
    }

    /// The world reads each option's own value, so a child on through its
    /// parent is on there only by what the parent's row forces.
    #[test]
    fn a_parent_forces_its_children() {
        let options = options();
        for (id, child) in [
            (Setting::RutoInJabu, Setting::JabuOpen),
            (Setting::RutoInJabu, Setting::KingZoraMoved),
            (Setting::Skip(Skip::All), Setting::Skip(Skip::Songs)),
        ] {
            let mut rows = options.as_array().unwrap().iter();
            let row = rows.find(|o| o["id"] == id.word()).unwrap();
            let forces = row["forces"].as_array().unwrap();
            assert!(forces.iter().any(|f| f == child.word()), "{id} {child}");
        }
    }

    /// The world reads its joint groups from the options, not a list of
    /// its own: each member says which group it is in.
    #[test]
    fn each_joint_option_names_its_group() {
        let options = options();
        for (n, group) in JOINT.iter().enumerate() {
            let named = (options.as_array().unwrap().iter()).filter(|o| o["joint"] == n);
            let mut named: Vec<&str> = named.map(|o| o["id"].as_str().unwrap()).collect();
            let mut want = group.iter().map(|id| id.word()).collect::<Vec<_>>();
            named.sort();
            want.sort();
            assert_eq!(named, want, "group {n}");
        }
        let members: usize = JOINT.iter().map(|g| g.len()).sum();
        let tagged = options
            .as_array()
            .unwrap()
            .iter()
            .filter(|o| o.get("joint").is_some());
        assert_eq!(tagged.count(), members);
    }
}
