//! A map's rails, the paths moving floors and walkers follow, and the
//! placements that ride them.

use std::collections::HashMap;

use anyhow::Result;
use ounce_formats::Byml;
use ounce_romfs::Romfs;

use crate::checks::{GYAML, actors, banc_files, hash_of, load_banc, str_field, vec3};
use crate::warp::map_of;

/// One rail: its points in order, and whether it closes into a loop.
#[derive(Clone, Debug, PartialEq)]
pub struct Rail {
    pub closed: bool,
    pub points: Vec<[f32; 3]>,
    /// Each point's Bézier controls, where it has them: the one on the
    /// way in from the point before (`Control0`) and the one on the way
    /// out to the next (`Control1`). Empty, or `None`, for a point the
    /// rail runs straight through.
    pub controls: Vec<[Option<[f32; 3]>; 2]>,
}

/// How many pieces a leg is cut into to measure its curve.
const PIECES: usize = 64;

impl Rail {
    /// The rail as the game draws it, a point every `step` m along it
    /// from its first: each leg a cubic Bézier through its ends' controls
    /// (a straight line where they have none), the closing leg too if it
    /// loops.
    pub fn curve(&self, step: f32) -> Vec<[f32; 3]> {
        let n = self.points.len();
        let mut legs: Vec<usize> = (0..n.saturating_sub(1)).collect();
        if self.closed && n > 1 {
            legs.push(n - 1);
        }
        let control = |i: usize, side: usize| {
            (self.controls.get(i).and_then(|c| c[side])).unwrap_or(self.points[i])
        };
        let mut out: Vec<[f32; 3]> = self.points.first().copied().into_iter().collect();
        let (mut walked, mut next) = (0.0, step);
        for i in legs {
            let j = (i + 1) % n;
            let ends = [self.points[i], control(i, 1), control(j, 0), self.points[j]];
            let mut last = ends[0];
            for k in 1..=PIECES {
                let p = bezier(&ends, k as f32 / PIECES as f32);
                let piece = dist(last, p);
                while piece > 0.0 && walked + piece >= next {
                    let t = (next - walked) / piece;
                    out.push(std::array::from_fn(|a| last[a] + (p[a] - last[a]) * t));
                    next += step;
                }
                walked += piece;
                last = p;
            }
        }
        out
    }
}

fn bezier([a, b, c, d]: &[[f32; 3]; 4], t: f32) -> [f32; 3] {
    let u = 1.0 - t;
    std::array::from_fn(|i| {
        u * u * u * a[i] + 3.0 * u * u * t * b[i] + 3.0 * u * t * t * c[i] + t * t * t * d[i]
    })
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

/// A placement that names a rail: what follows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Rider {
    pub hash: u64,
    pub name: String,
    pub rails: Vec<u64>,
}

/// Each rail of `rel`, a Banc file, with its hash when it has one.
pub fn rails_of(romfs: &Romfs, rel: &str) -> Result<Vec<(Option<u64>, Rail)>> {
    rails_from(&load_banc(romfs, rel)?.root)
}

pub(crate) fn rails_from(root: &Byml) -> Result<Vec<(Option<u64>, Rail)>> {
    let Some(Byml::Array(rails)) = root.as_map()?.get("Rails") else {
        return Ok(vec![]);
    };
    rails.iter().map(|r| Ok((hash_of(r), rail(r)?))).collect()
}

fn rail(rail: &Byml) -> Result<Rail> {
    let map = rail.as_map()?;
    let closed = (map.get("IsClosed").and_then(|b| b.as_bool().ok())).unwrap_or(false);
    let (mut points, mut controls) = (vec![], vec![]);
    if let Some(Byml::Array(all)) = map.get("Points") {
        for p in all {
            let Some(at) = vec3(p, "Translate") else {
                continue;
            };
            points.push(at);
            controls.push([vec3(p, "Control0"), vec3(p, "Control1")]);
        }
    }
    Ok(Rail {
        closed,
        points,
        controls,
    })
}

