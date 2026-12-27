//! GameData values held through a map load: a load clears some (a
//! Business Scrub's seller flag), and the map's actors read them as they
//! spawn, so each is written before the teleport and again at every look
//! until Link lands ([`Dev::land_holding`]).

use anyhow::{Context, Result, ensure};

use super::Dev;
use super::timing::timed;
use crate::live::{self, Memory};
use zootr_game::gamedata::GameData;
use zootr_game::known::MapName;

/// The GameData name and value an entry sets: `NAME=VALUE`, or a bare
/// `NAME` that sets a Bool true.
pub fn preset(entry: &str) -> (&str, &str) {
    entry.split_once('=').unwrap_or((entry, "true"))
}

/// Refuse `entries` the game can't hold, every one at once, before any is
/// written: a name it holds no value for, or a value of the wrong kind.
pub fn check<M: Memory>(dev: &Dev<M>, entries: &[String]) -> Result<()> {
    let mut bad = vec![];
    for entry in entries {
        let (name, value) = preset(entry);
        let hash = live::hash(name).with_context(|| format!("{entry}: no such name"))?;
        match live::inline(dev.game(), dev.global(), hash)? {
            None => bad.push(format!("{entry}: the game holds no value named {name}")),
            Some((kind, _, width)) => {
                if let Err(e) = zootr_game::value::encode(kind, value, width) {
                    bad.push(format!("{entry}: {e:#}"));
                }
            }
        }
    }
    ensure!(bad.is_empty(), "nothing held or sent: {}", bad.join("; "));
    Ok(())
}

/// [`check`] by `gd` alone, before the game is reached: a name it has no
/// entry for, or a value the entry doesn't take.
pub fn named(gd: &GameData, entries: &[String]) -> Result<()> {
    let bad: Vec<String> = (entries.iter())
        .filter_map(|entry| {
            let (name, value) = preset(entry);
            let checked = gd.info(name).and_then(|info| info.check(name, value));
            checked.err().map(|e| format!("{entry}: {e:#}"))
        })
        .collect();
    ensure!(bad.is_empty(), "nothing held or sent: {}", bad.join("; "));
    Ok(())
}

/// Write each of `entries`.
pub fn hold<M: Memory>(dev: &Dev<M>, entries: &[String]) -> Result<()> {
    held(dev, entries, |_| Ok(false)).map(drop)
}

/// Write each of `entries`, and name those `differs` says the game held
/// another value for, read just before its write.
pub fn held<M: Memory>(
    dev: &Dev<M>,
    entries: &[String],
    mut differs: impl FnMut(&str) -> Result<bool>,
) -> Result<Vec<String>> {
    let mut cleared = vec![];
    for entry in entries {
        if differs(entry)? {
            cleared.push(entry.clone());
        }
        let (name, value) = preset(entry);
        live::set(dev.game(), dev.global(), live::hash(name)?, value)?;
    }
    Ok(cleared)
}

impl<M: Memory> Dev<M> {
    /// Write `entries`, `go`, then wait for Link to land in `map`, writing
    /// them again at every look.
    pub fn go_holding<T>(
        &self,
        map: &MapName,
        entries: &[String],
        go: impl FnOnce() -> Result<T>,
    ) -> Result<T> {
        holding(
            || hold(self, entries),
            go,
            |held| timed("land", || self.land_holding(map, held)),
        )
    }
}

