//! `zootr logic move`: a derived place made hand-owned (hand-owned
//! places spec, A5), or with `--dry-run` what it would do.

use std::path::Path;

use anyhow::Result;
use ounce_romfs::Romfs;

use zootr_devtools::audits::moving::{self, Move};
use zootr_logic::rules::Book;

pub(super) fn run(
    romfs: &Romfs,
    place: Option<&str>,
    all: bool,
    dry_run: bool,
    dir: &Path,
) -> Result<()> {
    let tree = zootr_logic::rules::data::read(dir)?;
    if all {
        let book = Book::from_tree(&zootr_logic::rules::data::pairs(&tree))?;
        println!("| Place | Zones | Links | Own rules | Unreviewed | Joined | Dropped | Kind's |");
        println!("|---|---|---|---|---|---|---|---|");
        for folder in moving::movable(&book) {
            match moving::plan(romfs, &tree, &folder, false) {
                Ok(m) => println!("{}", row(&m)),
                Err(e) => println!("| {folder} | refused: {e:#} |||||||"),
            }
        }
        return Ok(());
    }
    let folder = place.expect("clap asks for a place without --all");
    let m = moving::plan(romfs, &tree, folder, true)?;
    print(&m);
    if !dry_run {
        moving::apply(dir, &m)?;
        println!("\nMoved.");
    }
    Ok(())
}

/// `before → after`, or one number when they're alike.
fn span(before: usize, after: usize) -> String {
    match before == after {
        true => before.to_string(),
        false => format!("{before} → {after}"),
    }
}

/// One place's row of the `--all` table.
fn row(m: &Move) -> String {
    let (b, a) = (&m.before, &m.after);
    format!(
        "| {} | {} | {} | {} | {} | {} | {} | {} |",
        m.place,
        span(b.parts, a.parts),
        span(b.links, a.links),
        span(b.own, a.own),
        span(b.unreviewed, a.unreviewed),
        m.merged,
        m.dropped,
        m.kinds
    )
}

fn print(m: &Move) {
    let (b, a) = (&m.before, &m.after);
    println!("# Moving {}\n", m.place);
    println!("| | Before | After |\n|---|---|---|");
    println!("| Zones | {} | {} |", b.parts, a.parts);
    println!("| Links | {} | {} |", b.links, a.links);
    println!("| Checks with their own rule | {} | {} |", b.own, a.own);
    println!("| Unreviewed | {} | {} |", b.unreviewed, a.unreviewed);
    println!(
        "\n{} zones joined, {} dead ends dropped, {} checks take their kind's need.",
        m.merged, m.dropped, m.kinds
    );
    match &m.changed {
        Some(c) if c.is_empty() => println!("Every check keeps its item sets."),
        Some(c) => println!("Refused: {} checks' sets change: {c:?}", c.len()),
        None => {}
    }
    println!("\n{} files:", m.files.len());
    for (path, text) in &m.files {
        let what = if text.is_some() { "write" } else { "remove" };
        println!("- {what} {path}");
    }
}
