//! The sides of a quest's step something asks for ([`Sides`]), and what a
//! BoolExp asks of each thing it reads ([`terms`]).

use std::fmt;

use serde::{Serialize, Serializer};

/// Where a quest may stand against one of its steps: any of before it, at
/// it and after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Sides(u8);

impl Sides {
    pub const BEFORE: Self = Self(1);
    pub const EQUAL: Self = Self(2);
    pub const AFTER: Self = Self(4);
    const WORDS: [(Self, &str); 3] = [
        (Self::BEFORE, "before"),
        (Self::EQUAL, "equal"),
        (Self::AFTER, "after"),
    ];

    /// The sides `self` leaves out.
    pub fn others(self) -> Self {
        Self(!self.0 & 7)
    }

    pub fn has(self, side: Self) -> bool {
        self.0 & side.0 == side.0
    }

    /// Whether it asks for anything: some sides and not all of them.
    pub fn asks(self) -> bool {
        self.0 != 0 && self.others().0 != 0
    }

    pub fn words(self) -> Vec<&'static str> {
        (Self::WORDS.iter())
            .filter(|(side, _)| self.has(*side))
            .map(|&(_, word)| word)
            .collect()
    }
}

impl FromIterator<Sides> for Sides {
    fn from_iter<I: IntoIterator<Item = Sides>>(sides: I) -> Self {
        Self(sides.into_iter().fold(0, |all, s| all | s.0))
    }
}

/// `equal|after`.
impl fmt::Display for Sides {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.words().join("|"))
    }
}

impl Serialize for Sides {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

/// One thing a BoolExp reads.
#[derive(Debug, PartialEq)]
pub(super) struct Term<'a> {
    pub(super) name: &'a str,
    /// The sides of the value it's compared with, on a comparison.
    pub(super) against: Option<(Sides, &'a str)>,
    /// Whether it counts as written, `!` turned round.
    pub(super) holds: bool,
    pub(super) reach: Reach,
}

/// Which of a BoolExp's answers settle one of its terms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Reach {
    /// It's true only with the term as it counts.
    pub(super) yes: bool,
    /// It's false only with the term the other way.
    pub(super) no: bool,
}

impl Reach {
    /// A term alone.
    pub(super) const BOTH: Self = Self {
        yes: true,
        no: true,
    };

    fn turned(self) -> Self {
        Self {
            yes: self.no,
            no: self.yes,
        }
    }

    /// The reach of a term of a BoolExp that `outer` reads as one of its
    /// own terms.
    pub(super) fn through(self, outer: &Term) -> Self {
        let inner = match outer.holds {
            true => self,
            false => self.turned(),
        };
        Self {
            yes: inner.yes && outer.reach.yes,
            no: inner.no && outer.reach.no,
        }
    }
}

/// What a rendered BoolExp reads. `A && !(B == C)` is true only with `A`
/// and with `B` anything but `C`, and false with either.
pub(super) fn terms(expr: &str) -> Vec<Term<'_>> {
    any(&mut words(expr).into_iter().peekable())
}

/// `expr`'s names, operators and parens. A paren straight after a name
/// opens our label for it, which goes: `#0123abcd (the fake flag)`.
fn words(expr: &str) -> Vec<&str> {
    let (mut words, mut named) = (Vec::new(), false);
    let mut rest = expr.trim_start();
    while let Some(first) = rest.chars().next() {
        let len = match first {
            '(' if named => label_len(rest),
            '(' | '!' | ')' => 1,
            _ => (rest.find(|c: char| c.is_whitespace() || c == ')')).unwrap_or(rest.len()),
        };
        let (word, after) = rest.split_at(len);
        if !(named && first == '(') {
            words.push(word);
        }
        named = !["(", "!", ")", "&&", "||", "<", "==", ">"].contains(&word);
        rest = after.trim_start();
    }
    words
}

/// How long the parens `text` opens with are.
fn label_len(text: &str) -> usize {
    let mut open = 0;
    for (i, c) in text.char_indices() {
        match c {
            '(' => open += 1,
            ')' => open -= 1,
            _ => {}
        }
        if open == 0 {
            return i + 1;
        }
    }
    text.len()
}

type Words<'a> = std::iter::Peekable<std::vec::IntoIter<&'a str>>;

fn any<'a>(words: &mut Words<'a>) -> Vec<Term<'a>> {
    joined(words, "||", all, |r| r.yes = false)
}