/// The order a load with held values takes: `write`, `go`, then `land`
/// with `write` to run at each of its looks.
fn holding<T>(
    write: impl Fn() -> Result<()>,
    go: impl FnOnce() -> Result<T>,
    land: impl FnOnce(&dyn Fn() -> Result<()>) -> Result<()>,
) -> Result<T> {
    write()?;
    let went = go()?;
    land(&write)?;
    Ok(went)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live::tests::{hash, ints};

    /// A dev over a game holding two Ints, `hash(2, 0)` and `hash(2, 1)`.
    fn two_ints(values: [u32; 2]) -> Dev<crate::live::tests::Fake> {
        Dev {
            game: ints(values),
            global: 0x1000,
            main: crate::live::Main::new(0, zootr_game::game::Release::V111),
            asking: Default::default(),
            found: Default::default(),
        }
    }

    fn int(dev: &Dev<crate::live::tests::Fake>, i: u32) -> u32 {
        let bytes = live::value(dev.game(), dev.global(), hash(2, i)).unwrap();
        u32::from_le_bytes(bytes[..4].try_into().unwrap())
    }

    #[test]
    fn a_name_the_game_lacks_is_refused_as_typed() {
        let dev = two_ints([5, 7]);
        let good = format!("#{:08x}=42", hash(2, 0));
        check(&dev, std::slice::from_ref(&good)).unwrap();
        let wrong = format!("#{:08x}=many", hash(2, 1));
        let err = check(&dev, &[good, "Zzz_FakeFlag".into(), wrong.clone()]).unwrap_err();
        let err = err.to_string();
        assert!(
            err.starts_with(
                "nothing held or sent: Zzz_FakeFlag: the game holds no value named Zzz_FakeFlag; "
            ),
            "{err}"
        );
        assert!(err.contains(&format!("; {wrong}: ")), "{err}");
        assert_eq!((int(&dev, 0), int(&dev, 1)), (5, 7));
    }

    #[test]
    fn a_name_or_value_gamedata_lacks_is_refused_without_the_game() {
        let gd = GameData::default().with_bool("FakeFlag_Done");
        named(&gd, &["FakeFlag_Done".into(), "FakeFlag_Done=false".into()]).unwrap();
        let bad = ["FakeFlag_Gone".into(), "FakeFlag_Done=7".into()];
        let err = named(&gd, &bad).unwrap_err().to_string();
        assert!(
            err.starts_with("nothing held or sent: FakeFlag_Gone: "),
            "{err}"
        );
        assert!(
            err.contains("; FakeFlag_Done=7: 7 isn't a value of FakeFlag_Done"),
            "{err}"
        );
    }

    /// A teleport's three looks before Link lands each write the values
    /// again, after the one write before the go.
    #[test]
    fn values_are_written_before_the_go_and_at_each_look_of_the_landing() {
        let log = std::cell::RefCell::new(vec![]);
        let note = |what: &'static str| -> Result<()> {
            log.borrow_mut().push(what);
            Ok(())
        };
        let land = |held: &dyn Fn() -> Result<()>| (0..3).try_for_each(|_| held());
        holding(|| note("write"), || note("go"), land).unwrap();
        assert_eq!(*log.borrow(), ["write", "go", "write", "write", "write"]);
        log.borrow_mut().clear();
        let refused = holding(
            || note("write"),
            || -> Result<()> { anyhow::bail!("refused") },
            |_| note("land"),
        );
        assert!(refused.is_err());
        assert_eq!(*log.borrow(), ["write"]);
    }

    #[test]
    fn a_preset_sets_a_bool_true_unless_it_names_a_value() {
        assert_eq!(preset("Flag"), ("Flag", "true"));
        assert_eq!(preset("Depth=9"), ("Depth", "9"));
    }

    /// Each look of a load writes the entries again: one the load cleared
    /// is back, and named as cleared.
    #[test]
    fn a_hold_writes_again_what_a_load_cleared() {
        let dev = two_ints([5, 7]);
        let entries = [
            format!("#{:08x}=42", hash(2, 0)),
            format!("#{:08x}=9", hash(2, 1)),
        ];
        hold(&dev, &entries).unwrap();
        assert_eq!((int(&dev, 0), int(&dev, 1)), (42, 9));
        // The load clears the first.
        live::set(dev.game(), dev.global(), hash(2, 0), "0").unwrap();
        let mut read = vec![];
        let differs = |entry: &str| {
            read.push(entry.to_owned());
            let (name, value) = preset(entry);
            let now = live::value(dev.game(), dev.global(), live::hash(name)?)?;
            Ok(u32::from_le_bytes(now[..4].try_into()?).to_string() != value)
        };
        let cleared = held(&dev, &entries, differs).unwrap();
        assert_eq!(cleared, [entries[0].clone()]);
        assert_eq!(read, entries);
        assert_eq!((int(&dev, 0), int(&dev, 1)), (42, 9));
    }
}
