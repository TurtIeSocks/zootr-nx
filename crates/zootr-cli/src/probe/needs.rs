//! `probe needs`: every rule the logic files load, compiled and settled at
//! each era, one line each, its parts sorted. Two checkouts' output diffs
//! to what a rewrite changed in logic, not in its text.

use std::path::Path;

use anyhow::Result;
use ounce_formats::Romfs;

use crate::rules::{Book, Ctx, Expr, Need};
use crate::settings::NewGame;
use crate::world::Era;

pub(super) fn needs(dir: Option<&Path>) -> Result<()> {
    let book = match dir {
        Some(dir) => Book::load_from(dir)?,
        None => Book::load()?,
    };
    let ctx = Ctx::new(&NewGame::default());
    let print = |what: &str, need: Result<Need>| {
        for era in [Era::Child, Era::Adult] {
            let need =
                (need.as_ref()).map_or_else(|e| format!("error: {e}"), |n| canon(&n.in_era(era)));
            println!("{what}\t{era:?}\t{need}");
        }
    };
    let line = |what: &str, expr: &Expr| print(what, book.need(expr, &ctx));
    for (hash, c) in book.checks() {
        line(&format!("check {hash}"), &c.needs);
    }
    for r in &book.rooms {
        for c in &r.file.check {
            line(&format!("{} check {}", r.leaf, c.hash), &c.expr);
        }
        for l in &r.file.link {
            line(&format!("{} link {:?} {}", r.leaf, l.from, l.to), &l.expr);
        }
        for f in &r.file.flag {
            line(&format!("{} flag {:08x}", r.leaf, f.hash), &f.expr);
        }
    }
    for p in book.insides.iter().chain(&book.alternatives) {
        line(&format!("place {}", p.place), &p.expr);
    }
    for e in &book.exits {
        line(&format!("exit {} {}", e.from, e.to), &e.expr);
    }
    for r in &book.rides {
        line(&format!("ride {} {}", r.from, r.to), &r.expr);
    }
    for k in &book.kinds {
        line(&format!("kind {:08x}", k.hash), &k.expr);
    }
    Ok(())
}

/// `need` as text with every group's parts and an item's actors sorted.
fn canon(need: &Need) -> String {
    let group = |parts: &[Need], op: &str| {
        let mut parts: Vec<String> = parts.iter().map(|p| format!("({})", canon(p))).collect();
        parts.sort();
        parts.join(op)
    };
    match need {
        Need::Items { actors, count } => {
            let mut actors = actors.clone();
            actors.sort();
            format!("{}*{count}", actors.join("|"))
        }
        Need::All(parts) => group(parts, " and "),
        Need::Any(parts) => group(parts, " or "),
        other => other.to_string(),
    }
}

/// Each check of `place` with the item sets that get it at each age, one
/// line a set, read from `dir`'s logic data or the one built in, from its
/// ways in or those `from` names. The places searched from come first.
pub(super) fn sets(
    romfs: &Romfs,
    place: &str,
    dir: Option<&Path>,
    from: Option<&str>,
    settings: Vec<(String, serde_json::Value)>,
) -> Result<()> {
    let book = match dir {
        Some(dir) => Book::load_from(dir)?,
        None => Book::load()?,
    };
    let found = zootr::logic::benchmark::whole::place_sets(
        romfs,
        &book,
        place,
        from,
        settings.into_iter().collect(),
    )?;
    for (era, starts) in Era::BOTH.into_iter().zip(&found.from) {
        for (start, sources) in starts {
            println!("# from\t{era}\t{start}\t<- {}", sources.join(", "));
        }
    }
    for (hash, name, eras) in found.checks {
        if eras.values().all(Vec::is_empty) {
            println!("{hash}\t{name}\t-\tnever");
        }
        for (era, sets) in eras {
            for set in sets {
                let items: Vec<String> = (set.iter())
                    .map(|(item, n)| match n {
                        1 => item.clone(),
                        n => format!("{item} x{n}"),
                    })
                    .collect();
                let items = match items.is_empty() {
                    true => "nothing".to_owned(),
                    false => items.join(" + "),
                };
                println!("{hash}\t{name}\t{era}\t{items}");
            }
        }
    }
    Ok(())
}
