//! `zootr probe objects`: a map's objects (derive from rooms, step 4),
//! counted by kind and room, then every one no rule knows, by name, and
//! every invisible wall by name with what it stops.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;
use ounce_romfs::Romfs;

use zootr_derive::map::objects::{Kind, objects};

/// Prints how many objects of each kind each room holds and how many
/// stand on no zone, then each `other` actor with its count, then each
/// wall actor with its count and what it stops.
pub(super) fn objects_of(romfs: &Romfs, game: &Path, map: &str) -> Result<()> {
    let (objects, _) = objects(romfs, game, map)?;
    let room = |r: Option<u32>| r.map_or("-".to_owned(), |r| r.to_string());
    let mut counts: BTreeMap<(Option<u32>, Kind), (usize, usize)> = BTreeMap::new();
    let mut others: BTreeMap<&str, usize> = BTreeMap::new();
    let mut walls: BTreeMap<(&str, String), usize> = BTreeMap::new();
    for o in &objects {
        let c = counts.entry((o.room, o.kind)).or_default();
        c.0 += 1;
        c.1 += usize::from(o.zone.is_none());
        if o.kind == Kind::Other {
            *others.entry(&o.name).or_default() += 1;
        }
        if let Some(f) = &o.footprint {
            *walls.entry((&o.name, f.stops())).or_default() += 1;
        }
    }
    println!("{map}: {} objects", objects.len());
    println!("room\tkind\tobjects\toff any zone");
    for ((r, k), (n, off)) in &counts {
        println!("{}\t{}\t{n}\t{off}", room(*r), k.name());
    }
    println!("\nother, by name:");
    for (name, n) in others {
        println!("  {n}\t{name}");
    }
    println!("\nwalls, by name: what each stops");
    for ((name, stops), n) in walls {
        println!("  {n}\t{name}\t{stops}");
    }
    Ok(())
}
