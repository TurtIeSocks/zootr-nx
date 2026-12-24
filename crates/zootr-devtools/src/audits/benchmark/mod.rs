//! The derive benchmark (derive benchmark spec): each hand link, check and
//! flag in a room folder set against the derived entry it replaced, with
//! logic's evaluator. Both needs are resolved like the always list's
//! ([`zootr_seed::bare`]: the Randomizer favorite, every ability shuffle on)
//! and compared by the item sets that meet them, at each age the room's
//! map has. Entries at a place's top folder (exits, events, the goal) and
//! links between spots on the floor, which derive reads, are left out.
//!
//! `benchmark.tsv` keeps each row's verdict and cause. The dump-backed test fails
//! when a row the file says matches no longer does; `ZOOTR_BENCHMARK=update`
//! rewrites it, so a derive change that adds matches shows them in its PR.

use ounce_formats::paths;
use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, bail};
use ounce_romfs::Romfs;

use zootr_game::world::Era;
use zootr_ids::settings::NewGame;
use zootr_logic::rules::rooms::{Overruled, Room, names_water, place_of};
use zootr_logic::rules::{Book, Ctx, Expr, Have, Need, parse};
use zootr_seed::bare::{self, Set};

pub mod held_out;
pub mod keys;
pub mod whole;
mod words;
pub use words::{Cause, Label};

/// The most ways one need is taken apart into before the benchmark gives
/// up on it.
const MOST_WAYS: usize = 4096;

/// How derive's need stands to the hand's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verdict {
    /// The same item sets meet both.
    Match,
    /// Derive reaches it in sets the hand refuses: a leak. A need looser
    /// one way and stricter another counts here.
    Looser,
    /// The hand reaches it in sets derive refuses: a missed route.
    Stricter,
}

impl Verdict {
    pub const ALL: [Verdict; 3] = [Verdict::Match, Verdict::Looser, Verdict::Stricter];

    pub fn word(self) -> &'static str {
        match self {
            Verdict::Match => "match",
            Verdict::Looser => "looser",
            Verdict::Stricter => "stricter",
        }
    }

    /// Looser where derive reaches more anywhere, else stricter where it
    /// reaches less, else a match.
    fn of(looser: bool, stricter: bool) -> Verdict {
        match (looser, stricter) {
            (true, _) => Verdict::Looser,
            (false, true) => Verdict::Stricter,
            (false, false) => Verdict::Match,
        }
    }

    /// What derive lacks, from the words as written: none for a match.
    fn cause(self, hand: &Expr, derived: &Expr) -> Option<Cause> {
        match self {
            Verdict::Match => None,
            Verdict::Looser => Some(Cause::of(hand, derived)),
            Verdict::Stricter => Some(Cause::of(derived, hand)),
        }
    }
}

/// What a row's verdict was read from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    /// The two entries' needs, each alone.
    Need,
    /// The check's whole need under each book ([`whole`]).
    Whole,
    /// Logic played with the one entry laid over ([`held_out`]).
    Reach,
}

impl By {
    pub const ALL: [By; 3] = [By::Need, By::Whole, By::Reach];

    pub fn word(self) -> &'static str {
        match self {
            By::Need => "need",
            By::Whole => "whole",
            By::Reach => "reach",
        }
    }
}

/// One hand entry at one leaf, against the derived entry it replaced.
#[derive(Debug)]
pub struct Row {
    /// Its place's folder under `areas/`.
    pub place: String,
    /// Its leaf's folder and its key there.
    pub key: String,
    pub verdict: Verdict,
    /// What derive lacks, for a non-match.
    pub cause: Option<Cause>,
    pub label: Label,
    pub hand: String,
    pub derived: String,
    /// The check a check row is for.
    pub check: Option<u64>,
    pub by: By,
}

