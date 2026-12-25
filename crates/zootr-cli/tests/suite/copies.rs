//! What a seed does to a file several actor packs hold a copy of. The game
//! keeps the copy of whichever pack loads first and serves it to them all,
//! so one a seed left as it was undoes the change wherever Link has been.
//! No two copies differ in the game itself.

use std::collections::{BTreeMap, HashMap};

use ounce_formats::murmur3;
use ounce_romfs::{pack_file, pack_of};
use roead::sarc::Sarc;
use zootr_game::flags::pack_actors;
use zootr_game::known::{ActorName, actor};

use crate::written;

/// Packs that are never loaded beside those they share files with. A shop's
/// keeper is another actor for each age, whose list each names its own
/// goods. Nothing places the plain Jabu-Jabu his own pack is built on.
fn apart(name: &str) -> bool {
    let children: [&ActorName; 2] = [
        actor::NPC_HYLIA_018_SHOP_CHILD,
        actor::NPC_HYLIA_020_SHOP_CHILD,
    ];
    children.iter().any(|who| who.get() == name)
        || name.strip_prefix(actor::NPC_JABU_JABU.get()) == Some("_DefaultActor")
}

/// The hash of each file in the pack `data`, by its path.
fn sums(data: Vec<u8>) -> HashMap<String, u32> {
    (Sarc::new(data).unwrap().files())
        .map(|f| (f.name().unwrap().to_owned(), murmur3(f.data())))
        .collect()
}

#[test]
fn a_file_is_the_same_in_every_pack_that_holds_it() {
    let mods = [written::every(), written::ways(), written::comforts()];
    let mods: Vec<_> = mods.into_iter().flatten().collect();
    let Some(first) = mods.first() else { return };
    let actors = pack_actors(&first.romfs).unwrap().into_iter();
    let game: BTreeMap<String, _> = (actors.filter(|name| !apart(name)))
        .map(|name| {
            let held = sums(first.romfs.read(&pack_file(&name)).unwrap());
            (name, held)
        })
        .collect();
    let mut differ = Vec::new();
    for made in mods {
        let mut packs = game.clone();
        for rel in made.paths() {
            if let Some(name) = pack_of(rel).filter(|name| !apart(name)) {
                packs.insert(name.to_owned(), sums(made.read(rel)));
            }
        }
        // The first pack found with each file, and what it holds.
        let mut seen: HashMap<&str, (&str, u32)> = HashMap::new();
        for (name, held) in &packs {
            for (path, sum) in held {
                let (other, like) = seen.entry(path).or_insert((name, *sum));
                if like != sum {
                    differ.push(format!("{path}: {other}'s isn't {name}'s"));
                }
            }
        }
    }
    differ.sort();
    differ.dedup();
    assert!(differ.is_empty(), "{}", differ.join("\n"));
}
