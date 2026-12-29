//! Goals: what Link has done, written once in the rule language and read
//! three ways. The game reads a goal as a BoolExp program, logic as a
//! [`Need`], and the app and the test setups as [`GoalProgress`]. See
//! `docs/superpowers/specs/2026-11-24-goals-engine-design.md`.
//!
//! A goal takes `item:` words (`item:gold-skulltula-token*50`), `beat:`
//! words, `and`, `or`, brackets and `N of` a group or a bracketed list
//! (`4 of medallions`, `2 of (beat:gohma, item:lens-of-truth)`). Any other
//! word is refused: each needs a reading in all three.

mod cards;
mod counted;
mod strip;
mod words;

use std::collections::HashMap;
use std::fmt;

use crate::lang::{self, Tree};
use anyhow::{Context, Result, bail, ensure};
use ounce_formats::murmur3;
use serde::Serialize;

use crate::dog_spots;
use crate::gamedata::{GameData, Op, got_key};
use crate::known::{ItemName, Name, flag};
use crate::rules::{Book, Ctx, Expr, Need};
use crate::vocab::{self, Beat, Item};
use zootr_ids::dogs::Dog;

/// The most words a goal may make ([`Goal::size`]).
pub use crate::lang::MOST_WORDS;
pub use cards::{
    GoalCard, Group, MOST_CARDS, Opened, STEPPED, cards, rule_item, text as cards_text,
};
pub use strip::{Gate, GoalLine, SeedGoal, Strip, check_custom};
pub use words::{Word, words};

/// A goal, parsed.
#[derive(Clone, Debug, PartialEq)]
pub struct Goal {
    text: String,
    part: Part,
    /// The goal with each `N of` as every way to pick `N`, as the game's
    /// program and logic read it.
    expr: Expr,
}

/// A goal as written, `N of` kept whole for its progress.
#[derive(Clone, Debug, PartialEq)]
enum Part {
    Word(String),
    All(Vec<Part>),
    Any(Vec<Part>),
    AtLeast {
        n: usize,
        parts: Vec<Part>,
        group: Option<String>,
    },
}

impl Tree for Part {
    fn word(word: &str) -> Self {
        Part::Word(word.into())
    }

    fn all(parts: Vec<Self>) -> Self {
        Part::All(parts)
    }

    fn any(parts: Vec<Self>) -> Self {
        Part::Any(parts)
    }

    fn at_least(n: usize, parts: Vec<Self>, group: Option<&str>) -> Self {
        let group = group.map(String::from);
        Part::AtLeast { n, parts, group }
    }

    fn words(&self) -> u64 {
        match self {
            Part::Word(_) => 1,
            Part::All(parts) | Part::Any(parts) => parts.iter().map(Tree::words).sum(),
            Part::AtLeast { n, parts, .. } => {
                let words = parts.iter().map(Tree::words).sum();
                lang::ways_words(*n, parts.len(), words)
            }
        }
    }
}

/// The part as a goal writes it, a group by its name.
impl fmt::Display for Part {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let list = |parts: &[Part], between: &str| {
            let each = parts.iter().map(|p| match p {
                Part::Word(_) | Part::AtLeast { .. } => p.to_string(),
                _ => format!("({p})"),
            });
            each.collect::<Vec<_>>().join(between)
        };
        match self {
            Part::Word(w) => write!(f, "{w}"),
            Part::All(parts) => write!(f, "{}", list(parts, " and ")),
            Part::Any(parts) => write!(f, "{}", list(parts, " or ")),
            Part::AtLeast {
                n, group: Some(g), ..
            } => write!(f, "{n} of {g}"),
            Part::AtLeast { n, parts, .. } => write!(f, "{n} of ({})", list(parts, ", ")),
        }
    }
}

impl Part {
    /// The part in plain words, as the app shows it: `Any 4 of the 6
    /// medallions, and Bongo Bongo beaten`. A count it asks for never
    /// reads as one Link holds: all of a group is `All 6 medallions`.
    fn reads(&self) -> String {
        let list = |parts: &[Part], last: &str| {
            let each: Vec<String> = (parts.iter())
                .map(|p| match p {
                    Part::All(_) | Part::Any(_) => format!("({})", p.reads()),
                    _ => p.reads(),
                })
                .collect();
            match each.split_last() {
                Some((end, rest)) if !rest.is_empty() => {
                    format!("{}, {last} {end}", rest.join(", "))
                }
                _ => each.concat(),
            }
        };
        match self {
            Part::Word(w) => reads(w),
            Part::All(parts) => list(parts, "and"),
            Part::Any(parts) => list(parts, "or"),
            Part::AtLeast {
                n,
                parts,
                group: Some(g),
            } => match *n == parts.len() {
                true => format!("All {n} {g}"),
                false => format!("Any {n} of the {} {g}", parts.len()),
            },
            Part::AtLeast { n, parts, .. } => match *n == parts.len() {
                true => format!("All of: {}", list(parts, "and")),
                false => format!("Any {n} of: {}", list(parts, "and")),
            },
        }
    }

