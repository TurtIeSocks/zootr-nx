//! The rule language's grammar: a rule parsed into an [`Expr`] of words.
//! [`crate::rules`] resolves them for a seed into a need it meets.

use anyhow::{Context, Result, bail, ensure};

use crate::rule_shapes::NEVER;

/// The prefix of a word that asks a setting.
pub const SETTING: &str = "setting:";

/// The prefix of a word that asks a flag.
pub const FLAG: &str = "flag:";

/// [`FLAG`] as a file writes it, before the flag's hash.
pub const FLAG_HASH: &str = "flag:#";

/// The setting a word asks: `bombchus` of `bombchus=free`.
pub fn setting_id(word: &str) -> &str {
    word.split_once('=').map_or(word, |(id, _)| id)
}

/// A parsed rule, words unresolved.
#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Word(String),
    All(Vec<Expr>),
    Any(Vec<Expr>),
}

/// The rule as a file writes it, with brackets only where they're needed.
impl std::fmt::Display for Expr {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let join = |parts: &[Expr], word: &str, f: &mut std::fmt::Formatter| {
            let parts: Vec<String> = (parts.iter())
                .map(|p| match p {
                    Expr::Word(_) => p.to_string(),
                    _ => format!("({p})"),
                })
                .collect();
            write!(f, "{}", parts.join(word))
        };
        match self {
            Expr::Word(w) => write!(f, "{w}"),
            Expr::All(parts) => join(parts, " and ", f),
            Expr::Any(parts) => join(parts, " or ", f),
        }
    }
}

/// What [`Expr::simplified`] settles a rule to.
enum Folded {
    True,
    False,
    Rule(Expr),
}

impl Expr {
    /// Every word it names, as written, nested groups' too.
    pub fn words(&self) -> impl Iterator<Item = &str> {
        let mut todo = vec![self];
        std::iter::from_fn(move || {
            loop {
                match todo.pop()? {
                    Expr::Word(w) => return Some(w.as_str()),
                    Expr::All(parts) | Expr::Any(parts) => todo.extend(parts.iter().rev()),
                }
            }
        })
    }

    /// [`Expr::words`], to rewrite in place.
    pub fn words_mut(&mut self) -> impl Iterator<Item = &mut String> {
        let mut todo = vec![self];
        std::iter::from_fn(move || {
            loop {
                match todo.pop()? {
                    Expr::Word(w) => return Some(w),
                    Expr::All(parts) | Expr::Any(parts) => todo.extend(parts.iter_mut().rev()),
                }
            }
        })
    }

    /// The rule in its simplest true form: inside an `and` that fixes the
    /// age, `adult` and `child` are settled (the other age is never), an
    /// `and` or `or` nested in its own kind joins it, repeats drop, and an
    /// `or` branch another one's parts all contain is absorbed
    /// (`x or (x and y)` is `x`). None when it always holds, `never` when it
    /// never can.
    pub fn simplified(&self) -> Option<Expr> {
        match self.fold(None) {
            Folded::True => None,
            Folded::False => Some(Expr::Word(NEVER.into())),
            Folded::Rule(e) => Some(e),
        }
    }

    /// `self` knowing the age (`adult` or `child`) the rule around it fixed.
    fn fold(&self, age: Option<&str>) -> Folded {
        let is_age = |w: &str| matches!(w, "adult" | "child");
        match self {
            Expr::Word(w) if is_age(w) => match age {
                Some(a) if a == w => Folded::True,
                Some(_) => Folded::False,
                None => Folded::Rule(self.clone()),
            },
            Expr::Word(w) if w == NEVER => Folded::False,
            Expr::Word(_) => Folded::Rule(self.clone()),
            Expr::All(parts) => {
                let mut inner = age;
                for p in parts {
                    if let Expr::Word(w) = p
                        && is_age(w)
                    {
                        match inner {
                            Some(a) if a != w => return Folded::False,
                            _ => inner = Some(w),
                        }
                    }
                }
                let mut out: Vec<Expr> = Vec::new();
                for p in parts {
                    let at = match p {
                        Expr::Word(w) if is_age(w) => age,
                        _ => inner,
                    };
                    match p.fold(at) {
                        Folded::True => {}
                        Folded::False => return Folded::False,
                        Folded::Rule(Expr::All(more)) => out.extend(more),
                        Folded::Rule(e) => out.push(e),
                    }
                }
                dedup(&mut out);
                Self::grouped(out, true)
            }
            Expr::Any(parts) => {
                let mut out: Vec<Expr> = Vec::new();
                for p in parts {
                    match p.fold(age) {
                        Folded::True => return Folded::True,
                        Folded::False => {}
                        Folded::Rule(Expr::Any(more)) => out.extend(more),
                        Folded::Rule(e) => out.push(e),
                    }
                }
                dedup(&mut out);
                let covers = |p: &Expr, q: &Expr| {
                    let asked = conjuncts(p);
                    conjuncts(q).iter().all(|c| asked.contains(c))
                };
                // Two that cover each other are one: the first stays.
                let covered = |i: usize, p: &Expr| {
                    (out.iter().enumerate())
                        .any(|(j, q)| j != i && covers(p, q) && (j < i || !covers(q, p)))
                };
                let out: Vec<Expr> = (out.iter().enumerate())
                    .filter(|(i, p)| !covered(*i, p))
                    .map(|(_, p)| p.clone())
                    .collect();
                Self::grouped(out, false)
            }
        }
    }

