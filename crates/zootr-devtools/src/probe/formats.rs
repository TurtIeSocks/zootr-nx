//! Raw-format subcommands: BYML, AINB, restbl, tagfile type and string
//! dumps, and the file greps over the unpacked game.

use std::path::Path;

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlDoc, Tagfile, paths};
use ounce_romfs::{ActorPack, PACKS, Romfs, pack_file};
use roead::sarc::Sarc;

use zootr_game::items::{scalar, show};

/// Every type a tagfile declares, with its fields.
pub(super) fn print_types(bytes: &[u8]) -> Result<()> {
    let file = Tagfile::parse(bytes)?;
    for (i, t) in file.types.iter().enumerate().skip(1) {
        println!("{i} {} parent {} size {}", t.name, t.parent, file.size(i));
        for f in &t.fields {
            println!("    {} @{} {}", f.name, f.offset, file.types[f.ty].name);
        }
    }
    Ok(())
}

pub(super) fn byml(romfs: &Romfs, game: &Path, pattern: &str, file: bool) -> Result<()> {
    let show = |path: &str, doc: &BymlDoc| {
        println!("{path}");
        print!("{}", tree(&doc.root, 1));
    };
    if file {
        let data = std::fs::read(pattern).with_context(|| format!("reading {pattern}"))?;
        let doc = BymlDoc::parse(&romfs.dicts().decompress(pattern, &data)?)
            .with_context(|| format!("{pattern} isn't BYML"))?;
        show(pattern, &doc);
        return Ok(());
    }
    // Most files a pattern matches aren't BYML: those are skipped.
    unpacked(romfs, game, pattern, |path, data, _| {
        if let Ok(doc) = BymlDoc::parse(data) {
            show(path, &doc);
        }
        Ok(())
    })
}

/// A value as indented lines: a map's keys in order, an array's items by
/// index, a scalar on its key's line.
fn tree(v: &Byml, depth: usize) -> String {
    let line = |key: &str, v: &Byml| match v {
        Byml::Map(_) | Byml::Array(_) => {
            format!("{:w$}{key}:\n{}", "", tree(v, depth + 1), w = depth * 2)
        }
        Byml::BinaryData(b) | Byml::FileData(b) => {
            format!("{:w$}{key}: <{} bytes>\n", "", b.len(), w = depth * 2)
        }
        v => format!("{:w$}{key}: {}\n", "", scalar(v), w = depth * 2),
    };
    match v {
        Byml::Map(m) => {
            let mut pairs: Vec<_> = m.iter().collect();
            pairs.sort_by_key(|(k, _)| k.as_str());
            pairs.iter().map(|(k, v)| line(k, v)).collect()
        }
        Byml::Array(a) => a
            .iter()
            .enumerate()
            .map(|(i, v)| line(&i.to_string(), v))
            .collect(),
        Byml::BinaryData(b) | Byml::FileData(b) => {
            format!("{:w$}<{} bytes>\n", "", b.len(), w = depth * 2)
        }
        v => format!("{:w$}{}\n", "", scalar(v), w = depth * 2),
    }
}

/// Print a graph, one node per line.
pub(super) fn ainb(romfs: &Romfs, path: &str, out: Option<&Path>) -> Result<()> {
    let bytes = graph_bytes(romfs, path)?;
    if let Some(out) = out {
        return std::fs::write(out, &bytes).with_context(|| format!("writing {}", out.display()));
    }
    let file = ounce_formats::ainb::File::parse(&bytes)?;
    let graph = file.graph()?;
    for (i, node) in graph.nodes.iter().enumerate() {
        let extras = file.child_extras(i)?;
        let children: Vec<_> = (file.children(i)?.into_iter().zip(extras))
            .map(|((plug, to), extra)| match extra.is_empty() {
                true => format!("{plug}:#{to}"),
                false => format!("{plug}{extra:x?}:#{to}"),
            })
            .chain((file.links(i)?.into_iter().zip(file.link_extras(i)?)).map(
                |((kind, to), extra)| match extra.is_empty() {
                    true => format!("~k{kind}:#{to}"),
                    false => format!("~k{kind}{extra:x?}:#{to}"),
                },
            ))
            .collect();
        let children = match children.is_empty() {
            true => String::new(),
            false => format!(" => {}", children.join(" ")),
        };
        println!("{}{children}", zootr_game::graphs::node_line(i, node));
    }
    Ok(())
}

