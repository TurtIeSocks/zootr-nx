//! One GameData value by its hash: found once through the type tables'
//! maps, then read or written where it sits.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use anyhow::{Context, Result, anyhow, bail, ensure};

use zootr_hook::layout::At;
use zootr_hook::layout::data::{Binary, String64, Table};

use super::Shape::{Blob, Inline, List};
use super::hex::unhex;
use super::{
    Memory, Row, TYPES, Values, entries_pointer, items, manager, map_pairs, quad, show, sized,
    table,
};
use zootr_game::gamedata::GameData;
use zootr_game::saved::{Reads, Saved, Writes};
use zootr_game::value;

/// A value's row of [`TYPES`] and its index in that table, or `None` for a
/// hash the game doesn't hold.
type Place = Option<(&'static Row, u32)>;

/// Where values were found: each one's place in its table, each table's
/// entries, and the pointers to the manager. All of it is checked as it's
/// used, never trusted.
#[derive(Default)]
pub struct Places(Mutex<Kept>);

#[derive(Default)]
struct Kept {
    /// The manager the places and entries were found under.
    manager: u64,
    places: HashMap<u32, Place>,
    /// Each table's entries, by its row.
    entries: HashMap<usize, u64>,
    /// The global, the word it holds, and the manager that word points at.
    chain: Option<(u64, u64, u64)>,
}

impl Places {
    /// What was found under `manager`.
    fn under(&self, manager: u64) -> std::sync::MutexGuard<'_, Kept> {
        let mut held = self.0.lock().unwrap();
        if held.manager != manager {
            held.manager = manager;
            held.places.clear();
            held.entries.clear();
        }
        held
    }

    fn get(&self, manager: u64, hash: u32) -> Option<Place> {
        self.under(manager).places.get(&hash).copied()
    }

    fn put(&self, manager: u64, hash: u32, place: Place) {
        self.under(manager).places.insert(hash, place);
    }

    /// `global`'s word and the manager, as last read.
    fn chain(&self, global: u64) -> Option<(u64, u64)> {
        let held = self.0.lock().unwrap();
        (held.chain).and_then(|(g, word, manager)| (g == global).then_some((word, manager)))
    }

    /// Forgets the pointers, once they've moved.
    fn forget(&self) {
        let mut held = self.0.lock().unwrap();
        held.chain = None;
        held.entries.clear();
    }
}

/// The manager's pointer `global` holds, and the manager, from `places`
/// when kept. Whether they were read just now.
fn chain(mem: &impl Memory, places: &Places, global: u64) -> Result<(u64, u64, bool)> {
    if let Some((word, manager)) = places.chain(global) {
        return Ok((word, manager, false));
    }
    let word = mem.u64(global)?;
    let manager = mem.u64(word)?;
    places.0.lock().unwrap().chain = Some((global, word, manager));
    Ok((word, manager, true))
}

/// `row`'s entries under `manager`, from `places` when kept. Whether they
/// were read just now.
fn entries(mem: &impl Memory, places: &Places, manager: u64, row: &Row) -> Result<(u64, bool)> {
    if let Some(&at) = places.under(manager).entries.get(&row.0) {
        return Ok((at, false));
    }
    let at = mem.u64(entries_pointer(manager, row))?;
    places.under(manager).entries.insert(row.0, at);
    Ok((at, true))
}