    fn grouped(mut parts: Vec<Expr>, all: bool) -> Folded {
        match parts.len() {
            0 if all => Folded::True,
            0 => Folded::False,
            1 => Folded::Rule(parts.remove(0)),
            _ if all => Folded::Rule(Expr::All(parts)),
            _ => Folded::Rule(Expr::Any(parts)),
        }
    }
}

/// `parts` without a repeat of an earlier one.
fn dedup(parts: &mut Vec<Expr>) {
    let mut seen: Vec<Expr> = Vec::new();
    parts.retain(|p| {
        let new = !seen.contains(p);
        seen.push(p.clone());
        new
    });
}

/// The parts an `or` branch asks all of.
fn conjuncts(e: &Expr) -> Vec<&Expr> {
    match e {
        Expr::All(parts) => parts.iter().collect(),
        _ => vec![e],
    }
}

/// The flag the rule word `word` names, `flag:` and its name or `#hash`,
/// as its GameData hash.
pub fn flag_named(word: &str) -> Option<u32> {
    flag_hash(word.strip_prefix(FLAG)?)
}

/// The hash 8 hex digits spell, as a `#hash` flag writes them.
pub fn flag_hex(hex: &str) -> Option<u32> {
    (hex.len() == 8).then(|| u32::from_str_radix(hex, 16).ok())?
}

/// A flag's GameData hash, from its name or its `#hash`.
pub fn flag_hash(flag: &str) -> Option<u32> {
    match flag.strip_prefix('#') {
        Some(hex) => flag_hex(hex),
        None => Some(ounce_formats::murmur3(flag)),
    }
}

/// What the grammar builds from a rule: an [`Expr`] for logic, or a
/// tree that keeps `N of` whole, as a goal's does for its progress.
pub trait Tree: Sized {
    fn word(word: &str) -> Self;
    fn all(parts: Vec<Self>) -> Self;
    fn any(parts: Vec<Self>) -> Self;
    /// At least `n` of `parts`, which the grammar has checked: `n` is 1 to
    /// their count, and they make at most [`MOST_WAYS`] ways. `group` is
    /// the group's name, when one gave them.
    fn at_least(n: usize, parts: Vec<Self>, group: Option<&str>) -> Self;
    /// How many words it is with every `N of` made into its ways.
    fn words(&self) -> u64;
}

/// An [`Expr`] knows no counts: `N of` is an `or` of every way to pick `N`.
impl Tree for Expr {
    fn word(word: &str) -> Self {
        Expr::Word(word.into())
    }

    fn all(parts: Vec<Self>) -> Self {
        Expr::All(parts)
    }

    fn any(parts: Vec<Self>) -> Self {
        Expr::Any(parts)
    }

    fn at_least(n: usize, parts: Vec<Self>, _: Option<&str>) -> Self {
        let one = |mut parts: Vec<Expr>, group: fn(Vec<Expr>) -> Expr| match parts.len() {
            1 => parts.remove(0),
            _ => group(parts),
        };
        let ways = ways(n, &parts).into_iter().map(|w| one(w, Expr::All));
        one(ways.collect(), Expr::Any)
    }

    fn words(&self) -> u64 {
        match self {
            Expr::Word(_) => 1,
            Expr::All(parts) | Expr::Any(parts) => parts.iter().map(Tree::words).sum(),
        }
    }
}

