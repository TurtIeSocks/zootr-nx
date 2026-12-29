//! `zootr probe`: quick questions about the game's data, one line per hit
//! so the output greps well.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result, ensure};
use ounce_formats::Texture;
use ounce_romfs::Romfs;

use zootr_game::items::show;
use zootr_game::known::MapName;
use zootr_ids::living::{SOULS, Soul};

mod actors;
mod args;
mod arsenal;
mod barren;
mod beans;
mod climbs;
mod collision;
mod colors;
mod depths;
mod door_events;
mod doors;
mod exefs;
mod fetches;
mod filter;
mod formats;
mod gamedata;
mod ground;
mod guard;
mod heights;
mod hooks;
mod hurts;
mod landmarks;
mod logic;
mod looks;
mod loudness;
mod map;
mod music;
mod n64;
mod names;
mod navmesh;
mod needs;
mod objects;
mod outline;
mod pacing;
mod panes;
mod parts;
mod patches;
mod plan;
mod poses;
mod pushables;
mod rails;
mod rooms;
mod shapes;
mod shelf;
mod silver;
mod spawn_pool;
mod stands;
mod strikes;
mod text;
mod unmapped;
mod uvs;
mod values;
mod warnings;
mod warp_spots;
mod water;
mod xlink;
mod zone_links;
mod zones;

use actors::print_actors;
pub use args::Probe;
pub use filter::Filter;
use formats::{
    ainb, ainbs, byml, files, grep, icons, names, pack, restbl, rsdb, tags, unpack, unpacked,
};
use logic::{checks, entrances, exits, gates, groups, pouch, settings, shops, spheres, tools};
use navmesh::nav;
pub use values::dungeon;

