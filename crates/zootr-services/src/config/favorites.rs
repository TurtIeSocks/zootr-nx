//! Favorites: drafts kept by name, a setting set with its plando, its
//! colors and its music. The player's own live in the config, and three come
//! built in ([`built_in`]).

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

use zootr_cosmetics::{audio, colors, season};
use zootr_ids::settings::Settings;
use zootr_ids::settings::favorites::built_in;
use zootr_seed::shuffle::Fixed;

/// A draft the player keeps by name: its settings, plando, colors and
/// music. Never a test setup or flag edits.
///
/// A pane is `None` when the favorite says nothing about it, which is how a
/// favorite saved before the panes were kept reads, and how a built-in
/// stands. `Some` with nothing in it says "nothing here": the plando
/// clears, the colors go Vanilla, the music goes vanilla.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Favorite {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// When it was saved or last updated, in seconds as History's times.
    pub time: u32,
    pub settings: Settings,
    /// The plando it pins: chest hash to the item it holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        feature = "specta",
        specta(type = Option<std::collections::BTreeMap<String, String>>)
    )]
    pub place: Option<Fixed>,
    /// The exclusion list it keeps: checks by name that hold filler only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exclude: Option<Vec<String>>,
    /// The colors as the Colors pane asked for them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colors: Option<colors::Draft>,
    /// The music as the Audio pane asked for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio: Option<audio::Draft>,
    /// The season as the Colors pane asked for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub season: Option<season::Pick>,
    /// Whether it hangs Christmas lights in the towns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub christmas_lights: Option<bool>,
}

/// The settings of the favorite called `name`: a built-in by its id or
/// name, else one of `mine` by name, ignoring case either way.
pub fn find(name: &str, mine: &[Favorite]) -> Result<Settings> {
    let built = built_in();
    let found = (built.iter())
        .find(|b| b.id.eq_ignore_ascii_case(name) || b.name.eq_ignore_ascii_case(name))
        .map(|b| &b.settings)
        .or_else(|| {
            (mine.iter())
                .find(|f| f.name.eq_ignore_ascii_case(name))
                .map(|f| &f.settings)
        });
    match found {
        Some(settings) => Ok(settings.clone()),
        None => {
            let names: Vec<&str> = (built.iter().map(|b| b.id))
                .chain(mine.iter().map(|f| f.name.as_str()))
                .collect();
            bail!("no favorite is called {name}: there's {}", names.join(", "))
        }
    }
}

/// Fails when `mine` can't be kept: a name blank, taken twice, or a
/// built-in's, ignoring case.
pub fn check(mine: &[Favorite]) -> Result<()> {
    let taken: Vec<String> = (built_in().iter())
        .flat_map(|b| [b.id, b.name])
        .map(str::to_lowercase)
        .collect();
    let mut seen = Vec::new();
    for f in mine {
        let name = f.name.trim().to_lowercase();
        if name.is_empty() {
            bail!("a favorite needs a name");
        }
        if taken.contains(&name) || seen.contains(&name) {
            bail!("a favorite is already called {}", f.name.trim());
        }
        seen.push(name);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_cosmetics::audio::Draft as AudioDraft;
    use zootr_cosmetics::colors::{Draft as PaletteDraft, Mode, Pick};
    use zootr_game::known::item;
    use zootr_ids::settings::Setting;
    use zootr_ids::settings::favorites::{randomizer, vanilla_plus};

    fn mine(name: &str, settings: Settings) -> Favorite {
        Favorite {
            name: name.into(),
            note: String::new(),
            time: 0,
            settings,
            place: None,
            exclude: None,
            colors: None,
            audio: None,
            season: None,
            christmas_lights: None,
        }
    }

    /// A favorite's own draft, panes named.
    fn draft(name: &str) -> Favorite {
        Favorite {
            place: Some(Fixed::from([(7, item::HOOKSHOT.to_string())])),
            exclude: Some(vec!["KF Fake Chest".into()]),
            colors: Some(PaletteDraft::from([(
                "kokiri-tunic".into(),
                Pick::Mode(Mode::Random),
            )])),
            audio: Some(AudioDraft::default()),
            season: Some(season::Pick::Winter),
            christmas_lights: Some(true),
            ..mine(name, Settings::new())
        }
    }

    #[test]
    fn a_favorite_keeps_its_draft_and_an_old_one_says_nothing() {
        let kept = draft("My Run");
        let json = serde_json::to_string(&kept).unwrap();
        assert_eq!(serde_json::from_str::<Favorite>(&json).unwrap(), kept);

        // A favorite saved before the panes were kept says nothing about them.
        let old = serde_json::to_string(&mine("Old", Settings::new())).unwrap();
        assert!(!old.contains("place") && !old.contains("colors"), "{old}");
        assert!(!old.contains("exclude"), "{old}");
        let read: Favorite = serde_json::from_str(&old).unwrap();
        assert_eq!((read.place, read.colors, read.audio), (None, None, None));
        assert_eq!((read.exclude, read.season), (None, None));
        assert_eq!(read.christmas_lights, None);

        // An empty pane is "nothing here", not silence: it clears.
        let cleared: Favorite = serde_json::from_str(
            r#"{"name":"Cleared","time":0,"settings":{},"place":{},"exclude":[],"colors":{},"audio":{}}"#,
        )
        .unwrap();
        assert_eq!(
            (cleared.place, cleared.colors, cleared.audio),
            (
                Some(Fixed::new()),
                Some(PaletteDraft::new()),
                Some(AudioDraft::default())
            )
        );
        assert_eq!(cleared.exclude, Some(vec![]));
    }

    #[test]
    fn a_favorite_is_found_by_id_or_name_ignoring_case() {
        let own = Settings::from([(Setting::Chests, false.into())]);
        let list = [mine("My Run", own.clone())];
        assert_eq!(find("randomizer", &list).unwrap(), randomizer());
        assert_eq!(find("VANILLA+", &list).unwrap(), vanilla_plus());
        assert_eq!(find("my run", &list).unwrap(), own);
        let err = find("nope", &list).unwrap_err().to_string();
        assert!(
            err.contains("vanilla-plus, randomizer, total-entrances, My Run"),
            "{err}"
        );
    }

    #[test]
    fn names_are_unique_ignoring_case_and_never_a_built_ins() {
        let s = Settings::new;
        assert!(check(&[mine("A", s()), mine("B", s())]).is_ok());
        assert!(check(&[mine("A", s()), mine(" a ", s())]).is_err());
        assert!(check(&[mine("randomizer", s())]).is_err());
        assert!(check(&[mine("Vanilla+", s())]).is_err());
        assert!(check(&[mine("  ", s())]).is_err());
    }
}