    fn words<'a>(&'a self, out: &mut Vec<&'a str>) {
        match self {
            Part::Word(w) => out.push(w),
            Part::All(parts) | Part::Any(parts) | Part::AtLeast { parts, .. } => {
                parts.iter().for_each(|p| p.words(out))
            }
        }
    }
}

/// What a word reads in the game: a Bool that holds when true, or an Int
/// that holds above a number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Term {
    pub hash: u32,
    /// The Int must be above this, or none for a Bool.
    pub above: Option<i64>,
}

impl Term {
    fn op(self) -> Op {
        match self.above {
            Some(n) => Op::IntAbove(self.hash, n),
            None => Op::Bool(self.hash),
        }
    }

    /// Whether `now`, the value the game holds, meets the term.
    fn met(self, now: &str) -> Result<bool> {
        Ok(match self.above {
            Some(n) => {
                now.parse::<i64>()
                    .with_context(|| format!("`{now}` isn't a number"))?
                    > n
            }
            None => now == "true",
        })
    }

    /// What the term asks for, as a player counts it.
    fn want(self) -> String {
        match self.above {
            Some(n) => (n + 1).to_string(),
            None => "true".into(),
        }
    }
}

/// A boss's defeat, which the game keeps as `count > 0`.
fn defeat(boss: Beat) -> &'static Name {
    match boss {
        Beat::Gohma => flag::HAVE_DEFEATED_ENEMY_ENEMY_DUNGEON_BOSS_GOHMA,
        Beat::KingDodongo => flag::HAVE_DEFEATED_ENEMY_ENEMY_DUNGEON_BOSS_DODONGO,
        Beat::Barinade => flag::HAVE_DEFEATED_ENEMY_ENEMY_DUNGEON_BOSS_BARINADE,
        Beat::PhantomGanon => flag::HAVE_DEFEATED_ENEMY_ENEMY_DUNGEON_BOSS_PHANTOM_GANON,
        Beat::Volvagia => flag::HAVE_DEFEATED_ENEMY_ENEMY_DUNGEON_BOSS_VOLVAGIA,
        Beat::Morpha => flag::HAVE_DEFEATED_ENEMY_ENEMY_DUNGEON_BOSS_MORPHA,
        Beat::BongoBongo => flag::HAVE_DEFEATED_ENEMY_ENEMY_DUNGEON_BOSS_BONGO_BONGO,
        Beat::Twinrova => flag::HAVE_DEFEATED_ENEMY_ENEMY_DUNGEON_BOSS_TWINROVA,
    }
}

/// A program that never holds, for a goal a seed leaves off: `x and not
/// x`, of a Bool every save has.
pub fn never(gd: &GameData) -> Result<Vec<Op>> {
    let x = Op::read(gd, flag::SEQUENCE_IS_CHILDHOOD)?;
    Ok(vec![x, x, Op::Not, Op::And])
}

/// The goal's progress, read from the game or a save.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct GoalProgress {
    pub met: bool,
    /// Each part the goal's top `and` joins, or the goal as one part.
    /// Empty when the goal is an `or`.
    pub parts: Vec<GoalMark>,
    /// When the goal is an `or`, each way it can be met, closest first:
    /// the most of its parts met.
    pub ways: Vec<GoalProgress>,
}

/// One part of a goal's [`GoalProgress`].
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct GoalMark {
    pub label: String,
    /// The label in plain words ([`Goal::reads`]).
    pub reads: String,
    /// The value it holds: an item's count, `true`, or how many of an `N
    /// of` hold. None for an `or` or an `and` inside a part.
    pub now: Option<String>,
    /// What it asks for: the count, `true`, or the `N` of an `N of`.
    pub want: Option<String>,
    pub met: bool,
    /// Why it couldn't be read. The other parts still are.
    pub error: Option<String>,
}

