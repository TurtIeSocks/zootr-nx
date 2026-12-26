//! The warp songs and owls each player's world rolls: the way each one
//! takes at each age, and every landing a roll can pick for its kind.

use super::*;
use serde_json::Map;

use zootr_logic::entrances::warps::{SONGS, owl_targets, song_targets};
use zootr_logic::entrances::{OWLS, SpawnPool, kebab};

/// Each kind of warp in the order the app rolls them: the setting that
/// shuffles it, its warps by the name a pin gives them, and its landings, a
/// start of the spawn table for each age it lands at. A warp's way at an
/// age is where it leaves `from`, its `rule`, and the place it lands `to`
/// while nothing moves it: none when it only counts once it moves
/// (`shuffled` moves every warp, `base` none).
pub(super) fn table(
    cx: &Ctx,
    rules: &mut Rules,
    pool: &SpawnPool,
    base: &World,
    shuffled: &World,
) -> Result<Value> {
    let songs = song_targets(pool);
    let songs = songs.iter().map(|to| json!(to.pins()));
    let owls = owl_targets(pool);
    let owls = owls
        .iter()
        .map(|to| json!({ Era::Child.to_string(): to.public() }));
    Ok(json!([
        {
            "setting": Setting::ShuffleWarpSongs,
            "warps": ways(cx, rules, base, shuffled, SONGS.iter().map(|s| s.pad.get()))?,
            "landings": songs.collect::<Vec<_>>(),
        },
        {
            "setting": Setting::ShuffleOwlDrops,
            "warps": ways(cx, rules, base, shuffled, OWLS.iter().map(|o| o.ride))?,
            "landings": owls.collect::<Vec<_>>(),
        },
    ]))
}

/// The way each of `warps` takes, by age.
fn ways<'a>(
    cx: &Ctx,
    rules: &mut Rules,
    base: &World,
    shuffled: &World,
    warps: impl Iterator<Item = &'a str>,
) -> Result<Value> {
    let place = |at: usize| -> Result<String> {
        let named = cx.reach.places.contains(&at).then(|| cx.names.place(at));
        named.context("a warp leaves from or lands at a place the world lacks")
    };
    let mut out = Map::new();
    for warp in warps {
        let mut ages = Map::new();
        for w in shuffled.warps.iter().filter(|w| w.warp == warp) {
            let edge = &shuffled.edges[w.edge];
            let era = cx.era(edge.to);
            let rule = rules.rule(&edge.need, era);
            let mut way = json!({
                "from": match edge.from {
                    Some(from) => place(from)?,
                    None => Namer::hub(era),
                },
                "rule": rule,
            });
            // The base has the same edge, under the rule it has unmoved.
            let still = (base.warps.iter())
                .filter(|b| b.warp == warp)
                .map(|b| &base.edges[b.edge])
                .find(|e| (e.from, e.to) == (edge.from, edge.to));
            let still = still.with_context(|| format!("{warp} has no way in the base"))?;
            let unmoved = rules.rule(&still.need, era);
            if unmoved != Value::Bool(false) {
                ensure!(unmoved == way["rule"], "{warp} asks for more once it moves");
                way["to"] = place(edge.to)?.into();
            }
            let twice = ages.insert(era.to_string(), way);
            ensure!(twice.is_none(), "{warp} has two ways as {era}");
        }
        ensure!(!ages.is_empty(), "{warp} has no way");
        out.insert(kebab(warp), ages.into());
    }
    Ok(out.into())
}
