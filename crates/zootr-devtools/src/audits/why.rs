//! `zootr logic why`: a check's trail in words (hand-owned places spec,
//! A6). The steps the map's card shows from its place's way in, then its
//! own need, its kind's and what code adds.

use std::collections::BTreeSet;
use std::fmt::Write;

use anyhow::{Context, Result, bail};
use ounce_romfs::Romfs;

use zootr_game::gamedata::GameData;
use zootr_ids::settings::NewGame;
use zootr_logic::entrances::Spawns;
use zootr_logic::logic::added;
use zootr_logic::rules::switches::Switches;
use zootr_logic::rules::{Book, Ctx, tricks};
use zootr_seed::bare::{self, Bare, every_check};
use zootr_seed::standing::Standing;

/// The check `check` names: its hash, or its name, whole or a part only
/// one check's name holds, in any case.
pub fn find(book: &Book, check: &str) -> Result<u64> {
    if let Ok(hash) = check.parse() {
        return Ok(hash);
    }
    let want = check.to_lowercase();
    let named = |whole: bool| -> Vec<(u64, &str)> {
        (book.checks())
            .filter(|(_, c)| {
                let name = c.name.to_lowercase();
                if whole {
                    name == want
                } else {
                    name.contains(&want)
                }
            })
            .map(|(h, c)| (h, c.name.as_str()))
            .collect()
    };
    let found = match named(true) {
        whole if !whole.is_empty() => whole,
        _ => named(false),
    };
    match found.as_slice() {
        [(hash, _)] => Ok(*hash),
        [] => bail!("no check is named {check}"),
        many => {
            let names: Vec<&str> = many.iter().map(|(_, n)| *n).collect();
            bail!("{check} names {} checks: {}", many.len(), names.join(", "))
        }
    }
}

/// The check `hash`'s trail, for Link holding nothing, with every shuffle
/// on, the abilities' too, as Markdown.
pub fn why(romfs: &Romfs, book: &Book, hash: u64) -> Result<String> {
    let name = book.check(hash).map_or("a check", |c| c.name.as_str());
    let mut settings = bare::settings();
    settings.lay(zootr_ids::settings::every_shuffle());
    let gd = GameData::load(romfs)?;
    let mut standing = Standing::known(
        romfs,
        1,
        &settings,
        &Default::default(),
        &[],
        &Spawns::default(),
        &Default::default(),
        &[],
        &gd,
    )?;
    standing.update(&[], &[], &BTreeSet::new());
    let switches = Switches::of(book, None);
    let show = |rule: &str| tricks::unscoped(&switches.show(rule));
    let mut out = format!("# Why: {name} ({hash})\n\n## The way\n\n");
    let details = standing.details(hash);
    if details.steps.is_empty() {
        writeln!(out, "Nothing: it takes nothing.")?;
    }
    for (i, s) in details.steps.iter().enumerate() {
        let at = match (&s.from, &s.to) {
            _ if s.reach => String::new(),
            (Some(f), Some(t)) => format!("{f} → {t}: "),
            (None, Some(t)) => format!("{t}: "),
            _ => "its own rule: ".to_owned(),
        };
        let flag = (s.flag.as_ref()).map_or(String::new(), |f| format!(" (to set {f})"));
        let met = if s.met { "" } else { " ✗" };
        writeln!(out, "{}. {at}{}{flag}{met}", i + 1, show(&s.words))?;
    }

    writeln!(out, "\n## Its own need\n")?;
    let copies: Vec<String> = (book.rooms.iter())
        .flat_map(|r| r.file.check.iter().map(move |c| (r, c)))
        .filter(|(_, c)| c.hash == hash)
        .map(|(r, c)| {
            let part = c.part.map_or(String::new(), |k| format!(" {k}"));
            let needs = match c.needs.is_empty() {
                true => "none: its kind's".to_owned(),
                false => show(&c.needs),
            };
            format!("- `{}`{part}: {needs}", r.leaf)
        })
        .collect();
    match (copies.is_empty(), book.check(hash)) {
        (false, _) => writeln!(out, "{}", copies.join("\n"))?,
        (true, Some(c)) => writeln!(out, "- its rule: {}", show(&c.needs.to_string()))?,
        (true, None) => writeln!(out, "- none")?,
    }

    let item = (every_check(romfs)?.into_iter())
        .find(|c| c.hash == hash)
        .context("no such check in the game")?;
    writeln!(out, "\n## Its kind's need\n")?;
    match added::kind_need(book, &item) {
        Some((word, code)) => writeln!(out, "- {word} (`{code}`)")?,
        None => writeln!(out, "- nothing")?,
    }

    writeln!(out, "\n## What code adds\n")?;
    let ctx = Ctx::unrolled(&NewGame::from_settings(&settings)?);
    let bare = Bare::build(romfs, book)?;
    let adds = bare.added(book, &ctx, &item, &zootr_edits::shops::slots(romfs)?)?;
    if adds.is_empty() {
        writeln!(out, "- nothing")?;
    }
    for a in adds {
        let need = a.word.unwrap_or_else(|| a.need.to_string());
        writeln!(
            out,
            "- {}: {} (`{}`, {}:{})",
            a.what,
            show(&need),
            a.code,
            a.file,
            a.line
        )?;
    }
    Ok(out)
}
