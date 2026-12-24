//! `probe key`, `probe data` and `probe resets`: what GameData holds for a
//! key or name, and what each reset type clears. `probe hash`: a name's
//! hashes.

use std::collections::BTreeMap;

use anyhow::{Context, Result, ensure};
use ounce_formats::murmur3;
use ounce_romfs::Romfs;

use zootr_game::checks::hash_of;
use zootr_game::gamedata::{GameData, document};
use zootr_game::items::show;
use zootr_game::known::field;

/// Prints each of `texts` with its hash in the game's data and its hash as
/// our code names it.
pub(super) fn hash(texts: &[String]) {
    for t in texts {
        let (data, ours) = (murmur3(t), zootr_game::known::hash(t));
        println!("{data:08x} n!({ours:#018x}) {t}");
    }
}

/// Each table of the GameData file and how many entries it holds, in the
/// file's order, or with `only` that table's first three entries (or the
/// save layout, for `MetaData`).
pub(super) fn tables(romfs: &Romfs, only: Option<&str>) -> Result<()> {
    let doc = document(romfs)?;
    let root = doc.root.as_map()?;
    if only == Some("MetaData") {
        println!("{:?}", root.get("MetaData"));
    }
    let data = root.get("Data").context("no Data")?.as_map()?;
    if let Some(t) = only.filter(|&t| t != "MetaData") {
        ensure!(data.contains_key(t), "no GameData table {t}");
    }
    for (table, list) in data {
        let list = list.as_array()?;
        match only {
            None => println!("{:>6} {table}", list.len()),
            Some(t) if t == table.as_str() => list.iter().take(3).for_each(|e| println!("{e:?}")),
            Some(_) => {}
        }
    }
    Ok(())
}

/// The per-placement flag of placement `hash`, as the file holds it.
pub(super) fn key(romfs: &Romfs, hash: u64) -> Result<()> {
    let doc = document(romfs)?;
    let keyed = doc.root.as_map()?["Data"].as_map()?[ounce_formats::KEYED].as_array()?;
    let found = keyed.iter().find(|e| hash_of(e) == Some(hash));
    println!("{:?}", found.with_context(|| format!("no key {hash}"))?);
    Ok(())
}

pub(super) fn data(
    romfs: &Romfs,
    key: &str,
    holders: bool,
    exps: bool,
    member: bool,
) -> Result<()> {
    if exps {
        let survey =
            zootr_game::flags::Survey::load(romfs, &zootr_game::events::Flows::load(romfs)?)?;
        let gd = &survey.gamedata;
        let mut found: Vec<_> = gd
            .of_kind(field::BOOL_EXP)
            .map(|h| Ok((gd.bare(h), gd.expr_of(h)?.unwrap_or_default())))
            .collect::<Result<_>>()?;
        found.retain(|(name, e)| name.contains(key) || e.contains(key));
        ensure!(
            !found.is_empty(),
            "no BoolExp's name or expression contains {key}"
        );
        found.sort();
        found.iter().for_each(|(name, e)| println!("{name}: {e}"));
        return Ok(());
    }
    let gd = GameData::load(romfs)?;
    let hash = match u32::from_str_radix(key.trim_start_matches('#'), 16) {
        Ok(h) if key.len() <= 9 && gd.entry(h).is_some() => h,
        _ => murmur3(key),
    };
    if holders || member {
        let mut found = Vec::new();
        for s in gd.of_kind("Struct") {
            let members = gd.members(s)?.into_iter();
            for (m, v) in members.filter(|&(m, v)| if member { m == hash } else { v == hash }) {
                let (s, m, v) = (gd.name(s), gd.name(m), gd.name(v));
                found.push(format!("{s} member {m} -> {v}"));
            }
        }
        found.sort();
        found.iter().for_each(|l| println!("{l}"));
        if found.is_empty() {
            ensure!(!member, "no Struct has a member {key}");
            ensure!(
                gd.entry(hash).is_some(),
                "{} has no entry named or hashed {key}",
                field::GAME_DATA
            );
            eprintln!("no Struct member points at {key}");
        }
        return Ok(());
    }
    let Some(entry) = gd.entry(hash) else {
        // The plain load only knows enum values. The flows name the rest.
        let gd = zootr_live::recorder::gamedata(romfs)?;
        let mut like: Vec<_> = gd
            .names()
            .filter(|n| n.to_lowercase().contains(&key.to_lowercase()))
            .collect();
        ensure!(
            !like.is_empty(),
            "{} has no entry named or hashed {key}",
            field::GAME_DATA
        );
        like.sort();
        like.iter().for_each(|n| println!("{n}"));
        return Ok(());
    };
    println!("{} {}", gd.name(hash), gd.kind(hash).unwrap_or_default());
    for (k, v) in entry.as_map()?.iter().filter(|(k, _)| k.as_str() != "Hash") {
        println!("  {k}: {}", show(v));
    }
    if gd.kind(hash) == Some("Struct") {
        for (member, value) in gd.members(hash)? {
            println!("  {} -> {}", gd.name(member), gd.name(value));
        }
    }
    Ok(())
}

/// Named entries shown per type when no `--bit` is given.
const SHOWN: usize = 12;

pub(super) fn resets(romfs: &Romfs, only: Option<u32>) -> Result<()> {
    let gd = GameData::named(romfs)?;
    let all: Vec<_> = gd.resets().collect();
    if only.is_none() {
        let mut masks = BTreeMap::<i64, (usize, usize)>::new();
        all.iter()
            .for_each(|e| masks.entry(e.2).or_default().0 += 1);
        gd.key_resets()
            .for_each(|(_, r)| masks.entry(r).or_default().1 += 1);
        for (mask, (entries, keys)) in masks {
            println!("mask {mask}: {entries} entries, {keys} placement keys");
        }
    }
    let bits = (0..16).filter(|b| only.is_none_or(|o| o == *b));
    for bit in bits {
        let has = |r: i64| r >> bit & 1 == 1;
        let mut tables = BTreeMap::new();
        let mut named = Vec::new();
        for &(h, table, _) in all.iter().filter(|e| has(e.2)) {
            *tables.entry(table).or_insert(0) += 1;
            if !GameData::unnamed(&gd.bare(h)) {
                named.push(format!("{} {table}", gd.bare(h)));
            }
        }
        let keys: Vec<_> = gd.key_resets().filter(|&(_, r)| has(r)).collect();
        if tables.is_empty() && keys.is_empty() {
            continue;
        }
        named.sort();
        let counts: Vec<_> = tables.iter().map(|(t, n)| format!("{n} {t}")).collect();
        println!(
            "type {bit} (mask {}): {}, {} placement keys",
            1 << bit,
            counts.join(", "),
            keys.len()
        );
        let shown = if only.is_some() { named.len() } else { SHOWN };
        named.iter().take(shown).for_each(|n| println!("  {n}"));
        if only.is_some() {
            keys.iter()
                .for_each(|(h, r)| println!("  key {h} mask {r}"));
        }
        if named.len() > shown {
            println!("  ... {} more named", named.len() - shown);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_or_key_that_matches_nothing_is_refused() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        assert!(tables(&romfs, Some("FakeTable")).is_err());
        assert!(tables(&romfs, Some("MetaData")).is_ok());
        assert!(key(&romfs, 1).is_err());
        let name = "FakeNothing_zz";
        assert!(data(&romfs, name, false, true, false).is_err(), "--exps");
        assert!(data(&romfs, name, true, false, false).is_err(), "--holders");
        assert!(data(&romfs, name, false, false, true).is_err(), "--member");
    }
}
