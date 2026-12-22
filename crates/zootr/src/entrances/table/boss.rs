//! The boss doors' exits (boss entrances spec). The game has no loading
//! zone at a boss's doorway, so no banc holds them: [`crate::entrances::boss`]
//! makes one each way once they shuffle.

use super::{Exit, Kind, Table, kebab};
use crate::entrances::{DUNGEONS, Role, boss};
use crate::rules::vocab::Place;

impl Table {
    /// The table with each boss doorway's two exits, each the other's way
    /// back: `fire-temple>volvagia-room` and `volvagia-room>fire-temple`.
    pub(super) fn with_bosses(self) -> Self {
        let made = boss::ways().map(|way| {
            let block = boss::block(way);
            let exit = Exit {
                from: DUNGEONS[way.dungeon()].node.get().to_owned(),
                name: boss::name(way).to_owned(),
                kind: Kind::Boss(way),
                ..Exit::with(id(way), [block.clone(), block])
            };
            (exit, id(way.back()))
        });
        self.with_made(made.collect())
    }

    /// The boss exit that is `way`.
    pub fn boss(&self, way: Role) -> Option<usize> {
        self.one(Kind::Boss(way))
    }

    /// The door into the boss room rules call `word` (`volvagia-room`).
    pub(super) fn boss_named(&self, word: &str) -> Option<usize> {
        let d = (0..DUNGEONS.len()).find(|&d| room(d).is_some_and(|r| r.word() == word))?;
        self.boss(Role::Into(d))
    }
}

/// Dungeon `d`'s boss room.
fn room(d: usize) -> Option<Place> {
    Place::from_name(DUNGEONS[d].boss?.get())
}

fn id(way: Role) -> String {
    let d = way.dungeon();
    let hall = kebab(DUNGEONS[d].node.get());
    let room = room(d).map_or("boss-room", Place::word);
    match way {
        Role::Into(_) => format!("{hall}>{room}"),
        Role::OutOf(_) => format!("{room}>{hall}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Era;

    #[test]
    fn each_boss_door_pairs_with_its_way_back() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let doors: Vec<&str> = (table.exits().iter())
            .filter(|e| matches!(e.kind, Kind::Boss(Role::Into(_))))
            .map(|e| e.id.as_str())
            .collect();
        assert_eq!(
            doors,
            [
                "dodongo-cavern>king-dodongo-room",
                "fire-temple>volvagia-room",
                "forest-temple>phantom-ganon-room",
                "inside-jabu-jabu-belly>barinade-room",
                "inside-the-deku-tree>gohma-room",
                "shadow-temple>bongo-bongo-room",
                "spirit-temple>twinrova-room",
                "water-temple>morpha-room",
            ]
        );
        for (d, _) in DUNGEONS.iter().enumerate().take(8) {
            let [into, out] = [Role::Into(d), Role::OutOf(d)].map(|w| table.boss(w).unwrap());
            assert_eq!(table.exit(into).pair, Some(out));
            assert_eq!(table.exit(out).pair, Some(into));
            // Each lands at the arrival point beside the other.
            for (way, beside) in [(into, out), (out, into)] {
                for era in Era::BOTH {
                    let lands = table.exit(way).lands_at(era, era).unwrap();
                    assert_eq!(lands.0, DUNGEONS[d].node.get());
                    assert_eq!(lands.1, table.exit(beside).name);
                }
            }
        }
        // The pairs the game has are still pairs.
        for (i, e) in table.exits().iter().enumerate() {
            assert!(
                e.pair.is_none_or(|p| table.exit(p).pair == Some(i)),
                "{}",
                e.id
            );
        }
        let volvagia = table.resolve("volvagia-room").unwrap();
        assert_eq!(table.exit(volvagia).id, "fire-temple>volvagia-room");
        assert!(
            table.boss(Role::Into(11)).is_none(),
            "Ganondorf's stays put"
        );
    }
}
