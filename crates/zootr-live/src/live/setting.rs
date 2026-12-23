//! `zootr set`: read or write one value of the running game's GameData.

use std::fmt;

use anyhow::Result;
use ounce_romfs::Romfs;
use serde::Serialize;

use super::lookup::saved_at;
use super::{Game, Memory, hash, inline, read};
use zootr_game::gamedata::{GameData, Info};

/// A value held inline, as its bytes and its saved copy's: empty for one
/// that has none.
#[derive(Clone, Debug, Serialize)]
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
#[derive(Debug, Serialize)]
pub enum Held {
    /// An array or a binary isn't held inline: read whole, after the write
    /// when there was one.
    Whole(String),
    Inline {
        kind: &'static str,
        at: u64,
        /// Not yet read, when the read failed.
        was: Option<Bytes>,
        /// After the write, when there was one.
        now: Option<Bytes>,
    },
}

/// A value looked up, or set.
#[derive(Debug, Serialize)]
pub struct Set {
    pub name: String,
    /// What it takes, when it was asked about.
    pub choices: Vec<String>,
    /// What a new game starts it at, when it was asked about.
    pub default: Option<String>,
    /// `None` until the game was read.
    pub held: Option<Held>,
}

impl fmt::Display for Set {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let name = &self.name;
        let mut lines = Vec::new();
        if !self.choices.is_empty() {
            lines.push(format!("{name} takes one of: {}", self.choices.join(", ")));
        }
        if let Some(default) = &self.default {
            lines.push(format!("default: {default}"));
        }
        match &self.held {
            None => {}
            Some(Held::Whole(text)) => lines.push(format!("{name}: {text}")),
            Some(Held::Inline { kind, at, was, now }) => {
                lines.push(format!("{name} is a {kind} at {at:#x}"));
                lines.extend(was.iter().map(|was| format!("was: {was}")));
                lines.extend(now.iter().map(|now| format!("now: {now}")));
            }
        }
        write!(f, "{}", lines.join("\n"))
    }
}

/// A set that failed: what it had learned by then, which the command line
/// prints before the error, and the error itself.
#[derive(Debug)]
pub struct Failed {
    /// Boxed: a `Result`'s error stays small.
    pub set: Box<Set>,
    pub source: anyhow::Error,
}

/// Set `name` to `value` in the running game, or with `?` look it up:
/// what it takes, its default and what the game holds. `attach` gives the
/// game (its argument says whether it will be written), and is called
/// only once `value` has passed GameData's check. A failure is a
/// [`Failed`], carrying what was learned before it.
pub fn set_named(
    romfs: &Romfs,
    name: &str,
    value: &str,
    attach: impl FnOnce(bool) -> Result<Game>,
) -> Result<Set, Failed> {
    let mut set = Set {
        name: name.into(),
        choices: Vec::new(),
        default: None,
        held: None,
    };
    let done = look(romfs, name, value, attach, &mut set);
    finish(done, set)
}

/// `set`, or a [`Failed`] with it and `done`'s error untouched.
fn finish(done: Result<()>, set: Set) -> Result<Set, Failed> {
    match done {
        Ok(()) => Ok(set),
        Err(source) => Err(Failed {
            set: Box::new(set),
            source,
        }),
    }
}

/// [`set_named`]'s work, noting in `set` what it learns as it goes.
fn look(
    romfs: &Romfs,
    name: &str,
    value: &str,
    attach: impl FnOnce(bool) -> Result<Game>,
    set: &mut Set,
) -> Result<()> {
    let gd = zootr_services::config::Config::game_data(romfs)?;
    let info = gd.info(name)?;
    let asking = value == "?";
    match asking {
        true => {
            set.choices = info.choices.clone();
            set.default = info.default.clone();
        }
        false => check(&info, name, value)?,
    }
    let hash = hash(name)?;
    let game = attach(!asking)?;
    apply(&game, game.global(), &gd, hash, value, set)
}

/// GameData's check of `value`: an array's one by one. A binary's hex is
/// checked as it's written.
fn check(info: &Info, name: &str, value: &str) -> Result<()> {
    match &*info.kind {
        "Binary" => Ok(()),
        k if k.ends_with("Array") => value
            .split(',')
            .try_for_each(|v| info.check(name, v.trim())),
        _ => info.check(name, value),
    }
}