impl Goal {
    /// `text` as a goal, or the first thing wrong with it.
    pub fn parse(text: &str) -> Result<Self> {
        let part: Part = lang::parse_as(text)?;
        let mut words = Vec::new();
        part.words(&mut words);
        for word in words {
            check(word).with_context(|| format!("goal `{text}`"))?;
        }
        Ok(Goal {
            text: text.trim().into(),
            part,
            expr: lang::parse(text)?,
        })
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// Whether it names `word`, counted or not.
    pub fn names(&self, word: &str) -> bool {
        let mut words = Vec::new();
        self.part.words(&mut words);
        let uncounted = |w: &str| w.split_once('*').map_or(w, |(w, _)| w) == word;
        words.into_iter().any(uncounted)
    }

    /// Whether it counts dogs, as only the Dog Hunt's own does.
    fn finds_dogs(&self) -> bool {
        let mut words = Vec::new();
        self.part.words(&mut words);
        words.iter().any(|w| w.starts_with("dog:"))
    }

    /// The goal in plain words: `Any 4 of the 6 medallions, and Bongo
    /// Bongo beaten`.
    pub fn reads(&self) -> String {
        self.part.reads()
    }

    /// The words the goal makes with each `N of` made into its ways, which
    /// may be at most [`lang::MOST_WORDS`].
    pub fn size(&self) -> u64 {
        Tree::words(&self.part)
    }

    /// The goal as a BoolExp program over what the game stores.
    pub fn program(&self, gd: &GameData) -> Result<Vec<Op>> {
        let mut out = Vec::new();
        ops(&self.expr, &mut |w| terms(gd, w), &mut out)?;
        Ok(out)
    }

    /// What logic asks of Link for the goal.
    pub fn need(&self, book: &Book, ctx: &Ctx) -> Result<Need> {
        need(&self.expr, book, ctx)
    }

    /// The goal's progress, each value read with `read(hash)`.
    pub fn eval(&self, gd: &GameData, read: impl FnMut(u32) -> Result<String>) -> GoalProgress {
        self.progress(|w| terms(gd, w), read)
    }

    /// [`Self::eval`] with each word's term from `term`.
    fn progress(
        &self,
        term: impl Fn(&str) -> Result<Vec<Term>>,
        mut read: impl FnMut(u32) -> Result<String>,
    ) -> GoalProgress {
        let mut seen: HashMap<String, Result<Vec<(Term, String)>>> = HashMap::new();
        let mut look = |word: &str| -> Result<Vec<(Term, String)>> {
            let found = seen.entry(word.into()).or_insert_with(|| {
                let each = term(word)?.into_iter();
                each.map(|t| Ok((t, read(t.hash)?))).collect()
            });
            let found = found.as_mut().map_err(|e| format!("{word}: {e:#}"));
            found.map(|f| f.clone()).map_err(anyhow::Error::msg)
        };
        let Part::Any(ways) = &self.part else {
            return way(&self.part, &mut look);
        };
        let mut ways: Vec<GoalProgress> = ways.iter().map(|p| way(p, &mut look)).collect();
        let near = |w: &GoalProgress| {
            let met = w.parts.iter().filter(|m| m.met).count();
            met as f64 / w.parts.len().max(1) as f64
        };
        ways.sort_by(|a, b| near(b).total_cmp(&near(a)));
        GoalProgress {
            met: ways.iter().any(|w| w.met),
            parts: vec![],
            ways,
        }
    }
}

/// The words an item's id spells without their apostrophe.
const POSSESSIVE: [&str; 8] = [
    "zeldas", "eponas", "sarias", "suns", "ganons", "dins", "farores", "nayrus",
];

/// Goal word `word` in plain words: `item:gold-skulltula-token*50` is
/// `50 Gold Skulltula Tokens`, `beat:gohma` is `Gohma beaten`.
fn reads(word: &str) -> String {
    let title = |id: &str| {
        let each = id.split('-').enumerate().map(|(i, w)| match w {
            "of" | "the" | "and" if i > 0 => w.to_string(),
            _ if POSSESSIVE.contains(&w) => {
                format!("{}{}'s", w[..1].to_uppercase(), &w[1..w.len() - 1])
            }
            _ => w[..1].to_uppercase() + &w[1..],
        });
        each.collect::<Vec<_>>().join(" ")
    };
    match word.split_once(':') {
        Some(("beat", boss)) => format!("{} beaten", title(boss)),
        Some(("dog", dog)) => format!("{} found", title(dog)),
        Some((_, id)) => match id.split_once('*') {
            Some((id, n)) if n != "1" => {
                let many = title(id);
                match many.ends_with('s') {
                    true => format!("{n} {many}"),
                    false => format!("{n} {many}s"),
                }
            }
            Some((id, _)) => title(id),
            None => title(id),
        },
        None => word.into(),
    }
}

/// The game id `word` names, counted as written: a rule word's, or for an
/// item the rules have no word for, the starting inventory word's actor
/// (`item:keaton-mask`), which logic reads by that id.
fn id(word: &str) -> Result<String> {
    vocab::id(word).or_else(|e| {
        let (base, n) = word
            .split_once('*')
            .map_or((word, None), |(b, n)| (b, Some(n)));
        let start = base.strip_prefix("item:").and_then(|w| {
            let actor = Item::from_word(w)?.slot()?;
            crate::rules::names_held(actor.get()).then(|| actor.get())
        });
        let Some(actor) = start else { return Err(e) };
        Ok(n.map_or_else(|| actor.to_owned(), |n| format!("{actor}*{n}")))
    })
}

/// What logic asks of Link for `expr`, each word by the game id it names
/// ([`id`]) or as [`counted`] counts it.
fn need(expr: &Expr, book: &Book, ctx: &Ctx) -> Result<Need> {
    let each = |exprs: &[Expr]| -> Result<Vec<Need>> {
        exprs.iter().map(|e| need(e, book, ctx)).collect()
    };
    match expr {
        Expr::All(exprs) => Ok(Need::All(each(exprs)?)),
        Expr::Any(exprs) => Ok(Need::Any(each(exprs)?)),
        Expr::Word(word) => match (counted::counted(word), word.strip_prefix("dog:")) {
            (Some(c), _) => Ok(c.need()),
            (_, Some(word)) => Ok(Need::Flag(dog_spots::found(dog(word)?))),
            _ => book.need(&Expr::Word(id(word)?), ctx),
        },
    }
}

/// Why `word` can't be a goal's, if it can't.
fn check(word: &str) -> Result<()> {
    if lang::group(word).is_some() {
        bail!("`{word}` is a group: count it, as `N of {word}`");
    }
    if let Some((_, n)) = word.split_once('*') {
        ensure!(
            n.parse::<u16>().is_ok_and(|n| n > 0),
            "`{word}` has a bad count"
        );
    }
    if counted::counted(word).is_some() {
        return Ok(());
    }
    match word.split_once(':') {
        Some(("item", _)) => {
            let id = id(word)?;
            let (actor, n) = id.split_once('*').unzip();
            let actor = actor.unwrap_or(id.as_str());
            ensure!(
                n.is_none() || crate::progressive::named(actor).is_none(),
                "`{word}` is one level of an upgrade line: it takes no count"
            );
            Ok(())
        }
        Some(("beat", word)) => boss(word).map(drop),
        Some(("dog", word)) => dog(word).map(drop),
        _ => bail!("`{word}` isn't a goal word: a goal takes `item:` and `beat:` words"),
    }
}

/// The boss a goal's `beat:<word>` names.
fn boss(word: &str) -> Result<Beat> {
    Beat::from_word(word).with_context(|| format!("no boss `beat:{word}`"))
}

/// The dog a goal's `dog:<word>` names.
fn dog(word: &str) -> Result<Dog> {
    Dog::from_word(word).with_context(|| format!("no dog `dog:{word}`"))
}

/// What `word`, which [`check`] passed, reads in the game.
fn term(gd: &GameData, word: &str) -> Result<Term> {
    if let Some(c) = counted::counted(word) {
        return c.term(gd, word);
    }
    if let Some(word) = word.strip_prefix("dog:") {
        return Ok(Term {
            hash: murmur3(dog(word)?.found()),
            above: None,
        });
    }
    if let Some(word) = word.strip_prefix("beat:") {
        let name = defeat(boss(word)?);
        let hash = murmur3(name);
        let [count] = gd.exp_inputs(hash)[..] else {
            bail!("{name} doesn't read one count");
        };
        let want = format!("{} > 0", gd.name(count));
        ensure!(
            gd.expr_of(hash)?.as_deref() == Some(want.as_str()),
            "{name} isn't `{want}`"
        );
        return Ok(Term {
            hash: count,
            above: Some(0),
        });
    }
    let id = id(word)?;
    let (item, n) = match id.split_once('*') {
        Some((item, n)) => (item, n.parse::<i64>()?),
        None => (id.as_str(), 1),
    };
    held_term(gd, word, &ItemName::of(item), n)
}

/// What `word` reads in the game: it holds when any of the terms does. A
/// level of an upgrade line holds when it or any level above it is held,
/// each level read by its own actor.
pub fn terms(gd: &GameData, word: &str) -> Result<Vec<Term>> {
    let id = (word.starts_with("item:") && counted::counted(word).is_none())
        .then(|| id(word))
        .transpose()?;
    let line = id
        .as_deref()
        .and_then(|id| Some((id, crate::progressive::named(id)?)));
    let Some((id, line)) = line else {
        return Ok(vec![term(gd, word)?]);
    };
    let at = (line.levels.iter())
        .position(|&(d, p)| *d == *id || *p == *id)
        .with_context(|| format!("`{word}` isn't a level of {}", line.label))?;
    (line.levels[at..].iter())
        .map(|&(_, held)| held_term(gd, word, held, 1))
        .collect()
}

/// How the game says Link holds `n` of `item`, for `word`.
fn held_term(gd: &GameData, word: &str, item: &ItemName, n: i64) -> Result<Term> {
    // The pool's name for an item can differ from the one Link holds (the
    // Lens of Truth's), which alone has the count or the flag.
    let held = crate::starting::cell_actor(item);
    for actor in std::iter::once(item).chain(held) {
        if let Some(hash) = crate::gamedata::stock(gd, actor)? {
            return Ok(Term {
                hash,
                above: Some(n - 1),
            });
        }
        if crate::gamedata::has_got_flag(gd, actor) {
            ensure!(n == 1, "`{word}`: the game only says whether Link has it");
            return Ok(Term {
                hash: got_key(actor),
                above: None,
            });
        }
    }
    bail!("`{word}` has no count and no get flag in the game's data")
}

/// `expr`'s program, appended to `out`, each word's term from `term`.
fn ops(
    expr: &Expr,
    term: &mut impl FnMut(&str) -> Result<Vec<Term>>,
    out: &mut Vec<Op>,
) -> Result<()> {
    let (parts, join) = match expr {
        Expr::Word(w) => {
            for (i, t) in term(w)?.into_iter().enumerate() {
                out.push(t.op());
                if i > 0 {
                    out.push(Op::Or);
                }
            }
            return Ok(());
        }
        Expr::All(parts) => (parts, Op::And),
        Expr::Any(parts) => (parts, Op::Or),
    };
    for (i, part) in parts.iter().enumerate() {
        ops(part, term, out)?;
        if i > 0 {
            out.push(join);
        }
    }
    Ok(())
}

/// A word's term and the value the game holds for it.
type Look<'a> = dyn FnMut(&str) -> Result<Vec<(Term, String)>> + 'a;

/// Whether a word holds, its value and what it asks: a word of one term
/// as that term counts it, a level of a line as whether it's held.
fn word_mark(word: &str, look: &mut Look) -> Result<(bool, Option<String>, Option<String>)> {
    let read = look(word)?;
    if let [(t, now)] = &read[..] {
        return Ok((t.met(now)?, Some(now.clone()), Some(t.want())));
    }
    let met = read.iter().try_fold(false, |any, (t, now)| {
        Ok::<_, anyhow::Error>(any || t.met(now)?)
    })?;
    Ok((met, Some(met.to_string()), Some("true".into())))
}

/// One way to meet a goal: each part its top `and` joins, or itself.
fn way(part: &Part, look: &mut Look) -> GoalProgress {
    let tops = match part {
        Part::All(parts) => parts.iter().collect(),
        part => vec![part],
    };
    let parts: Vec<GoalMark> = (tops.into_iter()).map(|p| mark(p, look)).collect();
    GoalProgress {
        met: parts.iter().all(|m| m.met),
        parts,
        ways: vec![],
    }
}

/// `part`'s mark: a word shows its value, an `N of` how many hold.
fn mark(part: &Part, look: &mut Look) -> GoalMark {
    let read = match part {
        Part::Word(w) => word_mark(w, look),
        Part::AtLeast { n, parts, .. } => each(parts, look).map(|each| {
            let have = each.iter().filter(|&&h| h).count();
            (have >= *n, Some(have.to_string()), Some(n.to_string()))
        }),
        _ => held(part, look).map(|met| (met, None, None)),
    };
    let (label, reads) = (part.to_string(), part.reads());
    match read {
        Ok((met, now, want)) => GoalMark {
            label,
            reads,
            now,
            want,
            met,
            error: None,
        },
        Err(e) => GoalMark {
            label,
            reads,
            now: None,
            want: None,
            met: false,
            error: Some(format!("{e:#}")),
        },
    }
}

/// Whether `part` holds.
fn held(part: &Part, look: &mut Look) -> Result<bool> {
    Ok(match part {
        Part::Word(w) => word_mark(w, look)?.0,
        Part::All(parts) => each(parts, look)?.into_iter().all(|h| h),
        Part::Any(parts) => each(parts, look)?.into_iter().any(|h| h),
        Part::AtLeast { n, parts, .. } => {
            each(parts, look)?.into_iter().filter(|&h| h).count() >= *n
        }
    })
}

/// Whether each of `parts` holds.
fn each(parts: &[Part], look: &mut Look) -> Result<Vec<bool>> {
    parts.iter().map(|p| held(p, look)).collect()
}

#[cfg(test)]
mod tests {

