//! One sub-table's rows, and what the drop settings make of them.

use anyhow::Result;
use ounce_formats::{Byml, BymlMap, murmur3};

use crate::known::{Name, actor, field};

/// A `LotteryType`: gives what Link is shortest of, from the candidates.
const BY_NEED: u32 = 0x44c2_3251;

/// The type of arrows and Deku Seeds, whichever Link's age shoots.
const RANGED: u32 = 0x4258_8df1;

/// The lists and the single rows a sub-table can hold.
pub const LISTS: [&Name; 2] = [field::ITEMS, field::ITEMS_MAX_SECOND_CANDIDATE];
pub const SINGLES: [&Name; 2] = [
    field::ITEMS_MAX_FIRST_CANDIDATE,
    field::ITEMS_MAX_THIRD_CANDIDATE,
];

/// What a row drops, as its `Type` says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Heart,
    Magic,
    Bombs,
    Bombchus,
    /// Arrows for an adult, Deku Seeds for a child.
    Ranged,
    Nuts,
    Sticks,
    Rupee,
}

impl Kind {
    pub const ALL: [Self; 8] = [
        Self::Heart,
        Self::Magic,
        Self::Bombs,
        Self::Bombchus,
        Self::Ranged,
        Self::Nuts,
        Self::Sticks,
        Self::Rupee,
    ];

    pub fn word(self) -> u32 {
        match self {
            Self::Heart => murmur3("Hp"),
            Self::Magic => murmur3("Mp"),
            Self::Bombs => murmur3("Bomb"),
            Self::Bombchus => murmur3("Bombchu"),
            Self::Ranged => RANGED,
            Self::Nuts => murmur3("DekuNut"),
            Self::Sticks => murmur3("DekuStick"),
            Self::Rupee => murmur3("Rupee"),
        }
    }

    /// What `row` drops: by its type, or by the actor it names where its
    /// type says only "Other".
    pub fn of(row: &Byml) -> Option<Self> {
        let row = row.as_map().ok()?;
        let word = row.get(field::TYPE.get())?.as_u32().ok()?;
        if let Some(kind) = Self::ALL.into_iter().find(|k| k.word() == word) {
            return Some(kind);
        }
        let named = row.get(field::DROP_ACTOR_NAME.get())?.as_string().ok()?;
        [
            (actor::OBJ_HEART, Self::Heart),
            (actor::OBJ_MAGIC_JAR_SMALL, Self::Magic),
            (actor::OBJ_BOMB, Self::Bombs),
            (actor::OBJ_DEKU_SEED, Self::Ranged),
            (actor::OBJ_RUPEE_GREEN, Self::Rupee),
            (actor::OBJ_RUPEE_BLUE, Self::Rupee),
        ]
        .into_iter()
        .find_map(|(actor, kind)| (*named == *reference(actor)).then_some(kind))
    }

    /// What a drop of it leaves, if it's ammo.
    pub fn ammo(self) -> &'static [&'static Name] {
        match self {
            Self::Bombs => &[actor::OBJ_BOMB],
            Self::Bombchus => &[actor::OBJ_BOMBCHU],
            Self::Ranged => &[actor::OBJ_ARROW_BUNDLE_SMALL, actor::OBJ_DEKU_SEED],
            Self::Nuts => &[actor::OBJ_DEKU_NUT],
            Self::Sticks => &[actor::OBJ_DEKU_STICK],
            Self::Heart | Self::Magic | Self::Rupee => &[],
        }
    }

    /// Its place in [`crate::settings::Weights`]: hearts, magic, ammo, rupees.
    fn share(self) -> usize {
        match self {
            Self::Heart => 0,
            Self::Magic => 1,
            Self::Rupee => 3,
            _ => 2,
        }
    }

    /// A row dropping one of it.
    fn row(self) -> BymlMap {
        let actor = match self {
            Self::Rupee => reference(actor::OBJ_RUPEE_GREEN),
            _ => String::new(),
        };
        let mut row = BymlMap::default();
        let mut set = |key: &Name, value: Byml| row.insert(key.get().into(), value);
        set(field::BAD_LUCK_VALUE_RATE, Byml::Float(1.0));
        set(field::DROP_ACTOR_NAME, Byml::String(actor.into()));
        set(field::DROP_CREATE_COUNT, Byml::I32(1));
        set(field::DROP_PROBABILITY, Byml::I32(0));
        set(field::IS_REPLACE, Byml::Bool(true));
        set(field::MOST_DEPLETED_RESOURCE, Byml::Array(Vec::new()));
        set(field::TYPE, Byml::U32(self.word()));
        row
    }

    /// A candidate of a table that picks by need.
    fn candidate(self) -> Byml {
        let mut row = BymlMap::default();
        row.insert(field::TYPE.get().into(), Byml::U32(self.word()));
        Byml::Map(row)
    }
}

/// How a drop row names `actor`.
pub fn reference(actor: &Name) -> String {
    format!("Work/Actor/{actor}.engine__actor__ActorParam.gyml")
}