impl Row {
    /// Gives the row `verdict`, read `by`, its cause read again from the
    /// needs as written.
    fn judged(&mut self, verdict: Verdict, by: By) -> Result<()> {
        self.verdict = verdict;
        self.by = by;
        self.cause = verdict.cause(&parse(&self.hand)?, &parse(&self.derived)?);
        Ok(())
    }
}

/// The ctx the benchmark resolves needs with: the always list's settings,
/// with the kinds the draw leaves standing for `defeat`.
pub fn ctx(romfs: &Romfs) -> Result<Ctx> {
    let ctx = Ctx::unrolled(&NewGame::from_settings(&bare::settings())?);
    Ok(ctx.with_defeats(romfs)?.unwrap_or(ctx))
}

/// A hand entry the benchmark judges, with its room.
struct Judged<'b> {
    /// Its place's folder under `areas/`.
    place: String,
    /// Its leaf's folder and its key there.
    key: String,
    room: &'b Room,
    entry: &'b Overruled,
}

/// Every hand entry the benchmark judges, room by room; only `place`'s
/// when it names one.
fn judged<'b>(book: &'b Book, place: Option<&str>) -> Result<Vec<Judged<'b>>> {
    let mut out = vec![];
    for room in &book.rooms {
        let folder = (place_of(&book.places, &room.node))
            .with_context(|| format!("{} is in no place", room.leaf))?;
        if place.is_some_and(|p| p != folder.folder) {
            continue;
        }
        let leaf = paths::file_name(&room.leaf);
        // Place-level entries are left out.
        let top = format!("{}/", folder.path());
        let rooms = (room.overruled.iter()).filter(|o| {
            let dir = o.origin.path.rsplit_once('/').map_or("", |(d, _)| d);
            format!("{dir}/") != top
        });
        out.extend(rooms.map(|entry| Judged {
            place: folder.folder.clone(),
            key: format!("{leaf}: {}", entry.key),
            room,
            entry,
        }));
    }
    if let Some(p) = place
        && out.is_empty()
        && !book.places.iter().any(|q| q.folder == p)
    {
        bail!("no place `{p}` under areas/");
    }
    Ok(out)
}

/// What each silver rupee's `rupee:` word stands for: its entry's need,
/// the hand's and the derived.
struct Rupees {
    hand: BTreeMap<String, Need>,
    derived: BTreeMap<String, Need>,
}

impl Rupees {
    fn of(book: &Book, ctx: &Ctx) -> Result<Self> {
        let (mut hand, mut derived) = (BTreeMap::new(), BTreeMap::new());
        for room in book.rooms.iter().filter(|r| r.live) {
            for r in &room.file.rupee {
                let key = format!("rupee {}", r.rupee);
                let was = room.overruled.iter().find(|o| o.key == key);
                let need = book.need(&r.expr, ctx)?;
                let base = match was {
                    Some(o) => book.need(&o.derived.1, ctx)?,
                    None => need.clone(),
                };
                hand.insert(r.word(), need);
                derived.insert(r.word(), base);
            }
        }
        Ok(Self { hand, derived })
    }
}

/// `need` with each `rupee:` flag `needs` holds read as its need there.
fn taken(need: &Need, needs: &BTreeMap<String, Need>) -> Need {
    match need {
        Need::Flag(f) => needs.get(f).cloned().unwrap_or_else(|| need.clone()),
        Need::All(v) => Need::All(v.iter().map(|n| taken(n, needs)).collect()),
        Need::Any(v) => Need::Any(v.iter().map(|n| taken(n, needs)).collect()),
        other => other.clone(),
    }
}

/// Every row, by place, then key; only `place`'s when it names one.
pub fn rows(book: &Book, ctx: &Ctx, place: Option<&str>) -> Result<Vec<Row>> {
    let mut by_key: BTreeMap<(String, String), Row> = BTreeMap::new();
    let rupees = Rupees::of(book, ctx)?;
    for j in judged(book, place)? {
        let o = j.entry;
        let row = row(book, ctx, &rupees, &j.room.node, o)
            .with_context(|| format!("{}: {}", o.origin, o.key))?;
        let row = Row {
            place: j.place,
            key: j.key,
            ..row
        };
        // A check in two parts is one row: the worse of the two.
        let slot = (row.place.clone(), row.key.clone());
        match by_key.get(&slot) {
            Some(had) if worse(had.verdict) >= worse(row.verdict) => {}
            _ => {
                by_key.insert(slot, row);
            }
        }
    }
    Ok(by_key.into_values().collect())
}

