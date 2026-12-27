//! `probe looks`: how every item stands wherever a holder can show it.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use ounce_romfs::{ActorPack, Romfs};

use super::heights::{items, pack};
use zootr_content::heights::{self, Role};
use zootr_content::standins::{fit, pose};
use zootr_game::actors::Tables;
use zootr_game::copies::UNTURNED;
use zootr_game::known::{ItemName, item};

/// How an item stands in one place.
struct Look {
    /// The pose it plays beside the spin, or its own actor's archives.
    pose: String,
    scale: f32,
    /// Its height and its width across the spin, in metres, at that scale.
    size: (f32, f32),
    /// Its reach along its own X, Y and Z, unturned: how its pose tips it.
    reach: [f32; 3],
    flat: bool,
}

/// How `item` stands on a shelf, off it on each template a drop or a pickup
/// is built on, and in a chest's get.
fn looks(
    tables: &Tables,
    goods: &ActorPack,
    templates: &[ActorPack],
    getters: &BTreeMap<ItemName, ActorPack>,
    item: &ActorPack,
) -> Result<BTreeMap<String, Look>> {
    let look = |on: &ActorPack, role, pose: Option<&str>, scale: f32| -> Result<Look> {
        let shown = heights::shown(on, item, role, pose)?;
        let hull = shown.hull(&tables.actor, &item.name)?.scaled(scale);
        Ok(Look {
            pose: pose.map_or_else(|| shown.archives.join("+"), str::to_string),
            scale,
            size: hull.size(),
            reach: [0, 1, 2].map(|i| hull.reach(i)),
            flat: hull.flat(),
        })
    };
    let resting = |on: &ActorPack| -> Result<Look> {
        let pose = pose(&tables.actor, item, Role::Rest)?;
        look(on, Role::Rest, Some(&pose), 1.0)
    };
    let shelf = fit(tables, goods, item, [0.0; 3], None, None)?;
    let mut out = BTreeMap::new();
    let on_shelf = look(goods, Role::Shelf, Some(&shelf.pose), shelf.scale)?;
    out.insert("shelf".to_string(), on_shelf);
    for template in templates {
        out.insert(template.name.clone(), resting(template)?);
    }
    let chest = match getters.get(&ItemName::of(&item.name)) {
        Some(getter) => resting(getter)?,
        None => look(item, Role::Rest, None, 1.0)?,
    };
    out.insert("chest".to_string(), chest);
    Ok(out)
}

/// Prints each item's looks, a line for each way it stands with the places
/// that share it, `FLAT` where it lies flat.
pub(super) fn print(romfs: &Romfs) -> Result<()> {
    let mut tables = Tables::load(romfs)?;
    let checks = zootr_logic::holders::roster::all(romfs)?;
    let items = items(romfs, &mut tables, checks.iter().map(|c| c.item))?;
    let goods = ActorPack::load(romfs, item::SHOP_DEKU_STICK)?;
    let templates = (zootr_edits::pickups::TEMPLATES.iter())
        .map(|t| ActorPack::load(romfs, t))
        .collect::<Result<Vec<_>>>()?;
    let getters = (UNTURNED.iter())
        .map(|(item, getter)| Ok((**item, ActorPack::load(romfs, getter)?)))
        .collect::<Result<BTreeMap<_, _>>>()?;
    for item in &items {
        let pack = pack(romfs, item)?;
        let mut ways: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (place, l) in looks(&tables, &goods, &templates, &getters, &pack)? {
            let flat = if l.flat { "\tFLAT" } else { "" };
            let (h, w) = l.size;
            let [x, y, z] = l.reach;
            let way = format!(
                "{}\t{:.2}\t{h:.2}x{w:.2}\t{x:.2} {y:.2} {z:.2}{flat}",
                l.pose, l.scale
            );
            ways.entry(way).or_default().insert(place);
        }
        for (way, places) in ways {
            let places = Vec::from_iter(places).join(" ");
            println!("{item}\t{places}\t{way}");
        }
    }
    Ok(())
}
