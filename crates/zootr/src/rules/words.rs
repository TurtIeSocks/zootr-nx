//! A check's rule in its rule file's own words, for people: each word
//! labelled and marked met or not. The Checks tab's detail strip reads it.

use std::collections::{BTreeSet, HashMap};

use anyhow::Result;
use serde::Serialize;

use super::{Book, Ctx, Expr, Have, Need, vocab};
use crate::world::Era;
use ounce_formats::Romfs;

/// One part of a rule as a player reads it.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Term {
    /// Its words, labelled. A compiled rule's fallback names item ids.
    pub text: String,
    pub met: bool,
    /// The item actors it comes down to.
    pub items: Vec<String>,
    /// An ability word's own rule, in words.
    pub more: Option<String>,
}

/// The rule book and one seed's settings, with a name for each item.
pub struct Words {
    book: Book,
    ctx: Ctx,
    /// Each item actor a word or rule names, by its game name.
    labels: HashMap<String, String>,
}

impl Words {
    pub(crate) fn new(romfs: &Romfs, book: Book, ctx: Ctx) -> Result<Self> {
        let mut actors = BTreeSet::new();
        let words = (vocab::ITEMS.iter()).map(|(word, _)| Expr::Word(format!("item:{word}")));
        let abilities = (book.abilities.keys()).map(|word| Expr::Word(word.clone()));
        let checks = book.checks().map(|(_, c)| c.needs.clone());
        let needs: Vec<Need> = (words.chain(abilities).chain(checks))
            .filter_map(|e| book.need(&e, &ctx).ok())
            .collect();
        needs.iter().for_each(|n| n.items(&mut actors));
        // Events and boss defeats count as items too, but have no pack.
        actors.retain(|a| a.starts_with("Item_"));
        let names = crate::names::Names::load(romfs, actors.iter().copied())?;
        let labels = (actors.iter())
            .map(|a| (a.to_string(), names.item(a)))
            .collect();
        Ok(Self { book, ctx, labels })
    }

    pub(crate) fn book(&self) -> &Book {
        &self.book
    }

    /// The check's rule as its `and` parts, or None when the book has no
    /// rule for it. Parts always met at `era` drop out.
    pub fn needs(&self, hash: u64, have: &Have, era: Era) -> Option<Vec<Term>> {
        let expr = &self.book.check(hash)?.needs;
        let parts = match self.prune(expr, era) {
            None => vec![],
            Some(Expr::All(parts)) => parts,
            Some(part) => vec![part],
        };
        Some(parts.iter().map(|p| self.term(p, have, era)).collect())
    }

    /// What the check's rule lacks for `have`: ability words opened into
    /// their rules, an `or` kept whole. None when the book has no rule.
    pub fn missing(&self, hash: u64, have: &Have, era: Era) -> Option<Vec<Term>> {
        let expr = &self.book.check(hash)?.needs;
        let mut out = Vec::new();
        self.lacking(expr, have, era, &mut out);
        Some(out)
    }

    fn lacking(&self, expr: &Expr, have: &Have, era: Era, out: &mut Vec<Term>) {
        if self.need(expr, era).met(have, era) {
            return;
        }
        match expr {
            Expr::All(parts) => parts.iter().for_each(|p| self.lacking(p, have, era, out)),
            Expr::Word(word) if let Some(inner) = self.book.abilities.get(word) => {
                self.lacking(inner, have, era, out)
            }
            Expr::Any(parts) => {
                let open: Vec<Expr> = (parts.iter())
                    .filter(|p| self.need(p, era).ever(era))
                    .cloned()
                    .collect();
                match open.as_slice() {
                    [one] => self.lacking(one, have, era, out),
                    _ => self.push(out, Expr::Any(open), have, era),
                }
            }
            word => self.push(out, word.clone(), have, era),
        }
    }

    fn push(&self, out: &mut Vec<Term>, expr: Expr, have: &Have, era: Era) {
        let term = self.term(&expr, have, era);
        if !out.iter().any(|t| t.text == term.text) {
            out.push(term);
        }
    }