/// Where each hash's entry is, as far as `places` knows, and the kept
/// pointers it was found through: the words to read, and what each should
/// hold. `check` and `expect` are empty when every pointer was read just
/// now.
struct Spots {
    at: Vec<Option<(&'static Row, u64)>>,
    check: Vec<(u64, usize)>,
    expect: Vec<u64>,
}

fn spots(mem: &impl Memory, places: &Places, global: u64, hashes: &[u32]) -> Result<Spots> {
    let (word, manager, mut fresh) = chain(mem, places, global)?;
    let mut s = Spots {
        at: Vec::new(),
        check: vec![(global, 8), (word, 8)],
        expect: vec![word, manager],
    };
    for found in places_of(mem, manager, hashes)? {
        let at = match found {
            Some((row, i)) => {
                let (list, read) = entries(mem, places, manager, row)?;
                fresh &= read;
                let pointer = entries_pointer(manager, row);
                if !s.check.contains(&(pointer, 8)) {
                    s.check.push((pointer, 8));
                    s.expect.push(list);
                }
                Some((row, list + u64::from(i) * row.2 as u64))
            }
            None => None,
        };
        s.at.push(at);
    }
    if fresh {
        (s.check, s.expect) = Default::default();
    }
    Ok(s)
}

/// What [`read_checked`] read for one hash: its row, its entry's address,
/// and the bytes `pick` asked for there.
type Checked = Option<(&'static Row, u64, Option<Vec<u8>>)>;

/// What [`read_checked`] returns: each hash's [`Checked`], then `extra`.
type Pass = (Vec<Checked>, Vec<Vec<u8>>);

/// For each of `hashes`, the range `pick` names off its row and entry,
/// read in one pass with the pointers it was found through, and `extra`
/// beside them. Should a pointer have moved, or lead somewhere that no
/// longer reads (kept while the game was still starting), everything is
/// found again and read once more: a stale address never answers.
fn read_checked(
    mem: &impl Memory,
    global: u64,
    hashes: &[u32],
    pick: impl Fn(&'static Row, u64) -> Option<(u64, usize)>,
    extra: &[(u64, usize)],
) -> Result<Pass> {
    let local = Places::default();
    let places = mem.places().unwrap_or(&local);
    let mut failed = None;
    for _ in 0..2 {
        match read_once(mem, places, global, hashes, &pick, extra) {
            Ok(Some(got)) => return Ok(got),
            Ok(None) => failed = None,
            Err(e) => failed = Some(e),
        }
        places.forget();
    }
    Err(failed.unwrap_or_else(|| anyhow!("GameData moved while it was being read")))
}

/// One pass of [`read_checked`], or `None` when a kept pointer moved.
fn read_once(
    mem: &impl Memory,
    places: &Places,
    global: u64,
    hashes: &[u32],
    pick: impl Fn(&'static Row, u64) -> Option<(u64, usize)>,
    extra: &[(u64, usize)],
) -> Result<Option<Pass>> {
    let s = spots(mem, places, global, hashes)?;
    let picks: Vec<_> = (s.at.iter())
        .map(|at| at.and_then(|(row, entry)| pick(row, entry)))
        .collect();
    let mut ranges = s.check.clone();
    ranges.extend(picks.iter().flatten());
    ranges.extend(extra);
    let mut got = mem.read_many(&ranges)?.into_iter();
    let held = (got.by_ref().take(s.check.len())).map(|b| (b.len() == 8).then(|| quad(&b, 0)));
    if !held.eq(s.expect.iter().map(|&e| Some(e))) {
        return Ok(None);
    }
    let out = (s.at.iter().zip(&picks))
        .map(|(at, pick)| at.map(|(row, entry)| (row, entry, pick.and_then(|_| got.next()))))
        .collect();
    Ok(Some((out, got.collect())))
}

/// The bytes of `hash`'s current value, held inline, and `extra` read in
/// the same pass. See [`read_checked`].
pub fn value_with(
    mem: &impl Memory,
    global: u64,
    hash: u32,
    extra: &[(u64, usize)],
) -> Result<(Vec<u8>, Vec<Vec<u8>>)> {
    let inline = |row: &Row, entry| match row.3 {
        Inline(off, len) => Some((entry + off as u64, len)),
        _ => None,
    };
    let (mut got, extra) = read_checked(mem, global, &[hash], inline, extra)?;
    match got.remove(0) {
        Some((_, _, Some(bytes))) => Ok((bytes, extra)),
        None => Err(Unheld(hash).into()),
        Some(_) => bail!("{hash:#010x} isn't a value the game holds inline"),
    }
}

/// The bytes of `hash`'s current value, held inline.
pub fn value(mem: &impl Memory, global: u64, hash: u32) -> Result<Vec<u8>> {
    Ok(value_with(mem, global, hash, &[])?.0)
}

/// The Int `hash` holds now.
pub fn int(mem: &impl Memory, global: u64, hash: u32) -> Result<i32> {
    let bytes = value(mem, global, hash)?;
    let bytes = bytes.as_slice().try_into().context("an Int is 4 bytes")?;
    Ok(i32::from_le_bytes(bytes))
}

/// What `id` holds now, as its own type. An entry the game holds as another
/// type is refused.
pub fn read_as<K: Reads>(mem: &impl Memory, global: u64, id: Saved<K>) -> Result<K::Value> {
    let inline = |row: &Row, entry| match row.3 {
        Inline(off, len) if row.1 == K::KIND => Some((entry + off as u64, len)),
        _ => None,
    };
    let (mut got, _) = read_checked(mem, global, &[id.id()], inline, &[])?;
    match got.remove(0) {
        Some((_, _, Some(bytes))) => K::read(&bytes).with_context(|| format!("{id} is cut short")),
        Some((row, ..)) => bail!("{id} is {} in the game, not {}", row.1, K::KIND),
        None => Err(Unheld(id.id()).into()),
    }
}

/// [`set`]s `id` to a value of its own type. An entry the game holds as
/// another type is refused.
pub fn write_as<K: Writes>(
    mem: &impl Memory,
    global: u64,
    id: Saved<K>,
    value: K::Value,
) -> Result<()> {
    if let Some((row, _)) = find(mem, global, id.id())? {
        ensure!(
            row.1 == K::KIND,
            "{id} is {} in the game, not {}",
            row.1,
            K::KIND
        );
    }
    set(mem, global, id.id(), &value.to_string())
}

fn find(mem: &impl Memory, global: u64, hash: u32) -> Result<Option<(&'static Row, u64)>> {
    let manager = manager(mem, global)?;
    let Some((row, i)) = place(mem, manager, hash)? else {
        return Ok(None);
    };
    let entries = mem.u64(entries_pointer(manager, row))?;
    Ok(Some((row, entries + u64::from(i) * row.2 as u64)))
}

/// `hash`'s place, from [`Memory::places`] once it's been found.
fn place(mem: &impl Memory, manager: u64, hash: u32) -> Result<Place> {
    Ok(places_of(mem, manager, &[hash])?[0])
}

/// Each of `hashes`' places: from [`Memory::places`] where found before,
/// the rest found together in one [`scan`].
fn places_of(mem: &impl Memory, manager: u64, hashes: &[u32]) -> Result<Vec<Place>> {
    let kept = mem.places();
    let mut out: Vec<_> = (hashes.iter())
        .map(|&h| kept.and_then(|k| k.get(manager, h)))
        .collect();
    let missing: Vec<u32> = (hashes.iter().zip(&out))
        .filter(|(_, o)| o.is_none())
        .map(|(&h, _)| h)
        .collect();
    if !missing.is_empty() {
        let found = scan(mem, manager, &missing)?;
        for (&hash, place) in hashes.iter().zip(&mut out) {
            if place.is_none() {
                let told = found.get(&hash).copied();
                if let (Some(kept), Some(told)) = (kept, told) {
                    kept.put(manager, hash, told);
                }
                *place = Some(told.flatten());
            }
        }
    }
    Ok(out.into_iter().map(Option::unwrap).collect())
}

/// `hashes`' places, read from the tables' maps: every table's header in
/// one read, then every map in another, however many hashes there are.
/// A hash goes by the first table whose map lists it. One no map lists is
/// `None`, or left out while a table's map isn't made yet: the game is
/// still starting, and may hold it once it has.
fn scan(mem: &impl Memory, manager: u64, hashes: &[u32]) -> Result<HashMap<u32, Place>> {
    let heads: Vec<_> = TYPES
        .iter()
        .map(|row| (table(manager, row).addr(), Table::MAP_SIZE.end()))
        .collect();
    let heads = mem.read_many(&heads)?;
    let mut maps = Vec::new();
    let mut unmade = false;
    for (row, head) in TYPES.iter().zip(&heads) {
        let cap = Table::MAP_SIZE.read(head) as usize;
        unmade |= cap == 0 && Table::COUNT.read(head) > 0;
        if cap > 0 {
            maps.push((
                row,
                Table::COUNT.read(head),
                (Table::MAP.read(head).addr(), sized(row.1, cap * 8)?),
            ));
        }
    }
    // No map at all is a manager not filled in yet.
    unmade |= maps.is_empty();
    let ranges: Vec<_> = maps.iter().map(|m| m.2).collect();
    let wanted: HashSet<u32> = hashes.iter().copied().collect();
    let mut found = HashMap::new();
    for ((row, count, _), map) in maps.iter().zip(mem.read_many(&ranges)?) {
        let mut seen = HashSet::new();
        for (hash, i) in map_pairs(&map) {
            if wanted.contains(&hash)
                && !found.contains_key(&hash)
                && seen.insert(hash)
                && i < *count
            {
                found.insert(hash, Some((*row, i)));
            }
        }
    }
    if !unmade {
        for hash in wanted {
            found.entry(hash).or_insert(None);
        }
    }
    Ok(found)
}

/// Whether each Bool in `hashes` is true, in one read once their places
/// are known: one request over a bridge. A hash the game doesn't hold as a
/// Bool reads false.
pub fn bools(mem: &impl Memory, global: u64, hashes: &[u32]) -> Result<Vec<bool>> {
    let held = held_bools(mem, global, hashes)?;
    Ok(held.into_iter().map(|on| on == Some(true)).collect())
}

/// [`bools`], `None` for a hash the game doesn't hold as a Bool.
pub fn held_bools(mem: &impl Memory, global: u64, hashes: &[u32]) -> Result<Vec<Option<bool>>> {
    nonzero_of(mem, global, hashes, |row| row.1 == "Bool")
}

/// Whether each value in `hashes` held inline, of any type, is other than
/// zero: [`bools`] for Ints and the rest too. A hash the game doesn't hold
/// inline reads false.
pub fn nonzero(mem: &impl Memory, global: u64, hashes: &[u32]) -> Result<Vec<bool>> {
    let held = nonzero_of(mem, global, hashes, |_| true)?;
    Ok(held.into_iter().map(|on| on == Some(true)).collect())
}

/// Whether each of `hashes` held inline in a row `kept` keeps is other
/// than zero, in one read once their places are known.
fn nonzero_of(
    mem: &impl Memory,
    global: u64,
    hashes: &[u32],
    kept: impl Fn(&Row) -> bool,
) -> Result<Vec<Option<bool>>> {
    let value = |row: &'static Row, entry| match row.3 {
        Inline(at, len) if kept(row) => Some((entry + at as u64, len)),
        _ => None,
    };
    let (got, _) = read_checked(mem, global, hashes, value, &[])?;
    Ok((got.into_iter())
        .map(|g| g.and_then(|(_, _, b)| b).map(|b| b.iter().any(|&b| b != 0)))
        .collect())
}

/// Where a value held inline keeps its current value: its type, address
/// and width. A scalar's saved copy sits right after. See
/// [`value::encode`] for what's writable.
pub fn locate(mem: &impl Memory, global: u64, hash: u32) -> Result<(&'static str, u64, usize)> {
    inline(mem, global, hash)?
        .with_context(|| format!("{hash:#010x} isn't a value the game holds inline"))
}

/// [`locate`], `None` for a hash the game holds no inline value for.
pub fn inline(
    mem: &impl Memory,
    global: u64,
    hash: u32,
) -> Result<Option<(&'static str, u64, usize)>> {
    if let Some(((_, kind, _, Inline(off, len)), entry)) = find(mem, global, hash)? {
        return Ok(Some((kind, entry + *off as u64, *len)));
    }
    Ok(None)
}

/// Why [`read`] has no value to give: the game holds none for the hash.
#[derive(Debug)]
pub struct Unheld(pub u32);

impl std::fmt::Display for Unheld {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{:#010x} isn't a value the game holds", self.0)
    }
}

impl std::error::Error for Unheld {}

/// The most array elements [`read`] spells out.
const SHOWN: usize = 64;

/// The current value of any entry the game holds, as the Live tab shows it:
/// an array's elements in brackets, a binary's size, a struct's members one
/// per line, `?` for one the game doesn't hold ([`Unheld`]). Any other
/// failed read of a member fails the whole.
pub fn read(mem: &impl Memory, gd: &GameData, global: u64, hash: u32) -> Result<String> {
    if gd.kind(hash) == Some("Struct") {
        let lines = (gd.members(hash)?.into_iter())
            .map(|(member, value)| {
                let now = match read(mem, gd, global, value) {
                    Err(e) if e.is::<Unheld>() => "?".into(),
                    now => now?,
                };
                Ok(format!("{} = {now}", gd.bare(member)))
            })
            .collect::<Result<Vec<String>>>()?;
        return Ok(lines.join("\n"));
    }
    let whole = |row: &Row, entry| Some((entry, row.2));
    let (mut got, _) = read_checked(mem, global, &[hash], whole, &[])?;
    let Some(((_, kind, _, shape), _, Some(entry))) = got.remove(0) else {
        return Err(Unheld(hash).into());
    };
    let items = items(mem, kind, &entry, *shape)?;
    Ok(match *kind {
        "Binary" => format!("{} bytes", items[0].len()),
        k if k.ends_with("Array") => {
            let more = items.len().saturating_sub(SHOWN);
            let mut shown: Vec<_> = items.iter().take(SHOWN).map(|b| show(gd, k, b)).collect();
            if more > 0 {
                shown.push(format!("... {more} more"));
            }
            format!("[{}]", shown.join(", "))
        }
        k => show(gd, k, &items[0]),
    })
}

/// How far past a `kind`'s current value, held inline in `width` bytes, its
/// saved copy is. Text has none but a String64: the next slot follows it.
pub(super) fn saved_at(kind: &str, width: usize) -> Option<usize> {
    match value::input(kind) {
        value::Input::Text => (kind == "String64").then_some(String64::SAVED.at()),
        _ => Some(width),
    }
}

/// Writes the current value and its saved copy ([`saved_at`]), the one the
/// game saves from. A number array takes its elements comma-separated, written
/// over both its copies and padded with zeros: never more than it holds.
/// Data pages only.
///
/// Its address is checked first (see [`read_checked`]): a write never
/// goes through a stale one.
pub fn set(mem: &impl Memory, global: u64, hash: u32, value: &str) -> Result<()> {
    let whole = |row: &Row, entry| Some((entry, row.2));
    let (mut got, _) = read_checked(mem, global, &[hash], whole, &[])?;
    let Some(((_, kind, _, shape), at, Some(entry))) = got.remove(0) else {
        bail!("{hash:#010x} isn't a value the game holds")
    };
    match *shape {
        Inline(off, width) => {
            let bytes = value::encode(kind, value, width)?;
            let at = at + off as u64;
            match saved_at(kind, width) {
                None => mem.write(at, &bytes),
                Some(after) if after == width => mem.write(at, &bytes.repeat(2)),
                Some(after) => {
                    mem.write(at, &bytes)?;
                    mem.write(at + after as u64, &bytes)
                }
            }
        }
        List(list, width, 0) if value::input(kind) == value::Input::Number => {
            set_list(mem, kind, &entry[list..], width, value)
        }
        Blob(copy) => set_blob(mem, at, &entry, copy, value),
        _ => bail!("{hash:#010x} is a {kind}, which isn't written here"),
    }
}

/// [`set`] for an array of numbers, `list` its bytes from its start on.
fn set_list(mem: &impl Memory, kind: &str, list: &[u8], width: usize, value: &str) -> Result<()> {
    let len = Values::LEN.read(list);
    sized(kind, len.saturating_mul(width))?;
    let copies = [list, &list[Values::SAVED.at()..]];
    for copy in copies {
        ensure!(
            Values::LEN.read(copy) == len && !Values::VALUES.read(copy).is_null(),
            "the game holds this {kind}'s two copies differently, so neither was written"
        );
    }
    let given: Vec<&str> = value.split(',').map(str::trim).collect();
    ensure!(
        given.len() <= len,
        "a {kind} of {len} can't take {} values",
        given.len()
    );
    let padded = given.into_iter().chain(std::iter::repeat("0")).take(len);
    let bytes = (padded.map(|v| value::encode(kind, v, width)))
        .collect::<Result<Vec<_>>>()?
        .concat();
    for copy in copies {
        mem.write(Values::VALUES.read(copy).addr(), &bytes)?;
    }
    Ok(())
}

/// [`set`] for a binary, given as hex: written over both its copies, the
/// first at `copy` in entry `e` (at `at`), padded with zeros to fill each, as
/// the game saves one.
fn set_blob(mem: &impl Memory, at: u64, e: &[u8], copy: usize, value: &str) -> Result<()> {
    let hex: String = value.split_whitespace().collect();
    ensure!(
        hex.len().is_multiple_of(2),
        "a Binary takes hex, two digits a byte"
    );
    let given = unhex(&hex).map_err(|_| anyhow!("a Binary takes hex"))?;
    let copies = [copy, copy + Binary::SAVED.at()];
    for c in copies {
        let cap = sized("Binary", Binary::ROOM.read(&e[c..]))?;
        ensure!(
            given.len() <= cap,
            "a Binary of {cap} bytes can't take {}",
            given.len()
        );
    }
    for c in copies {
        let (mut bytes, copy) = (given.clone(), &e[c..]);
        bytes.resize(Binary::ROOM.read(copy), 0);
        mem.write(Binary::BYTES.read(copy).addr(), &bytes)?;
        mem.set(At::from(at + c as u64), Binary::SIZE, bytes.len())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use zootr_game::saved;

    use super::super::tests::{Fake, HEAD, entry, game, hash, ints};
    use super::*;
    use crate::live::table;

    #[derive(Debug, PartialEq)]
    enum Read {
        One(usize),
        /// A `read_many`, by its range count.
        Many(usize),
    }
    use Read::*;

    /// [`Fake`] keeping [`Places`] as a [`Game`] does, with its reads.
    struct Kept(Fake, Places, std::cell::RefCell<Vec<Read>>);

    impl Kept {
        fn reads(&self) -> Vec<Read> {
            self.2.take()
        }
    }

    impl Memory for Kept {
        fn read(&self, at: u64, len: usize) -> Result<Vec<u8>> {
            self.2.borrow_mut().push(One(len));
            self.0.read(at, len)
        }

        fn write(&self, at: u64, data: &[u8]) -> Result<()> {
            self.0.write(at, data)
        }

        fn read_many(&self, ranges: &[(u64, usize)]) -> Result<Vec<Vec<u8>>> {
            self.2.borrow_mut().push(Many(ranges.len()));
            ranges
                .iter()
                .map(|&(at, len)| self.0.read(at, len))
                .collect()
        }

        fn places(&self) -> Option<&Places> {
            Some(&self.1)
        }
    }

    fn kept(fake: Fake) -> Kept {
        Kept(fake, Places::default(), Default::default())
    }

    #[test]
    fn a_kept_place_reads_no_map_again() {
        let mem = kept(ints([5, 7]));
        let first = locate(&mem, 0x1000, hash(2, 1)).unwrap();
        mem.reads();
        let (_, at, _) = locate(&mem, 0x1000, hash(2, 1)).unwrap();
        assert_eq!(at, first.1);
        assert_eq!(mem.u32(at).unwrap(), 7);
        // The manager, the table's entries, then the value.
        assert_eq!(mem.reads(), [One(8), One(8), One(8), One(4)]);
    }

    #[test]
    fn bools_read_every_flag_in_one_request() {
        let on = |b: u8| entry(0, &[(0x16, &[b])]);
        let int = entry(2, &[(0x1c, &1u32.to_le_bytes())]);
        let mem = kept(game(&[(0, vec![on(1), on(0), on(1)]), (2, vec![int])], &[]));
        let hashes = [hash(0, 0), hash(0, 1), hash(0, 2), hash(2, 0), 0xdead];
        let want = [true, false, true, false, false];
        assert_eq!(bools(&mem, 0x1000, &hashes).unwrap(), want);
        mem.reads();
        assert_eq!(bools(&mem, 0x1000, &hashes).unwrap(), want);
        // The flags at once with the pointers to them (the global's word,
        // the manager, the Bool and Int tables' entries): no map again,
        // even for the hash the game doesn't hold.
        assert_eq!(mem.reads(), [Many(4 + 3)]);
        // An Int and the unknown hash are no Bool, not a Bool that's off.
        let held = [Some(true), Some(false), Some(true), None, None];
        assert_eq!(held_bools(&mem, 0x1000, &hashes).unwrap(), held);
    }

    #[test]
    fn nonzero_reads_every_value_of_any_type_in_one_request() {
        let on = |b: u8| entry(0, &[(0x16, &[b])]);
        let int = |n: u32| entry(2, &[(0x1c, &n.to_le_bytes())]);
        let mem = kept(game(
            &[(0, vec![on(1), on(0)]), (2, vec![int(0), int(256)])],
            &[],
        ));
        let hashes = [hash(0, 0), hash(0, 1), hash(2, 0), hash(2, 1), 0xdead];
        let want = [true, false, false, true, false];
        assert_eq!(nonzero(&mem, 0x1000, &hashes).unwrap(), want);
        mem.reads();
        assert_eq!(nonzero(&mem, 0x1000, &hashes).unwrap(), want);
        assert_eq!(mem.reads(), [Many(4 + 4)]);
    }

    #[test]
    fn a_cold_pass_reads_each_map_once_however_many_flags() {
        let on = |b: u8| entry(0, &[(0x16, &[b])]);
        let flags: Vec<_> = (0..40).map(|i| on((i % 2) as u8)).collect();
        let fresh = || kept(game(&[(0, flags.clone())], &[]));
        let reads = |n: u32| {
            let mem = fresh();
            let hashes: Vec<_> = (0..n).map(|i| hash(0, i)).collect();
            let got = bools(&mem, 0x1000, &hashes).unwrap();
            assert_eq!(got, (0..n).map(|i| i % 2 == 1).collect::<Vec<_>>());
            mem.reads().len()
        };
        assert_eq!(reads(1), reads(40));
    }

    /// Where [`movable`] moves its manager and entries to.
    const MANAGER: u64 = 0x40000;
    const ENTRIES: u64 = 0x50000;

    /// [`ints`]'s game, with room to move its manager and Int entries.
    fn movable() -> Kept {
        let int = |v: u32| entry(2, &[(0x1c, &v.to_le_bytes())]);
        let room = [(MANAGER, vec![0; HEAD]), (ENTRIES, vec![0; 0x100])];
        kept(game(&[(2, vec![int(5), int(7)])], &room))
    }

    /// Moves the manager and its Int entries, as a reload might. Says
    /// where the old entries were.
    fn move_manager(mem: &Kept) -> u64 {
        let (fake, row) = (&mem.0, TYPES.iter().find(|t| t.0 == 2).unwrap());
        let pointer = entries_pointer(0, row) as usize;
        let mut manager = fake.read(0x3000, HEAD).unwrap();
        let old = quad(&manager, pointer);
        fake.write(ENTRIES, &fake.read(old, 2 * row.2).unwrap())
            .unwrap();
        manager[pointer..pointer + 8].copy_from_slice(&ENTRIES.to_le_bytes());
        fake.write(MANAGER, &manager).unwrap();
        fake.write(0x2000, &MANAGER.to_le_bytes()).unwrap();
        old
    }

    #[test]
    fn a_warm_value_is_one_read() {
        let mem = movable();
        assert_eq!(value(&mem, 0x1000, hash(2, 1)).unwrap(), 7u32.to_le_bytes());
        mem.reads();
        assert_eq!(value(&mem, 0x1000, hash(2, 1)).unwrap(), 7u32.to_le_bytes());
        // The global's word, the manager, the Int entries, the value.
        assert_eq!(mem.reads(), [Many(4)]);
    }

    #[test]
    fn a_moved_manager_is_found_again() {
        let mem = movable();
        value(&mem, 0x1000, hash(2, 1)).unwrap();
        let old = move_manager(&mem);
        let stride = TYPES.iter().find(|t| t.0 == 2).unwrap().2 as u64;
        mem.0
            .write(old + stride + 0x1c, &99u32.to_le_bytes())
            .unwrap();
        assert_eq!(value(&mem, 0x1000, hash(2, 1)).unwrap(), 7u32.to_le_bytes());
        assert!(bools(&mem, 0x1000, &[hash(2, 1)]).is_ok());
    }

    #[test]
    fn a_table_read_while_the_game_starts_is_found_again_once_filled() {
        let mem = movable();
        let row = TYPES.iter().find(|t| t.0 == 2).unwrap();
        let pointer = 0x3000 + entries_pointer(0, row);
        let entries = mem.0.read(pointer, 8).unwrap();
        // Starting, the game hasn't set the table's entries yet.
        mem.0.write(pointer, &[0; 8]).unwrap();
        assert!(value(&mem, 0x1000, hash(2, 1)).is_err());
        mem.0.write(pointer, &entries).unwrap();
        assert_eq!(value(&mem, 0x1000, hash(2, 1)).unwrap(), 7u32.to_le_bytes());
    }

    #[test]
    fn a_hash_asked_while_its_map_is_empty_is_asked_again() {
        let mem = movable();
        let row = TYPES.iter().find(|t| t.0 == 2).unwrap();
        let cap = Table::MAP_SIZE.span(table(0x3000, row)).0;
        let filled = mem.0.read(cap, 4).unwrap();
        // Starting, the game hasn't made the table's map yet.
        mem.0.write(cap, &[0; 4]).unwrap();
        assert!(value(&mem, 0x1000, hash(2, 1)).is_err());
        mem.0.write(cap, &filled).unwrap();
        assert_eq!(value(&mem, 0x1000, hash(2, 1)).unwrap(), 7u32.to_le_bytes());
    }

    #[test]
    fn a_write_after_a_move_lands_at_the_new_address() {
        let mem = movable();
        value(&mem, 0x1000, hash(2, 1)).unwrap();
        let old = move_manager(&mem);
        set(&mem, 0x1000, hash(2, 1), "42").unwrap();
        let stride = TYPES.iter().find(|t| t.0 == 2).unwrap().2 as u64;
        let at = |base: u64| mem.0.u32(base + stride + 0x1c).unwrap();
        assert_eq!((at(old), at(ENTRIES)), (7, 42));
    }

    #[test]
    fn a_new_manager_forgets_every_place() {
        let places = Places::default();
        places.put(1, 7, Some((&TYPES[0], 3)));
        assert!(places.get(1, 7).is_some());
        assert!(places.get(2, 7).is_none());
        assert!(places.get(1, 7).is_none());
    }

    #[test]
    fn locate_finds_a_scalar_through_its_map() {
        let mem = ints([5, 7]);
        let (kind, at, len) = locate(&mem, 0x1000, hash(2, 1)).unwrap();
        assert_eq!((kind, at, len), ("Int", 0x10000 + 0x28 + 0x1c, 4));
        assert_eq!(mem.u32(at).unwrap(), 7);
        assert!(locate(&mem, 0x1000, 0xdead).is_err());
    }

    /// An entry of `K`, the first in its table.
    fn first<K>(slot: usize) -> Saved<K> {
        Saved::at(hash(slot, 0))
    }

    #[test]
    fn an_entry_reads_and_writes_as_its_own_type() {
        let mem = ints([5, 7]);
        assert_eq!(read_as(&mem, 0x1000, first::<saved::Int>(2)).unwrap(), 5);
        write_as(&mem, 0x1000, first::<saved::Int>(2), 42).unwrap();
        assert_eq!(read_as(&mem, 0x1000, first::<saved::Int>(2)).unwrap(), 42);
        assert_eq!(value(&mem, 0x1000, hash(2, 1)).unwrap(), 7i32.to_le_bytes());
    }

    #[test]
    fn an_entry_of_another_type_than_its_row_says_is_refused() {
        let mem = ints([1, 7]);
        for err in [
            read_as(&mem, 0x1000, first::<saved::Bool>(2)).unwrap_err(),
            write_as(&mem, 0x1000, first::<saved::Bool>(2), true).unwrap_err(),
        ] {
            assert_eq!(err.to_string(), "#0000a020 is Int in the game, not Bool");
        }
        assert_eq!(value(&mem, 0x1000, hash(2, 0)).unwrap(), 1i32.to_le_bytes());
        assert!(read_as(&mem, 0x1000, Saved::<saved::Int>::at(0xdead)).is_err());
    }

    #[test]
    fn a_value_the_game_doesnt_hold_is_said_as_its_own_error() {
        let mem = ints([5, 7]);
        let err = read(&mem, &GameData::default(), 0x1000, 0xdead).unwrap_err();
        assert_eq!(err.to_string(), "0x0000dead isn't a value the game holds");
        assert!(err.is::<Unheld>());
    }

    #[test]
    fn a_struct_member_the_game_doesnt_hold_is_a_question_mark_and_a_failed_read_fails() {
        let gd = GameData::default().with_struct("FakeStruct", &["FakeMember"]);
        let fake = ounce_formats::murmur3(b"FakeStruct");
        let read = read(&ints([5, 7]), &gd, 0x1000, fake).unwrap();
        assert_eq!(read, "FakeMember = ?");
        let err = super::read(&Unreadable, &gd, 0x1000, fake).unwrap_err();
        assert!(!err.is::<Unheld>(), "{err:#}");
    }

    /// Memory no read reaches: a game whose connection is gone.
    struct Unreadable;

    impl Memory for Unreadable {
        fn read(&self, at: u64, _: usize) -> Result<Vec<u8>> {
            anyhow::bail!("FakeConnection lost reading {at:#x}")
        }

        fn write(&self, at: u64, _: &[u8]) -> Result<()> {
            anyhow::bail!("FakeConnection lost writing {at:#x}")
        }
    }

    #[test]
    fn a_wide_string_write_leaves_the_next_slot_alone() {
        needs_names!();
        let next = [0xee; 0xa8 - 0x74];
        let mem = game(&[(26, vec![entry(26, &[(0x74, &next)])])], &[]);
        set(&mem, 0x1000, hash(26, 0), "Hi").unwrap();
        let (_, at, len) = locate(&mem, 0x1000, hash(26, 0)).unwrap();
        let mut want = vec![b'H', 0, b'i', 0];
        want.resize(len, 0);
        assert_eq!(mem.read(at, len).unwrap(), want);
        assert_eq!(mem.read(at + len as u64, next.len()).unwrap(), next);
    }

    #[test]
    fn a_text_of_64_bytes_is_written_over_its_saved_copy_too() {
        needs_names!();
        let mem = game(&[(16, vec![entry(16, &[(0x74, &[0xee; 0x94])])])], &[]);
        set(&mem, 0x1000, hash(16, 0), "Hi").unwrap();
        let (_, at, len) = locate(&mem, 0x1000, hash(16, 0)).unwrap();
        let mut want = b"Hi".to_vec();
        want.resize(len, 0);
        for at in [at, at + 0x50] {
            assert_eq!(mem.read(at, len).unwrap(), want);
        }
        assert_eq!(mem.read(at + 0x40, 0x10).unwrap(), [0xee; 0x10]);
    }

    #[test]
    fn a_number_array_with_a_copy_missing_is_refused_unwritten() {
        needs_names!();
        let pairs: [(usize, &[u8]); 2] = [
            (0x20, &2u64.to_le_bytes()),
            (0x28, &0x50000u64.to_le_bytes()),
        ];
        let mem = game(
            &[(21, vec![entry(21, &pairs)])],
            &[(0x50000, vec![0xee; 8])],
        );
        assert!(set(&mem, 0x1000, hash(21, 0), "4, 7").is_err());
        assert_eq!(mem.read(0x50000, 8).unwrap(), [0xee; 8]);
    }

    #[test]
    fn read_shows_any_kind_the_way_the_live_tab_does() {
        needs_names!();
        let gd = GameData::default();
        let list = entry(
            3,
            &[
                (0x20, &3u64.to_le_bytes()),
                (0x28, &0x50000u64.to_le_bytes()),
            ],
        );
        let items: Vec<u8> = [1i32, -2, 3]
            .into_iter()
            .flat_map(i32::to_le_bytes)
            .collect();
        let blob = entry(
            18,
            &[
                (0x20, &0x60000u64.to_le_bytes()),
                (0x28, &0x300u64.to_le_bytes()),
            ],
        );
        let mem = game(
            &[
                (2, vec![entry(2, &[(0x1c, &(-5i32).to_le_bytes())])]),
                (3, vec![list]),
                (18, vec![blob]),
            ],
            &[(0x50000, items), (0x60000, vec![0; 0x300])],
        );
        let at = |slot| read(&mem, &gd, 0x1000, hash(slot, 0)).unwrap();
        assert_eq!(at(2), "-5");
        assert_eq!(at(3), "[1, -2, 3]");
        assert_eq!(at(18), "768 bytes");
        assert!(read(&mem, &gd, 0x1000, 0xdead).is_err());
    }

    #[test]
    fn a_number_array_is_written_over_both_its_copies_and_padded() {
        needs_names!();
        let pairs: [(usize, &[u8]); 4] = [
            (0x20, &8u64.to_le_bytes()),
            (0x28, &0x50000u64.to_le_bytes()),
            (0x30, &8u64.to_le_bytes()),
            (0x38, &0x51000u64.to_le_bytes()),
        ];
        let old = vec![0xee; 32];
        let heap = [(0x50000, old.clone()), (0x51000, old)];
        let mem = game(&[(21, vec![entry(21, &pairs)])], &heap);
        set(&mem, 0x1000, hash(21, 0), "4, 7").unwrap();
        let want: Vec<u8> = [4u32, 7, 0, 0, 0, 0, 0, 0]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect();
        assert_eq!(mem.read(0x50000, 32).unwrap(), want);
        assert_eq!(mem.read(0x51000, 32).unwrap(), want);
        let nine = ["1"; 9].join(",");
        assert!(set(&mem, 0x1000, hash(21, 0), &nine).is_err());
    }

    /// The Scarecrow's recorded take, live: 376 bytes in each copy, both
    /// sized 0 on a new file.
    #[test]
    fn a_binary_is_written_over_both_its_copies_padded_to_fill_them() {
        let copies: [(usize, &[u8]); 4] = [
            (0x18, &8u64.to_le_bytes()),
            (0x20, &0x50000u64.to_le_bytes()),
            (0x30, &8u64.to_le_bytes()),
            (0x38, &0x51000u64.to_le_bytes()),
        ];
        let heap = [(0x50000, vec![0xee; 8]), (0x51000, vec![0xee; 8])];
        let mem = game(&[(18, vec![entry(18, &copies)])], &heap);
        set(&mem, 0x1000, hash(18, 0), "0380 80").unwrap();
        for at in [0x50000, 0x51000] {
            assert_eq!(mem.read(at, 8).unwrap(), [3, 0x80, 0x80, 0, 0, 0, 0, 0]);
        }
        // The one entry, in the first table: each copy's size.
        for size in [0x10028, 0x10040] {
            assert_eq!(mem.read(size, 8).unwrap(), 8u64.to_le_bytes());
        }
        assert!(set(&mem, 0x1000, hash(18, 0), &"00".repeat(9)).is_err());
        assert!(set(&mem, 0x1000, hash(18, 0), "0g").is_err());
    }
}
