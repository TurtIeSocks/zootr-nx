//! Aiming a warp at a placed actor, and the warp itself.

use std::path::Path;

use anyhow::{Context, Result, bail};
use ounce_formats::vec3::flat;
use ounce_romfs::Romfs;

use super::counter::customer_of;
use super::{DOWN, FELL, Placed, Spot, Thrown, Warped, asked, choose, ice, yaw};
use crate::dev::body::{self, Body};
use crate::dev::timing::timed;
use crate::dev::{Dev, evidence};
use crate::live::Memory;
use crate::nav::here;
use crate::target::Target;
use zootr_derive::nav::bounds::Sight;
use zootr_derive::nav::graph::Graph;
use zootr_game::known::MapName;
use zootr_game::placed;
use zootr_game::placed::{Placement, Pose};

/// A warp to a placed actor, checked against the map's files before
/// anything is sent: the actor is placed there, and `top` and `below`
/// have its body to land by.
pub struct Aim {
    target: String,
    spot: Spot,
    hash: Option<u64>,
    placed: Placement,
    body: Option<Body>,
}

/// Aim at `spot` of `target`, a placement hash or a name `map` places
/// once. Refuses one the map doesn't place, a name it places more than
/// once (`link`, where Link stands, ranks the list), and `top` or `below`
/// of one with no collision shape.
pub fn aim(
    romfs: &Romfs,
    map: &MapName,
    target: &Target,
    spot: Spot,
    link: Option<[f32; 3]>,
) -> Result<Aim> {
    let hash = target.written_hash();
    let placed = target.placement(map, placed::placements_in(romfs, map)?, link)?;
    let body = body::body(romfs, &placed.name, placed.pose.scale)?;
    if body.is_none() && matches!(spot, Spot::Top | Spot::Below) {
        bail!("{} has no collision shape to land {spot} of", placed.name);
    }
    Ok(Aim {
        target: target.to_string(),
        spot,
        hash,
        placed,
        body,
    })
}

impl Aim {
    /// Warp Link there, by where the actor stands live when it's aimed at
    /// by hash and loaded, else by its placement.
    pub fn land<M: Memory>(self, dev: &Dev<M>, romfs: &Romfs, game: &Path) -> Result<Warped> {
        self.plan(dev, romfs, game)?.go(dev)
    }

    /// Decide where Link lands and how he faces, without moving him: a
    /// spot no side clears, or the level unread, is refused here.
    pub fn plan<M: Memory>(self, dev: &Dev<M>, romfs: &Romfs, game: &Path) -> Result<Planned> {
        let Self {
            target,
            spot,
            hash,
            placed,
            body,
        } = self;
        let live = match hash {
            Some(h) => evidence::live(dev, h)?.map(|a| a.pos),
            None => None,
        };
        let pose = Pose {
            at: live.unwrap_or(placed.pose.at),
            ..placed.pose
        };
        let mut frozen = None;
        let (at, auto) = match spot {
            Spot::Auto => {
                let level = timed("level", || here::floored(dev, romfs, game))?;
                let sight = timed("sight", || Sight::physical(romfs, &level))?;
                let chosen = match standing_ice(dev, romfs, &level.placed, &placed, pose.at)? {
                    Some(ice) => {
                        frozen = ice.hash;
                        let body = body::body(romfs, &ice.name, ice.pose.scale)?;
                        choose(&sight, ice, ice.pose.at, body, None)?
                    }
                    None => {
                        let customer = customer_of(romfs, &level.map, &placed)?;
                        choose(&sight, &placed, pose.at, body, customer)?
                    }
                };
                (chosen.at, Some(chosen))
            }
            asked_for => {
                let floor = |under| {
                    let level = here::level(dev, romfs, game)?;
                    Ok(floor_at(&level.graph(), under))
                };
                let at = asked(&placed.name, &pose, asked_for, body, floor)
                    .with_context(|| format!("{} {target}", asked_for.words()))?;
                (at, None)
            }
        };
        Ok(Planned {
            target,
            at,
            yaw: yaw(&placed.name, &pose, at),
            placed: Placed {
                spot: auto.as_ref().map_or(spot, |c| c.tried.spot()),
                live: live.is_some(),
                auto,
                ice: frozen,
            },
        })
    }
}

/// Just under the body of a thing standing at `at`, where the floor under
/// it is looked for from.
pub(super) fn under(at: [f32; 3], body: Body) -> [f32; 3] {
    [at[0], at[1] + body.min[1] - 0.05, at[2]]
}

/// The height of `graph`'s floor under `p`, no further than [`DOWN`] down.
pub(super) fn floor_at(graph: &Graph, p: [f32; 3]) -> Option<f32> {
    graph.floor_under(p, DOWN, |_| true).map(|s| s.at[1])
}