/// Words a set of `of` parts making `words` between them makes as the
/// ways to pick `n`: each part is in the ways that pick it and `n - 1` of
/// the rest.
pub fn ways_words(n: usize, of: usize, words: u64) -> u64 {
    words.saturating_mul(ways_count(n - 1, of - 1))
}

/// The most ways an `N of` may make. The game's data has no count, so
/// the bridge's program holds every way: `4 of medallions` is 15, `5 of
/// rewards` 126, `6 of songs` 924 (refused).
pub const MOST_WAYS: u64 = 256;
/// The most words a rule may make with its `N of`s made into ways, so an
/// `N of` nested in another can't grow it past what the game's data and
/// logic can hold (`4 of songs` makes 1980).
pub const MOST_WORDS: u64 = 4096;

/// The ways to pick `n` of `parts`, in order.
fn ways<T: Clone>(n: usize, parts: &[T]) -> Vec<Vec<T>> {
    match (n, parts.split_first()) {
        (0, _) => vec![vec![]],
        // Too few left: stop here, or a near-full pick walks every subset.
        _ if n > parts.len() => vec![],
        (_, None) => vec![],
        (_, Some((first, rest))) => {
            let with = ways(n - 1, rest).into_iter().map(|mut w| {
                w.insert(0, first.clone());
                w
            });
            with.chain(ways(n, rest)).collect()
        }
    }
}

/// How many ways [`ways`] makes, without making them: exact up to
/// `u64::MAX`, which stands for any count past it.
fn ways_count(n: usize, of: usize) -> u64 {
    if n > of {
        return 0;
    }
    let mut count: u128 = 1;
    for i in 0..n.min(of - n) as u128 {
        // Exact: the product of `i + 1` numbers in a row divides by `(i + 1)!`.
        count = count * (of as u128 - i) / (i + 1);
        if count > u64::MAX as u128 {
            return u64::MAX;
        }
    }
    count as u64
}

/// The sets `N of` counts in, by name. Each member is a rule word.
pub const GROUPS: [(&str, &[&[&str]]); 7] = [
    ("medallions", &[&MEDALLIONS]),
    ("stones", &[&STONES]),
    ("rewards", &[&STONES, &MEDALLIONS]),
    ("bosses", &[&BOSSES]),
    // Ship counts dungeons as the eight with a boss (`DungeonCount`).
    ("dungeons", &[&BOSSES]),
    ("songs", &[&SONGS]),
    // Bottle slot k is filled once Link holds k bottles.
    ("bottles", &[&BOTTLES]),
];
/// The dogs, which only the Dog Hunt's own goal counts: [`GROUPS`] is what a
/// player's can.
const DOGS: (&str, [&str; 12]) = (
    "dogs",
    [
        "dog:biscuit",
        "dog:mochi",
        "dog:pretzel",
        "dog:maple",
        "dog:pudding",
        "dog:croissant",
        "dog:beans",
        "dog:pickle",
        "dog:dumpling",
        "dog:noodle",
        "dog:waffles",
        "dog:richard",
    ],
);
const STONES: [&str; 3] = [
    "item:kokiri-emerald",
    "item:goron-ruby",
    "item:zora-sapphire",
];
const MEDALLIONS: [&str; 6] = [
    "item:forest-medallion",
    "item:fire-medallion",
    "item:water-medallion",
    "item:shadow-medallion",
    "item:spirit-medallion",
    "item:light-medallion",
];
const BOSSES: [&str; 8] = [
    "beat:gohma",
    "beat:king-dodongo",
    "beat:barinade",
    "beat:phantom-ganon",
    "beat:volvagia",
    "beat:morpha",
    "beat:bongo-bongo",
    "beat:twinrova",
];
const BOTTLES: [&str; 5] = [
    "item:bottle-1",
    "item:bottle-2",
    "item:bottle-3",
    "item:bottle-4",
    "item:bottle-5",
];
const SONGS: [&str; 12] = [
    "item:zeldas-lullaby",
    "item:eponas-song",
    "item:sarias-song",
    "item:suns-song",
    "item:song-of-time",
    "item:song-of-storms",
    "item:minuet-of-forest",
    "item:bolero-of-fire",
    "item:serenade-of-water",
    "item:requiem-of-spirit",
    "item:nocturne-of-shadow",
    "item:prelude-of-light",
];

/// Group `name`'s members, or none when no group has that name.
pub fn group(name: &str) -> Option<Vec<&'static str>> {
    if name == DOGS.0 {
        return Some(DOGS.1.to_vec());
    }
    let (_, parts) = GROUPS.iter().find(|(n, _)| *n == name)?;
    Some(parts.concat())
}