/// How bad a verdict is, for one row standing for two.
fn worse(v: Verdict) -> u8 {
    match v {
        Verdict::Match => 0,
        Verdict::Stricter => 1,
        Verdict::Looser => 2,
    }
}

/// The ages a room's map comes in: one for an age's copy, else both.
fn eras(node: &str) -> Vec<Era> {
    let map = zootr_game::world::plain_map(node);
    match zootr_game::placed::era(map) {
        Some(true) => vec![Era::Child],
        Some(false) => vec![Era::Adult],
        None => Era::BOTH.to_vec(),
    }
}

/// The ctxs entry `o` in a room at `node` resolves with: one per level of
/// its place's water where either side names a `water:` word, as logic
/// splits a need over a part's copies, else `ctx` alone.
fn levels(book: &Book, node: &str, o: &Overruled, ctx: &Ctx) -> Vec<Ctx> {
    match names_water(&o.expr) || names_water(&o.derived.1) {
        true => ctx.at_levels(&book.places, node),
        false => vec![ctx.clone()],
    }
}

/// How `derived` stands to `hand` at each level, each pair resolved at
/// one: the worst of them.
pub fn by_level(sides: &[(Need, Need)], eras: &[Era]) -> Result<Verdict> {
    let mut out = Verdict::Match;
    for (hand, derived) in sides {
        let v = verdict(hand, derived, eras)?;
        if worse(v) > worse(out) {
            out = v;
        }
    }
    Ok(out)
}

fn row(book: &Book, ctx: &Ctx, rupees: &Rupees, node: &str, o: &Overruled) -> Result<Row> {
    let mut sides = vec![];
    for ctx in levels(book, node, o, ctx) {
        let hand = taken(&book.need(&o.expr, &ctx)?, &rupees.hand);
        let derived = taken(&book.need(&o.derived.1, &ctx)?, &rupees.derived);
        sides.push((hand, derived));
    }
    let verdict = by_level(&sides, &eras(node))?;
    // Causes read the words as written: `event:` and `beat:`, not the
    // names they stand for.
    let cause = verdict.cause(&parse(&o.needs)?, &parse(&o.derived.0)?);
    Ok(Row {
        place: String::new(),
        key: String::new(),
        verdict,
        cause,
        label: Label::of(&o.evidence),
        hand: o.needs.clone(),
        derived: o.derived.0.clone(),
        check: o.key.strip_prefix("check ").and_then(|h| h.parse().ok()),
        by: By::Need,
    })
}

/// How `derived` stands to `hand` at `eras`.
pub fn verdict(hand: &Need, derived: &Need, eras: &[Era]) -> Result<Verdict> {
    let (mut looser, mut stricter) = (false, false);
    for &era in eras {
        looser |= !implies(derived, hand, era)?;
        stricter |= !implies(hand, derived, era)?;
    }
    Ok(Verdict::of(looser, stricter))
}

/// Whether every set that meets `a` at `era` meets `b`. Needs only grow
/// with what Link holds, so `a`'s smallest sets settle it. The parts both
/// share are taken apart first, so a long need both ask (the trials)
/// isn't spelled out set by set.
fn implies(a: &Need, b: &Need, era: Era) -> Result<bool> {
    if a == b || b.met(&Have::default(), era) {
        return Ok(true);
    }
    match (a, b) {
        (_, Need::All(bs)) => {
            for b in bs {
                if !implies(a, b, era)? {
                    return Ok(false);
                }
            }
            return Ok(true);
        }
        (Need::Any(as_), _) => {
            for a in as_ {
                if !implies(a, b, era)? {
                    return Ok(false);
                }
            }
            return Ok(true);
        }
        (Need::All(as_), _) if as_.iter().any(|a| a == b) => return Ok(true),
        (_, Need::Any(bs)) if bs.iter().any(|b| b == a) => return Ok(true),
        _ => {}
    }
    Ok(ways(a, era)?.iter().all(|set| {
        let mut have = Have::default();
        set.add_to(&mut have);
        b.met(&have, era)
    }))
}

