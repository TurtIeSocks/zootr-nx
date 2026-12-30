//! `zootr probe nav`: a map's navmesh, its counts and bounds, where a
//! point stands on it and the borders around it, or the route between two
//! points and where it breaks off.

use std::collections::BTreeMap;

use anyhow::{Context, Result};
use ounce_formats::NavMesh;
use ounce_formats::vec3::dist;
use ounce_romfs::Romfs;

use super::formats::print_types;
use super::values::point;
use zootr_derive::nav::graph::Graph;
use zootr_derive::nav::{Level, navmesh_file, route};
use zootr_game::checks::xyz;
use zootr_game::known::MapName;

pub(super) fn nav(
    romfs: &Romfs,
    map: &MapName,
    types: bool,
    at: Option<[f32; 3]>,
    within: f32,
) -> Result<()> {
    let bytes = navmesh_file(romfs, map)?
        .with_context(|| format!("{map} has no navmesh of its own (Hyrule Field's is in tiles)"))?;
    if types {
        return print_types(&bytes);
    }
    let mesh = NavMesh::parse(&bytes)?;
    println!(
        "{} faces, {} edges ({} on the border), {} vertices, from {} to {}, kept {:.2} from walls",
        mesh.faces.len(),
        mesh.edges.len(),
        mesh.edges.iter().filter(|e| e.across.is_none()).count(),
        mesh.vertices.len(),
        xyz(mesh.min),
        xyz(mesh.max),
        mesh.erosion,
    );
    let grounds = NavMesh::grounds(&bytes)?;
    let Some(p) = at else {
        let mut kinds = BTreeMap::new();
        for (face, ground) in mesh.faces.iter().zip(&grounds) {
            let kind = kinds
                .entry(ground)
                .or_insert((0, mesh.vertices[mesh.edges[face.start_edge].a]));
            kind.0 += 1;
        }
        for (ground, (faces, spot)) in kinds {
            println!("{faces:>6} faces of {ground:?}, one at {}", xyz(spot));
        }
        return Ok(());
    };
    match mesh.footing(p, 3.0) {
        Some(f) => println!(
            "{} stands on face {}, floor {:+.1}, ground {:?}",
            xyz(p),
            f.face,
            f.height - p[1],
            grounds[f.face]
        ),
        None => println!("{} has no face within 3 of its height", xyz(p)),
    }
    println!("distance  x,z toward  past it  edge");
    for b in mesh.borders(p, within, 3.0, 0.5) {
        let past = b.beyond.map_or("no mesh".into(), |h| format!("{h:+.1}"));
        let [x, z] = b.toward;
        println!(
            "{:>8.1}  {x:+.2},{z:+.2}  {past:>7}  {}",
            b.distance, b.edge
        );
    }
    Ok(())
}

/// The faces a walk over `next` gets to from face `from`.
fn reached(from: usize, next: &[Vec<usize>]) -> Vec<bool> {
    let mut seen = vec![false; next.len()];
    let mut open = vec![from];
    seen[from] = true;
    while let Some(face) = open.pop() {
        for &to in &next[face] {
            if !std::mem::replace(&mut seen[to], true) {
                open.push(to);
            }
        }
    }
    seen
}

/// Where the way from `at` to `to` breaks off: the two face centers nearest
/// each other, one on floor Link gets to from `at`, one on floor that leads
/// to `to`.
fn gap(graph: &Graph, at: [f32; 3], to: [f32; 3]) -> Option<String> {
    let (start, goal) = (graph.locate(at)?, graph.locate(to)?);
    let ahead: Vec<Vec<usize>> = (graph.arcs.iter())
        .map(|arcs| arcs.iter().map(|a| a.to).collect())
        .collect();
    let mut back = vec![vec![]; ahead.len()];
    for (from, tos) in ahead.iter().enumerate() {
        tos.iter().for_each(|&to| back[to].push(from));
    }
    let on = |seen: Vec<bool>| -> Vec<[f32; 3]> {
        (graph.centers.iter().zip(seen))
            .filter_map(|(&c, seen)| seen.then_some(c))
            .collect()
    };
    let (near, far) = (
        on(reached(start.face, &ahead)),
        on(reached(goal.face, &back)),
    );
    let (a, b) = (near.iter())
        .flat_map(|&a| far.iter().map(move |&b| (a, b)))
        .min_by(|(a, b), (c, d)| dist(*a, *b).total_cmp(&dist(*c, *d)))?;
    Some(format!(
        "{} faces from Link, {} to the goal, nearest at {} and {} ({:.1} m)",
        near.len(),
        far.len(),
        xyz(a),
        xyz(b),
        dist(a, b)
    ))
}

/// The route from `at` to `to` in `map`, on the navmesh and then with the
/// collision floors.
pub(super) fn route(romfs: &Romfs, map: &MapName, at: [f32; 3], to: &str) -> Result<()> {
    let level = Level::of(romfs, map)?;
    let to = match to.parse() {
        Ok(hash) => level.placement(hash)?.pose.at,
        Err(_) => point(to)?,
    };
    let print = |on: &str, level: &Level| {
        let graph = level.graph();
        match route::plan(&graph, at, to) {
            Ok(route) => {
                println!(
                    "{on}: {} waypoints, {:.1} m",
                    route.waypoints.len(),
                    route.length
                );
                for w in &route.waypoints {
                    println!("  {}  {}", xyz(w.at), w.via);
                }
            }
            Err(e) => {
                println!("{on}: {e}");
                if let Some(gap) = gap(&graph, at, to) {
                    println!("  {gap}");
                }
            }
        }
    };
    print("navmesh", &level);
    print("with floors", &level.with_floors(romfs, &[])?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_derive::nav::fixture::{mesh, quad};
    use zootr_game::known::map;

    #[test]
    fn a_route_that_breaks_off_names_the_faces_nearest_each_other() {
        let floors = [
            quad(0.0, 0.0, 2.0, 2.0, 0.0),
            quad(2.0, 0.0, 4.0, 2.0, 0.0),
            quad(20.0, 0.0, 22.0, 2.0, 0.0),
        ];
        let level = Level::new(&MapName::of("FakeIslands"), mesh(&floors), vec![]);
        let (at, to) = ([1.0, 0.0, 1.0], [21.0, 0.0, 1.0]);
        assert!(route::plan(&level.graph(), at, to).is_err());
        assert_eq!(
            gap(&level.graph(), at, to).unwrap(),
            "2 faces from Link, 1 to the goal, nearest at 3.0,0.0,1.0 and 21.0,0.0,1.0 (18.0 m)"
        );
    }

    /// The runs D start in Kokiri Forest stands on the mesh. Where walk-to
    /// stopped against a tree trunk, Link stood off it, inside the gap the
    /// mesh keeps from walls, with the trunk's border under a metre away.
    #[test]
    fn kokiri_navmesh_matches_where_link_stood() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let mesh = NavMesh::parse(
            &navmesh_file(&romfs, map::KOKIRI_FOREST_CHILD)
                .unwrap()
                .unwrap(),
        )
        .unwrap();
        let start = mesh.footing([-32.0, 121.2, -65.2], 3.0).unwrap();
        assert!((start.height - 121.2).abs() < 0.1, "{start:?}");
        let trunk = [-45.2, 113.0, -42.4];
        assert_eq!(mesh.footing(trunk, 3.0), None);
        let wall = mesh.borders(trunk, 2.0, 3.0, 0.5)[0];
        assert!(wall.distance < 1.0 && wall.beyond.is_none(), "{wall:?}");
    }
}
