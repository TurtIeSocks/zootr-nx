//! Each soft soil's bean ride, and where it lets Link off.

use std::path::Path;

use anyhow::Result;
use ounce_romfs::Romfs;

use zootr_derive::derive::rooms::beans::{Near, checks_in, every_check, landings, passed};
use zootr_game::checks::xyz;
use zootr_game::soils::soils;
use zootr_game::world::shown;

/// One row per soil: area, soil hash and spot, its two maps, the planted
/// member and presence its plant needs, the ride's rail, length and stops,
/// the checks near its path, then each stop's anchor, the floor beside it
/// and the checks near it.
pub fn beans(romfs: &Romfs, game: &Path) -> Result<()> {
    let every = every_check(romfs)?;
    for s in soils(romfs)? {
        let planted = s.planted.map_or("-".into(), |p| p.to_string());
        let gate = format!("planted:{planted},{}", shown(s.presence.as_ref()));
        let head = format!(
            "{} soil={} at={} maps={},{} plant={} gate={gate}",
            s.area,
            s.adult.hash,
            xyz(s.adult.at),
            s.child.map,
            s.adult.map,
            s.plant.hash
        );
        let Some(ride) = &s.ride else {
            println!("{head} ride=-");
            continue;
        };
        let all = checks_in(romfs, &every, &s.adult.map)?;
        let stops: Vec<String> = landings(romfs, game, &s.adult.map, ride, &all)?
            .iter()
            .map(|l| {
                let floor = l.floor.map_or("-".into(), xyz);
                format!(
                    "{} {:.0}m {} floor={floor} [{}]",
                    s.adult.map,
                    l.stop.along,
                    xyz(l.stop.anchor.at),
                    names(&l.checks)
                )
            })
            .collect();
        let others: Vec<String> = (ride.others.iter())
            .map(|o| format!("{}@{}", o.actor, xyz(o.at)))
            .collect();
        println!(
            "{head} ride={} {:.1}m {} stops={} others=[{}] passes=[{}] | {}",
            ride.rail,
            ride.length,
            if ride.path.closed { "loop" } else { "line" },
            ride.stops.len(),
            others.join(", "),
            names(&passed(&all, ride)),
            stops.join(" | ")
        );
    }
    Ok(())
}

/// Each check's name and distance.
fn names(near: &[Near]) -> String {
    let named: Vec<String> = (near.iter())
        .map(|c| format!("{} {:.1}m", c.name, c.distance))
        .collect();
    named.join(", ")
}