/// Every graph the AINB reader can't parse, loose and in packs, counted
/// by its first error line with one example each, and how many links it
/// reads without knowing their output (`?N`).
pub(super) fn ainbs(romfs: &Romfs) -> Result<()> {
    use ounce_romfs::files_with_suffix;
    let mut files = files_with_suffix(romfs.root(), ".ainb")?;
    files.extend(files_with_suffix(romfs.root(), ".pack.zs")?);
    let unknown = std::sync::atomic::AtomicUsize::new(0);
    let failed = graph_failures(romfs, &files, &unknown);
    let mut by: std::collections::BTreeMap<String, (usize, String)> = Default::default();
    for (why, name) in &failed {
        let key = why.split(" from ").next().unwrap_or(why);
        let key = key
            .split_whitespace()
            .filter(|w| !w.contains('.'))
            .collect::<Vec<_>>()
            .join(" ");
        let e = by.entry(key).or_insert((0, format!("{name}: {why}")));
        e.0 += 1;
    }
    let mut rows: Vec<_> = by.into_iter().collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.1.0));
    println!("{} graphs fail", failed.len());
    println!(
        "{} links reach an output the reader can't name (?N)",
        unknown.into_inner()
    );
    for (key, (count, example)) in rows {
        println!("{count:>6} {key}\n         e.g. {example}");
    }
    Ok(())
}

/// Each graph in `files` that fails, with why, adding to `unknown` the
/// links read without knowing their output.
fn graph_failures(
    romfs: &Romfs,
    files: &[std::path::PathBuf],
    unknown: &std::sync::atomic::AtomicUsize,
) -> Vec<(String, String)> {
    ounce_formats::par_map(files, |path| {
        let Ok(rel) = romfs.rel(path) else {
            return Vec::new();
        };
        let graphs = match graphs_of(romfs, &rel) {
            Ok(graphs) => graphs,
            Err(e) => return vec![(format!("{e:#}"), rel)],
        };
        (graphs.into_iter())
            .filter_map(|(name, g)| match ounce_formats::ainb::Graph::parse(&g) {
                Ok(g) => {
                    let links = g
                        .nodes
                        .iter()
                        .flat_map(|n| &n.inputs)
                        .flat_map(|i| &i.sources);
                    let n = links.filter(|l| l.output.starts_with('?')).count();
                    unknown.fetch_add(n, std::sync::atomic::Ordering::Relaxed);
                    None
                }
                Err(e) => Some((format!("{e:#}"), name)),
            })
            .collect()
    })
    .into_iter()
    .flatten()
    .collect()
}

/// The graphs `rel` holds, by name: itself, or each in its pack.
fn graphs_of(romfs: &Romfs, rel: &str) -> Result<Vec<(String, Vec<u8>)>> {
    let data = romfs.read(rel)?;
    if rel.ends_with(".ainb") {
        return Ok(vec![(rel.to_owned(), data)]);
    }
    Ok((Sarc::new(&data)?.files())
        .filter_map(|f| Some((f.name?, f.data)))
        .filter(|(name, _)| name.ends_with(".ainb"))
        .map(|(name, g)| (format!("{rel}/{name}"), g.to_vec()))
        .collect())
}

/// A graph's bytes: a romfs file, or a file inside an actor pack when the
/// path runs through `Pack/Actor/NAME.pack.zs/`.
fn graph_bytes(romfs: &Romfs, path: &str) -> Result<Vec<u8>> {
    // A graph on disk, like one a seed or a tool wrote.
    if Path::new(path).is_file() {
        return std::fs::read(path).with_context(|| format!("reading {path}"));
    }
    let Some((actor, inner)) = in_pack(path) else {
        let Some((pack, inner)) = path.split_once(".pack.zs/") else {
            return romfs.read(path);
        };
        // A shared pack, like `Pack/AI.Global.Product.111.pack.zs`.
        let data = romfs.read(&format!("{pack}.pack.zs"))?;
        let sarc = Sarc::new(&data)?;
        let file = sarc.get_data(inner);
        return Ok(file
            .with_context(|| format!("{pack} has no {inner}"))?
            .to_vec());
    };
    let pack = ActorPack::load(romfs, actor)?;
    let data = pack.raw(inner).with_context(|| {
        format!("{actor}'s pack has no {inner}. `zootr probe pack {actor}` lists its files")
    })?;
    Ok(data.to_vec())
}

