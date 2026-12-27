//! What the 3D map's walls look like (map in 3D spec, 7).

use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr_derive::map::ground::{SIDE, Skins};
use zootr_seed::map::shown::Shown;

use super::{On, drape, ground, on, pieces};
use crate::{Res, blocking};

/// Triangles one after the other that every state shows or hides together.
#[derive(Debug, PartialEq, Serialize, Type)]
pub(crate) struct SkinRun {
    /// The piece they're there with, in the ground's.
    piece: u32,
    /// The first of them.
    from: u32,
    triangles: u32,
}

/// What a dungeon's pieces look like, all but the triangles and pictures.
#[derive(Serialize, Type)]
pub(crate) struct MapSkins {
    /// Where the map's scheme serves the rest, once.
    path: String,
    points: u32,
    /// How many pictures there are, and how wide and high each is.
    pictures: u32,
    side: u32,
    /// The looks' triangles.
    skins: Vec<SkinRun>,
    /// Those of the ground's own that have no look.
    bare: Vec<SkinRun>,
}

/// What the pieces of area `area`'s ground look like, as [`super::map_ground`]
/// has it.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_skins(
    app: AppHandle,
    area: String,
    child: bool,
    after: bool,
) -> Res<MapSkins> {
    blocking(move || {
        let state = Shown {
            after,
            ..Shown::new_file(child)
        };
        let ground = ground(&app, &area, &state)?;
        let On {
            romfs, map, clip, ..
        } = on(&app, &area, &state)?;
        let skins = Skins::of(&romfs, &map, Some(&clip), &ground)?;
        let sizes: Vec<(usize, bool)> = pieces(&ground)
            .map(|(piece, some)| (some.len(), piece.unseen))
            .collect();
        let own = (ground.mesh.pieces.iter()).map(|p| p.triangles.len());
        let all: Vec<_> = own.zip(skins.pieces.iter().copied()).collect();
        let [skinned, bare] = runs(&sizes, &all);
        let id = app.state::<drape::Drapes>().keep(skins.body());
        Ok(MapSkins {
            path: format!("{}{}{id}", super::PATH, drape::PATH),
            points: skins.points.len() as u32,
            pictures: (skins.pictures.len() / (SIDE * SIDE * 4)) as u32,
            side: SIDE as u32,
            skins: skinned,
            bare,
        })
    })
    .await
}

/// The runs of the looks' triangles, and those of the ground's that have
/// none: `all` has how many triangles each piece has and its look's, and
/// `sizes` how many of them each piece the app knows is, and whether Link
/// doesn't see it. Those are drawn on their own, when asked for.
fn runs(sizes: &[(usize, bool)], all: &[(usize, Option<usize>)]) -> [Vec<SkinRun>; 2] {
    let mut out = [vec![], vec![]];
    let mut from = [0; 2];
    let mut add = |to: usize, piece: usize, at: &mut u32, triangles: usize| {
        let (piece, triangles) = (piece as u32, triangles as u32);
        let runs: &mut Vec<SkinRun> = &mut out[to];
        match runs.last_mut() {
            Some(r) if r.piece == piece && r.from + r.triangles == *at => r.triangles += triangles,
            _ if triangles > 0 => runs.push(SkinRun {
                piece,
                from: *at,
                triangles,
            }),
            _ => {}
        }
        *at += triangles;
    };
    let whose = (sizes.iter().enumerate()).flat_map(|(i, (n, _))| std::iter::repeat_n(i, *n));
    let [skins, bare] = &mut from;
    for (piece, &(own, look)) in whose.zip(all) {
        match look {
            Some(look) => {
                add(0, piece, skins, look);
                *bare += own as u32;
            }
            None if sizes[piece].1 => *bare += own as u32,
            None => add(1, piece, bare, own),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_draws_its_look_or_itself() {
        let run = |piece, from, triangles| SkinRun {
            piece,
            from,
            triangles,
        };
        // The app's first piece is three of the ground's, its second two.
        let all = [
            (10, None),
            (5, Some(7)),
            (2, Some(0)),
            (4, Some(3)),
            (6, None),
        ];
        let [skins, bare] = runs(&[(3, false), (2, false)], &all);
        assert_eq!(skins, [run(0, 0, 7), run(1, 7, 3)]);
        assert_eq!(bare, [run(0, 0, 10), run(1, 21, 6)]);
        // One Link doesn't see has no look, and isn't bare ground either.
        let [skins, bare] = runs(&[(1, false), (1, true), (1, false)], &[(4, None); 3]);
        assert_eq!(skins, []);
        assert_eq!(bare, [run(0, 0, 4), run(2, 8, 4)]);
    }
}
