//! Great Fairies' fountains inside their host's picture (room plans
//! spec): each a room plan of its own, found by its pieces, the
//! placements whose names hold `FOUNTAIN`, round its Great Fairy's
//! check. Derive ([`super::walked`]) finds them; [`super::room_plans`]
//! takes their floor.

use ounce_formats::vec3::flat;

/// What a Great Fairy's fountain's pieces' names hold.
const FOUNTAIN: &str = "GreatFairyFountain";
/// How near a fountain's piece a check stands to be in the fountain, and
/// a face's middle to be its floor, seen from above, in m.
const PIECE_REACH: f32 = 8.0;
/// How far over or under a check a fountain's piece stands to be its
/// fountain's, and a face's middle to be its floor, in m: the fountain's
/// music plays 10 m over it.
const PIECE_HEIGHT: f32 = 3.0;
/// How far from a check a fountain's piece stands, at most, to be its
/// fountain's, seen from above, in m.
const FOUNTAIN_SIZE: f32 = 60.0;

/// Whether `p` lies in the fountain whose `pieces` stand round `at`, its
/// check, and whose door is `door`: among its pieces, no farther from
/// `at` than its door, and level with it.
pub fn holds(pieces: &[[f32; 3]], at: [f32; 3], door: [f32; 3], p: [f32; 3]) -> bool {
    (p[1] - at[1]).abs() <= PIECE_HEIGHT
        && flat(p, at) <= flat(door, at)
        && pieces.iter().any(|&piece| flat(piece, p) <= PIECE_REACH)
}

/// The pieces of the Great Fairy's fountain `at` stands in, of `placed`
/// (each name and where it stands): none where it stands in none.
pub fn pieces<'a>(
    placed: impl IntoIterator<Item = (&'a str, [f32; 3])>,
    at: [f32; 3],
) -> Vec<[f32; 3]> {
    let pieces: Vec<[f32; 3]> = (placed.into_iter())
        .filter(|(name, p)| {
            name.contains(FOUNTAIN)
                && (p[1] - at[1]).abs() <= PIECE_HEIGHT
                && flat(*p, at) <= FOUNTAIN_SIZE
        })
        .map(|(_, p)| p)
        .collect();
    match pieces.iter().any(|&p| flat(p, at) <= PIECE_REACH) {
        true => pieces,
        false => Vec::new(),
    }
}

/// A fountain's door, of its `pieces`: the one farthest from `at`, at the
/// end of its way in.
pub fn door(pieces: &[[f32; 3]], at: [f32; 3]) -> Option<[f32; 3]> {
    (pieces.iter().copied()).max_by(|&a, &b| flat(a, at).total_cmp(&flat(b, at)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::plan::Spot;
    use crate::map::room_plans::tests::{plan, room};
    use crate::map::room_plans::{Keep, faces};

    /// A Great Fairy's fountain inside the picture takes the floor among
    /// its pieces, up to its door: not the ground past its way in, nor
    /// the ground under it.
    #[test]
    fn a_fountain_takes_the_floor_among_its_pieces_up_to_its_door() {
        let mut plan = plan(
            &[
                [0.0, 100.0, 0.0],  // the basin
                [10.0, 100.0, 0.0], // the way in
                [20.0, 100.0, 0.0], // its door
                [30.0, 100.0, 0.0], // the ground past it
                [0.0, 94.0, 10.0],  // the ground under it
            ],
            vec![vec![1, 4], vec![0, 2], vec![1, 3], vec![2], vec![0]],
        );
        let piece = |name: &str, at: [f32; 3]| Spot {
            hash: None,
            name: name.into(),
            label: None,
            at,
            room: None,
            dungeon_room: None,
            floor: 0,
        };
        plan.placed = vec![
            piece("FakeGreatFairyFountainBasin", [5.0, 100.0, 5.0]),
            piece("FakeGreatFairyFountainBase", [15.0, 100.0, 5.0]),
            piece("FakeGreatFairyFountainBase", [25.0, 100.0, 5.0]),
            // Its music, over it.
            piece("FakeGreatFairyFountainMusic", [60.0, 110.0, 5.0]),
            piece("FakeRock", [45.0, 100.0, 5.0]),
        ];
        let placed = || plan.placed.iter().map(|s| (s.name.as_str(), s.at));
        let at = [5.0, 101.0, 5.0];
        let pieces = pieces(placed(), at);
        assert_eq!(pieces.len(), 3);
        let door = door(&pieces, at).unwrap();
        assert_eq!(door, [25.0, 100.0, 5.0]);
        assert!(super::pieces(placed(), [45.0, 100.0, 5.0]).is_empty());
        let fountain = room(at, Keep::Fountain { at, door });
        assert_eq!(faces(&plan, &fountain), [0, 1, 2]);
    }
}
