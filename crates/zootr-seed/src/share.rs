//! Share codes: a seed with its settings and extras in one line of text,
//! so a friend can build the same mod. The icons confirm the match.

use anyhow::{Context, Result, anyhow, bail, ensure};
use serde::{Deserialize, Serialize};
use zstd::bulk::Compressor;

use crate::generate::Extras;
use crate::plain::Plain;
use crate::rng::time_seed;
use crate::settings::{Settings, SettingsVersion};

/// Starts every code, and names the format so a later one can differ:
/// `ZR2-` codes are read with vanilla defaults.
const PREFIX: &str = "ZR2-";
/// Starts a code for settings alone, so a player can tell at a glance
/// that it names no seed. Read as `ZR2-` codes are, with vanilla defaults.
const SETTINGS_PREFIX: &str = "ZRS-";
/// Started codes from before the defaults went vanilla.
const OLD_PREFIX: &str = "ZR1-";
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
/// Far above any real settings, so a bad code can't ask for a huge buffer.
const MAX_JSON: usize = 1 << 20;

/// What a player reads of a code with a part missing or changed.
const DAMAGED: &str =
    "This share code got cut or changed on the way. Copy the whole code again and paste it in";
/// What a player reads of a whole code this version can't use.
const OTHER_VERSION: &str =
    "This share code is from another version of the app. Update the app and paste it in again";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Shared {
    /// The seed, or none for a code that shares only the settings:
    /// whoever reads it draws a new one. Codes from before it could be
    /// left out always have one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<u64>,
    pub settings: Settings,
    #[serde(default, skip_serializing_if = "Extras::is_empty")]
    pub extras: Extras,
    /// Which defaults `settings` were saved under. `ZR2-` codes from before
    /// it was written are [`SettingsVersion::SHUFFLED`].
    #[serde(default = "unwritten")]
    pub settings_version: SettingsVersion,
}

/// What a `ZR2-` code that names no version was saved under.
fn unwritten() -> SettingsVersion {
    SettingsVersion::SHUFFLED
}

/// Whether `text` looks like a share code rather than a seed number.
pub fn is_code(text: &str) -> bool {
    let text = text.trim();
    [PREFIX, SETTINGS_PREFIX, OLD_PREFIX]
        .iter()
        .any(|p| text.starts_with(p))
}

/// The code for a seed. It leaves the build out: placements are the same
/// on both, and the receiver's own target picks theirs. It leaves the
/// colors and music out too: the receiver uses their own.
pub fn encode(seed: u64, settings: &Settings, extras: &Extras) -> String {
    pack(Some(seed), settings, extras, true)
}

/// [`encode`]'s code without its checksum, as every code was before it had
/// one. Installs are told apart by it, so it can't change under them.
pub(crate) fn encode_for_stamp(seed: u64, settings: &Settings, extras: &Extras) -> String {
    pack(Some(seed), settings, extras, false)
}

/// The code for settings alone: it names no seed, so whoever pastes it
/// draws a new one. Built as [`encode`] builds one.
pub fn encode_settings(settings: &Settings, extras: &Extras) -> String {
    pack(None, settings, extras, true)
}

/// The checksum is zstd's own, so versions from before it check it too.
fn pack(seed: Option<u64>, settings: &Settings, extras: &Extras, checksum: bool) -> String {
    let shared = Shared {
        seed,
        settings: settings.clone(),
        extras: Extras {
            release: None,
            ..extras.cosmetic_free()
        },
        settings_version: SettingsVersion::CURRENT,
    };
    let json = serde_json::to_vec(&shared).expect("plain data serializes");
    let packed = Compressor::new(19)
        .and_then(|mut zstd| {
            zstd.include_checksum(checksum)?;
            zstd.compress(&json)
        })
        .expect("compressing to memory works");
    let prefix = match seed {
        Some(_) => PREFIX,
        None => SETTINGS_PREFIX,
    };
    format!("{prefix}{}", to_base64(&packed))
}