    use super::*;
    use crate::game::dev_dump;
    use crate::gamedata::{add_exps, got_flag, stock_flag};
    use crate::rules::Have;
    use crate::settings::{NewGame, Settings};
    use crate::world::Era;

    const BOSSES: &str =
        "beat:gohma and 2 of (beat:morpha, beat:twinrova or beat:volvagia, beat:barinade)";

    /// Each word an Int at its own hash, held at `beaten`'s words.
    fn progress(goal: &str, beaten: &[&str], unread: &[&str]) -> GoalProgress {
        let hash = |w: &str| murmur3(w);
        let term = |w: &str| {
            Ok(vec![Term {
                hash: hash(w),
                above: Some(0),
            }])
        };
        let read = |h: u32| {
            if unread.iter().any(|w| hash(w) == h) {
                bail!("FakeConnection lost");
            }
            Ok(u8::from(beaten.iter().any(|w| hash(w) == h)).to_string())
        };
        Goal::parse(goal).unwrap().progress(term, read)
    }

    /// A count of none would be met from the start, and one past what the
    /// game stores wraps round.
    #[test]
    fn a_count_of_none_or_past_all_is_refused() {
        let words = [
            counted::HEARTS,
            crate::settings::PIECE_WORD,
            "item:gold-skulltula-token",
        ];
        for word in words {
            assert!(Goal::parse(&format!("{word}*3")).is_ok(), "{word}");
            for n in ["0", "-1", "1000000000", "", "three"] {
                let text = format!("{word}*{n}");
                assert!(Goal::parse(&text).is_err(), "{text}");
            }
        }
    }

