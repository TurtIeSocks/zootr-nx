//! A rule in two halves, as a door's or a link's card edits it (draw the
//! logic spec, 7): the switches and the small key it needs whatever else it
//! says, each a chip, and the rest as text. Split and joined as text, so
//! an `N of (...)` in the rest stays as typed.

use serde::{Deserialize, Serialize};

use super::rooms::LOCK;
use super::{ALWAYS, Expr, flag_named};
use crate::lang::FLAG_HASH;

/// A word a whole rule needs, which a card shows as a chip.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Chip {
    /// A switch, by its flag's hash.
    Switch { hash: u32 },
    /// A small key, spent on the door its chain lock names.
    Key { door: String },
}

impl Chip {
    /// Every switch of `known` and small key `rule` names, whether or not
    /// all of it needs them.
    pub fn named(rule: &Expr, known: impl Fn(u32) -> bool) -> Vec<Self> {
        let mut out: Vec<Self> = vec![];
        for chip in rule.words().filter_map(|w| Chip::of(w, &known)) {
            if !out.contains(&chip) {
                out.push(chip);
            }
        }
        out
    }

    /// The chip `w` is, one word and its switch one of `known`.
    fn of(w: &str, known: &impl Fn(u32) -> bool) -> Option<Self> {
        if w.contains(char::is_whitespace) {
            return None;
        }
        if let Some(door) = w.strip_prefix(LOCK) {
            return Some(Chip::Key { door: door.into() });
        }
        let hash = flag_named(w).filter(|&h| known(h))?;
        Some(Chip::Switch { hash })
    }

    /// Its word, as a file keeps it.
    fn word(&self) -> String {
        match self {
            Chip::Switch { hash } => format!("{FLAG_HASH}{hash:08x}"),
            Chip::Key { door } => format!("{LOCK}{door}"),
        }
    }
}

/// A rule's chips and the rest of it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Needs {
    pub chips: Vec<Chip>,
    /// What else it asks: `always` for nothing.
    pub rest: String,
}

impl Needs {
    /// `rule` in its two halves. A chip is a word all of it is joined to by
    /// `and`: with an `or` outside every bracket, it's all rest. A switch
    /// not `known` stays text.
    pub fn of(rule: &str, known: impl Fn(u32) -> bool) -> Self {
        let mut needs = Self::default();
        let rule = bare(rule);
        let mut rest = vec![];
        for part in split(rule, " and ") {
            match Chip::of(bare(part), &known) {
                Some(chip) if !splits(rule, " or ") => needs.chips.push(chip),
                _ => rest.push(part),
            }
        }
        needs.rest = match rest[..] {
            [] => ALWAYS.into(),
            [one] => bare(one).into(),
            _ => rest.join(" and "),
        };
        needs
    }

    /// The whole rule, as a file keeps it.
    pub fn text(&self) -> String {
        let rest = self.rest.trim();
        let mut parts: Vec<String> = self.chips.iter().map(Chip::word).collect();
        match splits(rest, " or ") {
            _ if parts.is_empty() => return rest.into(),
            _ if rest == ALWAYS || rest.is_empty() => {}
            true => parts.push(format!("({rest})")),
            false => parts.push(rest.into()),
        }
        parts.join(" and ")
    }
}

/// `rule` at each `word` outside every bracket.
fn split<'r>(rule: &'r str, word: &str) -> Vec<&'r str> {
    let (mut out, mut from, mut depth) = (vec![], 0, 0);
    for (i, c) in rule.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ if depth == 0 && i >= from && rule[i..].starts_with(word) => {
                out.push(rule[from..i].trim());
                from = i + word.len();
            }
            _ => {}
        }
    }
    out.push(rule[from..].trim());
    out
}

/// Whether `rule` has `word` outside every bracket.
fn splits(rule: &str, word: &str) -> bool {
    split(rule, word).len() > 1
}

