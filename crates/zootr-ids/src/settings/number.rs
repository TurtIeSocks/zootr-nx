//! Number settings: their values on their steps.

use serde_json::Value;

use super::{Kind, Setting, SettingDef, Settings};

/// The game's own counts: every cucco of Anju's, and the Big Poes the Poe
/// collector's gold takes.
pub const CUCCOS: i32 = 7;
pub const BIG_POES: i32 = 10;

/// `value` on its number setting's steps: the nearest one from `min`, or
/// `None` outside `min..=max`.
pub fn snap(value: i64, min: i32, max: i32, step: i32) -> Option<i32> {
    let (min, max, step) = (i64::from(min), i64::from(max), i64::from(step));
    if !(min..=max).contains(&value) {
        return None;
    }
    let steps = (value - min + step / 2) / step;
    i32::try_from((min + steps * step).min(max)).ok()
}

/// Number setting `id`'s value in `settings`, on its steps, or its default
/// when unset or out of range. Zero for an id that isn't a number setting.
pub(crate) fn number_of(schema: &[SettingDef], settings: &Settings, id: Setting) -> i32 {
    let Some(Kind::Number {
        default,
        min,
        max,
        step,
    }) = schema.iter().find(|d| d.id == id).map(|d| &d.kind)
    else {
        return 0;
    };
    (settings.get(id).and_then(Value::as_i64))
        .and_then(|v| snap(v, *min, *max, *step))
        .unwrap_or(*default)
}

/// Number setting `id`'s value in `settings`, or `None` at its default,
/// which leaves the game as it is.
pub(crate) fn number_moved(schema: &[SettingDef], settings: &Settings, id: Setting) -> Option<i32> {
    let usual = schema.iter().find(|d| d.id == id)?.kind.default_value();
    let n = number_of(schema, settings, id);
    (usual != n).then_some(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_snaps_to_its_nearest_step_inside_its_range() {
        let snap = |v| snap(v, 0, 1000, 5);
        assert_eq!(snap(0), Some(0));
        assert_eq!(snap(42), Some(40));
        assert_eq!(snap(43), Some(45));
        assert_eq!(snap(1000), Some(1000));
        assert_eq!(snap(-1), None);
        assert_eq!(snap(1001), None);
        // Steps count from the minimum, and the top stays the maximum.
        assert_eq!(super::snap(7, 1, 10, 3), Some(7));
        assert_eq!(super::snap(10, 1, 10, 3), Some(10));
    }
}