    #[test]
    fn each_form_parses_and_a_group_keeps_its_name() {
        let goal = Goal::parse(" 2 of (beat:gohma, beat:morpha) and 1 of bosses ").unwrap();
        assert_eq!(
            goal.text(),
            "2 of (beat:gohma, beat:morpha) and 1 of bosses"
        );
        assert_eq!(
            goal.part.to_string(),
            "2 of (beat:gohma, beat:morpha) and 1 of bosses"
        );
        assert_eq!(
            Goal::parse("beat:gohma or beat:morpha")
                .unwrap()
                .part
                .to_string(),
            "beat:gohma or beat:morpha"
        );
    }

    #[test]
    fn a_word_without_a_game_reading_is_refused_by_name() {
        let err = |t: &str| format!("{:#}", Goal::parse(t).unwrap_err());
        assert!(
            err("bow").contains("`bow` isn't a goal word"),
            "{}",
            err("bow")
        );
        assert!(err("beat:gohma and adult").contains("`adult`"));
        assert!(err("setting:open-forest").contains("`setting:open-forest`"));
        assert!(err("medallions").contains("count it, as `N of medallions`"));
        assert!(err("beat:ganon").contains("no boss `beat:ganon`"));
        assert!(err("6 of songs").contains("924 ways"));
    }

