//! A rule file's friendly words, swapped for the game's names.

use anyhow::{Result, bail};

use super::Expr;
use crate::vocab::{ITEM_PREFIXES, held, id};

/// Swaps each friendly word in `expr` for the game's name, and refuses a
/// name written out in a rule file.
pub fn words(expr: &mut Expr) -> Result<()> {
    for word in expr.words_mut() {
        let friendly = ["item:", "beat:", "event:"]
            .iter()
            .any(|k| word.starts_with(k));
        let written_out = ITEM_PREFIXES.iter().any(|p| word.starts_with(p)) || held(word);
        if written_out {
            bail!("`{word}` names the game: use an `item:`, `beat:` or `event:` word");
        }
        // By name, a misspelt one would load and never be met.
        if word
            .strip_prefix("flag:")
            .is_some_and(|f| !f.starts_with('#'))
        {
            bail!("`{word}`: a rule file writes a flag as `flag:#1a2b3c4d`");
        }
        if friendly {
            *word = id(word)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::vocab::{Beat, Event, Item};

    /// The words rule files use, comments left out.
    fn used() -> BTreeSet<String> {
        let word = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "-:*".contains(c);
        let files = crate::rules::files::hand_files(crate::rules::data::BUILT_IN).unwrap();
        (files.iter())
            .flat_map(|(_, text)| text.lines())
            .map(|line| line.split('#').next().unwrap_or_default())
            .flat_map(|line| line.split(|c: char| !word(c)))
            .map(|w| w.split('*').next().unwrap_or_default().to_owned())
            .collect()
    }

    #[test]
    fn every_word_is_used_by_a_rule_file() {
        let used = used();
        // A place word also names its node for the ledger, the AP export and
        // the probes, so it stays without a rule. A slot is what a new game
        // starts with, which no rule asks for.
        let items = Item::all_held().map(|(item, _)| ("item", item.word()));
        let beats = Beat::ALL.iter().map(|b| ("beat", b.word()));
        let events = Event::ALL.iter().map(|e| ("event", e.word()));
        let unused: Vec<_> = (items.chain(beats).chain(events))
            .filter(|&(kind, word)| match kind {
                // Prices ask their wallet in code (`Ctx::wallet`); the word
                // names it in an item set, as `logic sample` takes one.
                "item" if word.ends_with("-wallet") => false,
                _ => !used.contains(&format!("{kind}:{word}")),
            })
            .collect();
        assert!(unused.is_empty(), "no rule file uses {unused:?}");
    }

    #[test]
    fn a_name_written_out_and_an_unknown_word_are_refused() {
        let mut written = Expr::Word("Item_A".into());
        assert!(words(&mut written).is_err());
        // A flag by its name would never be met if misspelt.
        assert!(words(&mut Expr::Word("flag:FakeSoil".into())).is_err());
        assert!(words(&mut Expr::Word("flag:#0000000a".into())).is_ok());
        let mut friendly = Expr::Any(vec![Expr::Word("item:no-such".into())]);
        assert!(format!("{:#}", words(&mut friendly).unwrap_err()).contains("item:no-such"));
    }
}
