//! The stamp an install leaves in each target's mod folder: the version of
//! zootr that built it, then what tells one seed's mod from another's.
//! Continue reads it to keep an install or build the seed again.

use std::fs;
use std::path::Path;

use crate::generate::Extras;
use crate::settings::Settings;

/// The file in a mod folder naming the seed an install finished writing.
pub const STAMP: &str = ".zootr-seed";

/// This version of zootr, which a stamp names as its install's builder.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// How a stamp's first line starts, before the version that wrote it.
const VERSION_LINE: &str = "version ";

/// What an install of seed `seed` stamps: [`VERSION`], then
/// [`seed_stamp`]. The dump and the checkout that built it aren't in it:
/// one seed in the same looks is the same install whichever built it.
pub fn seed_key(seed: u64, settings: &Settings, extras: &Extras) -> String {
    format!(
        "{VERSION_LINE}{VERSION}\n{}",
        seed_stamp(seed, settings, extras)
    )
}

/// The seed's part of the stamp in `mod_dir`: [`seed_stamp`] as the seed's
/// install wrote it. None without one.
pub fn stamped_seed(mod_dir: &Path) -> Option<String> {
    Stamp::read(mod_dir).map(|s| s.seed)
}

/// The seed's part of [`seed_key`]: its share string, then what the
/// share code leaves out but the mod differs by. Its colors, audio,
/// season, lights and mods, so two runs of one seed in different looks
/// don't share a stamp, and whether it leaves the tab out, which changes
/// the patch.
pub fn seed_stamp(seed: u64, settings: &Settings, extras: &Extras) -> String {
    let share = crate::share::encode_for_stamp(seed, settings, extras);
    let looks = Extras {
        colors: extras.colors.clone(),
        audio: extras.audio.clone(),
        season: extras.season,
        christmas_lights: extras.christmas_lights,
        overlays: extras.overlays.clone(),
        ..Default::default()
    };
    let looks = match looks.is_empty() {
        true => String::new(),
        false => format!(
            "\nlooks {}",
            serde_json::to_string(&looks).expect("plain data")
        ),
    };
    let tab = match extras.no_randomizer_tab {
        true => "\nno-randomizer-tab",
        false => "",
    };
    format!("{share}{looks}{tab}")
}

/// A stamp read back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stamp {
    /// The version of zootr that built the install. None for a stamp from
    /// before stamps kept it.
    pub version: Option<String>,
    /// Its [`seed_stamp`].
    pub seed: String,
}

impl Stamp {
    /// The stamp in `mod_dir`. None without one.
    pub fn read(mod_dir: &Path) -> Option<Self> {
        Self::parse(&fs::read_to_string(mod_dir.join(STAMP)).ok()?)
    }

    /// A stamp's text: [`seed_key`]'s, or one from before stamps kept the
    /// version, which began with two lines of the build and the dump.
    pub fn parse(text: &str) -> Option<Self> {
        match text.strip_prefix(VERSION_LINE) {
            Some(rest) => {
                let (version, seed) = rest.split_once('\n')?;
                Some(Self {
                    version: Some(version.to_owned()),
                    seed: seed.to_owned(),
                })
            }
            None => Some(Self {
                version: None,
                seed: text.splitn(3, '\n').nth(2)?.to_owned(),
            }),
        }
    }

    /// Whether a version older than this one built it. A stamp from
    /// before versions, or with one this version can't read, is older.
    pub fn older(&self) -> bool {
        let built = self.version.as_deref().and_then(numbers);
        built < numbers(VERSION)
    }
}

/// A version's numbers, `0.33.1` as `[0, 33, 1]`, anything after a `-` or
/// `+` left out. None when a part isn't a number.
fn numbers(version: &str) -> Option<Vec<u64>> {
    let plain = version.split(['-', '+']).next()?;
    plain.split('.').map(|n| n.parse().ok()).collect()
}

