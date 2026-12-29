//! Every file of a kind in the game, read and written back byte for byte: a
//! made-up one can't show what the game's own hold.

use ounce_formats::{Flowchart, ainb, par_map};
use ounce_romfs::files_with_suffix;
use roead::sarc::Sarc;
use zootr_game::flows;
use zootr_game::game::dev_dump;

/// The two graphs where a node reads a place whose source has no plug for it.
const UNPLUGGED: [&str; 2] = [
    "AI/Wolfos.action.Run.module.ainb",
    "AI/Lizalfos.action.Strafe.module.ainb",
];

/// Every graph, loose and in packs, comes back as it was, and every link
/// the writer can make is made there the way the writer makes it.
#[test]
fn every_graph_writes_back_as_it_was() {
    let Some(romfs) = dev_dump() else { return };
    let files = [".ainb", ".pack.zs"].map(|s| files_with_suffix(romfs.root(), s).unwrap());
    let check = |name: &str, g: &[u8]| {
        let links = ainb::Graph::parse(g).and_then(|_| ainb::check(g));
        links.map_err(|e| format!("{name}: {e:#}"))
    };
    let found = par_map(&files.concat(), |path| {
        let rel = romfs.rel(path).unwrap();
        let data = romfs.read(&rel).unwrap();
        if rel.ends_with(".ainb") {
            return vec![check(&rel, &data)];
        }
        let pack = Sarc::new(&data).unwrap();
        let members = pack.files().filter_map(|f| Some((f.name?, f.data)));
        let graphs = members.filter(|(name, _)| name.ends_with(".ainb"));
        graphs
            .map(|(name, g)| check(&format!("{rel}/{name}"), g))
            .collect()
    });
    let results: Vec<_> = found.into_iter().flatten().collect();
    let mut failed: Vec<_> = results.iter().filter_map(|r| r.as_ref().err()).collect();
    let odd = |e: &&String| {
        UNPLUGGED
            .iter()
            .any(|g| e.contains(g) && e.contains("AttackPos"))
    };
    assert_eq!(failed.iter().filter(|e| odd(e)).count(), UNPLUGGED.len());
    failed.retain(|e| !odd(e));
    assert!(
        failed.is_empty(),
        "{} of {}: {:#?}",
        failed.len(),
        results.len(),
        &failed[..failed.len().min(10)]
    );
    let links: usize = results.iter().flatten().sum();
    assert!(
        results.len() > 9000 && links > 60_000,
        "{} graphs, {links} links",
        results.len()
    );
}

/// The calls each entry point lists, which `to_bytes` works out from the
/// events, are the game's own.
#[test]
fn every_flow_writes_back_as_it_was() {
    let Some(romfs) = dev_dump() else { return };
    let mut differ = flows::names(&romfs).unwrap();
    differ.retain(|name| {
        let data = romfs.read(&flows::rel(name)).unwrap();
        let flow = Flowchart::parse(&data).unwrap();
        flow.is_some_and(|flow| flow.to_bytes() != data)
    });
    assert!(
        differ.is_empty(),
        "{} differ: {:?}",
        differ.len(),
        &differ[..differ.len().min(10)]
    );
}