/// The smallest sets that meet `need` at `era`, none holding another.
fn ways(need: &Need, era: Era) -> Result<Vec<Set>> {
    let out = match need {
        Need::Always => vec![Set::default()],
        Need::Never | Need::Setting(_) => vec![],
        Need::Era(e) => match *e == era {
            true => vec![Set::default()],
            false => vec![],
        },
        Need::Flag(f) => vec![Set {
            flags: BTreeSet::from([f.clone()]),
            ..Set::default()
        }],
        Need::Items { actors, count } => {
            let actors: BTreeSet<&String> = actors.iter().collect();
            let actors: Vec<&String> = actors.into_iter().collect();
            let mut out = vec![];
            split(&actors, *count, &mut BTreeMap::new(), &mut out)?;
            out
        }
        Need::All(needs) => {
            let mut out = vec![Set::default()];
            for n in needs {
                let more = ways(n, era)?;
                let joined =
                    (out.iter()).flat_map(|a| more.iter().map(move |b| a.clone().and(b.clone())));
                out = minimal(joined.collect());
                if out.len() > MOST_WAYS {
                    bail!("more than {MOST_WAYS} ways to meet it");
                }
            }
            out
        }
        Need::Any(needs) => {
            let mut out = vec![];
            for n in needs {
                out.extend(ways(n, era)?);
            }
            minimal(out)
        }
    };
    Ok(out)
}

/// The least to take from everything so `need` is unmet at `era`: one
/// thing short of each of its [`ways`]. Each is a set Link holds fewer of
/// than it counts, and none of its flags.
fn short_of(need: &Need, era: Era) -> Result<Vec<Set>> {
    let mut out = vec![Set::default()];
    for way in ways(need, era)? {
        let mut next = vec![];
        for short in out {
            if misses(&short, &way) {
                next.push(short);
                continue;
            }
            for (a, &n) in &way.items {
                let mut more = short.clone();
                let count = more.items.entry(a.clone()).or_insert(n);
                *count = (*count).min(n);
                next.push(more);
            }
            for f in &way.flags {
                let mut more = short.clone();
                more.flags.insert(f.clone());
                next.push(more);
            }
        }
        out = vec![];
        for short in next {
            if out.iter().any(|o| leaves_more(o, &short)) {
                continue;
            }
            out.retain(|o| !leaves_more(&short, o));
            out.push(short);
        }
        if out.len() > MOST_WAYS {
            bail!("more than {MOST_WAYS} ways to fall short of it");
        }
    }
    Ok(out)
}

/// Whether holding short of `short` leaves `way` unmet.
fn misses(short: &Set, way: &Set) -> bool {
    let items = (short.items.iter()).any(|(a, n)| way.items.get(a).is_some_and(|m| n <= m));
    items || !short.flags.is_disjoint(&way.flags)
}

/// Whether falling short of `a` leaves Link all falling short of `b` does.
fn leaves_more(a: &Set, b: &Set) -> bool {
    let items = (a.items.iter()).all(|(x, n)| b.items.get(x).is_some_and(|m| m <= n));
    items && a.flags.is_subset(&b.flags)
}

