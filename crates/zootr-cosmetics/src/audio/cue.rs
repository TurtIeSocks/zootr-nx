//! Sound cues: a cue plays another user's cue once that user's
//! bank loads beside its own.

use anyhow::{Context, Result, bail};
use ounce_formats::{Byml, BymlDoc, BymlMap};

use crate::known::field;

/// The bank list's rows, by user.
fn table(doc: &BymlDoc) -> Result<&BymlMap> {
    let rows = doc.root.as_map()?.get(field::BARSLIST_TABLE.get());
    Ok(rows
        .with_context(|| format!("no {}", field::BARSLIST_TABLE))?
        .as_map()?)
}

/// [`table`], to edit.
fn table_mut(doc: &mut BymlDoc) -> Result<&mut BymlMap> {
    let rows = doc.root.as_mut_map()?.get_mut(field::BARSLIST_TABLE.get());
    Ok(rows
        .with_context(|| format!("no {}", field::BARSLIST_TABLE))?
        .as_mut_map()?)
}

/// Every user the bank list gives a bank, by name.
pub fn banked_users(banks: &[u8]) -> Result<Vec<String>> {
    let doc = BymlDoc::parse(banks)?;
    Ok(table(&doc)?.keys().map(|k| k.to_string()).collect())
}

/// `user`'s banks in the bank list.
pub fn banks_of<'a>(doc: &'a BymlDoc, user: &str) -> Result<Vec<&'a str>> {
    let row = (table(doc)?.get(user)).with_context(|| format!("{user} has no banks"))?;
    let Some(Byml::Array(list)) = row.as_map()?.get(field::BARS.get()) else {
        bail!("{user} has no {}", field::BARS);
    };
    list.iter().map(|b| Ok(b.as_string()?.as_str())).collect()
}

/// The bank list at `bytes` with each `(to, from)` pair's `to` loading
/// `from`'s banks beside its own. A pair of one user changes nothing.
pub fn load(bytes: &[u8], pairs: &[(&str, &str)]) -> Result<Vec<u8>> {
    let mut doc = BymlDoc::parse(bytes)?;
    let shipped = BymlDoc::parse(bytes)?;
    for &(to, from) in pairs {
        let theirs = banks_of(&shipped, from)?;
        let row =
            (table_mut(&mut doc)?.get_mut(to)).with_context(|| format!("{to} has no banks"))?;
        let Some(Byml::Array(list)) = row.as_mut_map()?.get_mut(field::BARS.get()) else {
            bail!("{to} has no {}", field::BARS);
        };
        for bank in theirs {
            let bank = Byml::String(bank.into());
            if !list.contains(&bank) {
                list.push(bank);
            }
        }
    }
    Ok(doc.to_binary())
}
