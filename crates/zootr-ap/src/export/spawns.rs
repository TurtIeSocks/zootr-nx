//! The starts each player's world rolls when spawns shuffle: every one a
//! roll can pick, with the place it lands at, and the vanilla pair the
//! world keeps otherwise.

use super::*;
use serde_json::Map;

use zootr_logic::entrances::{SpawnPool, Spawns, kebab};

/// The spawn table. Every start must land at a place the world has, or
/// a seed could start Link where the world can't follow.
pub(super) fn table(cx: &Ctx, pool: &SpawnPool, w: &World) -> Result<Value> {
    let (mut starts, mut seen) = (Vec::new(), BTreeSet::new());
    for ((era, start), lands) in pool.starts().iter().zip(&w.starts.landings) {
        let spawn = start.public();
        let place = (lands.filter(|p| cx.reach.places.contains(p)))
            .with_context(|| format!("{era} start {spawn} lands nowhere the world has"))?;
        ensure!(
            seen.insert((*era, spawn.clone())),
            "two {era} starts are {spawn}"
        );
        starts.push(json!({
            "age": era.to_string(),
            "spawn": spawn,
            "name": start.name,
            "area": kebab(&start.area()),
            "region": kebab(&pool.region(start).replace('_', "")),
            "place": cx.names.place(place),
        }));
    }
    // Each age's vanilla start, and where Return to Start leaves from.
    let (vanilla, mut kept, mut hubs) = (Spawns::default(), Map::new(), Map::new());
    for era in Era::BOTH {
        kept.insert(era.to_string(), vanilla.of(era).public().into());
        hubs.insert(era.to_string(), Namer::hub(era).into());
    }
    Ok(json!({ "vanilla": kept, "hubs": hubs, "starts": starts }))
}
