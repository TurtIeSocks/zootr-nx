//! Every word a goal takes, for what lists them: the Archipelago world,
//! which reads a player's own goal itself.

use std::collections::BTreeSet;

use super::Goal;
use super::counted::HEARTS;
use crate::settings::PIECE_WORD;
use crate::vocab::{Beat, Item};

/// A word a goal takes, less any `*N`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Word {
    pub text: String,
    /// Whether it takes a `*N`: a level of an upgrade line, a bottle slot
    /// and a boss's defeat take none.
    pub counted: bool,
}

/// Each word a goal takes, once, in order.
pub fn words() -> BTreeSet<Word> {
    let items = Item::ALL.iter().map(|item| format!("item:{item}"));
    let ours = [HEARTS, PIECE_WORD].map(str::to_owned);
    let bosses = Beat::ALL.iter().map(|boss| format!("beat:{}", boss.word()));
    (items.chain(ours).chain(bosses))
        .filter(|text| Goal::parse(text).is_ok())
        .map(|text| Word {
            counted: Goal::parse(&format!("{text}*2")).is_ok(),
            text,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_says_whether_it_takes_a_count() {
        let words = words();
        let counted = |text: &str| words.iter().find(|w| w.text == text).map(|w| w.counted);
        assert_eq!(counted("item:gold-skulltula-token"), Some(true));
        assert_eq!(counted(HEARTS), Some(true));
        assert_eq!(counted(PIECE_WORD), Some(true));
        assert_eq!(counted("item:longshot"), Some(false));
        assert_eq!(counted("item:bottle-2"), Some(false));
        assert_eq!(counted("beat:gohma"), Some(false));
        assert_eq!(counted("item:fake-item"), None);
    }

    #[test]
    fn every_group_counts_words_a_goal_takes() {
        let words = words();
        for (group, parts) in crate::lang::GROUPS {
            for word in parts.concat() {
                let known = words.iter().any(|w| w.text == word);
                assert!(known, "{group}: {word}");
            }
        }
    }
}