pub fn decode(code: &str) -> Result<Shared> {
    let code = code.trim();
    // Each prefix's body, whether it's from before the defaults went
    // vanilla, and whether it names a seed.
    let (body, old, seeded) = if let Some(body) = code.strip_prefix(PREFIX) {
        (body, false, true)
    } else if let Some(body) = code.strip_prefix(SETTINGS_PREFIX) {
        (body, false, false)
    } else {
        let body = code.strip_prefix(OLD_PREFIX).context("not a share code")?;
        (body, true, true)
    };
    let packed = from_base64(body)
        .context("a share code got cut or changed")
        .context(Plain(DAMAGED.into()))?;
    let json = zstd::bulk::decompress(&packed, MAX_JSON)
        .context("a share code got cut")
        .context(Plain(DAMAGED.into()))?;
    let mut shared: Shared = serde_json::from_slice(&json).map_err(|e| {
        // A changed character can still unpack, into JSON that doesn't parse.
        let (raw, plain) = match e.is_data() {
            true => ("a share code from another version", OTHER_VERSION),
            false => ("a share code got changed", DAMAGED),
        };
        anyhow!(e).context(raw).context(Plain(plain.into()))
    })?;
    if shared.seed.is_some() != seeded {
        let says = if seeded { "it names" } else { "it leaves out" };
        let raw = anyhow!("a share code got changed: its start says {says} a seed");
        return Err(raw.context(Plain(DAMAGED.into())));
    }
    let from = match old {
        true => SettingsVersion::RANDOMIZER,
        false => shared.settings_version,
    };
    shared.extras.vanilla |= crate::settings::upgrade(&mut shared.settings, from);
    crate::settings::keep_deal(&mut shared.settings, from);
    // A code with no seed draws a new one, which takes today's rules.
    match shared.seed {
        Some(_) => shared.extras.keep_rules(&shared.settings, from),
        None => (shared.extras.boss_moat, shared.extras.songless_door) = (false, false),
    }
    shared.settings_version = SettingsVersion::CURRENT;
    // Codes from before [`encode`] left the build out.
    shared.extras.release = None;
    Ok(shared)
}

/// URL-safe base64 without padding, so a code survives chat apps.
fn to_base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..=chunk.len() {
            out.push(ALPHABET[(n >> (18 - 6 * i)) as usize & 63] as char);
        }
    }
    out
}

fn from_base64(text: &str) -> Result<Vec<u8>> {
    ensure!(text.len() % 4 != 1, "odd length");
    let digit = |c: u8| match ALPHABET.iter().position(|&a| a == c) {
        Some(d) => Ok(d as u32),
        None => bail!("{:?} isn't in a share code", c as char),
    };
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    for chunk in text.as_bytes().chunks(4) {
        let mut n = 0;
        for (i, &c) in chunk.iter().enumerate() {
            n |= digit(c)? << (18 - 6 * i);
        }
        for i in 0..chunk.len() - 1 {
            out.push((n >> (16 - 8 * i)) as u8);
        }
    }
    Ok(out)
}

/// What the text of a seed box builds ([`typed`]).
#[derive(Debug, Clone)]
pub struct Typed {
    pub seed: u64,
    pub settings: Settings,
    pub extras: Extras,
    /// The settings and extras came from a share code.
    pub shared: bool,
}