/// Each spot of the widest sweep mix: hash, area, trigger or skip reason,
/// name.
pub(super) fn pool(romfs: &Romfs, seed: u64, untracked: bool) -> Result<()> {
    use zootr_live::sweep::night::{self, mix, pinned};
    let (_, settings) = mix(pinned("everything")?);
    let pool = super::plan::round(romfs, seed, &settings)?;
    if untracked {
        let spots: Vec<_> = pool.iter().map(|p| p.spot.clone()).collect();
        let gd = zootr_game::gamedata::GameData::load(romfs)?;
        let tracker = zootr_seed::tracker::Tracker::new(&gd, &spots)?;
        let left = spots.iter().filter(|s| tracker.flag(s.hash).is_none());
        for s in left {
            println!("{:<20} {:<24} {}", s.hash, s.area, s.holder);
        }
        return Ok(());
    }
    for p in pool {
        let how = night::how(&p.trigger);
        println!(
            "{:<20} {:<24} {how:<10} {}",
            p.spot.hash,
            p.spot.area,
            night::name(&p)
        );
    }
    Ok(())
}

pub(super) fn restbl(romfs: &Romfs, paths: &[String]) -> Result<()> {
    let table = ounce_formats::Restbl::parse(&romfs.read(&romfs.restbl_rel()?)?)?;
    for p in paths {
        let size = table.get(p).map_or("-".into(), |s| s.to_string());
        println!("{size} {p}");
    }
    Ok(())
}