    fn term(&self, expr: &Expr, have: &Have, era: Era) -> Term {
        let need = self.need(expr, era);
        let mut items = BTreeSet::new();
        need.items(&mut items);
        let more = match expr {
            Expr::Word(word) => (self.book.abilities.get(word)).map(|inner| {
                self.prune(inner, era)
                    .map_or(String::new(), |e| self.text(&e))
            }),
            _ => None,
        };
        Term {
            text: self
                .prune(expr, era)
                .map_or(String::new(), |e| self.text(&e)),
            met: need.met(have, era),
            items: items.into_iter().map(str::to_owned).collect(),
            more,
        }
    }

    /// `expr` resolved and settled at `era`. A word the book can't resolve
    /// reads as never.
    fn need(&self, expr: &Expr, era: Era) -> Need {
        (self.book.need(expr, &self.ctx))
            .unwrap_or(Need::Never)
            .in_era(era)
    }

    /// `expr` without what's always met at `era` (None when that's all of
    /// it), and without the `or` branches nothing could ever open.
    fn prune(&self, expr: &Expr, era: Era) -> Option<Expr> {
        if self.need(expr, era) == Need::Always {
            return None;
        }
        let group = |parts: Vec<Expr>, all: bool| match parts.len() {
            1 => parts.into_iter().next(),
            _ if all => Some(Expr::All(parts)),
            _ => Some(Expr::Any(parts)),
        };
        match expr {
            Expr::Word(_) => Some(expr.clone()),
            Expr::All(parts) => group(
                parts.iter().filter_map(|p| self.prune(p, era)).collect(),
                true,
            ),
            Expr::Any(parts) => {
                let open: Vec<Expr> = (parts.iter())
                    .filter(|p| self.need(p, era).ever(era))
                    .filter_map(|p| self.prune(p, era))
                    .collect();
                match open.is_empty() {
                    true => Some(Expr::Word("never".into())),
                    false => group(open, false),
                }
            }
        }
    }

    /// `expr` with each word labelled, brackets where a group nests.
    fn text(&self, expr: &Expr) -> String {
        let join = |parts: &[Expr], op: &str| {
            (parts.iter())
                .map(|p| match p {
                    Expr::Word(w) => self.label(w),
                    _ => format!("({})", self.text(p)),
                })
                .collect::<Vec<_>>()
                .join(op)
        };
        match expr {
            Expr::Word(w) => self.label(w),
            Expr::All(parts) => join(parts, " and "),
            Expr::Any(parts) => join(parts, " or "),
        }
    }

    /// A word as a player says it: an item by its game name, an ability
    /// by its item's when its rule names one item, anything else
    /// title-cased.
    fn label(&self, word: &str) -> String {
        if let Some(label) = self.labels.get(word) {
            return label.clone();
        }
        if let Some(inner) = self.book.abilities.get(word)
            && let [one] = (direct(inner).into_iter())
                .filter_map(|w| self.labels.get(w))
                .collect::<Vec<_>>()
                .as_slice()
        {
            return (*one).clone();
        }
        let bare = ["item:", "event:", "flag:", "setting:"]
            .iter()
            .find_map(|p| word.strip_prefix(p))
            .unwrap_or(word);
        match bare.contains('_') {
            true => crate::names::pretty(bare),
            false => title(&bare.replace([':', '='], " ")),
        }
    }
}

/// The words `expr` names itself, not inside a nested group.
fn direct(expr: &Expr) -> Vec<&String> {
    match expr {
        Expr::Word(w) => vec![w],
        Expr::All(v) | Expr::Any(v) => (v.iter())
            .filter_map(|e| match e {
                Expr::Word(w) => Some(w),
                _ => None,
            })
            .collect(),
    }
}

/// `deku-tree beat` reads `Deku Tree Beat`; small words stay small.
fn title(words: &str) -> String {
    (words
        .split(['-', ' '])
        .filter(|w| !w.is_empty())
        .enumerate())
    .map(|(i, w)| match w {
        "of" | "the" | "and" | "to" | "in" | "on" if i > 0 => w.to_owned(),
        _ => {
            let mut c = w.chars();
            c.next()
                .map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
        }
    })
    .collect::<Vec<_>>()
    .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_title_cases_with_small_words_kept_small() {
        assert_eq!(title("lens-of-truth"), "Lens of Truth");
        assert_eq!(title("beat gohma"), "Beat Gohma");
        assert_eq!(title("the-fake-hill"), "The Fake Hill");
    }
}
