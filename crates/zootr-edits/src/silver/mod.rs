//! Silver rupees in the pool (silver rupees spec). Each rupee a counter
//! links becomes a marker: a hidden actor that stands while Link holds
//! fewer of the puzzle's rupees than its number, then deletes itself. The
//! counter counts a linked actor gone as a rupee got, so it fills and
//! opens its door as Link's count rises, wherever he found the rupees.
//! The room's logic module still creates each marker with the counter, as
//! it created the rupee: a placement of our own would load after the
//! counter, which deletes itself finding nothing alive. Each check is a
//! copy of the rupee at its spot.

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{Byml, BymlDoc};
use ounce_romfs::{ActorPack, ModBuilder, Romfs, pack_file};
use roead::sarc::Sarc;

use crate::actors;
use crate::actors::{CopyFile, Tables, actor_path};
use crate::checks::{GYAML, actor_list, hash_of, rehash};
use crate::known::actor;
use crate::settings::SilverRupees;

mod graph;
pub mod hold;
pub use crate::holders::silver::*;

/// What every marker's name starts with, and nothing else's.
const MARK: &str = "RandoSilverMark";
/// What marker `m`'s Int, the count it stands below, is named after `m`.
const NEED: &str = "Rando_Need_";
/// What every marker of puzzle `nn` is named with.
fn prefix(nn: usize) -> String {
    format!("{MARK}{nn:02}_")
}

/// Marker `k` (1 to 5) of puzzle `nn`.
pub fn marker(nn: usize, k: usize) -> String {
    format!("{}{k}", prefix(nn))
}

/// The Ints the markers read, each with its value in a new game: every
/// puzzle's count at 0, and each marker's number under its own name.
pub fn ints(mode: SilverRupees) -> Vec<(String, i64)> {
    if !mode.moved() {
        return Vec::new();
    }
    let mut ints = Vec::new();
    for (nn, _) in numbered() {
        ints.push((count(nn), 0));
        for k in 1..=PER_PUZZLE {
            ints.push((format!("{NEED}{}", marker(nn, k)), k as i64));
        }
    }
    ints
}

/// Each linked rupee's placement hash with its spot copy's, when `mode`
/// moves them: the copy takes the rupee's GameData key, so it's taken once.
pub fn pairs(romfs: &Romfs, mode: SilverRupees) -> Result<Vec<(u64, u64)>> {
    if !mode.moved() {
        return Ok(Vec::new());
    }
    Ok(spots(romfs)?
        .into_iter()
        .map(|(_, h, spot)| (h, spot))
        .collect())
}

/// Makes each rupee a counter in `root` (a map's doc) links its marker,
/// and copies it to its spot as the check there. Whether the map changed.
pub fn place(root: &mut Byml, mode: SilverRupees) -> Result<bool> {
    if !mode.moved() {
        return Ok(false);
    }
    let Some(list) = actor_list(root)? else {
        return Ok(false);
    };
    let mut spots = Vec::new();
    for (nn, k, hash) in linked(list)? {
        let rupee = (list.iter_mut().find(|a| hash_of(a) == Some(hash)))
            .with_context(|| format!("puzzle {nn:02}'s rupee {hash} isn't in its map"))?;
        let mut spot = rupee.clone();
        rehash(&mut spot, spot_hash(hash))?;
        spots.push(spot);
        let name = Byml::String(marker(nn, k).into());
        rupee.as_mut_map()?.insert(GYAML.into(), name);
    }
    let placed = !spots.is_empty();
    list.extend(spots);
    Ok(placed)
}

/// Writes the rupee's graph with the markers' branch into every pack that
/// carries it, and each marker's pack and table rows.
pub fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    mode: SilverRupees,
) -> Result<()> {
    if !mode.moved() {
        return Ok(());
    }
    let global = romfs.read(crate::known::GLOBAL_AI)?;
    let global = Sarc::new(&global)?;
    let rupee = actor::OBJ_RUPEE_TOKEN_SILVER.get();
    // The rupee has a hook's hold already ([`hold`]).
    let token = builder.pack(rupee)?;
    let path = graph_path(&token)?;
    let plain = token.raw(&path).context("no rupee graph")?;
    let compares = romfs.read(&pack_file(actor::GAME_DATA_ACTOR.get()))?;
    let compares = Sarc::new(&compares)?;
    let edited = graph::edited(&global, &compares, plain, PUZZLES.len())?;

    let mut marking = None;
    for name in [rupee, actor::OBJ_RUPEE_SILVER.get()] {
        let pack = builder.pack(name)?;
        ensure!(
            pack.raw(&path) == Some(plain),
            "{name}'s graph isn't the rupee's"
        );
        let bytes = pack
            .writer()
            .with_file(path.as_str(), edited.clone())
            .to_binary();
        builder.write(&pack_file(name), &bytes)?;
        if name == rupee {
            marking = Some(ActorPack::from_bytes(name, bytes)?);
        }
    }
    builder.resize(&path, plain.len(), edited.len())?;

    let marking = marking.context("no rupee pack")?;
    let like = actor_path(rupee);
    // A marker is hidden, so it stays the game's rupee: no hook may hit it.
    let vanilla = ActorPack::load(romfs, rupee)?;
    let param = vanilla.raw(&like).context("no rupee actor")?;
    for (nn, _) in numbered() {
        for k in 1..=PER_PUZZLE {
            let name = marker(nn, k);
            let files = [CopyFile {
                path: actor_path(&name),
                doc: BymlDoc::parse(param)?,
                like: like.clone(),
            }];
            actors::write_clone(builder, &marking, &name, files)?;
            tables.copy(&name, rupee)?;
            tables.name_itself(&name)?;
        }
    }
    Ok(())
}