/// `game` is the dump, for the probes that read its packages.
pub fn run(romfs: &Romfs, game: &Path, probe: Probe) -> Result<()> {
    match probe {
        Probe::Actors(filter) => print_actors(romfs, &filter),
        Probe::Tools(filter) => tools(romfs, &filter),
        Probe::Data {
            key,
            holders,
            exps,
            member,
        } => gamedata::data(romfs, &key, holders, exps, member),
        Probe::Key { hash } => gamedata::key(romfs, hash),
        Probe::Resets { bit } => gamedata::resets(romfs, bit),
        Probe::Tables { table } => gamedata::tables(romfs, table.as_deref()),
        Probe::Arsenal { grep } => arsenal::arsenal(romfs, grep.as_deref()),
        Probe::Hurts {
            actors,
            map,
            by_link,
        } => hurts::print(romfs, &actors, map, by_link),
        Probe::Pack {
            actor,
            file,
            mod_dir,
            out,
        } => pack(
            romfs,
            &actor,
            file.as_deref(),
            mod_dir.as_deref(),
            out.as_deref(),
        ),
        Probe::Hash { text } => {
            gamedata::hash(&text);
            Ok(())
        }
        Probe::Loudness { prefix } => loudness::loudness(romfs, &prefix),
        Probe::Music => music::music(romfs),
        Probe::N64 {
            rom,
            sample,
            render,
            out,
        } => n64::n64(&rom, sample.as_deref(), render, &out),
        Probe::Text {
            pattern,
            mod_dir,
            tags,
        } => text::text(romfs, &pattern, mod_dir.as_deref(), tags),
        Probe::TrapNames { language, rolls } => text::trap_names(romfs, &language, rolls),
        Probe::Settings => {
            settings();
            Ok(())
        }
        Probe::Needs { dir } => needs::needs(dir.as_deref()),
        Probe::Files {
            pattern,
            out,
            length,
        } => files(romfs, &pattern, out.as_deref(), length),
        Probe::Mesh { boxes: true, .. } => collision::boxes(romfs),
        Probe::Mesh { name, .. } => collision::mesh(romfs, &name.context("a mesh's name")?),
        Probe::Map(p) => map::run(romfs, p),
        Probe::Guard(p) => guard::run(p),
        Probe::WarpSpots(p) => warp_spots::run(romfs, p),
        Probe::Where(p) => stands::run(romfs, p),
        Probe::Rooms { map } => rooms::rooms(romfs, &map),
        Probe::Zones { map, rings } => zones::zones_of(romfs, &map, &rings),
        Probe::Objects { map } => objects::objects_of(romfs, &map),
        Probe::Hooks {
            map,
            checks: true,
            data,
        } => fetches::fetches(romfs, &map, data.as_deref()),
        Probe::Hooks { map, .. } => hooks::hooks_of(romfs, &map),
        Probe::Parts { map, rings } => parts::parts(romfs, &map, &rings),
        Probe::Landmarks { map } => landmarks::landmarks_of(romfs, map.as_ref()),
        Probe::Names { area } => names::draft(romfs, &area),
        Probe::DoorHints => doors::run(romfs),
        Probe::Silver => silver::names(romfs),
        Probe::Barren { seeds, dealt } => barren::barren(romfs, seeds, dealt.settings()),
        Probe::SpawnPool { new_game } => spawn_pool::run(romfs, &new_game.resolve()?),
        Probe::Climbs { map } => climbs::climbs(romfs, &map),
        Probe::Depths { map } => depths::depths(romfs, &map),
        Probe::Ground {
            map,
            patches: Some(step),
            jumps,
            least,
            ..
        } => patches::patches(romfs, &map, step, jumps, least),
        Probe::Ground {
            map,
            links: true,
            jumps,
            data,
            ..
        } => zone_links::zone_links(romfs, &map, jumps, data.as_deref()),
        Probe::Ground { map, at, .. } => ground::ground(romfs, &map, &at),
        Probe::Water {
            map,
            from: Some(from),
            to: Some(to),
            ..
        } => water::route(romfs, &map, from, to),
        Probe::Water {
            map,
            svg,
            at,
            within,
            ..
        } => {
            let picture = svg.map(|svg| water::Draw { svg, at, within });
            water::water(romfs, &map, picture)
        }
        Probe::Shapes {
            map, cross: true, ..
        } => shapes::crossings(romfs, &map),
        Probe::Shapes { map, gyaml, .. } => shapes::shapes(romfs, &map, gyaml.as_deref()),
        Probe::Collision {
            types: Some(mesh), ..
        } => collision::types(romfs, &mesh),
        Probe::Collision {
            tagged: Some(tag), ..
        } => collision::tagged(romfs, &tag),
        Probe::Collision {
            map,
            under,
            at,
            near,
            ..
        } => {
            let map = map.context("a map's name")?;
            collision::collision(romfs, &map, under, at, near)
        }
        Probe::Nav {
            map,
            at: Some(at),
            to: Some(to),
            ..
        } => navmesh::route(romfs, &map, at, &to),
        Probe::Nav {
            map,
            types,
            at,
            within,
            to: _,
        } => nav(romfs, &map, types, at, within),
        Probe::Version => exefs::version(romfs, game),
        Probe::Main { build, out } => exefs::print_main(game, build, &out),
        Probe::PlainMain { release, out } => exefs::plain_main(game, release, &out),
        Probe::Port { to, report, out } => exefs::port(game, to, report.as_deref(), &out),
        Probe::Addr { from, addrs } => exefs::map_addrs(game, from, &addrs),
        Probe::Plan { mix, seed, only } => plan::plan(romfs, mix.as_deref(), seed, only.as_deref()),
        Probe::Unpack { pattern, out } => unpack(romfs, &pattern, &out),
        Probe::Grep { needle, path } => grep(romfs, &needle, &path),
        Probe::Strings { path } => names(romfs, &path),
        Probe::Poses { path, frames, anim } => {
            poses::poses(romfs, &path, frames.as_deref(), anim.as_deref())
        }
        Probe::Bones { path } => poses::bones(romfs, &path),
        Probe::Bounds { path, pose } => poses::bounds(romfs, &path, pose.as_deref()),
        Probe::Heights => heights::heights(romfs),
        Probe::Shelves { try_items, shop } => heights::shelves(romfs, &try_items, shop.as_deref()),
        Probe::Looks => looks::print(romfs),
        Probe::Icons { pattern, out } => icons(romfs, &pattern, &out),
        Probe::Ghosts { out, only } => {
            let named = |s: &&Soul| s.item.word().contains(only.as_deref().unwrap_or_default());
            SOULS.iter().filter(named).try_for_each(|soul| {
                write_png(&out, &zootr_content::ghosts::drawn(romfs, soul, 360)?)
            })
        }
        Probe::DogIcon { out } => write_png(&out, &zootr_content::hunt::dog::icon(romfs)?),
        Probe::Uvs { pattern, out } => uvs::uvs(romfs, &pattern, &out),
        Probe::Marks { out } => zootr_content::marks::preview(romfs, &out),
        Probe::ChuBagIcons { out } => zootr_content::bombchu_bags::preview(romfs, &out),
        Probe::Chests { out } => zootr_edits::chest_looks::preview(romfs, &out),
        Probe::Materials { model } => colors::materials(romfs, &model),
        Probe::Textures { file, out } => colors::textures(romfs, &file, out.as_deref()),
        Probe::Model { model, raw } => colors::model(romfs, &model, raw.as_deref()),
        Probe::Band {
            texture,
            bands,
            png,
        } => colors::band(romfs, &texture, &bands, png.as_deref()),
        Probe::Layout { name, uses, record } => {
            colors::layout(romfs, &name, uses, record.as_deref())
        }
        Probe::Panes { name } => panes::panes(romfs, &name),
        Probe::Sarc { path, out } => panes::sarc(romfs, &path, out.as_deref()),
        Probe::Atlas { name, out, hues } => colors::atlas(romfs, &name, out.as_deref(), hues),
        Probe::Vfx { bundle, sum, raw } => colors::vfx(romfs, &bundle, &sum, raw.as_deref()),
        Probe::Pouch { slot, all } => pouch(romfs, &slot, all),
        Probe::Places { filter } => warp_spots::places(romfs, &filter.unwrap_or_default()),
        Probe::DoorEvents { filter, all } => door_events::doors(romfs, filter.as_deref(), all),
        Probe::Rails { map, hash } => rails::rails(romfs, &map, hash),
        Probe::Beans => beans::beans(romfs),
        Probe::Pushables { dungeon } => pushables::pushables(romfs, dungeon),
        Probe::Exits { node } => exits(romfs, &node),
        Probe::Calls {
            user,
            grep,
            tree,
            children,
            triggers,
            params,
        } => xlink::calls(romfs, user, grep, tree, children, triggers, params),
        Probe::Gates {
            trace,
            node,
            inputs,
            creators,
            checks,
        } => gates(romfs, trace, node, &inputs, creators, checks),
        Probe::Checks {
            area,
            settings,
            never,
        } => checks(romfs, area.as_deref(), &settings, never),
        Probe::Entrances {
            rolls,
            settings,
            why,
            ids,
            placed,
        } => entrances(romfs, rolls, &settings, why, ids, placed),
        Probe::Spheres { seeds, dealt } => spheres(romfs, seeds, dealt.settings()),
        Probe::Seeds { seeds, dealt } => logic::seeds(romfs, seeds, dealt.settings()),
        Probe::Pacing { seeds, dealt } => pacing::pacing(romfs, seeds, dealt.settings()),
        Probe::Plando { dealt } => logic::plando(romfs, dealt.settings()),
        Probe::Byml { pattern, file } => byml(romfs, &pattern, file),
        Probe::Ainb { path, out } => ainb(romfs, &path, out.as_deref()),
        Probe::Ainbs => ainbs(romfs),
        Probe::Rsdb { table, pattern } => rsdb(romfs, &table, &pattern),
        Probe::Tags { actors } => tags(romfs, &actors),
        Probe::Groups { file, logic } => groups(romfs, &file, &logic),
        Probe::Restbl { paths } => restbl(romfs, &paths),
        Probe::Shops { seed } => shops(romfs, seed),
        Probe::Pool { seed, untracked } => plan::spots(romfs, seed, untracked),
        Probe::Ledger { unknown } => {
            zootr_seed::ledger::print(&zootr_live::sweep::ledger::build(romfs)?, unknown)
        }
    }
}

