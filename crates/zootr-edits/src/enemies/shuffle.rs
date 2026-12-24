//! Shuffled enemies: each enemy placement of a kind in [`FAMILIES`] draws
//! a kind of its habitat from the seed, and the seed's maps carry it as the
//! placement's `Gyaml`. Its Hash, links and params stay, so a gate that
//! reads the placement's death still fires (spike, `enemy-spawn-hook.md`).
//! Spec: enemy randomizer (2026-12-02).

use anyhow::Result;
use ounce_formats::Byml;

use crate::checks::{GYAML, actors_mut, hash_of};
pub use crate::holders::enemies::*;

/// Give each placement in `root` the kind `drawn` holds for it. Returns
/// the hashes changed.
pub fn place(root: &mut Byml, drawn: &EnemyMap) -> Result<Vec<u64>> {
    let mut changed = Vec::new();
    if drawn.is_empty() {
        return Ok(changed);
    }
    for a in actors_mut(root)? {
        let Some((hash, kind)) = hash_of(a).and_then(|h| Some((h, drawn.get(&h)?))) else {
            continue;
        };
        a.as_mut_map()?
            .insert(GYAML.into(), Byml::String(kind.as_str().into()));
        changed.push(hash);
    }
    Ok(changed)
}

/// The spoiler's section: each swap by area and room, with its Hash.
pub fn spoiler(dump: &Dump, drawn: &EnemyMap) -> Result<String> {
    if drawn.is_empty() {
        return Ok(String::new());
    }
    let book = crate::rules::Book::built_in()?;
    let named = |kind: &str| {
        let words = crate::tools::words(kind);
        words.strip_prefix("Enemy ").unwrap_or(&words).to_owned()
    };
    let mut lines: Vec<(String, String)> = (drawn.iter())
        .filter_map(|(hash, kind)| {
            let p = dump.placed.get(hash)?;
            let area = crate::tools::words(&p.area);
            let folder = crate::rules::rooms::folder(&p.area);
            let room = (p.room).and_then(|r| {
                let room =
                    (book.rooms.iter()).find(|room| room.folder == folder && room.file.room == r);
                room.map(|room| room.file.name.clone())
            });
            let place = match room {
                Some(room) => format!("{area}, {room}"),
                None => area,
            };
            let swap = format!("{} → {} ({hash})", named(&p.kind), named(kind));
            Some((place, swap))
        })
        .collect();
    lines.sort();
    let body: String = lines
        .into_iter()
        .map(|(place, swap)| format!("  {place}: {swap}\n"))
        .collect();
    Ok(format!("\nEnemies\n{body}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::{actor, field};

    #[test]
    fn placing_changes_only_the_kind() {
        needs_names!();
        let room = field::DEFAULT_DUNGEON_ROOM_INDEX.get();
        let at = |hash: u64, kind: &str| {
            Byml::from_iter([
                ("Hash", Byml::from(hash)),
                (GYAML, kind.into()),
                ("Dynamic", Byml::from_iter([(room, Byml::from(4u32))])),
            ])
        };
        let gibdo = actor::ENEMY_GIBDO.get();
        let mut root = Byml::from_iter([("Actors", Byml::from(vec![at(1, gibdo), at(2, gibdo)]))]);
        let knuckle = String::from(actor::ENEMY_IRON_KNUCKLE_SILVER.get());
        let drawn = EnemyMap::from([(2, knuckle.clone())]);
        assert_eq!(place(&mut root, &drawn).unwrap(), [2]);
        let mut want =
            Byml::from_iter([("Actors", Byml::from(vec![at(1, gibdo), at(2, &knuckle)]))]);
        assert_eq!(root, want);
        assert!(place(&mut want, &EnemyMap::new()).unwrap().is_empty());
    }
}