/// Every row of `table`.
pub fn rows(table: &BymlMap) -> impl Iterator<Item = &Byml> {
    let listed = |key: &&Name| table.get(key.get()).and_then(|l| l.as_array().ok());
    (LISTS.iter().filter_map(listed).flatten())
        .chain(SINGLES.iter().filter_map(|key| table.get(key.get())))
}

/// `edit` on every row of `table`.
fn each_row(table: &mut BymlMap, mut edit: impl FnMut(&mut Byml) -> Result<()>) -> Result<()> {
    for key in LISTS {
        if let Some(Byml::Array(rows)) = table.get_mut(key.get()) {
            rows.iter_mut().try_for_each(&mut edit)?;
        }
    }
    for key in SINGLES {
        if let Some(row) = table.get_mut(key.get()) {
            edit(row)?;
        }
    }
    Ok(())
}

/// `table` with `items` to roll and nothing else to pick from. What it says
/// of where a drop starts stays.
fn rolling(table: &BymlMap, items: Vec<Byml>) -> BymlMap {
    let mut table = table.clone();
    for key in SINGLES.iter().chain(&LISTS).chain([&field::LOTTERY_TYPE]) {
        table.remove(key.get());
    }
    table.insert(field::ITEMS.get().into(), Byml::Array(items));
    table
}

/// `table`, dropping nothing.
pub fn empty(table: &BymlMap) -> BymlMap {
    rolling(table, Vec::new())
}

/// `row`'s number at `key`, or 0.
fn number(row: &Byml, key: &Name) -> i32 {
    let value = row.as_map().ok().and_then(|r| r.get(key.get()));
    value.and_then(|v| v.as_i32().ok()).unwrap_or(0)
}

/// `table`, giving which of `kinds` Link is shortest of, and its own rupee
/// once he's short of none. One that picks by need already stays as it is.
pub fn by_need(table: &BymlMap, kinds: &[Kind]) -> Result<BymlMap> {
    let lottery = table.get(field::LOTTERY_TYPE.get());
    if matches!(lottery, Some(Byml::U32(BY_NEED))) {
        return Ok(table.clone());
    }
    let rupee = (rows(table).filter(|row| Kind::of(row) == Some(Kind::Rupee)))
        .max_by_key(|row| number(row, field::DROP_PROBABILITY));
    let from = match rupee {
        Some(row) => row.as_map()?.clone(),
        None => Kind::Rupee.row(),
    };
    let mut last = BymlMap::default();
    for key in [
        field::DROP_ACTOR_NAME,
        field::DROP_CREATE_COUNT,
        field::TYPE,
    ] {
        if let Some(value) = from.get(key.get()) {
            last.insert(key.get().into(), value.clone());
        }
    }
    let mut table = rolling(table, Vec::new());
    table.remove(field::ITEMS.get());
    let mut set = |key: &Name, value: Byml| table.insert(key.get().into(), value);
    set(field::LOTTERY_TYPE, Byml::U32(BY_NEED));
    let kinds = kinds.iter().map(|k| k.candidate()).collect();
    set(field::ITEMS_MAX_SECOND_CANDIDATE, Byml::Array(kinds));
    set(field::ITEMS_MAX_THIRD_CANDIDATE, Byml::Map(last));
    Ok(table)
}