pub fn parse(text: &str) -> Result<Expr> {
    parse_as(text)
}

/// `text` as any [`Tree`].
pub fn parse_as<T: Tree>(text: &str) -> Result<T> {
    let spaced = spaced(text);
    let tokens: Vec<&str> = spaced.split_whitespace().collect();
    let mut at = 0;
    let expr = or(&tokens, &mut at).with_context(|| format!("rule `{text}`"))?;
    ensure!(
        at == tokens.len(),
        "rule `{text}`: unexpected `{}`",
        tokens[at]
    );
    Ok(expr)
}

/// `rule` with its brackets and commas set apart, to split into words.
pub(crate) fn spaced(rule: &str) -> String {
    (rule.replace('(', " ( ").replace(')', " ) ")).replace(',', " , ")
}

fn or<T: Tree>(tokens: &[&str], at: &mut usize) -> Result<T> {
    joined(tokens, at, "or", and, T::any)
}

fn and<T: Tree>(tokens: &[&str], at: &mut usize) -> Result<T> {
    joined(tokens, at, "and", atom, T::all)
}

/// Terms parsed by `term`, separated by `op`. `and` binds tighter than `or`.
fn joined<T>(
    tokens: &[&str],
    at: &mut usize,
    op: &str,
    term: fn(&[&str], &mut usize) -> Result<T>,
    group: fn(Vec<T>) -> T,
) -> Result<T> {
    let mut terms = vec![term(tokens, at)?];
    while tokens.get(*at) == Some(&op) {
        *at += 1;
        terms.push(term(tokens, at)?);
    }
    Ok(if terms.len() == 1 {
        terms.remove(0)
    } else {
        group(terms)
    })
}

fn atom<T: Tree>(tokens: &[&str], at: &mut usize) -> Result<T> {
    let Some(&token) = tokens.get(*at) else {
        bail!("ends early");
    };
    *at += 1;
    match token {
        "(" => {
            let inner = or(tokens, at)?;
            ensure!(tokens.get(*at) == Some(&")"), "missing `)`");
            *at += 1;
            Ok(inner)
        }
        ")" | "and" | "or" | "," | "of" => bail!("unexpected `{token}`"),
        n if tokens.get(*at) == Some(&"of") => {
            *at += 1;
            let n: usize = (n.parse()).with_context(|| format!("`{n} of` needs a number"))?;
            count(n, tokens, at)
        }
        word => Ok(T::word(word)),
    }
}

