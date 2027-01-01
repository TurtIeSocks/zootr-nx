//! A rule file's word for an item, a boss defeat or a story event, and the id
//! the game holds behind it: `item:silver-scale*2` both ways.

use anyhow::{Result, bail};

use super::{deeds, items};

/// What an `item:`, `beat:` or `event:` word a file spells stands for, any
/// `*n` count kept. Code writes `Beat::Gohma.id()`.
pub fn id(word: &str) -> Result<String> {
    let (base, count) = counted(word);
    let id = match base.split_once(':') {
        Some(("item", w)) => items::Item::from_word(w)
            .and_then(items::Item::held)
            .map(|n| n.get().to_owned()),
        Some(("beat", w)) => deeds::Beat::from_word(w).map(deeds::Beat::id),
        Some(("event", w)) => deeds::Event::from_word(w).map(deeds::Event::id),
        _ => None,
    };
    match id {
        Some(id) => Ok(format!("{id}{count}")),
        None => bail!("unknown word `{word}`"),
    }
}

/// The word a rule file writes for `id`, [`id`] backwards:
/// `item:silver-scale*2` for the Silver Scale's id counted twice. Any
/// other word is its own.
pub fn spelled(id: &str) -> String {
    let (base, count) = counted(id);
    match items::Item::from_held(base)
        .map(|item| format!("item:{item}"))
        .or_else(|| deeds::Deed::from_id(base).map(|d| d.to_string()))
    {
        Some(word) => format!("{word}{count}"),
        None => id.to_owned(),
    }
}

/// A word without its `*n` count, and that count as written.
fn counted(word: &str) -> (&str, String) {
    match word.split_once('*') {
        Some((base, n)) => (base, format!("*{n}")),
        None => (word, String::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::{deeds, id, items, spelled};
    use crate::known::{field, item};

    #[test]
    fn every_word_spells_back_from_its_id() {
        let words = items::Item::all_held()
            .map(|(item, _)| format!("item:{}", item.word()))
            .chain(
                deeds::Beat::ALL
                    .iter()
                    .map(|b| format!("beat:{}", b.word())),
            )
            .chain(
                deeds::Event::ALL
                    .iter()
                    .map(|e| format!("event:{}", e.word())),
            );
        for w in words.chain(["item:silver-scale*2".to_owned()]) {
            assert_eq!(spelled(&id(&w).unwrap()), w);
        }
        assert_eq!(spelled("hookshot"), "hookshot");
    }

    #[test]
    fn every_deed_id_spells_back_and_forth() {
        let each = deeds::Beat::ALL
            .iter()
            .copied()
            .map(deeds::Deed::Beat)
            .chain(deeds::Event::ALL.iter().copied().map(deeds::Deed::Event));
        for deed in each {
            assert_eq!(id(&deed.to_string()).unwrap(), deed.id());
            assert_eq!(deeds::Deed::from_id(&deed.id()), Some(deed));
        }
    }

    #[test]
    fn friendly_words_become_names_and_unknown_ones_fail() {
        assert_eq!(id("item:hookshot").unwrap(), item::HOOKSHOT.get());
        assert_eq!(
            id("item:silver-scale*2").unwrap(),
            format!("{}*2", item::SCALE_SILVER.get())
        );
        assert_eq!(
            id("beat:gohma").unwrap(),
            format!("{}{}", deeds::BEAT, field::GOHMA)
        );
        for bad in ["item:no-such", "beat:", "hookshot"] {
            assert!(id(bad).is_err(), "{bad}");
        }
    }
}
