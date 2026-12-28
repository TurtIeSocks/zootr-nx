//! Each cutscene's own skip, before [`Setting::SkipCutscenes`] skipped them
//! all.

use super::SettingsVersion;
use crate::settings::{Setting, Settings, Skip};

/// Any skip on turns the one toggle on. An old seed's items stay put: no
/// logic rule reads a skip.
pub fn old_skips(settings: &mut Settings, from: SettingsVersion) {
    // Two were on by default once.
    let usual =
        |skip| from < SettingsVersion::VANILLA && [Skip::Intro, Skip::Arrivals].contains(&skip);
    let mut any = false;
    for &skip in Skip::ALL {
        any |= match settings.take(skip.word()) {
            Some(on) => on == true,
            None => usual(skip),
        };
    }
    if any {
        settings.set(Setting::SkipCutscenes, true);
    }
}

#[cfg(test)]
mod tests {
    use super::super::upgrade;
    use super::*;

    /// What `saved`, by its old ids, reads as from `version`.
    fn read(saved: &[(&str, bool)], version: SettingsVersion) -> Option<bool> {
        let mut s = Settings::spelled(saved.iter().map(|&(id, on)| (id, on.into())));
        upgrade(&mut s, version);
        for skip in Skip::ALL {
            assert_eq!(s.old(skip.word()), None, "{skip} stays");
        }
        s.get(Setting::SkipCutscenes).map(|on| on == true)
    }

    #[test]
    fn any_old_skip_on_skips_them_all() {
        let all = Setting::SkipCutscenes.word();
        for skip in Skip::ALL {
            let one = [(skip.word(), true)];
            assert_eq!(read(&one, SettingsVersion::PACKS), Some(true), "{skip}");
            let under = [(all, false), (skip.word(), true)];
            assert_eq!(read(&under, SettingsVersion::PACKS), Some(true), "{skip}");
        }
        let over = [(all, true), (Skip::Intro.word(), false)];
        assert_eq!(read(&over, SettingsVersion::PACKS), Some(true));
    }

    #[test]
    fn none_on_skips_nothing() {
        let off = [(Skip::Intro.word(), false), (Skip::Owl.word(), false)];
        assert_eq!(read(&off, SettingsVersion::PACKS), None);
        assert_eq!(read(&[], SettingsVersion::PACKS), None);
        assert_eq!(read(&[], SettingsVersion::VANILLA), None);
    }

    /// The intro and the area intros were skipped by default.
    #[test]
    fn the_oldest_settings_skip_unless_they_turned_both_off() {
        let (intro, arrivals) = (Skip::Intro.word(), Skip::Arrivals.word());
        let oldest = SettingsVersion::RANDOMIZER;
        assert_eq!(read(&[], oldest), Some(true));
        assert_eq!(read(&[(intro, false)], oldest), Some(true));
        assert_eq!(read(&[(intro, false), (arrivals, false)], oldest), None);
    }
}
