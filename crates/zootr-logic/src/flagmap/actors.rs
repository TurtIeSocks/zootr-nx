//! The flag map's edges from actor AI: every AINB in every actor pack. An
//! actor has its graphs; each graph reads and writes GameData, runs its
//! modules and uses node classes as a level's logic graph does.

use std::collections::{HashMap, HashSet};

use anyhow::Result;
use ounce_formats::ainb::Graph as Ainb;
use ounce_formats::{par_map, paths};
use ounce_romfs::{Romfs, pack_file};
use roead::sarc::Sarc;

use super::{Graph, Kind, Link, placed, scene};
use crate::gamedata::GameData;

const AINB: &str = ".ainb";

/// One actor's graphs: its name, each member path with the graph, the
/// members the AINB reader can't parse yet, and the event its pack names
/// to play ([`placed::replaced`]).
type Pack = (String, Vec<(String, Ainb)>, Vec<String>, Option<String>);

/// What the packs give the rest of the map: each graph by the path
/// `source` cites, and each actor's event to play.
type Read = (HashMap<String, Ainb>, HashMap<String, String>);

/// Adds every pack's graphs, and returns them by the path `source` cites,
/// with the event each actor's pack names to play.
pub(super) fn add(g: &mut Graph, romfs: &Romfs, gd: &GameData) -> Result<Read> {
    let actors = crate::flags::pack_actors(romfs)?;
    let packs: Vec<Result<Pack>> = par_map(&actors, |actor| {
        let rel = pack_file(actor);
        let data = romfs.read(&rel)?;
        let sarc = Sarc::new(&data)?;
        let (mut graphs, mut unread) = (Vec::new(), Vec::new());
        let members = (sarc.files()).filter_map(|f| Some((f.name?, f.data)));
        for (name, data) in members.filter(|(name, _)| name.ends_with(AINB)) {
            let file = format!("{rel}/{name}");
            match Ainb::parse(data) {
                Ok(ainb) => graphs.push((file, ainb)),
                Err(_) => unread.push(file),
            }
        }
        let event = placed::replaced(actor, &sarc, &data)?;
        Ok((actor.clone(), graphs, unread, event))
    });
    let (mut kept, mut events) = (HashMap::new(), HashMap::new());
    for pack in packs {
        let (actor, graphs, unread, event) = pack?;
        g.unread.extend(unread);
        if let Some(event) = event {
            events.insert(actor.clone(), event);
        }
        if graphs.is_empty() {
            continue;
        }
        let stems: HashSet<String> = graphs.iter().map(|(file, _)| stem(file)).collect();
        let has = g.node(Kind::Actor, &actor, || None);
        for (file, ainb) in graphs {
            let graph = g.node(Kind::Graph, &format!("{actor}/{}", stem(&file)), || None);
            g.edge(has, graph, Link::Has, String::new(), &file, None);
            // A module the pack holds is its own; any other is shared.
            let module = |child: &str| match stems.contains(child) {
                true => format!("{actor}/{child}"),
                false => child.to_owned(),
            };
            scene::own(g, graph, &file, &ainb, gd, module);
            kept.insert(file, ainb);
        }
    }
    Ok((kept, events))
}

/// `.../AI/NAME.utility.root.ainb` is `NAME.utility.root`.
fn stem(file: &str) -> String {
    let name = paths::file_name(file);
    name.trim_end_matches(AINB).to_owned()
}