/// The names in a file's bytes, sorted: AINB keeps node, parameter and
/// blackboard names in one string pool, an ASB its commands and clips.
pub(super) fn strings(data: &[u8]) -> Vec<String> {
    let mut out: Vec<String> = data
        .split(|b| !b.is_ascii_graphic())
        .filter(|s| s.len() >= 4 && s[0].is_ascii_alphabetic())
        .filter(|s| {
            s.iter()
                .all(|b| b.is_ascii_alphanumeric() || b"._:".contains(b))
        })
        .map(|s| String::from_utf8_lossy(s).into_owned())
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Hands `f` each file whose path contains `pattern`, decompressed, or each
/// member in its place when it's a SARC archive, marked as one. A pattern
/// no path has is refused.
pub(super) fn unpacked(
    romfs: &Romfs,
    game: &Path,
    pattern: &str,
    f: impl FnMut(&str, &[u8], bool) -> Result<()>,
) -> Result<()> {
    let hit = std::cell::Cell::new(false);
    let keep = |p: &str| {
        let keep = p.contains(pattern);
        hit.set(hit.get() || keep);
        keep
    };
    zootr_game::game::unpacked_where(romfs, game, keep, f)?;
    ensure!(hit.get(), "no file in the dump has {pattern} in its path");
    Ok(())
}

pub(super) fn grep(romfs: &Romfs, game: &Path, needle: &str, path: &str) -> Result<()> {
    let needle = needle.as_bytes();
    let mut found = 0;
    unpacked(romfs, game, path, |path, data, _| {
        let n = data.windows(needle.len()).filter(|w| *w == needle).count();
        if n > 0 {
            println!("{n:>5} {path}");
            found += 1;
        }
        Ok(())
    })?;
    eprintln!("{found} files");
    Ok(())
}

pub(super) fn files(
    romfs: &Romfs,
    game: &Path,
    pattern: &str,
    out: Option<&Path>,
    length: bool,
) -> Result<()> {
    let found = zootr_game::game::search(game, pattern)?;
    for (path, data) in &found {
        match ounce_formats::bwav::header(data) {
            Ok(head) if length => {
                let looping = if head.loop_start.is_some() {
                    " loop"
                } else {
                    ""
                };
                println!("{:>10} {path} {:.2}{looping}", data.len(), head.seconds());
            }
            _ => println!("{:>10} {path}", data.len()),
        }
        if let Some(out) = out {
            write_under(out, path, &romfs.dicts().decompress(path, data)?)?;
        }
    }
    eprintln!("{} files", found.len());
    Ok(())
}

/// Writes every file whose path contains `pattern` under `out`,
/// decompressed and with each SARC archive opened into a folder of its
/// members, so plain tools (`rg`, `ls`) can search the result.
pub(super) fn unpack(romfs: &Romfs, game: &Path, pattern: &str, out: &Path) -> Result<()> {
    let mut written = 0;
    unpacked(romfs, game, pattern, |path, data, _| {
        written += 1;
        write_under(out, path, data)
    })?;
    eprintln!("{written} files");
    Ok(())
}

/// Writes `data` at its romfs `path` under `out`, `.zs` dropped from each
/// part of it (an archive's own name becomes its members' folder).
fn write_under(out: &Path, path: &str, data: &[u8]) -> Result<()> {
    let dest = out.join(path.replace(".zs/", "/").trim_end_matches(".zs"));
    std::fs::create_dir_all(dest.parent().context("no parent")?)?;
    std::fs::write(&dest, data)?;
    Ok(())
}

/// The actor and the file inside its pack, for a path into an actor pack.
fn in_pack(path: &str) -> Option<(&str, &str)> {
    let (dir, suffix) = PACKS;
    let (pack, inner) = path.split_once(&format!("{suffix}/"))?;
    Some((pack.strip_prefix(dir)?.strip_prefix('/')?, inner))
}

pub(super) fn pack(
    romfs: &Romfs,
    actor: &str,
    file: Option<&str>,
    mod_dir: Option<&Path>,
    out: Option<&Path>,
) -> Result<()> {
    let pack = match mod_dir {
        None => ActorPack::load(romfs, actor)?,
        Some(dir) => {
            let rel = pack_file(actor);
            let at = dir.join("romfs").join(&rel);
            let raw = std::fs::read(&at).with_context(|| format!("reading {}", at.display()))?;
            ActorPack::from_bytes(actor, romfs.dicts().decompress(&rel, &raw)?)?
        }
    };
    for name in pack.files() {
        match file {
            None => println!("{name}"),
            Some(want) if name.contains(want) && out.is_some() => {
                let dir = out.unwrap_or(Path::new("."));
                let at = dir.join(paths::file_name(&name));
                std::fs::create_dir_all(dir)?;
                std::fs::write(&at, pack.raw(&name).unwrap_or_default())?;
                println!("{}", at.display());
            }
            Some(want) if name.contains(want) && name.ends_with(".ainb") => {
                println!("{name}");
                for s in strings(pack.raw(&name).unwrap_or_default()) {
                    println!("  {s}");
                }
            }
            Some(want) if name.contains(want) => {
                println!("{name}");
                let map = pack.resolve(&name)?.unwrap_or_default();
                let mut keys: Vec<_> = map.iter().collect();
                keys.sort_by_key(|(k, _)| k.as_str());
                for (k, v) in keys {
                    println!("  {k}: {}", show(v));
                }
            }
            Some(_) => {}
        }
    }
    Ok(())
}

pub(super) fn names(romfs: &Romfs, game: &Path, path: &str) -> Result<()> {
    unpacked(romfs, game, path, |path, data, _| {
        println!("{path}");
        for name in strings(data) {
            println!("  {name}");
        }
        Ok(())
    })
}

pub(super) fn rsdb(romfs: &Romfs, game: &Path, table: &str, pattern: &str) -> Result<()> {
    let mut found = false;
    unpacked(romfs, game, &format!("RSDB/{table}."), |_, data, _| {
        let doc = ounce_formats::BymlDoc::parse(data)?;
        for row in doc.root.as_array()? {
            let name = row.as_map()?.get("__RowId").map(scalar).unwrap_or_default();
            if name.contains(pattern) {
                println!("{name} {}", show(row));
                found = true;
            }
        }
        Ok(())
    })?;
    ensure!(found, "no row of {table} has {pattern} in its id");
    Ok(())
}

pub(super) fn tags(romfs: &Romfs, game: &Path, actors: &[String]) -> Result<()> {
    unpacked(romfs, game, "RSDB/Tag.", |_, data, _| {
        let table = zootr_game::rsdb::Tags::parse(data)?;
        for actor in actors {
            match table.of(actor) {
                Some(on) => println!("{actor}: {}", on.join(" ")),
                None => println!("{actor}: not listed"),
            }
        }
        Ok(())
    })
}

pub(super) fn icons(romfs: &Romfs, game: &Path, pattern: &str, out: &Path) -> Result<()> {
    std::fs::create_dir_all(out)?;
    unpacked(romfs, game, pattern, |path, data, member| {
        if member && !path.ends_with(".bntx") {
            return Ok(());
        }
        match ounce_formats::textures(data) {
            Ok(all) => {
                let redrawn = match ounce_formats::format(data) {
                    Ok(f) if ounce_formats::redraws(f) => format!("format {f:#06x}, redrawable"),
                    Ok(f) => format!("format {f:#06x}, not redrawable"),
                    Err(e) => format!("format unread: {e:#}"),
                };
                for t in all {
                    std::fs::write(
                        out.join(format!("{}.png", t.name)),
                        zootr_game::pictures::png(&t)?,
                    )?;
                    println!("{}x{} {} {path} ({redrawn})", t.width, t.height, t.name);
                }
            }
            Err(e) => println!("FAIL {path}: {e:#}"),
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_game::known::{actor, field};

    #[test]
    fn an_archive_member_lands_in_a_folder_named_for_its_archive() {
        let out = scratch::dir("zootr-unpack");
        write_under(&out, "Pack/Actor/FakeActor.pack.zs/AI/Fake.ainb", b"ai").unwrap();
        write_under(&out, "Banc/FakeMap.bcett.byml.zs", b"map").unwrap();
        let read = |p: &str| std::fs::read(out.join(p)).unwrap();
        assert_eq!(read("Pack/Actor/FakeActor.pack/AI/Fake.ainb"), b"ai");
        assert_eq!(read("Banc/FakeMap.bcett.byml"), b"map");
    }

    #[test]
    fn names_are_four_or_more_name_bytes() {
        needs_names!();
        let data = b"\0\x01Rotate_Shop\0ab\0Item_C\xff";
        assert_eq!(strings(data), ["Item_C", field::ROTATE_SHOP]);
    }

    #[test]
    fn a_byml_tree_puts_one_value_on_each_line_under_its_key() {
        let map = |pairs: Vec<(&str, Byml)>| {
            Byml::Map(pairs.into_iter().map(|(k, v)| (k.into(), v)).collect())
        };
        let array = Byml::Array(vec![Byml::I32(1), Byml::String("x".into())]);
        let doc = map(vec![
            ("b", array),
            ("a", map(vec![("c", Byml::Bool(true))])),
        ]);
        assert_eq!(tree(&doc, 0), "a:\n  c: true\nb:\n  0: 1\n  1: x\n");
    }

    #[test]
    fn a_path_through_an_actor_pack_names_the_actor_and_its_file() {
        let path = &format!(
            "Pack/Actor/{}.pack.zs/AI/{}.brain.root.ainb",
            actor::ENEMY_SCRUB_BUSINESS,
            actor::ENEMY_SCRUB_BUSINESS
        );
        assert_eq!(
            in_pack(path),
            Some((
                actor::ENEMY_SCRUB_BUSINESS.get(),
                format!("AI/{}.brain.root.ainb", actor::ENEMY_SCRUB_BUSINESS).as_str()
            ))
        );
        assert_eq!(in_pack("Logic/FakeMap_Common.logic.module.ainb"), None);
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let graph = ounce_formats::ainb::Graph::parse(&graph_bytes(&romfs, path).unwrap()).unwrap();
        assert!(!graph.nodes.is_empty());
    }

    #[test]
    fn a_pack_that_wont_read_counts_as_a_failure() {
        let Some(dump) = zootr_game::game::dev_dump() else {
            return;
        };
        let root = scratch::dir("zootr-ainbs");
        std::fs::create_dir_all(root.join("Pack")).unwrap();
        let dicts = ounce_formats::DICT_PACK;
        std::fs::copy(dump.root().join(dicts), root.join(dicts)).unwrap();
        let bad = root.join("Pack/Fake.pack.zs");
        std::fs::write(&bad, b"no pack").unwrap();
        let romfs = Romfs::open(&*root).unwrap();
        let failed = graph_failures(&romfs, &[bad], &Default::default());
        assert_eq!(failed.len(), 1, "{failed:?}");
        assert_eq!(failed[0].1, "Pack/Fake.pack.zs");
    }

    #[test]
    fn a_path_or_row_pattern_that_matches_nothing_is_refused() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let game = Path::new(zootr_game::game::DEV_DUMP);
        assert!(unpacked(&romfs, game, "FakeNowhere/", |_, _, _| Ok(())).is_err());
        assert!(rsdb(&romfs, game, "FakeTable", "").is_err());
        assert!(rsdb(&romfs, game, "EventSetting", "FakeRow").is_err());
    }
}