/// `table`, rolling hearts, magic, ammo and rupees by `weights`. Its own rows
/// of each split that one's share as they did, so a Keese's ammo stays arrows
/// and an Iron Knuckle's rupee stays red. Where it has none, hearts, magic
/// and a Green Rupee are one row each and `ammo` splits evenly.
pub fn by_weight(table: &BymlMap, weights: [i32; 4], ammo: &[Kind]) -> Result<BymlMap> {
    let total: i32 = weights.iter().sum();
    if total == 0 {
        return Ok(empty(table));
    }
    let own: Vec<&Byml> = match table.get(field::ITEMS.get()) {
        Some(items) => items.as_array()?.iter().collect(),
        None => Vec::new(),
    };
    let usual: [&[Kind]; 4] = [&[Kind::Heart], &[Kind::Magic], ammo, &[Kind::Rupee]];
    let mut items: Vec<(Byml, f64)> = Vec::new();
    for (at, usual) in usual
        .into_iter()
        .enumerate()
        .filter(|(at, _)| weights[*at] > 0)
    {
        let mine = own
            .iter()
            .filter(|r| Kind::of(r).map(Kind::share) == Some(at));
        let mut rows: Vec<(Byml, i32)> = mine
            .map(|r| ((*r).clone(), number(r, field::DROP_PROBABILITY)))
            .collect();
        if rows.iter().all(|(_, odds)| *odds == 0) {
            rows = usual.iter().map(|k| (Byml::Map(k.row()), 1)).collect();
        }
        let sum: i32 = rows.iter().map(|(_, odds)| odds).sum();
        let share = 100.0 * f64::from(weights[at]) / f64::from(total);
        items.extend(
            (rows.into_iter()).map(|(r, odds)| (r, share * f64::from(odds) / f64::from(sum))),
        );
    }
    // Rounded down, then the leftover points to the largest remainders, so
    // the rows always sum to 100.
    let mut odds: Vec<i32> = items
        .iter()
        .map(|(_, share)| share.floor() as i32)
        .collect();
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by(|a, b| items[*b].1.fract().total_cmp(&items[*a].1.fract()));
    let left = 100 - odds.iter().sum::<i32>();
    for at in order.into_iter().take(left as usize) {
        odds[at] += 1;
    }
    let items = (items.into_iter().zip(odds))
        .map(|((mut row, _), odds)| {
            row.as_mut_map()?
                .insert(field::DROP_PROBABILITY.get().into(), Byml::I32(odds));
            Ok(row)
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(rolling(table, items))
}

/// Has each of `table`'s ammo rows leave as many pieces as `pieces` says.
pub fn resize(table: &mut BymlMap, pieces: impl Fn(Kind) -> Option<i32>) -> Result<()> {
    each_row(table, |row| {
        if let Some(n) = Kind::of(row).and_then(&pieces) {
            row.as_mut_map()?
                .insert(field::DROP_CREATE_COUNT.get().into(), Byml::I32(n));
        }
        Ok(())
    })
}

/// Has each small magic jar `table` names be a large one.
pub fn enlarge_jars(table: &mut BymlMap) -> Result<()> {
    let small = reference(actor::OBJ_MAGIC_JAR_SMALL);
    each_row(table, |row| {
        let named = row.as_mut_map()?.get_mut(field::DROP_ACTOR_NAME.get());
        if let Some(Byml::String(name)) =
            named.filter(|n| matches!(n, Byml::String(s) if **s == *small))
        {
            *name = reference(actor::OBJ_MAGIC_JAR_LARGE).into();
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A table rolling each of `rows` at its odds.
    fn table(rows: &[(Kind, i32)]) -> BymlMap {
        let row = |(kind, odds): &(Kind, i32)| {
            let mut row = kind.row();
            row.insert(field::DROP_PROBABILITY.get().into(), Byml::I32(*odds));
            Byml::Map(row)
        };
        let mut table = BymlMap::default();
        let rows = rows.iter().map(row).collect();
        table.insert(field::ITEMS.get().into(), Byml::Array(rows));
        table
    }

    fn odds(table: &BymlMap) -> Vec<(Kind, i32)> {
        let odds = |row| (Kind::of(row).unwrap(), number(row, field::DROP_PROBABILITY));
        rows(table).map(odds).collect()
    }

    const AMMO: [Kind; 3] = [Kind::Ranged, Kind::Bombs, Kind::Nuts];

    #[test]
    fn a_weight_splits_as_the_tables_own_rows_did() {
        needs_names!();
        let own = table(&[(Kind::Bombs, 10), (Kind::Nuts, 30), (Kind::Rupee, 60)]);
        assert_eq!(
            odds(&by_weight(&own, [10, 0, 40, 50], &AMMO).unwrap()),
            [
                (Kind::Heart, 10),
                (Kind::Bombs, 10),
                (Kind::Nuts, 30),
                (Kind::Rupee, 50)
            ]
        );
        assert!(odds(&by_weight(&own, [0; 4], &AMMO).unwrap()).is_empty());
    }

    #[test]
    fn the_odds_always_sum_to_100() {
        needs_names!();
        for weights in [[1, 1, 1, 0], [25; 4], [0, 0, 7, 0], [100, 3, 41, 9]] {
            let all = odds(&by_weight(&table(&[]), weights, &AMMO).unwrap());
            assert_eq!(all.iter().map(|(_, n)| n).sum::<i32>(), 100, "{all:?}");
        }
    }

    #[test]
    fn by_need_ends_on_the_tables_own_rupee() {
        needs_names!();
        let mut own = table(&[(Kind::Heart, 10), (Kind::Rupee, 90)]);
        let red = Byml::String(reference(actor::OBJ_RUPEE_RED).into());
        let Some(Byml::Array(items)) = own.get_mut(field::ITEMS.get()) else {
            panic!("no rows");
        };
        let rupee = items[1].as_mut_map().unwrap();
        rupee.insert(field::DROP_ACTOR_NAME.get().into(), red.clone());
        let need = by_need(&own, &AMMO).unwrap();
        let last = need[field::ITEMS_MAX_THIRD_CANDIDATE.get()]
            .as_map()
            .unwrap();
        assert_eq!(last[field::DROP_ACTOR_NAME.get()], red);
        assert_eq!(rows(&need).count(), AMMO.len() + 1);
        assert!(!need.contains_key(field::ITEMS.get()));
        // One that picks by need already keeps its own candidates.
        assert_eq!(by_need(&need, &[Kind::Heart]).unwrap(), need);
    }
}