/// The rupee's one root graph.
fn graph_path(pack: &ActorPack) -> Result<String> {
    let mut roots = pack
        .files()
        .into_iter()
        .filter(|f| f.ends_with(".root.ainb"));
    match (roots.next(), roots.next()) {
        (Some(root), None) => Ok(root),
        _ => bail!("the rupee hasn't exactly one root graph"),
    }
}

#[cfg(test)]
mod tests {
    use oot_api::Check;

    use super::*;
    use crate::checks::{TRANSLATE, load_banc};
    use crate::game::dev_dump;
    use crate::known::map;
    use crate::settings::Setting;

    /// The well's basement stairs open to the main hall only from their own
    /// side, so their four pots are behind the basement's rupees.
    #[test]
    fn the_basement_stairs_pots_are_behind_the_basement_rupees() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let mut settings = crate::settings::Settings::new();
        settings.set(Setting::Pots, true);
        let settings = crate::settings::favorites::randomizer_and(settings);
        let new_game = crate::start_edits::new_game(&settings).unwrap();
        let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
        let basement = by_slug("bottom-of-the-well-basement").unwrap().1;
        let stairs = [
            Check::BotWB1LeftSidePot1,
            Check::BotWB1LeftSidePot2,
            Check::BotWB1LeftSidePot6,
            Check::BotWB1LeftSidePot7,
        ]
        .map(|p| p.hash());
        for hash in stairs {
            let pot = checks.iter().find(|c| c.hash == hash);
            let pot = pot.unwrap_or_else(|| panic!("{hash} isn't dealt"));
            assert!(basement.behind(pot), "{hash}");
        }
    }

    #[test]
    fn every_marker_reads_a_count_and_its_own_number() {
        assert!(ints(SilverRupees::Vanilla).is_empty());
        let ints = ints(SilverRupees::Shuffled);
        assert_eq!(ints.len(), PUZZLES.len() * (PER_PUZZLE + 1));
        assert_eq!(ints[0], ("Rando_Silver_01".into(), 0));
        assert_eq!(ints[5], ("Rando_Need_RandoSilverMark01_5".into(), 5));
    }

    #[test]
    fn the_well_rupees_become_its_markers_and_their_spots_checks() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let well = map::BOTTOM_OF_THE_WELL;
        let path = static_banc(well);
        let mut doc = load_banc(&romfs, &path).unwrap();
        let find = |doc: &BymlDoc, hash: u64| {
            let list = doc.root.as_map().unwrap()["Actors"].as_array().unwrap();
            list.iter().find(|a| hash_of(a) == Some(hash)).cloned()
        };
        let counter = PUZZLES[0].counter;
        let before = find(&doc, counter).unwrap();
        let rupees = references(&before);
        let list = doc.root.as_map().unwrap()["Actors"].as_array().unwrap();
        let linked = linked(list).unwrap();
        assert_eq!(linked.len(), PER_PUZZLE);
        assert!(linked.iter().all(|(nn, ..)| *nn == 1));
        assert!(place(&mut doc.root, SilverRupees::Shuffled).unwrap());

        assert_eq!(find(&doc, counter).unwrap(), before);
        for (k, hash) in (1..).zip(rupees) {
            let marker = find(&doc, hash).unwrap();
            let marker = marker.as_map().unwrap();
            assert_eq!(marker[GYAML].as_string().unwrap(), &super::marker(1, k));
            let spot = find(&doc, spot_hash(hash)).unwrap();
            let spot = spot.as_map().unwrap();
            assert_eq!(
                spot[GYAML].as_string().unwrap(),
                actor::OBJ_RUPEE_TOKEN_SILVER.get()
            );
            assert_eq!(spot[TRANSLATE], marker[TRANSLATE]);
        }
    }
}