/// Reads `text`: a seed number, or blank to draw one, builds with
/// `settings` and `extras`. A share code brings its own of both, and its
/// seed if it names one. It leaves mods and music out, so this machine's
/// folders in `extras` stay.
pub fn typed(text: Option<&str>, settings: &Settings, extras: Extras) -> Result<Typed> {
    let own = |seed| Typed {
        seed,
        settings: settings.clone(),
        extras: extras.clone(),
        shared: false,
    };
    match text.map(str::trim) {
        None | Some("") => Ok(own(time_seed())),
        Some(code) if is_code(code) => {
            let code = decode(code)?;
            Ok(Typed {
                seed: code.seed.unwrap_or_else(time_seed),
                settings: code.settings,
                extras: Extras {
                    overlays: extras.overlays,
                    music_folders: extras.music_folders,
                    n64_rom: extras.n64_rom,
                    ..code.extras
                },
                shared: true,
            })
        }
        Some(s) => Ok(own(
            (s.parse()).map_err(|_| anyhow!("A seed is a whole number"))?
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Release;
    use crate::known::item;
    use crate::settings::{ChildStory, DoorOfTime, Logic, OpenForest, Setting, Sizes, tricks};

    #[test]
    fn base64_round_trips_every_tail_length() {
        for len in 0..10u8 {
            let bytes: Vec<u8> = (0..len).map(|b| b.wrapping_mul(97)).collect();
            assert_eq!(from_base64(&to_base64(&bytes)).unwrap(), bytes);
        }
        assert_eq!(to_base64(b"Man"), "TWFu");
        assert_eq!(to_base64(&[0xfb, 0xff]), "-_8");
    }

    #[test]
    fn a_code_brings_back_the_seed_settings_and_extras() {
        let settings = Settings::from([
            (Setting::OpenForest, OpenForest::Open.into()),
            (Setting::Logic, Logic::Glitchless.into()),
        ]);
        let extras = Extras {
            give: vec![item::HOOKSHOT.to_string()],
            ..Default::default()
        };
        let code = encode(u64::MAX, &settings, &extras);
        assert!(is_code(&code) && !is_code("12345"));
        let back = decode(&format!("  {code}\n")).unwrap();
        assert_eq!(
            (back.seed, back.settings, back.extras),
            (Some(u64::MAX), settings, extras)
        );
    }

    #[test]
    fn a_seed_boxs_text_is_a_number_a_code_or_blank() {
        let settings = Settings::from([(Setting::Logic, Logic::Glitchless.into())]);
        let own = Extras {
            overlays: vec!["/fake/mod".into()],
            give: vec![item::HOOKSHOT.to_string()],
            ..Default::default()
        };
        let read = |text| typed(text, &settings, own.clone());
        let number = read(Some(" 12 ")).unwrap();
        assert_eq!((number.seed, number.shared), (12, false));
        assert_eq!(
            (number.settings, number.extras),
            (settings.clone(), own.clone())
        );
        for blank in [None, Some(""), Some("  ")] {
            assert!(!read(blank).unwrap().shared);
        }
        let error = read(Some("twelve")).unwrap_err();
        assert_eq!(error.to_string(), "A seed is a whole number");

        let theirs = Settings::from([(Setting::OpenForest, OpenForest::Open.into())]);
        let code = encode(7, &theirs, &Extras::default());
        let shared = read(Some(&format!(" {code} "))).unwrap();
        assert_eq!(
            (shared.seed, shared.settings, shared.shared),
            (7, theirs, true)
        );
        assert_eq!(
            shared.extras.overlays, own.overlays,
            "this machine's mods stay"
        );
        assert!(shared.extras.give.is_empty(), "the rest is the code's");
    }

    #[test]
    fn a_code_carries_the_exclusion_list_and_an_empty_one_adds_nothing() {
        let settings = Settings::from([(Setting::OpenForest, OpenForest::Open.into())]);
        let names = crate::check_names::all().values().take(100).cloned();
        let extras = Extras {
            exclude: names.collect(),
            ..Default::default()
        };
        let code = encode(7, &settings, &extras);
        assert_eq!(decode(&code).unwrap().extras, extras);
        // A hundred names from every area fit one chat message (Step 0:
        // 1692 characters; a list grouped by area, half that).
        assert!(code.len() < 2000, "{} characters", code.len());
        let plain = encode(7, &settings, &Extras::default());
        let json = zstd::bulk::decompress(&from_base64(&plain[4..]).unwrap(), MAX_JSON).unwrap();
        let json = String::from_utf8(json).unwrap();
        assert!(!json.contains("exclude"), "{json}");
    }

    #[test]
    fn each_prefix_says_whether_a_seed_comes_with_it() {
        let settings = Settings::from([(Setting::OpenForest, OpenForest::Open.into())]);
        let extras = Extras::default();
        let whole = encode(7, &settings, &extras);
        let bare = encode_settings(&settings, &extras);
        let swap = |code: &str, from: &str, to: &str| code.replacen(from, to, 1);
        assert!(decode(&swap(&whole, "ZR2-", "ZRS-")).is_err());
        assert!(decode(&swap(&bare, "ZRS-", "ZR2-")).is_err());
    }

    #[test]
    fn a_code_can_leave_the_seed_out() {
        let settings = Settings::from([(Setting::OpenForest, OpenForest::Open.into())]);
        let extras = Extras {
            give: vec![item::HOOKSHOT.to_string()],
            ..Default::default()
        };
        let code = encode_settings(&settings, &extras);
        assert!(code.starts_with("ZRS-") && is_code(&code));
        let back = decode(&code).unwrap();
        assert_eq!(
            (back.seed, back.settings, back.extras),
            (None, settings.clone(), extras.clone())
        );
        assert_eq!(
            decode(&encode(0, &settings, &extras)).unwrap().seed,
            Some(0)
        );
        assert_ne!(code, encode(0, &settings, &extras));
    }

    #[test]
    fn a_code_leaves_the_build_to_the_receiver() {
        let extras = Extras {
            give: vec![item::HOOKSHOT.to_string()],
            release: Some(Release::V100),
            ..Default::default()
        };
        let code = encode(7, &Settings::new(), &extras);
        let without = Extras {
            release: None,
            ..extras.clone()
        };
        assert_eq!(code, encode(7, &Settings::new(), &without));
        assert_eq!(decode(&code).unwrap().extras, without);
        let old = Shared {
            seed: Some(7),
            settings: Settings::new(),
            extras,
            settings_version: SettingsVersion::SHUFFLED,
        };
        let packed = zstd::bulk::compress(&serde_json::to_vec(&old).unwrap(), 19).unwrap();
        let old = decode(&format!("{PREFIX}{}", to_base64(&packed))).unwrap();
        assert_eq!(old.extras.release, None, "an older code's build is dropped");
    }

    #[test]
    fn an_old_code_keeps_the_randomizers_defaults() {
        let settings = Settings::from([(Setting::Chests, false.into())]);
        let code = encode(7, &settings, &Extras::default());
        assert!(code.starts_with("ZR2-"));
        assert_eq!(decode(&code).unwrap().settings, settings);
        let old = code.replacen("ZR2-", "ZR1-", 1);
        assert!(is_code(&old));
        let mut want = crate::settings::before_vanilla();
        want.set(Setting::Chests, false);
        want.set(Setting::PackSizes, Sizes::Vanilla);
        want.set(Setting::RedeadsNeedSunsSong, true);
        assert_eq!(decode(&old).unwrap().settings, want);
    }

    /// A seed dealt while bosses brought the moat scene may hold a stone
    /// behind it. Its settings alone, and a game that's no randomizer, don't.
    #[test]
    fn a_code_from_before_the_moat_stones_keeps_its_bosses() {
        let randomizer = Settings::from([(Setting::Chests, true.into())]);
        let old = |code: String| {
            let mut json = serde_json::to_value(decode(&code).unwrap()).unwrap();
            json["settings_version"] = serde_json::to_value(SettingsVersion::REDEADS).unwrap();
            let packed = zstd::bulk::compress(json.to_string().as_bytes(), 19).unwrap();
            let prefix = match json.get("seed") {
                Some(seed) if !seed.is_null() => PREFIX,
                _ => SETTINGS_PREFIX,
            };
            decode(&format!("{prefix}{}", to_base64(&packed))).unwrap()
        };
        let extras = Extras::default();
        let code = encode(7, &randomizer, &extras);
        assert!(!decode(&code).unwrap().extras.boss_moat);
        let kept = old(code).extras;
        assert!(kept.boss_moat);
        assert!(
            decode(&encode(7, &randomizer, &kept))
                .unwrap()
                .extras
                .boss_moat
        );
        assert!(
            !decode(&encode_settings(&randomizer, &kept))
                .unwrap()
                .extras
                .boss_moat
        );
        assert!(!old(encode_settings(&randomizer, &extras)).extras.boss_moat);
        assert!(!old(encode(7, &Settings::new(), &extras)).extras.boss_moat);
    }

    /// The Song of Time may lie behind a door that asked for no song.
    #[test]
    fn a_code_from_before_the_held_song_keeps_its_door() {
        let closed = Settings::from([(Setting::Chests, true.into())]);
        let open = Settings::from([
            (Setting::Chests, true.into()),
            (Setting::DoorOfTime, DoorOfTime::Open.into()),
        ]);
        let old = |code: String| {
            let mut json = serde_json::to_value(decode(&code).unwrap()).unwrap();
            json["settings_version"] = serde_json::to_value(SettingsVersion::MOAT_STONES).unwrap();
            let packed = zstd::bulk::compress(json.to_string().as_bytes(), 19).unwrap();
            decode(&format!("{PREFIX}{}", to_base64(&packed))).unwrap()
        };
        let code = |settings: &Settings, extras: &Extras| encode(7, settings, extras);
        let today = decode(&code(&closed, &Extras::default())).unwrap();
        assert!(!today.extras.songless_door);
        let kept = old(code(&closed, &Extras::default()));
        assert!(kept.extras.songless_door && !kept.extras.boss_moat);
        let story = kept.settings.get(Setting::ChildStoryNeeds).unwrap();
        assert_eq!(story, ChildStory::Stones.word());
        let again = decode(&code(&closed, &kept.extras)).unwrap();
        assert!(again.extras.songless_door);
        let reroll = decode(&encode_settings(&closed, &kept.extras)).unwrap();
        assert!(
            !reroll.extras.songless_door,
            "a new seed takes today's rule"
        );
        let open = old(code(&open, &Extras::default()));
        assert!(!open.extras.songless_door);
    }

    #[test]
    fn a_code_from_before_beans_keeps_its_bean_seller_check() {
        let settings = Settings::from([(Setting::Merchants, true.into())]);
        let code = encode(7, &settings, &Extras::default());
        assert_eq!(decode(&code).unwrap().settings, settings);
        // A `ZR2-` code that names no version is from before Beans.
        let mut json = serde_json::to_value(decode(&code).unwrap()).unwrap();
        json.as_object_mut().unwrap().remove("settings_version");
        let packed = zstd::bulk::compress(json.to_string().as_bytes(), 19).unwrap();
        let old = decode(&format!("{PREFIX}{}", to_base64(&packed))).unwrap();
        assert_eq!(old.settings.get(Setting::Beans), Some(&"shuffled".into()));
    }

    #[test]
    fn a_code_from_before_the_forest_split_opens_it_for_both_ages() {
        let forest = Setting::OpenForest;
        let settings = Settings::from([(forest, true.into())]);
        let old = Shared {
            seed: Some(7),
            settings: settings.clone(),
            extras: Extras::default(),
            settings_version: SettingsVersion::FROGS,
        };
        let packed = zstd::bulk::compress(&serde_json::to_vec(&old).unwrap(), 19).unwrap();
        let old = decode(&format!("{PREFIX}{}", to_base64(&packed))).unwrap();
        let adult = Setting::OpenForestAdult;
        assert_eq!(old.settings.get(adult), Some(&true.into()));
        assert_eq!(old.settings.get(forest), Some(&"open".into()));
        let settings = Settings::from([(forest, "open".into())]);
        let new = decode(&encode(7, &settings, &Extras::default())).unwrap();
        assert_eq!(new.settings, settings);
    }

    #[test]
    fn a_code_with_an_items_trick_on_still_says_only_that() {
        for item in tricks::ITEMS {
            let settings = Settings::from([(item.everywhere, true.into())]);
            let code = encode(7, &settings, &Extras::default());
            assert_eq!(decode(&code).unwrap().settings, settings);
        }
    }

    /// What a player reads of `code`'s error, and the chain under it.
    fn said(code: &str) -> (String, String) {
        let error = decode(code).unwrap_err();
        let (plain, raw) = crate::plain::split(&error).expect("a player's wording");
        (plain.to_owned(), raw)
    }

    #[test]
    fn a_damaged_code_says_to_copy_it_again() {
        let settings = Settings::from([(Setting::OpenForest, OpenForest::Open.into())]);
        let code = encode(7, &settings, &Extras::default());
        // Cut at every length, so a tail base64 can't read is among them.
        for end in PREFIX.len()..code.len() {
            let (plain, raw) = said(&code[..end]);
            assert_eq!(plain, DAMAGED, "cut at {end}");
            assert!(raw.contains("a share code got"), "{raw}");
        }
        // A character no code holds, and a start that lies about the seed.
        let middle = code.len() / 2;
        let changed = format!("{}!{}", &code[..middle], &code[middle + 1..]);
        assert_eq!(said(&changed).0, DAMAGED);
        assert_eq!(said(&code.replacen("ZR2-", "ZRS-", 1)).0, DAMAGED);
        assert!(decode("12345").is_err());
    }

    #[test]
    fn no_changed_character_reads_as_other_settings() {
        let settings = Settings::from([
            (Setting::OpenForest, OpenForest::Open.into()),
            (Setting::Logic, Logic::Glitchless.into()),
        ]);
        let extras = Extras::default();
        for code in [
            encode(7, &settings, &extras),
            encode_settings(&settings, &extras),
        ] {
            let whole = decode(&code).unwrap();
            for at in PREFIX.len()..code.len() {
                for &c in ALPHABET {
                    let mut changed = code.clone().into_bytes();
                    changed[at] = c;
                    let changed = String::from_utf8(changed).unwrap();
                    match decode(&changed) {
                        // The last character may hold bits no byte uses.
                        Ok(back) => assert_eq!(back, whole, "{changed}"),
                        Err(_) => assert_eq!(said(&changed).0, DAMAGED, "{changed}"),
                    }
                }
            }
        }
    }

    #[test]
    fn a_stamps_code_is_as_codes_were_before_the_checksum() {
        let settings = Settings::from([(Setting::OpenForest, OpenForest::Open.into())]);
        let extras = Extras::default();
        let bare = encode_for_stamp(7, &settings, &extras);
        let whole = decode(&encode(7, &settings, &extras)).unwrap();
        let json = serde_json::to_vec(&whole).unwrap();
        let before = zstd::bulk::compress(&json, 19).unwrap();
        assert_eq!(bare, format!("{PREFIX}{}", to_base64(&before)));
        assert_eq!(decode(&bare).unwrap(), whole, "an older code still reads");
    }

    #[test]
    fn a_code_from_a_newer_version_says_to_update() {
        let newer = br#"{"seed":7,"settings":["a shape of its own"]}"#;
        let packed = zstd::bulk::compress(newer, 19).unwrap();
        let (plain, raw) = said(&format!("{PREFIX}{}", to_base64(&packed)));
        assert_eq!(plain, OTHER_VERSION);
        assert!(
            raw.starts_with("a share code from another version: "),
            "{raw}"
        );
    }
}
