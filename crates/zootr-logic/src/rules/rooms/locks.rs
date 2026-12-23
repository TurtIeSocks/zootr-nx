//! The small-key doors rules name: a `lock:` word is a door's id, and a
//! dungeon with keys names each door it crosses rather than plain
//! `small-key`.

use std::collections::BTreeMap;

use anyhow::{Result, ensure};

use super::{Entry, Expr, LOCK, RoomFile, Spots};

/// Each `lock:` word `expr` names is a door's id: a placement hash.
pub(super) fn shaped(expr: &Expr) -> Result<()> {
    match expr {
        Expr::All(exprs) | Expr::Any(exprs) => exprs.iter().try_for_each(shaped),
        Expr::Word(w) => match w.strip_prefix(LOCK) {
            Some(id) => {
                ensure!(id.parse::<u64>().is_ok(), "`{w}` isn't a lock's id");
                Ok(())
            }
            None => Ok(()),
        },
    }
}

/// Whether `expr` names plain `small-key`.
pub(in crate::rules) fn says_small_key(expr: &Expr) -> bool {
    match expr {
        Expr::All(exprs) | Expr::Any(exprs) => exprs.iter().any(says_small_key),
        Expr::Word(w) => w == crate::tools::SMALL_KEY.word(),
    }
}

/// Each rule in a dungeon with keys names the small-key doors it crosses
/// (`lock:` and its id), never plain `small-key`, which says no door. The
/// Gerudo Fortress's cells keep it: the carpenters' logic counts their keys.
pub(super) fn check(rooms: &BTreeMap<(String, u32), (RoomFile, Spots)>) -> Result<()> {
    fn each<T: Entry>(entries: &[T], node: &str) -> Result<()> {
        for e in entries {
            if let Some((_, expr)) = e.rule() {
                ensure!(
                    !says_small_key(expr),
                    "{}: {} in {node} says `small-key`: name its door, `{LOCK}` and its id",
                    e.origin(),
                    e.key()
                );
            }
        }
        Ok(())
    }
    let keyed = (rooms.iter()).filter(|((node, _), _)| crate::keys::dungeon_in(node).is_some());
    for ((node, _), (file, _)) in keyed {
        each(&file.link, node)?;
        each(&file.check, node)?;
        each(&file.flag, node)?;
        each(&file.bean, node)?;
        each(&file.rupee, node)?;
        each(&file.level, node)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::load::load;
    use super::super::load::tests::{BASE, base, loaded};
    use super::super::parse::rule;
    use crate::rules::data::pairs;
    use crate::rules::rooms::tree::tests::split;

    /// A `lock:` word names a door by a placement hash, or fails to load.
    #[test]
    fn a_lock_word_is_a_hash() {
        assert!(rule("lock:6366132769367170560 and hookshot").is_ok());
        for bad in ["lock:", "lock:door", "lock:-1"] {
            assert!(rule(bad).is_err(), "{bad}");
        }
    }

    /// A dungeon with keys names each small-key door; plain `small-key`
    /// loads only where no door spends a dungeon's keys.
    #[test]
    fn plain_small_key_fails_in_a_dungeon_with_keys() {
        needs_names!();
        let room = BASE.replace("needs = \"always\"", "needs = \"small-key\"");
        assert!(loaded(&[base(&room)]).is_ok());
        let forest = "name = \"Forest Temple\"\nderived = true\nrooms = \"forest-temple\"\n";
        let files = [
            vec![(
                "areas/forest-temple/place.toml".to_owned(),
                forest.to_owned(),
            )],
            split("areas/forest-temple/room-04", true, &room),
        ];
        let err = load(&pairs(&files.concat())).unwrap_err();
        assert!(format!("{err:#}").contains("says `small-key`"), "{err:#}");
        let named = room.replace("small-key", "lock:5");
        let files = [
            files[0].clone(),
            split("areas/forest-temple/room-04", true, &named),
        ];
        assert!(load(&pairs(&files.concat())).is_ok());
    }
}