/// Each way to hold `count` of `actors` between them, into `out`.
fn split(
    actors: &[&String],
    count: u32,
    held: &mut BTreeMap<String, u32>,
    out: &mut Vec<Set>,
) -> Result<()> {
    let Some((first, rest)) = actors.split_first() else {
        if count == 0 {
            out.push(Set {
                items: held.clone(),
                ..Set::default()
            });
        }
        return Ok(());
    };
    if rest.is_empty() {
        return split(rest, 0, &mut with(held, first, count), out);
    }
    for n in (0..=count).rev() {
        split(rest, count - n, &mut with(held, first, n), out)?;
        if out.len() > MOST_WAYS {
            bail!("more than {MOST_WAYS} ways to hold {count} of {actors:?}");
        }
    }
    Ok(())
}

/// `held` with `n` of `actor` added, none left out as a zero.
fn with(held: &BTreeMap<String, u32>, actor: &str, n: u32) -> BTreeMap<String, u32> {
    let mut out = held.clone();
    if n > 0 {
        out.insert(actor.to_owned(), n);
    }
    out
}

/// `sets` without repeats or any set that holds another.
fn minimal(mut sets: Vec<Set>) -> Vec<Set> {
    sets.sort_by_key(|s| s.items.values().sum::<u32>() + s.flags.len() as u32);
    let mut out: Vec<Set> = vec![];
    for s in sets {
        if !out.iter().any(|o| within(o, &s)) {
            out.push(s);
        }
    }
    out
}

/// Whether `b` holds all `a` does.
fn within(a: &Set, b: &Set) -> bool {
    let items = (a.items.iter()).all(|(x, n)| b.items.get(x).is_some_and(|m| m >= n));
    items && a.flags.is_subset(&b.flags)
}

/// `text` with each run of white space, line breaks too, as one space.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A table under `title` with a column for each verdict: each row's label,
/// then how many of its verdicts are each.
fn table<'a>(title: &str, rows: impl IntoIterator<Item = (&'a str, Vec<Verdict>)>) -> String {
    let words = Verdict::ALL.map(Verdict::word).join("\t");
    let mut out = format!("{title}\t{words}\n");
    for (label, verdicts) in rows {
        let count = |v| verdicts.iter().filter(|&&x| x == v).count().to_string();
        out += &format!("{label}\t{}\n", Verdict::ALL.map(count).join("\t"));
    }
    out
}

