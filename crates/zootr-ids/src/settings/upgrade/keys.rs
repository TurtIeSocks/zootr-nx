//! The dungeons' keys from before where they land and whether they come as
//! rings were rows of their own: one pick said both, and a toggle beside it
//! kept each kind in its own dungeon.

use serde_json::Value;

use crate::dungeon::KEYED;
use crate::settings::{BossKeys, DungeonKeys, Id, KeyRings, Setting, Settings};

const KEYS_OWN_DUNGEON: &str = "keys-own-dungeon";
const BOSS_KEYS_OWN_DUNGEON: &str = "boss-keys-own-dungeon";

/// Small Keys' old picks that shuffled, each as what Key Rings picks now.
const SHUFFLED: [(&str, KeyRings); 3] = [
    ("rings", KeyRings::On),
    ("singles", KeyRings::Off),
    ("mixed", KeyRings::Random),
];
/// Boss Keys' old pick that did.
const BOSSES_SHUFFLED: &str = "shuffled";

/// The old picks and toggles in `settings` as the rows they became. A
/// toggle did nothing while chests were kept.
pub fn old_keys(settings: &mut Settings) {
    let chests = settings.get(Setting::Chests) == Some(&true.into());
    let mut inside = |toggle| settings.take(toggle) == Some(true.into()) && chests;
    let (smalls, bosses) = (inside(KEYS_OWN_DUNGEON), inside(BOSS_KEYS_OWN_DUNGEON));
    let picked = |settings: &Settings, id: Setting| {
        let pick = settings.get(id).and_then(Value::as_str);
        pick.map(str::to_owned)
    };
    let keys = picked(settings, Setting::Keys);
    if let Some((_, rings)) = SHUFFLED
        .iter()
        .find(|(old, _)| Some(*old) == keys.as_deref())
    {
        let lands = match smalls {
            true => DungeonKeys::OwnDungeon,
            false => DungeonKeys::Anywhere,
        };
        settings.set(Setting::Keys, lands);
        settings.set(Setting::KeyRings, *rings);
    }
    if picked(settings, Setting::BossKeys).as_deref() == Some(BOSSES_SHUFFLED) {
        let lands = match bosses {
            true => BossKeys::OwnDungeon,
            false => BossKeys::Anywhere,
        };
        settings.set(Setting::BossKeys, lands);
    }
    for n in 1..=KEYED {
        if let Some(mode) = settings.take(&Id::Part(Setting::Keys, n).word()) {
            settings.set(Id::Part(Setting::KeyRings, n), mode);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{SettingsVersion, upgrade};

    fn upgraded(old: &[(&str, Value)]) -> Settings {
        let mut settings = Settings::spelled(old.iter().cloned());
        upgrade(&mut settings, SettingsVersion::CURRENT);
        settings
    }

    /// Each old pick deals what it did, wherever its toggle kept it.
    #[test]
    fn an_old_pick_becomes_where_its_keys_land_and_how_they_come() {
        for (old, rings) in SHUFFLED {
            for (own, chests, lands) in [
                (false, true, DungeonKeys::Anywhere),
                (true, true, DungeonKeys::OwnDungeon),
                // With chests kept the toggle did nothing.
                (true, false, DungeonKeys::Anywhere),
            ] {
                let now = upgraded(&[
                    (Setting::Keys.word(), old.into()),
                    (KEYS_OWN_DUNGEON, own.into()),
                    (Setting::Chests.word(), chests.into()),
                ]);
                let want = Settings::from([
                    (Setting::Keys, lands.into()),
                    (Setting::KeyRings, rings.into()),
                    (Setting::Chests, chests.into()),
                ]);
                assert_eq!(now, want, "{old} {own} {chests}");
            }
        }
        for (own, lands) in [(false, BossKeys::Anywhere), (true, BossKeys::OwnDungeon)] {
            let now = upgraded(&[
                (Setting::BossKeys.word(), BOSSES_SHUFFLED.into()),
                (BOSS_KEYS_OWN_DUNGEON, own.into()),
                (Setting::Chests.word(), true.into()),
            ]);
            assert_eq!(now.get(Setting::BossKeys), Some(&lands.into()), "{own}");
            assert_eq!(now.old(BOSS_KEYS_OWN_DUNGEON), None);
        }
    }

    /// A pick that never shuffled stays, and its toggle goes: it did nothing.
    #[test]
    fn a_pick_that_kept_its_word_stays() {
        for keys in [DungeonKeys::Vanilla, DungeonKeys::Start] {
            let now = upgraded(&[
                (Setting::Keys.word(), keys.into()),
                (KEYS_OWN_DUNGEON, true.into()),
            ]);
            assert_eq!(now, Settings::from([(Setting::Keys, keys.into())]));
        }
    }

    /// A dungeon's own roll goes with the row that rolls it now.
    #[test]
    fn a_dungeon_s_carried_mode_moves_to_key_rings() {
        let now = upgraded(&[("keys@3", "rings".into())]);
        let part = Id::Part(Setting::KeyRings, 3);
        assert_eq!(now, Settings::from([(part, "rings".into())]));
    }
}