    #[test]
    fn a_level_of_an_upgrade_line_takes_no_count() {
        needs_names!();
        Goal::parse("item:hookshot and item:longshot").unwrap();
        let err = format!("{:#}", Goal::parse("item:hookshot*2").unwrap_err());
        assert!(err.contains("takes no count"), "{err}");
    }

    #[test]
    fn a_goal_reads_in_plain_words() {
        let reads = |t: &str| Goal::parse(t).unwrap().reads();
        assert_eq!(
            reads("4 of medallions and beat:bongo-bongo"),
            "Any 4 of the 6 medallions, and Bongo Bongo beaten"
        );
        assert_eq!(
            reads("item:gold-skulltula-token*50"),
            "50 Gold Skulltula Tokens"
        );
        assert_eq!(
            reads("item:zeldas-lullaby or item:song-of-time or beat:gohma"),
            "Zelda's Lullaby, Song of Time, or Gohma beaten"
        );
        assert_eq!(
            reads("2 of (beat:gohma, beat:barinade, item:light-arrows)"),
            "Any 2 of: Gohma beaten, Barinade beaten, and Light Arrows"
        );
        assert_eq!(reads("6 of medallions"), "All 6 medallions");
        assert_eq!(reads(zootr_ids::dogs::HUNTED), "All 12 dogs");
    }