/// The romfs file `rel`, decompressed: a mod folder's when `mod_dir` is
/// given, else the dump's.
fn read_from(romfs: &Romfs, mod_dir: Option<&Path>, rel: &str) -> Result<Vec<u8>> {
    let Some(dir) = mod_dir else {
        return romfs.read(rel);
    };
    let path = dir.join("romfs").join(rel);
    let raw = std::fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
    romfs.dicts().decompress(rel, &raw)
}

/// `value`, or `-` where there's none.
pub(crate) fn or_dash<T: std::fmt::Display>(value: Option<T>) -> String {
    value.map_or_else(|| "-".into(), |v| v.to_string())
}

/// Writes `texture` into the folder `out` as `NAME.png`, making the folder.
fn write_png(out: &Path, texture: &Texture) -> Result<()> {
    std::fs::create_dir_all(out)?;
    let png = zootr_game::pictures::png(texture)?;
    std::fs::write(out.join(format!("{}.png", texture.name)), png)?;
    Ok(())
}

/// `map`'s banc files, refused for a map the game doesn't have.
fn map_files(romfs: &Romfs, map: &MapName) -> Result<Vec<String>> {
    let files = zootr_game::placed::files_of(romfs, map)?;
    ensure!(!files.is_empty(), "no map {map}");
    Ok(files)
}

/// Counts one more `key` in `by`, making its value with `make` the first
/// time it's seen.
fn tally<'a, T>(
    by: &mut BTreeMap<&'a str, (usize, T)>,
    key: &'a str,
    make: impl FnOnce() -> Result<T>,
) -> Result<()> {
    match by.entry(key) {
        std::collections::btree_map::Entry::Occupied(e) => e.into_mut().0 += 1,
        std::collections::btree_map::Entry::Vacant(e) => {
            e.insert((1, make()?));
        }
    }
    Ok(())
}
