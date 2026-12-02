//! `zootr set`: read or write one value of the running game's GameData.

use std::fmt;

use anyhow::Result;
use ounce_formats::Romfs;
use serde::Serialize;

use super::{Game, Memory, hash, locate, read};
use crate::gamedata::GameData;

/// A value held inline, as its bytes and the saved copy after them.
#[derive(Serialize)]
pub struct Bytes {
    pub value: Vec<u8>,
    pub saved: Vec<u8>,
}

impl fmt::Display for Bytes {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{:02x?} saved {:02x?}", self.value, self.saved)
    }
}

/// What the game holds of the value.
#[derive(Serialize)]
pub enum Held {
    /// An array or a binary isn't held inline: read whole.
    Whole(String),
    Inline {
        kind: &'static str,
        at: u64,
        was: Bytes,
        /// After the write, when there was one.
        now: Option<Bytes>,
    },
}

/// A value looked up, or set.
#[derive(Serialize)]
pub struct Set {
    pub name: String,
    /// What it takes, when it was asked about.
    pub choices: Vec<String>,
    /// What a new game starts it at, when it was asked about.
    pub default: Option<String>,
    pub held: Held,
}

impl fmt::Display for Set {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let name = &self.name;
        if !self.choices.is_empty() {
            writeln!(f, "{name} takes one of: {}", self.choices.join(", "))?;
        }
        if let Some(default) = &self.default {
            writeln!(f, "default: {default}")?;
        }
        match &self.held {
            Held::Whole(text) => write!(f, "{name}: {text}"),
            Held::Inline { kind, at, was, now } => {
                write!(f, "{name} is a {kind} at {at:#x}\nwas: {was}")?;
                match now {
                    Some(now) => write!(f, "\nnow: {now}"),
                    None => Ok(()),
                }
            }
        }
    }
}

/// Set `name` to `value` in the running game, or with `?` look it up:
/// what it takes, its default and what the game holds. `attach` gives the
/// game (its argument says whether it will be written), and is called
/// only once `value` has passed GameData's check.
pub fn set_named(
    romfs: &Romfs,
    name: &str,
    value: &str,
    attach: impl FnOnce(bool) -> Result<Game>,
) -> Result<Set> {
    let gd = GameData::installed(romfs)?;
    let info = gd.info(name)?;
    let asking = value == "?";
    let (choices, default) = match asking {
        true => (info.choices.clone(), info.default.clone()),
        false => {
            info.check(name, value)?;
            (Vec::new(), None)
        }
    };
    let hash = hash(name)?;
    let game = attach(!asking)?;
    let located = locate(&game, game.global(), hash);
    let set = |held| Set {
        name: name.into(),
        choices: choices.clone(),
        default: default.clone(),
        held,
    };
    if let (Err(_), true) = (&located, asking) {
        return Ok(set(Held::Whole(read(&game, &gd, game.global(), hash)?)));
    }
    let (kind, at, len) = located?;
    let seen = || -> Result<Bytes> {
        let both = game.read(at, len * 2)?;
        Ok(Bytes {
            value: both[..len].to_vec(),
            saved: both[len..].to_vec(),
        })
    };
    let was = seen()?;
    let now = match asking {
        true => None,
        false => {
            game.set(hash, value)?;
            Some(seen()?)
        }
    };
    Ok(set(Held::Inline { kind, at, was, now }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game;
    use crate::known::flag;

    #[test]
    fn set_refuses_a_bad_enum_or_bool_before_looking_for_the_game() {
        let Some(romfs) = game::dev_dump() else {
            return;
        };
        for (name, value, valid) in [
            (
                crate::steps::saved(crate::known::flow::GOTO_HYRULE_CASTLE).as_str(),
                "Step1",
                format!("{}, Ready, Step01", flag::NOT_READY).as_str(),
            ),
            (flag::HYRULE_FIELD_ARRIVE_ENTRANCE, "yes", "true, false"),
        ] {
            let said = set_named(&romfs, name, value, |_| unreachable!("no game yet"))
                .err()
                .unwrap()
                .to_string();
            assert!(
                said.contains(format!("{value} isn't a value of {name}").as_str()),
                "{said}"
            );
            assert!(said.contains(valid), "{said}");
        }
    }

    fn inline(now: Option<Bytes>) -> Held {
        Held::Inline {
            kind: "Int",
            at: 0x7f00_1000,
            was: Bytes {
                value: vec![0x0f, 0x01],
                saved: vec![0x00, 0xa0],
            },
            now,
        }
    }

    #[test]
    fn a_value_says_what_it_takes_what_it_holds_and_what_it_became() {
        let looked = Set {
            name: "FakeCount".into(),
            choices: vec!["true".into(), "false".into()],
            default: Some("false".into()),
            held: inline(None),
        };
        assert_eq!(
            looked.to_string(),
            "FakeCount takes one of: true, false\n\
             default: false\n\
             FakeCount is a Int at 0x7f001000\n\
             was: [0f, 01] saved [00, a0]"
        );
        let written = Set {
            name: "FakeCount".into(),
            choices: Vec::new(),
            default: None,
            held: inline(Some(Bytes {
                value: vec![0x10, 0x01],
                saved: vec![0x10, 0x01],
            })),
        };
        assert_eq!(
            written.to_string(),
            "FakeCount is a Int at 0x7f001000\n\
             was: [0f, 01] saved [00, a0]\n\
             now: [10, 01] saved [10, 01]"
        );
        let whole = Set {
            name: "FakeList".into(),
            choices: Vec::new(),
            default: None,
            held: Held::Whole("[1, 2]".into()),
        };
        assert_eq!(whole.to_string(), "FakeList: [1, 2]");
    }
}