/// `rule` out of the brackets round all of it.
fn bare(rule: &str) -> &str {
    let rule = rule.trim();
    let mut depth = 0;
    let shuts = rule.char_indices().find(|&(_, c)| {
        depth += i32::from(c == '(') - i32::from(c == ')');
        depth == 0
    });
    match shuts {
        Some((i, ')')) if i + 1 == rule.len() => bare(&rule[1..i]),
        _ => rule,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::{Book, Expr, parse};

    const A: Chip = Chip::Switch { hash: 0x0bad_f1a6 };
    const B: Chip = Chip::Switch { hash: 0x0bad_f1a7 };

    fn needs(rule: &str) -> (Vec<Chip>, String) {
        let n = Needs::of(rule, |_| true);
        (n.chips, n.rest)
    }

    #[test]
    fn a_word_the_whole_rule_needs_is_a_chip() {
        let key = || Chip::Key { door: "42".into() };
        let of = |chips: Vec<Chip>, rest: &str| (chips, rest.to_owned());
        assert_eq!(needs("flag:#0badf1a6"), of(vec![A], "always"));
        assert_eq!(
            needs("(flag:#0badf1a6) and (flag:#0badf1a7)"),
            of(vec![A, B], "always")
        );
        assert_eq!(
            needs("lock:42 and (bow or jump) and flag:#0badf1a6"),
            of(vec![key(), A], "bow or jump")
        );
        assert_eq!(
            needs("bow and 2 of (jump, swim, dive) and lock:42"),
            of(vec![key()], "bow and 2 of (jump, swim, dive)")
        );
        assert_eq!(needs("(bow and jump)"), of(vec![], "bow and jump"));
    }

    #[test]
    fn a_word_beside_an_or_stays_in_the_text() {
        for rule in ["flag:#0badf1a6 or bow", "bow and (lock:42 or jump)"] {
            assert_eq!(needs(rule), (vec![], rule.to_owned()));
        }
        // `and` binds first: the bow does without the switch here.
        let mixed = "flag:#0badf1a6 and jump or bow";
        assert_eq!(needs(mixed), (vec![], mixed.to_owned()));
        let named = |rule| Chip::named(&parse(rule).unwrap(), |_| true);
        assert_eq!(named(mixed), [A]);
        assert_eq!(named("bow and (lock:42 or lock:42)").len(), 1);
        // Another map's switch.
        let far = Needs::of("flag:#0badf1a6 and bow", |_| false);
        assert_eq!(
            (far.chips.len(), far.text().as_str()),
            (0, "flag:#0badf1a6 and bow")
        );
    }

    #[test]
    fn a_rest_with_an_or_joins_its_chips_in_brackets() {
        let text = |chips: Vec<Chip>, rest: &str| {
            let rest = rest.into();
            Needs { chips, rest }.text()
        };
        assert_eq!(text(vec![], "bow or jump"), "bow or jump");
        assert_eq!(text(vec![A], "always"), "flag:#0badf1a6");
        assert_eq!(text(vec![A], " "), "flag:#0badf1a6");
        assert_eq!(
            text(vec![A], "bow or jump"),
            "flag:#0badf1a6 and (bow or jump)"
        );
        assert_eq!(
            text(vec![A], "bow and jump"),
            "flag:#0badf1a6 and bow and jump"
        );
    }

    /// The words a rule joins by `and`, in any order.
    fn asks(rule: &str) -> Vec<String> {
        let mut parts = match parse(rule).unwrap() {
            Expr::All(parts) => parts.iter().map(Expr::to_string).collect(),
            one => vec![one.to_string()],
        };
        parts.retain(|p| p != ALWAYS);
        parts.sort();
        parts.dedup();
        parts
    }

    /// Every link's rule comes back from its halves asking the same.
    #[test]
    fn every_links_rule_joins_back_as_it_was() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let links = book.rooms.iter().flat_map(|r| &r.file.link);
        let mut chips = 0;
        for l in links {
            let halves = Needs::of(&l.needs, |_| true);
            chips += halves.chips.len();
            let whole = halves.text();
            assert_eq!(asks(&whole), asks(&l.needs), "{}", l.needs);
            assert_eq!(Needs::of(&whole, |_| true), halves, "{}", l.needs);
        }
        assert!(chips > 200, "{chips} chips");
    }
}