/// Whether Continue keeps the install stamped `stamp` for a run whose
/// seed stamps `seed`, `test` for a run the CLI made. Another seed or none
/// is installed. A test run keeps any build of its seed, so a branch's
/// build stays until it's replaced by hand. Any other run keeps one this
/// version or a newer one built, and builds one an older version made
/// again, which brings it this version's fixes.
pub fn keeps(stamp: Option<&Stamp>, seed: &str, test: bool) -> bool {
    match stamp {
        Some(stamp) if stamp.seed == seed => test || !stamp.older(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEED: &str = "ZR2-FakeSeed";

    /// The stamp `version` writes for [`SEED`].
    fn built_by(version: &str) -> Stamp {
        Stamp::parse(&format!("{VERSION_LINE}{version}\n{SEED}")).unwrap()
    }

    #[test]
    fn a_stamp_holds_the_version_and_the_seed_and_not_the_dump() {
        let (settings, extras) = (Settings::new(), Extras::default());
        let key = seed_key(7, &settings, &extras);
        let seed = seed_stamp(7, &settings, &extras);
        assert_eq!(key, format!("version {VERSION}\n{seed}"));
        let read = Stamp::parse(&key).unwrap();
        assert_eq!(read.version.as_deref(), Some(VERSION));
        assert_eq!(read.seed, seed);
    }

    #[test]
    fn continue_keeps_any_build_of_a_test_runs_seed() {
        for version in ["0.0.1", VERSION, "999.0.0"] {
            assert!(keeps(Some(&built_by(version)), SEED, true), "{version}");
        }
    }

    #[test]
    fn continue_reinstalls_a_seed_an_older_version_built() {
        assert!(built_by("0.0.1").older());
        assert!(!keeps(Some(&built_by("0.0.1")), SEED, false));
    }

    #[test]
    fn continue_keeps_a_seed_this_version_or_a_newer_one_built() {
        for version in [VERSION, "999.0.0", "999.0.0-beta.1"] {
            assert!(keeps(Some(&built_by(version)), SEED, false), "{version}");
        }
    }

    #[test]
    fn continue_installs_over_another_seed_or_none() {
        let other = Stamp {
            seed: "ZR2-FakeOther".into(),
            ..built_by(VERSION)
        };
        for test in [false, true] {
            assert!(!keeps(None, SEED, test), "nothing installed");
            assert!(!keeps(Some(&other), SEED, test), "another seed");
        }
    }

    #[test]
    fn a_stamp_from_before_versions_counts_as_older() {
        let old = Stamp::parse(&format!("fake build\n/fake/romfs\n{SEED}")).unwrap();
        assert_eq!(old.version, None);
        assert_eq!(old.seed, SEED);
        assert!(old.older());
        assert!(!keeps(Some(&old), SEED, false), "built again");
        assert!(keeps(Some(&old), SEED, true), "a test run keeps it");
        assert!(built_by("not a version").older());
    }

    #[test]
    fn a_seed_without_the_tab_has_its_own_stamp() {
        let settings = Settings::new();
        let key = |no_randomizer_tab| {
            let extras = Extras {
                no_randomizer_tab,
                ..Default::default()
            };
            seed_key(7, &settings, &extras)
        };
        assert_ne!(key(false), key(true), "a reinstall writes the other patch");
        assert_eq!(
            key(true),
            key(false) + "\nno-randomizer-tab",
            "one with it keeps its stamp"
        );
    }

    #[test]
    fn a_seed_in_another_look_has_its_own_stamp() {
        let settings = Settings::new();
        let plain = Extras::default();
        let stamp = |extras: &Extras| seed_stamp(7, &settings, extras);
        let colors = Extras::default()
            .styled(
                crate::generate::Drafts {
                    colors: [(
                        "hair".to_string(),
                        crate::colors::Pick::Mode(crate::colors::Mode::Random),
                    )]
                    .into(),
                    ..Default::default()
                },
                7,
            )
            .unwrap();
        let audio = Extras {
            audio: [("FakeSlot".to_string(), "FakeTrack".to_string())].into(),
            ..Default::default()
        };
        let mods = Extras {
            overlays: vec!["/fake/mod".into()],
            ..Default::default()
        };
        let winter = Extras {
            season: crate::season::Season::Winter,
            ..Default::default()
        };
        let lights = Extras {
            christmas_lights: true,
            ..Default::default()
        };
        let stamps = [&plain, &colors, &audio, &mods, &winter, &lights].map(stamp);
        for (i, a) in stamps.iter().enumerate() {
            for b in &stamps[i + 1..] {
                assert_ne!(a, b, "two looks, two stamps");
            }
        }
        assert_eq!(
            stamp(&plain),
            crate::share::encode_for_stamp(7, &settings, &plain),
            "a plain seed keeps its stamp"
        );
    }
}