/// The red ice `thing`, standing at `at`, is frozen in, while it stands: it
/// goes from the game once it melts.
fn standing_ice<'p, M: Memory>(
    dev: &Dev<M>,
    romfs: &Romfs,
    placed: &'p [Placement],
    thing: &Placement,
    at: [f32; 3],
) -> Result<Option<&'p Placement>> {
    let Some(ice) = ice::round(romfs, placed, thing, at)? else {
        return Ok(None);
    };
    let stands = match ice.hash {
        Some(hash) => evidence::live(dev, hash)?.is_some(),
        None => false,
    };
    Ok(stands.then_some(ice))
}

/// An [`Aim`] decided: where Link lands, how he faces, and why there.
pub struct Planned {
    target: String,
    at: [f32; 3],
    yaw: Option<f32>,
    placed: Placed,
}

impl Planned {
    /// Warp Link there, and watch whether the game throws him back.
    pub fn go<M: Memory>(self, dev: &Dev<M>) -> Result<Warped> {
        let Self {
            target,
            at,
            yaw,
            placed,
        } = self;
        watched(dev, target, at, yaw, Some(placed))
    }
}

/// How far Link, warped to `at`, fell to `here`, when that's past [`FELL`].
fn fallen(at: [f32; 3], here: [f32; 3]) -> Option<f32> {
    let down = at[1] - here[1];
    (down > FELL).then_some(down)
}

/// Warp Link to `at` for `target`, turned to `yaw`, and watch whether the
/// game throws him back off it, or he falls from it.
fn watched<M: Memory>(
    dev: &Dev<M>,
    target: String,
    at: [f32; 3],
    yaw: Option<f32>,
    placed: Option<Placed>,
) -> Result<Warped> {
    let done = timed("warp", || dev.warp_facing(at, yaw))?;
    let thrown = timed("watch", || dev.thrown_back(at))?.map(|here| Thrown {
        at: here,
        off: flat(here, at),
    });
    let fell = match thrown {
        Some(_) => None,
        None => fallen(at, here::settled(dev)?),
    };
    Ok(Warped {
        done: thrown.map_or(done, |_| "thrown back"),
        target,
        placed,
        yaw,
        thrown,
        fell,
    })
}

/// A warp to a target, decided before anything is sent: onto a point, or
/// beside a placement of Link's map, planned.
pub enum Resolved {
    Point(String, [f32; 3]),
    Aimed(Planned),
}

/// Resolve a warp to `spot` of `target`, a placement hash or name of the
/// map Link is in, or a point. Refuses as [`aim`] and [`Aim::plan`] do.
pub fn resolve<M: Memory>(
    dev: &Dev<M>,
    romfs: &Romfs,
    game: &Path,
    target: &Target,
    spot: Spot,
) -> Result<Resolved> {
    if let Some(at) = target.point() {
        return Ok(Resolved::Point(target.to_string(), at));
    }
    let map = dev.map()?;
    let aimed = aim(romfs, &map, target, spot, target.link(dev)?)?;
    Ok(Resolved::Aimed(aimed.plan(dev, romfs, game)?))
}

impl Resolved {
    /// Warp Link there, and watch whether the game throws him back: a
    /// point under a floor or inside a wall is undone like a spot beside a
    /// thing.
    pub fn land<M: Memory>(self, dev: &Dev<M>) -> Result<Warped> {
        match self {
            Resolved::Point(target, at) => watched(dev, target, at, None, None),
            Resolved::Aimed(planned) => planned.go(dev),
        }
    }
}

/// Warp Link to `spot` of `target`, a placement hash or name of the map
/// he's in, or onto `target`'s point.
pub fn warp<M: Memory>(
    dev: &Dev<M>,
    romfs: &Romfs,
    game: &Path,
    target: &Target,
    spot: Spot,
) -> Result<Warped> {
    resolve(dev, romfs, game, target, spot)?.land(dev)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A warp's own drop is no fall, nor a step off a ledge beside the thing.
    /// The Spirit Temple's lowered platform, still up, let him down 20 m.
    #[test]
    fn a_fall_is_told_from_the_drop_every_warp_ends_with() {
        assert_eq!(fallen([0.0, 10.5, 0.0], [0.0, 10.0, 0.0]), None);
        assert_eq!(fallen([0.0, 10.5, 0.0], [0.3, 8.2, 0.0]), None);
        assert_eq!(fallen([0.0, 134.0, 0.0], [0.0, 114.0, 0.0]), Some(20.0));
        // Thrown up through water: no fall.
        assert_eq!(fallen([0.0, 10.0, 0.0], [0.0, 12.0, 0.0]), None);
    }
}
