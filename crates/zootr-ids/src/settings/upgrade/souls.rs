//! The one choice that shuffled NPC souls, before a toggle for each group.
//! No release had it, but seeds and favorites made while it was built do.

use serde_json::Value;

use crate::npcs::SETTINGS;
use crate::settings::Settings;

const NPC_SOULS: &str = "npc-souls";

/// Its picks past `off`. Each shuffled its own group and those before it.
const PICKS: [&str; SETTINGS.len()] = ["story", "quests", "games", "merchants", "all"];

/// The old pick in `settings` as the toggles it covered.
pub(super) fn groups(settings: &mut Settings) {
    let old = settings.take(NPC_SOULS);
    let pick = old.as_ref().and_then(Value::as_str);
    if let Some(last) = PICKS.iter().position(|p| Some(*p) == pick) {
        for id in &SETTINGS[..=last] {
            settings.or_set(*id, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{SettingsVersion, upgrade};

    #[test]
    fn an_old_pick_turns_on_its_group_and_those_before_it() {
        for (pick, on) in [("off", 0), ("story", 1), ("merchants", 4), ("all", 5)] {
            let saved = serde_json::json!({ NPC_SOULS: pick });
            let mut settings: Settings = serde_json::from_value(saved).unwrap();
            upgrade(&mut settings, SettingsVersion::CURRENT);
            let want: Settings = SETTINGS[..on].iter().map(|&id| (id, true.into())).collect();
            assert_eq!(settings, want, "{pick}");
        }
    }
}
