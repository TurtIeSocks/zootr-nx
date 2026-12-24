//! `zootr probe`: quick questions about the game's data, one line per hit
//! so the output greps well.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result, ensure};
use ounce_formats::{Texture, murmur3};
use ounce_romfs::Romfs;

use zootr_game::items::show;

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
mod filter;
mod formats;
mod gamedata;
mod guard;
mod heights;
mod hooks;
mod hurts;
mod landmarks;
mod logic;
mod loudness;
mod map;
mod n64;
mod names;
mod navmesh;
mod needs;
mod objects;
mod panes;
mod parts;
mod plan;
mod poses;
mod pushables;
mod rails;
mod rooms;
mod shapes;
mod silver;
mod spawn_pool;
mod stands;
mod strikes;
mod text;
mod unmapped;
mod uvs;
mod warp_spots;
mod water;
mod zones;

use actors::print_actors;
pub use args::Probe;
pub use filter::Filter;
use formats::{
    ainb, ainbs, byml, files, grep, icons, names, pack, pool, print_types, restbl, rsdb, tags,
    unpack, unpacked,
};
use logic::{checks, entrances, exits, gates, groups, pouch, settings, shops, spheres, tools};
use navmesh::nav;

/// `game` is the dump, for the probes that read past the extracted romfs.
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
            text.iter().for_each(|t| {
                let (data, ours) = (murmur3(t), zootr_game::known::hash(t));
                println!("{data:08x} n!({ours:#018x}) {t}");
            });
            Ok(())
        }
        Probe::Loudness { prefix } => loudness::loudness(game, &prefix),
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
        } => files(romfs, game, &pattern, out.as_deref(), length),
        Probe::Mesh { boxes: true, .. } => collision::boxes(romfs, game),
        Probe::Mesh { name, .. } => {
            let name = name.context("a mesh's name")?;
            let mesh = zootr_derive::nav::mesh::mesh(romfs, game, &name)?
                .with_context(|| format!("the dump has no mesh {name}"))?;
            let xyz = |p: [f32; 3]| format!("{:.3},{:.3},{:.3}", p[0], p[1], p[2]);
            let (lo, hi) = mesh.bounds().context("the mesh has no vertices")?;
            println!(
                "{} vertices, {} triangles, from {} to {}",
                mesh.vertices.len(),
                mesh.triangles.len(),
                xyz(lo),
                xyz(hi)
            );
            Ok(())
        }
        Probe::Map(p) => map::run(romfs, game, p),
        Probe::Guard(p) => guard::run(p),
        Probe::WarpSpots(p) => warp_spots::run(romfs, game, p),
        Probe::Where(p) => stands::run(romfs, game, p),
        Probe::Rooms { map } => rooms::rooms(romfs, game, &map),
        Probe::Zones { map } => zones::zones_of(romfs, game, &map),
        Probe::Objects { map } => objects::objects_of(romfs, game, &map),
        Probe::Hooks { map } => hooks::hooks_of(romfs, game, &map),
        Probe::Parts { map } => parts::parts(romfs, game, &map),
        Probe::Landmarks { map } => landmarks::landmarks_of(romfs, game, map.as_deref()),
        Probe::Names { area } => names::draft(romfs, &area),
        Probe::DoorHints => doors::run(romfs),
        Probe::Silver => silver::names(romfs),
        Probe::Barren {
            seeds,
            favorite,
            settings,
        } => barren::barren(romfs, seeds, favorite.unwrap_or_default(), &settings),
        Probe::SpawnPool { new_game } => spawn_pool::run(romfs, &new_game.resolve()?),
        Probe::Climbs { map } => climbs::climbs(romfs, game, &map),
        Probe::Depths { map } => depths::depths(romfs, game, &map),
        Probe::Water {
            map,
            from: Some(from),
            to: Some(to),
            ..
        } => water::route(romfs, game, &map, from, to),
        Probe::Water {
            map,
            svg,
            at,
            within,
            ..
        } => water::water(romfs, game, &map, svg.map(|f| (f, at, within))),
        Probe::Shapes {
            map, cross: true, ..
        } => shapes::crossings(romfs, game, &map),
        Probe::Shapes { map, gyaml, .. } => shapes::shapes(romfs, game, &map, gyaml.as_deref()),
        Probe::Collision {
            types: Some(mesh), ..
        } => {
            let bytes =
                zootr_derive::nav::dump_file(romfs, game, &format!("Phive/Shape/Dcc/{mesh}."))?;
            let bytes = bytes.with_context(|| format!("no mesh {mesh}"))?;
            print_types(&bytes)?;
            let m = ounce_formats::ShapeMesh::parse(&bytes)?;
            println!("sections {:?}", m.section_sizes);
            for (key, tag) in &m.tag_runs {
                println!("tag run {key:#x} ({key}) -> {tag}");
            }
            let filter = zootr_derive::nav::filter::Filter::get(romfs)?;
            for (i, mat) in m.materials.iter().enumerate() {
                let name =
                    |names: &[String], n: u32| names.get(n as usize).cloned().unwrap_or_default();
                println!(
                    "material {i}: {} / {}, tags {:?}",
                    name(&filter.materials, mat.material),
                    name(&filter.sub_materials, mat.sub),
                    filter.tag_names(mat.tags)
                );
            }
            Ok(())
        }
        Probe::Collision {
            tagged: Some(tag), ..
        } => collision::tagged(romfs, game, &tag),
        Probe::Collision {
            map,
            under,
            at,
            near,
            ..
        } => {
            let map = map.context("a map's name")?;
            collision::collision(romfs, game, &map, under, at, near)
        }
        Probe::Nav {
            map,
            at: Some(at),
            to: Some(to),
            ..
        } => navmesh::route(romfs, game, &map, at, &to),
        Probe::Nav {
            map,
            types,
            at,
            within,
            to: _,
        } => nav(romfs, game, &map, types, at, within),
        Probe::Version => exefs::version(romfs, game),
        Probe::Main { build, out } => exefs::print_main(game, build, &out),
        Probe::PlainMain { release, out } => exefs::plain_main(game, release, &out),
        Probe::Port { to, report, out } => exefs::port(game, to, report.as_deref(), &out),
        Probe::Addr { from, addrs } => exefs::map_addrs(game, from, &addrs),
        Probe::Plan { mix, seed, only } => plan::plan(romfs, mix.as_deref(), seed, only.as_deref()),
        Probe::Unpack { pattern, out } => unpack(romfs, game, &pattern, &out),
        Probe::Grep { needle, path } => grep(romfs, game, &needle, &path),
        Probe::Strings { path } => names(romfs, game, &path),
        Probe::Poses { path, frames, anim } => {
            poses::poses(romfs, game, &path, frames.as_deref(), anim.as_deref())
        }
        Probe::Bones { path } => poses::bones(romfs, game, &path),
        Probe::Bounds { path, pose } => poses::bounds(romfs, game, &path, pose.as_deref()),
        Probe::Heights => heights::heights(romfs, game),
        Probe::Shelves { try_items, shop } => {
            heights::shelves(romfs, game, &try_items, shop.as_deref())
        }
        Probe::Icons { pattern, out } => icons(romfs, game, &pattern, &out),
        Probe::Uvs { pattern, out } => uvs::uvs(romfs, game, &pattern, &out),
        Probe::Marks { out } => zootr_content::marks::preview(romfs, &out),
        Probe::ChuBagIcons { out } => zootr_content::bombchu_bags::preview(romfs, &out),
        Probe::Chests { out } => zootr_edits::chest_looks::preview(romfs, &out),
        Probe::Materials { model } => colors::materials(romfs, game, &model),
        Probe::Textures { file, out } => colors::textures(romfs, game, &file, out.as_deref()),
        Probe::Model { model, raw } => colors::model(romfs, game, &model, raw.as_deref()),
        Probe::Band {
            texture,
            bands,
            png,
        } => colors::band(romfs, game, &texture, &bands, png.as_deref()),
        Probe::Layout { name, uses, record } => {
            colors::layout(romfs, &name, uses, record.as_deref())
        }
        Probe::Panes { name } => panes::panes(romfs, &name),
        Probe::Sarc { path, out } => panes::sarc(romfs, &path, out.as_deref()),
        Probe::Atlas { name, out, hues } => colors::atlas(romfs, &name, out.as_deref(), hues),
        Probe::Vfx { bundle, sum, raw } => colors::vfx(romfs, game, &bundle, &sum, raw.as_deref()),
        Probe::Pouch { slot, all } => pouch(romfs, &slot, all),
        Probe::Places { filter } => {
            let filter = filter.unwrap_or_default().to_lowercase();
            for place in zootr_live::dev::places(romfs)? {
                let place = place.to_string();
                if place.to_lowercase().contains(&filter) {
                    println!("{place}");
                }
            }
            Ok(())
        }
        Probe::DoorEvents { filter, all } => door_events::doors(romfs, filter.as_deref(), all),
        Probe::Rails { map, hash } => rails::rails(romfs, &map, hash),
        Probe::Beans => beans::beans(romfs, game),
        Probe::Pushables { dungeon } => pushables::pushables(romfs, dungeon),
        Probe::Exits { node } => exits(romfs, &node),
        Probe::Calls {
            user,
            grep,
            tree,
            children,
            triggers,
            params,
        } => {
            let file = romfs.read(zootr_game::known::SOUNDS)?;
            let grep = grep.unwrap_or_default().to_lowercase();
            if params {
                let every = user == "*";
                let users = match every {
                    true => zootr_cosmetics::audio::banked_users(
                        &romfs.read(zootr_game::known::BANKS)?,
                    )?,
                    false => vec![user],
                };
                for user in users {
                    let table = match ounce_formats::xlink_call_table(&file, &user) {
                        Err(_) if every => continue,
                        table => table?,
                    };
                    let names = ounce_formats::xlink_calls(&file, &user)?;
                    for (name, call) in names.iter().zip(&table) {
                        let (kind, names) = match call.container {
                            true => ("container", String::new()),
                            false => {
                                let names = ounce_formats::xlink_asset_names(&file, call.param)?;
                                let names = names.iter().map(|(bit, n)| format!("{bit}:{n}"));
                                ("asset", names.collect::<Vec<_>>().join(" "))
                            }
                        };
                        let seen = match every {
                            true => format!("{name} {names}"),
                            false => name.to_string(),
                        };
                        if seen.to_lowercase().contains(&grep) {
                            let at = if every {
                                format!("{user}\t")
                            } else {
                                String::new()
                            };
                            println!("{at}{name}\t{kind}\t{:#x}\t{names}", call.param);
                        }
                    }
                }
                return Ok(());
            }
            let names = match (tree, children) {
                (Some(key), _) => ounce_formats::xlink_tree(&file, &user, &key)?,
                (_, Some(key)) => ounce_formats::xlink_children(&file, &user, &key)?,
                _ if triggers => ounce_formats::xlink_triggers(&file, &user)?,
                _ => ounce_formats::xlink_calls(&file, &user)?,
            };
            for name in names {
                if name.to_lowercase().contains(&grep) {
                    println!("{name}");
                }
            }
            Ok(())
        }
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
        Probe::Spheres {
            seeds,
            favorite,
            settings,
        } => spheres(romfs, seeds, favorite.unwrap_or_default(), &settings),
        Probe::Seeds {
            seeds,
            favorite,
            settings,
        } => logic::seeds(romfs, seeds, favorite.unwrap_or_default(), &settings),
        Probe::Plando { favorite, settings } => {
            logic::plando(romfs, favorite.unwrap_or_default(), &settings)
        }
        Probe::Byml { pattern, file } => byml(romfs, game, &pattern, file),
        Probe::Ainb { path, out } => ainb(romfs, &path, out.as_deref()),
        Probe::Ainbs => ainbs(romfs),
        Probe::Rsdb { table, pattern } => rsdb(romfs, game, &table, &pattern),
        Probe::Tags { actors } => tags(romfs, game, &actors),
        Probe::Groups { file, logic } => groups(romfs, &file, &logic),
        Probe::Restbl { paths } => restbl(romfs, &paths),
        Probe::Shops { seed } => shops(romfs, seed),
        Probe::Pool { seed, untracked } => pool(romfs, seed, untracked),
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
fn map_files(romfs: &Romfs, map: &str) -> Result<Vec<String>> {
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