/// The set after `N of`: a group's name, or rules in brackets between
/// commas.
fn count<T: Tree>(n: usize, tokens: &[&str], at: &mut usize) -> Result<T> {
    let Some(&token) = tokens.get(*at) else {
        bail!("`{n} of` ends early");
    };
    *at += 1;
    let (parts, named) = match token {
        "(" => {
            let mut parts = vec![or(tokens, at)?];
            while tokens.get(*at) == Some(&",") {
                *at += 1;
                parts.push(or(tokens, at)?);
            }
            ensure!(tokens.get(*at) == Some(&")"), "missing `)`");
            *at += 1;
            (parts, None)
        }
        name => {
            let names = GROUPS.map(|(n, _)| n).join(", ");
            let members = (group(name))
                .with_context(|| format!("no group `{name}`: the groups are {names}"))?;
            (members.into_iter().map(T::word).collect(), Some(name))
        }
    };
    let of = parts.len();
    ensure!((1..=of).contains(&n), "`{n} of` {of}: it takes 1 to {of}");
    let count = ways_count(n, of);
    ensure!(
        count <= MOST_WAYS,
        "`{n} of` {of} makes {count} ways, past the most, {MOST_WAYS}"
    );
    let words = ways_words(n, of, parts.iter().map(T::words).sum());
    ensure!(
        words <= MOST_WORDS,
        "`{n} of` {of} makes {words} words, past the most, {MOST_WORDS}"
    );
    Ok(T::at_least(n, parts, named))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rule_settles_the_age_its_branch_fixes() {
        let rule = |t: &str| parse(t).unwrap().simplified().map(|e| e.to_string());
        let want = Some("(adult and longshot) or child".to_string());
        assert_eq!(
            rule("(adult and (child or longshot)) or (child and (child or longshot))"),
            want
        );
        assert_eq!(rule("adult and child"), Some("never".into()));
        assert_eq!(
            rule("adult and (child or hammer)"),
            Some("adult and hammer".into())
        );
    }

    #[test]
    fn an_or_absorbs_a_branch_that_asks_more_than_another() {
        let rule = |t: &str| parse(t).unwrap().simplified().map(|e| e.to_string());
        assert_eq!(rule("bow or (bow and hammer)"), Some("bow".into()));
        assert_eq!(rule("bow or hammer or bow"), Some("bow or hammer".into()));
        assert_eq!(rule("adult and (adult or hammer)"), Some("adult".into()));
        let either_way = rule("(bow and hammer) or (hammer and bow)");
        assert_eq!(either_way, Some("bow and hammer".into()));
    }

    fn w(s: &str) -> Expr {
        Expr::Word(s.into())
    }

    #[test]
    fn and_binds_tighter_than_or() {
        assert_eq!(
            parse("a or b and c").unwrap(),
            Expr::Any(vec![w("a"), Expr::All(vec![w("b"), w("c")])])
        );
        assert_eq!(
            parse("(a or b) and c").unwrap(),
            Expr::All(vec![Expr::Any(vec![w("a"), w("b")]), w("c")])
        );
        assert_eq!(parse("  a  ").unwrap(), w("a"));
    }

    #[test]
    fn n_of_is_every_way_to_pick_n() {
        assert_eq!(
            parse("2 of (a, b or c, d)").unwrap(),
            Expr::Any(vec![
                Expr::All(vec![w("a"), Expr::Any(vec![w("b"), w("c")])]),
                Expr::All(vec![w("a"), w("d")]),
                Expr::All(vec![Expr::Any(vec![w("b"), w("c")]), w("d")]),
            ])
        );
        assert_eq!(parse("1 of (a, b)").unwrap(), parse("a or b").unwrap());
        assert_eq!(parse("2 of (a, b)").unwrap(), parse("a and b").unwrap());
        assert_eq!(parse("1 of (a)").unwrap(), w("a"));
        assert_eq!(
            parse("x and 1 of (a, b)").unwrap(),
            Expr::All(vec![w("x"), Expr::Any(vec![w("a"), w("b")])])
        );
    }

    #[test]
    fn a_group_counts_its_members() {
        let Expr::Any(ways) = parse("4 of medallions").unwrap() else {
            panic!("not an or")
        };
        assert_eq!(ways.len(), 15);
        assert_eq!(
            parse("3 of stones")
                .unwrap()
                .to_string()
                .matches(':')
                .count(),
            3
        );
        assert_eq!(group("rewards").unwrap().len(), 9);
        assert_eq!(group("dungeons"), group("bosses"));
        assert_eq!(ways_count(5, 9), 126);
        assert_eq!(ways_count(6, 12), 924);
        assert_eq!(ways_count(9, 9), 1);
        assert_eq!(ways_count(190, 200), 22_451_004_309_013_280);
        assert_eq!(
            ways_count(100, 200),
            u64::MAX,
            "past u64, never wrapped small"
        );
    }

    #[test]
    fn a_bad_n_of_says_what_is_wrong() {
        let err = |t: &str| format!("{:#}", parse(t).unwrap_err());
        assert!(
            err("6 of songs").contains("924 ways"),
            "{}",
            err("6 of songs")
        );
        assert!(err("7 of medallions").contains("takes 1 to 6"));
        assert!(err("0 of (a, b)").contains("takes 1 to 2"));
        assert!(err("2 of trinkets").contains("no group `trinkets`"));
        assert!(err("x of (a, b)").contains("needs a number"));
        // Each level doubles the words, so the cap stops it, not memory.
        let nested = (0..40).fold("a".to_string(), |r, _| format!("2 of ({r}, a, b)"));
        assert!(
            err(&nested).contains("words, past the most"),
            "{}",
            err(&nested)
        );
        let many: Vec<String> = (0..200).map(|i| format!("w{i}")).collect();
        let huge = err(&format!("190 of ({})", many.join(", ")));
        assert!(huge.contains("ways, past the most"), "{huge}");
        let all: Vec<String> = (0..60).map(|i| format!("w{i}")).collect();
        let full = parse(&format!("60 of ({})", all.join(", "))).unwrap();
        let words = all.iter().map(|w| Expr::Word(w.clone()));
        assert_eq!(full, Expr::All(words.collect()));
        for bad in ["2 of", "2 of (a, b", "of a", "a , b", "2 of (a,)"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn bad_rules_fail() {
        for bad in ["", "a or", "(a", "a)", "a b", "and a", "()"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }
}