    #[test]
    fn an_or_shows_each_way_closest_first() {
        let p = progress(
            "(beat:gohma and beat:morpha) or (beat:barinade and beat:twinrova and beat:bongo-bongo)",
            &["beat:twinrova", "beat:barinade"],
            &[],
        );
        assert!(!p.met && p.parts.is_empty());
        let met = |w: &GoalProgress| w.parts.iter().filter(|m| m.met).count();
        assert_eq!((p.ways.len(), met(&p.ways[0]), met(&p.ways[1])), (2, 2, 0));
        assert_eq!(p.ways[0].parts[0].label, "beat:barinade");
        let p = progress("beat:gohma or beat:morpha", &["beat:morpha"], &[]);
        assert!(p.met && p.ways[0].met);
    }

    #[test]
    fn progress_shows_each_part_and_an_n_of_as_have_of_n() {
        let p = progress(BOSSES, &["beat:gohma", "beat:volvagia"], &[]);
        assert!(!p.met);
        assert_eq!(p.parts.len(), 2);
        let (gohma, two) = (&p.parts[0], &p.parts[1]);
        assert_eq!(gohma.label, "beat:gohma");
        assert!(gohma.met);
        assert_eq!(
            (gohma.now.as_deref(), gohma.want.as_deref()),
            (Some("1"), Some("1"))
        );
        assert_eq!(
            two.label,
            "2 of (beat:morpha, (beat:twinrova or beat:volvagia), beat:barinade)"
        );
        assert_eq!(
            (two.now.as_deref(), two.want.as_deref()),
            (Some("1"), Some("2"))
        );
        assert!(!two.met);
        let all = ["beat:gohma", "beat:volvagia", "beat:barinade"];
        assert!(progress(BOSSES, &all, &[]).met);
    }

    #[test]
    fn an_unreadable_word_marks_its_part_not_the_whole_goal() {
        let p = progress(BOSSES, &["beat:gohma"], &["beat:barinade"]);
        assert!(!p.met);
        assert!(p.parts[0].met && p.parts[0].error.is_none());
        let err = p.parts[1].error.as_deref().unwrap();
        assert!(err.contains("beat:barinade: FakeConnection lost"), "{err}");
    }

    #[test]
    fn a_goal_of_one_part_is_one_mark() {
        let p = progress(
            "2 of (beat:gohma, beat:morpha, beat:barinade)",
            &["beat:morpha"],
            &[],
        );
        assert!(!p.met);
        assert_eq!(p.parts.len(), 1);
        assert_eq!(p.parts[0].now.as_deref(), Some("1"));
    }

    #[test]
    fn the_program_joins_every_way_of_an_n_of() {
        let goal =
            Goal::parse("beat:gohma and 2 of (beat:morpha, beat:twinrova, beat:barinade)").unwrap();
        let mut out = Vec::new();
        let mut term = |w: &str| {
            Ok(vec![Term {
                hash: murmur3(w),
                above: None,
            }])
        };
        ops(&goal.expr, &mut term, &mut out).unwrap();
        let count = |op: Op| out.iter().filter(|&&o| o == op).count();
        // Three ways of two under an or, beside Gohma under an and.
        assert_eq!((count(Op::Or), count(Op::And)), (2, 4));
        assert_eq!(out.len(), 1 + 6 + 2 + 4);
        assert_eq!(out[0], Op::Bool(murmur3(b"beat:gohma")));
    }

    #[test]
    fn a_level_holds_with_it_or_any_level_above_it() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let read = |word: &str| terms(&gd, word).unwrap();
        let (hookshot, longshot) = (read("item:hookshot"), read("item:longshot"));
        assert_eq!(hookshot.len(), 2);
        assert_eq!(hookshot[1..], longshot[..]);
        let goal = Goal::parse("item:hookshot").unwrap();
        let held = |h: u32| Ok(if h == longshot[0].hash { "1" } else { "0" }.to_string());
        let p = goal.progress(|w| terms(&gd, w), held);
        assert!(p.met, "{p:?}");
    }