fn all<'a>(words: &mut Words<'a>) -> Vec<Term<'a>> {
    joined(words, "&&", one, |r| r.no = false)
}

/// The terms of every part `op` joins, each `loosened` when there's more
/// than one.
fn joined<'a>(
    words: &mut Words<'a>,
    op: &str,
    part: fn(&mut Words<'a>) -> Vec<Term<'a>>,
    loosened: fn(&mut Reach),
) -> Vec<Term<'a>> {
    let mut terms = part(words);
    let mut alone = true;
    while words.next_if_eq(&op).is_some() {
        alone = false;
        terms.extend(part(words));
    }
    if !alone {
        terms.iter_mut().for_each(|t| loosened(&mut t.reach));
    }
    terms
}

fn one<'a>(words: &mut Words<'a>) -> Vec<Term<'a>> {
    match words.next() {
        Some("!") => {
            let mut terms = one(words);
            for t in &mut terms {
                (t.holds, t.reach) = (!t.holds, t.reach.turned());
            }
            terms
        }
        Some("(") => {
            let terms = any(words);
            words.next_if_eq(&")");
            terms
        }
        Some(name) => {
            let side = words.peek().and_then(|op| match *op {
                "<" => Some(Sides::BEFORE),
                "==" => Some(Sides::EQUAL),
                ">" => Some(Sides::AFTER),
                _ => None,
            });
            let against = side.and_then(|side| {
                words.next();
                Some((side, words.next()?))
            });
            vec![Term {
                name,
                against,
                holds: true,
                reach: Reach::BOTH,
            }]
        }
        None => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each term as `name`, whether it counts as written, and the answers
    /// that settle it.
    fn read(expr: &str) -> Vec<(&str, bool, bool, bool)> {
        (terms(expr).iter())
            .map(|t| (t.name, t.holds, t.reach.yes, t.reach.no))
            .collect()
    }

    #[test]
    fn a_term_is_settled_by_the_answers_its_operators_leave() {
        assert_eq!(read("A"), [("A", true, true, true)]);
        assert_eq!(read("!A"), [("A", false, true, true)]);
        assert_eq!(
            read("A && B"),
            [("A", true, true, false), ("B", true, true, false)]
        );
        assert_eq!(
            read("A || B"),
            [("A", true, false, true), ("B", true, false, true)]
        );
        // False only with both, so `!(A || B)` is true only with neither.
        assert_eq!(
            read("!(A || B) && C"),
            [
                ("A", false, true, false),
                ("B", false, true, false),
                ("C", true, true, false)
            ]
        );
        assert_eq!(
            read("(A && !B) || C"),
            [
                ("A", true, false, false),
                ("B", false, false, false),
                ("C", true, false, true)
            ]
        );
    }

    #[test]
    fn a_comparison_keeps_its_value_inside_parens() {
        let read = terms("FakeFlag && !(Step_FakeSage == Ready)");
        assert_eq!(read[0].against, None);
        assert_eq!(read[1].name, "Step_FakeSage");
        assert_eq!(read[1].against, Some((Sides::EQUAL, "Ready")));
        assert!(!read[1].holds && read[1].reach.yes && !read[1].reach.no);
    }

    #[test]
    fn a_label_after_a_name_is_no_part_of_it() {
        let read = terms("!(#0123abcd (the fake (old) flag) == #4567cdef (on)) || B");
        assert_eq!(read[0].name, "#0123abcd");
        assert_eq!(read[0].against, Some((Sides::EQUAL, "#4567cdef")));
        assert_eq!((read.len(), read[1].name), (2, "B"));
    }

    #[test]
    fn a_term_inside_a_boolexp_another_one_turns_round_is_turned_too() {
        let (inner, outer) = (terms("A || B"), terms("!FakeEither && C"));
        // `!(A || B) && C`: true only with no A.
        let reach = inner[0].reach.through(&outer[0]);
        assert_eq!((reach.yes, reach.no), (true, false));
    }

    #[test]
    fn the_sides_left_out_are_the_ones_the_other_answer_passes() {
        assert_eq!(Sides::AFTER.others().to_string(), "before|equal");
        assert_eq!(Sides::EQUAL.others().to_string(), "before|after");
        let every: Sides = [Sides::BEFORE, Sides::EQUAL, Sides::AFTER]
            .into_iter()
            .collect();
        assert!(!every.asks() && !every.others().asks() && Sides::EQUAL.asks());
    }
}