/// Every rail of `map`, by hash, and each placement there that names one.
pub fn rails_in(romfs: &Romfs, map: &str) -> Result<(HashMap<u64, Rail>, Vec<Rider>)> {
    let (mut rails, mut riders) = (HashMap::new(), vec![]);
    for rel in banc_files(romfs)?.iter().filter(|rel| map_of(rel) == map) {
        let doc = load_banc(romfs, rel)?;
        for (hash, r) in rails_from(&doc.root)? {
            rails.extend(hash.map(|h| (h, r)));
        }
        for a in actors(&doc.root)? {
            let Some(Byml::Array(named)) = a.as_map()?.get("Rails") else {
                continue;
            };
            let dst: Vec<u64> = (named.iter())
                .filter_map(|r| r.as_map().ok()?.get("Dst")?.as_int::<u64>().ok())
                .collect();
            if let (Some(hash), false) = (hash_of(a), dst.is_empty()) {
                let name = str_field(a, GYAML).unwrap_or_default().to_owned();
                riders.push(Rider {
                    hash,
                    name,
                    rails: dst,
                });
            }
        }
    }
    Ok((rails, riders))
}

#[cfg(test)]
mod tests {
    use oot_api::Placement;

    use super::*;
    use crate::game::dev_dump;
    use crate::known::map;

    fn spaced(curve: &[[f32; 3]], step: f32) -> bool {
        curve
            .windows(2)
            .all(|w| (dist(w[0], w[1]) - step).abs() < 0.01)
    }

    /// A rail with no controls runs straight from point to point, and back
    /// to its first when it loops.
    #[test]
    fn a_rail_without_controls_is_drawn_straight() {
        let rail = Rail {
            closed: true,
            points: vec![[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [4.0, 0.0, 3.0]],
            controls: vec![],
        };
        let curve = rail.curve(0.5);
        assert_eq!(curve.len(), 25, "12 m of rail, a point every 0.5 m");
        assert!(spaced(&curve, 0.5));
        assert_eq!(curve[0], [0.0, 0.0, 0.0]);
        assert!(dist(curve[8], [4.0, 0.0, 0.0]) < 0.01);
        assert!(dist(curve[14], [4.0, 0.0, 3.0]) < 0.01);
        assert!(curve.iter().all(|p| p[1] == 0.0));
    }

    /// A leg between points with controls bows out along them, as the game
    /// draws it: a quarter turn from (0, 0, 0) to (4, 0, 4) through the
    /// corner (4, 0, 0) passes well off the straight line between them.
    #[test]
    fn a_rail_with_controls_is_drawn_along_its_curve() {
        let k = 4.0 * 0.5523;
        let rail = Rail {
            closed: false,
            points: vec![[0.0, 0.0, 0.0], [4.0, 0.0, 4.0]],
            controls: vec![
                [None, Some([k, 0.0, 0.0])],
                [Some([4.0, 0.0, 4.0 - k]), None],
            ],
        };
        let curve = rail.curve(0.5);
        assert!(spaced(&curve, 0.5));
        // A quarter circle of radius 4 m: 6.3 m long.
        assert_eq!(curve.len(), 13);
        let centre = [0.0, 0.0, 4.0];
        assert!(curve.iter().all(|p| (dist(*p, centre) - 4.0).abs() < 0.01));
    }

    /// The Shadow Temple's Huge Pit lift rides a rail from the corridor at
    /// 73.2 m down to the hall at 63.1 m.
    #[test]
    fn a_lift_names_the_rail_it_rides() {
        let Some(romfs) = dev_dump() else { return };
        let (rails, riders) = rails_in(&romfs, map::SHADOW_TEMPLE).unwrap();
        let lift = (riders
            .iter()
            .find(|r| r.hash == Placement::ShadowTempleHugePitLift))
        .unwrap();
        let ys: Vec<f32> = rails[&lift.rails[0]].points.iter().map(|p| p[1]).collect();
        assert!(
            matches!(ys[..], [a, b] if (a - 73.2).abs() < 0.1 && (b - 63.1).abs() < 0.1),
            "{ys:?}"
        );
    }

    /// The Colossus bean leaf's rail rises straight from the soil, then
    /// curves along each point's controls: its third point's lead in from
    /// the west and out to the north-east.
    #[test]
    fn a_rail_point_carries_its_bezier_controls() {
        let Some(romfs) = dev_dump() else { return };
        let (rails, _) = rails_in(&romfs, map::DESERT_COLOSSUS_ADULT).unwrap();
        let rail = &rails[&16282284974642341230];
        assert_eq!(rail.controls.len(), rail.points.len());
        assert_eq!(rail.controls[1], [None, None]);
        let [Some(lead_in), Some(lead_out)] = rail.controls[2] else {
            panic!("{:?}", rail.controls[2]);
        };
        assert!(dist(lead_in, [-150.69, 98.80, 17.61]) < 0.01, "{lead_in:?}");
        assert!(
            dist(lead_out, [-138.18, 104.21, 26.85]) < 0.01,
            "{lead_out:?}"
        );
    }
}