    #[test]
    fn the_program_renders_back_from_the_game_data() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let goal = Goal::parse("2 of medallions and beat:gohma and item:zeldas-lullaby").unwrap();
        let name = "ZootrFakeGoal".to_string();
        let mut edited = GameData::edited(&romfs, |root| {
            add_exps(root, &[(name.clone(), goal.program(&gd).unwrap())])
        })
        .unwrap();
        let medal = crate::rules::MEDALLIONS[0];
        let stock = stock_flag(medal);
        let song = got_flag(Item::ZeldasLullaby.held().unwrap());
        [&stock, &song].iter().for_each(|n| edited.learn(n));
        let text = edited.expr(&name).unwrap().unwrap();
        assert!(text.contains(&format!("{stock} > 0")), "{text}");
        let gohma = term(&gd, "beat:gohma").unwrap();
        assert!(text.contains(&format!("#{:08x} > 0", gohma.hash)), "{text}");
        assert!(text.ends_with(&song), "{text}");
        assert_eq!(text.matches("||").count(), 14, "15 ways: {text}");
    }

    #[test]
    fn a_token_count_reads_its_stock_above_one_less() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let t = term(&gd, "item:gold-skulltula-token*50").unwrap();
        assert_eq!(t.above, Some(49));
        assert_eq!(t.want(), "50");
        assert!(t.met("50").unwrap() && !t.met("49").unwrap());
        let song = term(&gd, "item:zeldas-lullaby").unwrap();
        assert_eq!(song.above, None);
        let err = format!("{:#}", term(&gd, "item:zeldas-lullaby*2").unwrap_err());
        assert!(err.contains("only says whether"), "{err}");
    }

    #[test]
    fn logic_needs_the_goal_as_written() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let ctx = Ctx::unrolled(&NewGame::from_settings(&Settings::default()).unwrap());
        let need = Goal::parse("2 of (beat:gohma, beat:morpha, beat:twinrova)")
            .unwrap()
            .need(book, &ctx)
            .unwrap();
        let have = |words: &[&str]| {
            let mut have = Have::default();
            words.iter().for_each(|w| have.add(&id(w).unwrap()));
            have
        };
        assert!(!need.met(&have(&["beat:gohma"]), Era::Adult));
        assert!(need.met(&have(&["beat:gohma", "beat:twinrova"]), Era::Adult));
        // Hearts count containers and every four pieces past a new game's.
        let five = Goal::parse("item:hearts*5")
            .unwrap()
            .need(book, &ctx)
            .unwrap();
        let held = |c: usize, p: usize| {
            let mut have = Have::default();
            (0..c).for_each(|_| have.add(crate::known::item::OBJ_HEART_CONTAINER.get()));
            (0..p).for_each(|_| have.add(crate::known::item::OBJ_HEART_PIECE.get()));
            have
        };
        assert!(five.met(&held(2, 0), Era::Child) && five.met(&held(1, 4), Era::Child));
        assert!(!five.met(&held(1, 3), Era::Child) && !five.met(&held(0, 7), Era::Child));
        // A bottle slot counts bottles of any kind.
        let two = Goal::parse("2 of bottles")
            .unwrap()
            .need(book, &ctx)
            .unwrap();
        assert!(two.met(&have(&["item:bottle-fairy", "item:bottle-poe"]), Era::Child));
        assert!(!two.met(&have(&["item:bottle-fairy"]), Era::Child));
        // A word the rules don't have reads as its actor.
        let mask = Goal::parse("item:keaton-mask")
            .unwrap()
            .need(book, &ctx)
            .unwrap();
        assert!(mask.met(&have(&["item:keaton-mask"]), Era::Child));
        assert!(!mask.met(&have(&["item:zora-mask"]), Era::Child));
        let longshot = Goal::parse("item:longshot")
            .unwrap()
            .need(book, &ctx)
            .unwrap();
        let hookshot = Goal::parse("item:hookshot")
            .unwrap()
            .need(book, &ctx)
            .unwrap();
        let one = have(&["item:hookshot"]);
        assert!(hookshot.met(&one, Era::Adult) && !longshot.met(&one, Era::Adult));
        assert!(longshot.met(&have(&["item:hookshot", "item:longshot"]), Era::Adult));
    }
}