/// [`set_named`]'s work on the game's memory, noting in `set` what it
/// finds as it goes.
fn apply(
    mem: &impl Memory,
    global: u64,
    gd: &GameData,
    hash: u32,
    value: &str,
    set: &mut Set,
) -> Result<()> {
    let asking = value == "?";
    let Some((kind, at, len)) = inline(mem, global, hash)? else {
        if !asking {
            super::set(mem, global, hash, value)?;
        }
        set.held = Some(Held::Whole(read(mem, gd, global, hash)?));
        return Ok(());
    };
    let mut note = |was, now| set.held = Some(Held::Inline { kind, at, was, now });
    let seen = || -> Result<Bytes> {
        let saved = saved_at(kind, len);
        let both = mem.read(at, saved.unwrap_or(0) + len)?;
        Ok(Bytes {
            value: both[..len].to_vec(),
            saved: saved.map_or(Vec::new(), |after| both[after..].to_vec()),
        })
    };
    note(None, None);
    let was = seen()?;
    note(Some(was.clone()), None);
    if !asking {
        super::set(mem, global, hash, value)?;
        note(Some(was), Some(seen()?));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Fake, hash, ints};
    use super::*;
    use oot_api::{GotoHyruleCastle, Step};
    use zootr_game::game;
    use zootr_game::known::flag;

    #[test]
    fn set_refuses_a_bad_enum_or_bool_before_looking_for_the_game() {
        let Some(romfs) = game::dev_dump() else {
            return;
        };
        let steps = [
            GotoHyruleCastle::NotReady,
            GotoHyruleCastle::Ready,
            GotoHyruleCastle::Step01,
        ];
        for (name, value, valid) in [
            (
                zootr_ids::steps::saved(zootr_game::known::flow::GOTO_HYRULE_CASTLE).as_str(),
                "Step1",
                steps.map(Step::name).join(", ").as_str(),
            ),
            (flag::HYRULE_FIELD_ARRIVE_ENTRANCE, "yes", "true, false"),
        ] {
            let said = set_named(&romfs, name, value, |_| unreachable!("no game yet"))
                .err()
                .unwrap()
                .source
                .to_string();
            assert!(
                said.contains(format!("{value} isn't a value of {name}").as_str()),
                "{said}"
            );
            assert!(said.contains(valid), "{said}");
        }
    }

    fn inline(now: Option<Bytes>) -> Option<Held> {
        Some(Held::Inline {
            kind: "Int",
            at: 0x7f00_1000,
            was: Some(Bytes {
                value: vec![0x0f, 0x01],
                saved: vec![0x00, 0xa0],
            }),
            now,
        })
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
            held: Some(Held::Whole("[1, 2]".into())),
        };
        assert_eq!(whole.to_string(), "FakeList: [1, 2]");
        let nothing = Set {
            held: None,
            ..whole
        };
        assert_eq!(nothing.to_string(), "");
    }

    /// Memory over an Int that can fail a write, and fail every read
    /// after one.
    struct Flaky(Fake, bool, std::cell::Cell<bool>);

    impl Memory for Flaky {
        fn read(&self, at: u64, len: usize) -> Result<Vec<u8>> {
            anyhow::ensure!(!self.2.get(), "the game went away");
            self.0.read(at, len)
        }

        fn write(&self, at: u64, data: &[u8]) -> Result<()> {
            anyhow::ensure!(!self.1, "the write was refused");
            self.0.write(at, data)?;
            self.2.set(true);
            Ok(())
        }
    }

    fn lookup(value: &str, mem: &impl Memory) -> (Result<()>, Set) {
        let mut set = Set {
            name: "FakeCount".into(),
            choices: vec!["a".into()],
            default: Some("0".into()),
            held: None,
        };
        let done = apply(
            mem,
            0x1000,
            &GameData::default(),
            hash(2, 1),
            value,
            &mut set,
        );
        (done, set)
    }

    #[test]
    fn a_lookup_the_game_cannot_answer_keeps_what_it_takes_and_its_default() {
        let (done, set) = lookup("?", &Fake::new(Vec::new()));
        assert!(done.is_err());
        assert_eq!(set.to_string(), "FakeCount takes one of: a\ndefault: 0");
    }

    #[test]
    fn an_array_is_checked_number_by_number() {
        let info = |kind: &str| Info {
            kind: kind.into(),
            input: zootr_game::value::input(kind),
            choices: Vec::new(),
            default: None,
        };
        assert!(check(&info("IntArray"), "FakeList", "4, 7").is_ok());
        assert!(check(&info("IntArray"), "FakeList", "4, x").is_err());
        assert!(check(&info("Binary"), "FakeTake", "0380 80").is_ok());
        assert!(check(&info("Int"), "FakeCount", "4, 7").is_err());
    }

    #[test]
    fn a_failed_write_keeps_where_the_value_is_and_what_it_was() {
        let (done, set) = lookup("9", &Flaky(ints([5, 7]), true, Default::default()));
        assert_eq!(done.unwrap_err().to_string(), "the write was refused");
        let lines = set.to_string();
        assert!(lines.contains("FakeCount is a Int at 0x10044"), "{lines}");
        assert!(
            lines.ends_with("was: [07, 00, 00, 00] saved [00, 00, 00, 00]"),
            "{lines}"
        );
    }

    #[test]
    fn a_failed_read_after_the_write_keeps_the_same() {
        let (done, set) = lookup("9", &Flaky(ints([5, 7]), false, Default::default()));
        assert_eq!(done.unwrap_err().to_string(), "the game went away");
        let lines = set.to_string();
        assert!(lines.contains("is a Int at"), "{lines}");
        assert!(lines.contains("was: [07, 00, 00, 00]"), "{lines}");
        assert!(!lines.contains("now:"), "{lines}");
    }

    #[derive(Debug)]
    struct FakeRefusal;

    impl fmt::Display for FakeRefusal {
        fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("refused")
        }
    }

    impl std::error::Error for FakeRefusal {}

    /// Memory that refuses every read with an error of its own type.
    struct Refusing;

    impl Memory for Refusing {
        fn read(&self, _: u64, _: usize) -> Result<Vec<u8>> {
            Err(anyhow::Error::new(FakeRefusal).context("reading"))
        }

        fn write(&self, _: u64, _: &[u8]) -> Result<()> {
            Err(anyhow::Error::new(FakeRefusal))
        }
    }

    #[test]
    fn a_failure_hands_back_its_cause_as_it_went_in() {
        let (done, set) = lookup("?", &Refusing);
        let failed = finish(done, set).unwrap_err();
        assert!(failed.source.chain().any(|c| c.is::<FakeRefusal>()));
        assert!(failed.source.root_cause().is::<FakeRefusal>());
        assert_eq!(
            failed.set.to_string(),
            "FakeCount takes one of: a\ndefault: 0"
        );
    }
}