/// `rows` for people: their verdicts by place, the non-matches by cause
/// and every verdict by the hand entries' evidence, then each non-match.
pub fn report(rows: &[Row]) -> String {
    let of = |keep: &dyn Fn(&Row) -> bool| -> Vec<Verdict> {
        (rows.iter().filter(|r| keep(r)).map(|r| r.verdict)).collect()
    };
    let places: BTreeSet<&str> = rows.iter().map(|r| r.place.as_str()).collect();
    let places = places.into_iter().map(|p| (p, of(&|r| r.place == p)));
    let mut out = [
        table("place", places.chain([("total", of(&|_| true))])),
        table(
            "cause",
            Cause::ALL.map(|c| (c.word(), of(&|r| r.cause == Some(c)))),
        ),
        table("by", By::ALL.map(|b| (b.word(), of(&|r| r.by == b)))),
        table(
            "evidence",
            Label::ALL.map(|l| (l.word(), of(&|r| r.label == l))),
        ),
    ]
    .join("\n");
    out.push('\n');
    for r in rows.iter().filter(|r| r.verdict != Verdict::Match) {
        out.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\thand: {}\tderived: {}\n",
            r.verdict.word(),
            r.by.word(),
            r.cause.map_or("-", Cause::word),
            r.label.word(),
            r.place,
            r.key,
            one_line(&r.hand),
            one_line(&r.derived),
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    /// The baseline, in the logic data folder.
    const FILE: &str = "benchmark.tsv";
    /// Its first line.
    const HEADER: &str = "place\tkey\tverdict\tcause";

    fn items(actors: &[&str], count: u32) -> Need {
        Need::Items {
            actors: actors.iter().map(|a| (*a).to_owned()).collect(),
            count,
        }
    }

    fn hook() -> Need {
        items(&["Item_FakeHook"], 1)
    }

    #[test]
    fn the_same_sets_match_however_written() {
        let both = Need::All(vec![hook(), Need::Flag("#0000002a".into())]);
        let spread = Need::Any(vec![
            Need::All(vec![Need::Flag("#0000002a".into()), hook()]),
            Need::All(vec![
                hook(),
                Need::Flag("#0000002a".into()),
                items(&["Item_FakeBow"], 1),
            ]),
        ]);
        assert_eq!(verdict(&both, &spread, &Era::BOTH).unwrap(), Verdict::Match);
    }

    /// With vanilla rupees a door asks for its rupees: each `rupee:` word
    /// reads as its entry's need, the hand's on the hand side.
    #[test]
    fn a_rupee_word_reads_as_its_entry_s_need() {
        let flag = Need::Flag("#0000002a".into());
        let door = Need::All(vec![
            Need::Flag("rupee:1".into()),
            Need::Any(vec![Need::Flag("rupee:2".into()), flag.clone()]),
        ]);
        let needs = BTreeMap::from([
            ("rupee:1".to_owned(), hook()),
            ("rupee:2".into(), Need::Never),
        ]);
        assert_eq!(
            taken(&door, &needs),
            Need::All(vec![hook(), Need::Any(vec![Need::Never, flag])])
        );
        let (hand, derived) = (taken(&door, &needs), taken(&door, &BTreeMap::new()));
        assert_eq!(
            verdict(&hand, &derived, &Era::BOTH).unwrap(),
            Verdict::Looser,
            "a rupee derive takes freely leaks"
        );
    }

    #[test]
    fn derive_reaching_in_sets_the_hand_refuses_is_looser() {
        let both = Era::BOTH;
        assert_eq!(
            verdict(&hook(), &Need::Always, &both).unwrap(),
            Verdict::Looser
        );
        assert_eq!(
            verdict(&Need::Always, &hook(), &both).unwrap(),
            Verdict::Stricter
        );
        assert_eq!(
            verdict(&Need::Never, &Need::Always, &both).unwrap(),
            Verdict::Looser
        );
        // A need looser one way and stricter another is a leak.
        let bow = items(&["Item_FakeBow"], 1);
        assert_eq!(verdict(&hook(), &bow, &both).unwrap(), Verdict::Looser);
    }

    #[test]
    fn a_need_is_compared_at_each_age_its_map_has() {
        let child = Need::All(vec![Need::Era(Era::Child), hook()]);
        assert_eq!(
            verdict(&child, &hook(), &[Era::Child]).unwrap(),
            Verdict::Match
        );
        assert_eq!(
            verdict(&child, &hook(), &Era::BOTH).unwrap(),
            Verdict::Looser,
            "the adult can't, by the hand"
        );
        assert_eq!(eras("FakeVale_Child"), [Era::Child]);
        assert_eq!(eras("FakeVale_Adult_Alternative"), [Era::Adult]);
        assert_eq!(eras("FakeTemple"), Era::BOTH);
    }

    /// A row in a place with water levels is the worst of its levels: a
    /// match at two and looser at one is looser.
    #[test]
    fn a_row_is_its_worst_water_level() {
        let at = [
            (hook(), hook()),
            (Need::Never, Need::Never),
            (Need::Never, hook()),
        ];
        let both = Era::BOTH;
        assert_eq!(by_level(&at[..2], &both).unwrap(), Verdict::Match);
        assert_eq!(by_level(&at, &both).unwrap(), Verdict::Looser);
        let stricter = [(hook(), hook()), (hook(), Need::Never)];
        assert_eq!(by_level(&stricter, &both).unwrap(), Verdict::Stricter);
    }

    #[test]
    fn copies_between_actors_count_each_way_to_hold_them() {
        let two = items(&["Item_FakeA", "Item_FakeB"], 2);
        assert_eq!(ways(&two, Era::Child).unwrap().len(), 3);
        let a_two = items(&["Item_FakeA"], 2);
        assert_eq!(
            verdict(&a_two, &two, &[Era::Child]).unwrap(),
            Verdict::Looser,
            "one of each meets derive's alone"
        );
    }

    #[test]
    fn falling_short_of_a_need_misses_each_way() {
        let flag = Need::Flag("#0000002a".into());
        let need = Need::Any(vec![
            items(&["Item_FakeA"], 2),
            Need::All(vec![items(&["Item_FakeB"], 1), flag.clone()]),
        ]);
        let shorts = short_of(&need, Era::Child).unwrap();
        let a_and = |more: Set| {
            Set {
                items: BTreeMap::from([("Item_FakeA".into(), 2)]),
                ..Set::default()
            }
            .and(more)
        };
        let b = Set {
            items: BTreeMap::from([("Item_FakeB".into(), 1)]),
            ..Set::default()
        };
        let f = Set {
            flags: BTreeSet::from(["#0000002a".into()]),
            ..Set::default()
        };
        assert_eq!(shorts, [a_and(b), a_and(f)]);
        let mut all = Have::default();
        ["Item_FakeA", "Item_FakeA", "Item_FakeA", "Item_FakeB"]
            .iter()
            .for_each(|a| all.add(a));
        for short in &shorts {
            let without = crate::audits::bypass::Without::short(&all, short);
            assert!(!need.met(&without.have, Era::Child));
            assert_eq!(without.have.items.get("Item_FakeA"), Some(&1));
        }
        assert!(short_of(&Need::Always, Era::Child).unwrap().is_empty());
    }

    /// `rows` as [`FILE`] holds them: a header, then place, key, verdict and
    /// cause, tab apart.
    fn text(rows: &[Row]) -> String {
        let mut out = format!("{HEADER}\n");
        for r in rows {
            let cause = r.cause.map_or("-", Cause::word);
            let line = [r.place.as_str(), &r.key, r.verdict.word(), cause].join("\t");
            out.push_str(&line);
            out.push('\n');
        }
        out
    }

    /// Each row `baseline` says matches that `rows` has as a non-match. A
    /// baseline without the header is refused.
    fn lost<'a>(baseline: &str, rows: &'a [Row]) -> Result<Vec<&'a Row>> {
        let mut lines = baseline.lines();
        anyhow::ensure!(
            lines.next() == Some(HEADER),
            "the baseline's header isn't `{HEADER}`"
        );
        let matched: BTreeSet<(&str, &str)> = lines
            .filter_map(|l| {
                let mut cols = l.split('\t');
                let (place, key, verdict) = (cols.next()?, cols.next()?, cols.next()?);
                (verdict == Verdict::Match.word()).then_some((place, key))
            })
            .collect();
        Ok((rows.iter())
            .filter(|r| r.verdict != Verdict::Match)
            .filter(|r| matched.contains(&(r.place.as_str(), r.key.as_str())))
            .collect())
    }

    fn fake(key: &str, verdict: Verdict) -> Row {
        Row {
            place: "fake-temple".into(),
            key: key.into(),
            verdict,
            cause: (verdict != Verdict::Match).then_some(Cause::Reach),
            label: Label::Play,
            hand: "hookshot".into(),
            derived: "always".into(),
            check: None,
            by: By::Need,
        }
    }

    #[test]
    fn a_match_the_baseline_has_lost_is_reported() {
        let was = [
            fake("room-01-fake: check 1", Verdict::Match),
            fake("room-01-fake: check 2", Verdict::Looser),
        ];
        let baseline = text(&was);
        assert_eq!(
            baseline,
            "place\tkey\tverdict\tcause\n\
             fake-temple\troom-01-fake: check 1\tmatch\t-\n\
             fake-temple\troom-01-fake: check 2\tlooser\treach\n"
        );
        let now = [
            fake("room-01-fake: check 1", Verdict::Looser),
            fake("room-01-fake: check 2", Verdict::Match),
        ];
        let gone: Vec<&str> = lost(&baseline, &now)
            .unwrap()
            .iter()
            .map(|r| r.key.as_str())
            .collect();
        assert_eq!(gone, ["room-01-fake: check 1"]);
        assert!(lost(&baseline, &was).unwrap().is_empty());
    }

    /// A baseline with no header, or other columns, matches nothing: it's
    /// refused, not passed.
    #[test]
    fn a_baseline_without_its_header_is_refused() {
        let now = [fake("room-01-fake: check 1", Verdict::Looser)];
        for baseline in [
            "",
            "place\tverdict\tkey\tcause\n\
             fake-temple\tmatch\troom-01-fake: check 1\t-\n",
        ] {
            assert!(lost(baseline, &now).is_err(), "{baseline:?}");
        }
    }

    /// The report's tables, column for column.
    #[test]
    fn a_report_counts_each_verdict_by_place_cause_judge_and_evidence() {
        let rows = [
            fake("room-01-fake: check 1", Verdict::Match),
            fake("room-01-fake: check 2", Verdict::Looser),
        ];
        assert_eq!(
            report(&rows),
            "place\tmatch\tlooser\tstricter\n\
             fake-temple\t1\t1\t0\n\
             total\t1\t1\t0\n\
             \ncause\tmatch\tlooser\tstricter\n\
             CAUSES\
             \nby\tmatch\tlooser\tstricter\n\
             BY\
             \nevidence\tmatch\tlooser\tstricter\n\
             LABELS\
             \nlooser\tneed\treach\tplay\tfake-temple\troom-01-fake: check 2\t\
             hand: hookshot\tderived: always\n"
                .replace(
                    "CAUSES",
                    &counts(Cause::ALL.map(|c| (c.word(), c == Cause::Reach)))
                )
                .replace("BY", &every(By::ALL.map(|b| (b.word(), b == By::Need))))
                .replace(
                    "LABELS",
                    &every(Label::ALL.map(|l| (l.word(), l == Label::Play)))
                )
        );
    }

    /// The lines of a table whose row marked `true` holds the looser check.
    fn counts<const N: usize>(rows: [(&str, bool); N]) -> String {
        (rows.iter())
            .map(|(word, hit)| format!("{word}\t0\t{}\t0\n", u8::from(*hit)))
            .collect()
    }

    /// [`counts`] where the marked row holds both checks.
    fn every<const N: usize>(rows: [(&str, bool); N]) -> String {
        (rows.iter())
            .map(|(word, hit)| format!("{word}\t{0}\t{0}\t0\n", u8::from(*hit)))
            .collect()
    }

    /// Fails when a hand entry derive matched in the committed baseline no
    /// longer matches. Rewrite the baseline, after a change that adds
    /// matches too, with `ZOOTR_BENCHMARK=update`.
    #[test]
    fn no_match_in_the_baseline_turns_into_a_non_match() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let book = Book::load().unwrap();
        let mut rows = rows(&book, &ctx(&romfs).unwrap(), None).unwrap();
        whole::judge(&romfs, &mut rows).unwrap();
        let path = Path::new(zootr_logic::rules::LOGIC_DIR).join(FILE);
        if std::env::var("ZOOTR_BENCHMARK").as_deref() == Ok("update") {
            std::fs::write(&path, text(&rows)).unwrap();
        }
        let baseline = std::fs::read_to_string(&path).unwrap();
        let lost: Vec<String> = (lost(&baseline, &rows).unwrap().iter())
            .map(|r| format!("{}\t{}\t{}", r.place, r.key, r.verdict.word()))
            .collect();
        assert!(
            lost.is_empty(),
            "{} hand entries derive matched no longer match:\n{}\n\
             Rewrite the baseline once that's meant: \
             ZOOTR_BENCHMARK=update cargo test -p zootr-devtools --lib -- audits::benchmark",
            lost.len(),
            lost.join("\n")
        );
    }
}
