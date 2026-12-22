//! The options as the world exposes them.

use serde_json::{Value, json};

use super::super::{
    JOINT, OPTIONS, SETS, SPLIT, ap_forces, default_of, described, offered, option_name, rolls,
};
use crate::settings::{Kind, SettingDef, schema, was_toggle};

/// Each exposed option as AP builds it.
pub(super) fn options() -> Value {
    let defs = schema();
    let rows = OPTIONS
        .iter()
        .filter_map(|id| defs.iter().find(|d| d.id == *id));
    let rows = rows.map(|d| {
        let mut row = match &d.kind {
            Kind::Toggle { .. } => json!({
                "id": d.id, "label": d.label, "description": described(d.id, d.description),
                "kind": "toggle", "default": default_of(d),
            }),
            Kind::Choice { default, .. } => json!({
                "id": d.id, "label": d.label, "description": described(d.id, d.description),
                "kind": "choice", "default": default,
                "options": offered(d.id, &d.kind)
                    .map(|o| {
                        let mut row = json!({
                            "id": o.id, "name": option_name(&o.id),
                            "label": o.label, "forces": ap_forces(d.id, &o.id, &o.forces),
                        });
                        if let Some(among) = rolls(d.id, &o.id) {
                            row["rolls"] = json!(among);
                        }
                        // The world rolls each part, as `ap::SPLIT` says.
                        if let Some((.., parts, among)) =
                            SPLIT.iter().find(|s| (s.0, s.1) == (d.id, &o.id))
                        {
                            row["parts"] = json!({ "count": parts, "among": among });
                        }
                        row
                    })
                    .collect::<Vec<_>>(),
            }),
            Kind::Number {
                default,
                min,
                max,
                step,
            } => json!({
                "id": d.id, "label": d.label, "description": d.description,
                "kind": "number", "default": default, "min": min, "max": max, "step": step,
            }),
            Kind::Inventory { default } => json!({
                "id": d.id, "label": d.label, "description": d.description,
                "kind": "inventory", "default": default,
            }),
            Kind::Goal { default } => json!({
                "id": d.id, "label": d.label, "description": d.description,
                "kind": "goal", "default": default,
            }),
        };
        // A YAML from when this choice was a toggle still says true or false.
        if let (Some(on), Some(off)) = (was_toggle(d.id, true), was_toggle(d.id, false)) {
            row["toggle"] = json!({ "true": option_name(&on), "false": option_name(&off) });
        }
        // The group of options whose combinations the world's tests run.
        if let Some(group) = JOINT.iter().position(|g| g.contains(&d.id)) {
            row["joint"] = group.into();
        }
        row
    });
    let sets = SETS.iter().map(|set| {
        let members = set.members();
        let on = |d: &&SettingDef| matches!(d.kind, Kind::Toggle { default: true });
        let mut row = json!({
            "id": set.id, "label": set.label, "kind": "set",
            "description": set.description,
            "options": (members.iter())
                .map(|d| json!({ "id": d.id, "label": d.label }))
                .collect::<Vec<_>>(),
            "default": members.iter().filter(on).map(|d| &d.id).collect::<Vec<_>>(),
        });
        if let Some(parent) = set.parent() {
            row["parent"] = json!(parent);
        }
        row
    });
    Value::Array(rows.chain(sets).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Setting, favorites::COMFORTS};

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
