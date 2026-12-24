//! GameData values read and written live in the running game, from
//! outside the game. Plain memory access, no hooks. Layout in `docs/research/live-flags.md`.
//! Reading the table is here; `game` attaches to the running game and `poll`
//! watches it for changes.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::sync::LazyLock;
use std::time::Duration;

use anyhow::{Result, bail};

use ounce_formats::KEYED;
use zootr_hook::keys::find;
use zootr_hook::layout::data::{
    self, Array, Binary, Bool, GameData as Manager, Int, Int64, Key, Kind, String16, String32,
    String64, String64Item, Table, Vector3, WString16Item,
};
use zootr_hook::layout::{At, Field, InRows, Path, Plain};

use zootr_game::gamedata::GameData;
use zootr_game::known::field;
use zootr_game::savefile::{self, Change};
use zootr_game::value;

/// Where a type keeps its current value in an entry.
#[derive(Clone, Copy)]
enum Shape {
    /// This many bytes at an offset.
    Inline(usize, usize),
    /// A [`Binary`] at an offset.
    Blob(usize),
    /// An [`Array`] at an offset, of elements this wide whose value starts
    /// this far in.
    List(usize, usize, usize),
}
use Shape::*;

/// An array, whatever its elements.
type Values = Array<()>;

/// A type's manager slot, name, entry stride and current value.
type Row = (usize, &'static str, usize, Shape);

/// The types GameData holds. BoolArray and BinaryArray are left out until
/// their layout is confirmed.
static TYPES: LazyLock<[Row; 21]> = LazyLock::new(|| {
    let text = (String64Item::TEXT.at(), WString16Item::TEXT.at());
    [
        held("Bool", data::BOOL, Bool::NOW),
        held("Int", data::INT, Int::NOW),
        list(field::INT_ARRAY, data::INT_ARRAY, 0),
        held("Float", data::FLOAT, Int::NOW),
        list(field::FLOAT_ARRAY, data::FLOAT_ARRAY, 0),
        held("Enum", data::ENUM, Int::NOW),
        list(field::ENUM_ARRAY, data::ENUM_ARRAY, 0),
        held("Vector3", data::VECTOR3, Vector3::NOW),
        held("String16", data::STRING16, String16::NOW),
        held("String32", data::STRING32, String32::NOW),
        held("String64", data::STRING64, String64::NOW),
        list(field::STRING64_ARRAY, data::STRING64_ARRAY, text.0),
        blob("Binary", data::BINARY),
        held("UInt", data::UINT, Int::NOW),
        list(field::U_INT_ARRAY, data::UINT_ARRAY, 0),
        held("Int64", data::INT64, Int64::NOW),
        list(field::INT64_ARRAY, data::INT64_ARRAY, 0),
        held(field::U_INT64, data::UINT64, Int64::NOW),
        list(field::U_INT64_ARRAY, data::UINT64_ARRAY, 0),
        held(field::W_STRING16, data::WSTRING16, String32::NOW),
        list(field::W_STRING16_ARRAY, data::WSTRING16_ARRAY, text.1),
    ]
});

/// The [`Row`] of a type that keeps its current value in the entry, at `now`.
fn held<V, N>(name: &'static str, kind: Kind<V>, now: Field<V, N>) -> Row {
    let (table, stride, value) = kind.0;
    let shape = Inline(value + now.at(), size_of::<N>());
    (table, name, stride, shape)
}

/// The [`Row`] of an array, whose elements keep their value `skip` in.
fn list<T: InRows>(name: &'static str, kind: Kind<Array<T>>, skip: usize) -> Row {
    let (table, stride, value) = kind.0;
    (table, name, stride, List(value, T::SIZE, skip))
}

/// The [`Row`] of a binary.
fn blob(name: &'static str, kind: Kind<Binary>) -> Row {
    let (table, stride, value) = kind.0;
    (table, name, stride, Blob(value))
}

/// More bytes than this in one read means the layout is off.
const MAX: usize = 1 << 24;
/// How often [`Poll`] is meant to be called.
pub const TICK: Duration = Duration::from_millis(100);
/// More changes than this in [`WINDOW`] mutes a value.
pub const BURST: u32 = 5;
pub const WINDOW: Duration = Duration::from_secs(10);

/// A running game's memory: read directly through Mach, or another
/// backend.
pub trait Memory {
    fn read(&self, at: u64, len: usize) -> Result<Vec<u8>>;

    fn write(&self, at: u64, data: &[u8]) -> Result<()>;

    /// A write that still goes out once the caller is out of time, and waits
    /// a second at most: what takes back a request the caller gave up on.
    fn write_late(&self, at: u64, data: &[u8]) -> Result<()> {
        self.write(at, data)
    }

    /// Each range's bytes: over a bridge, in as few requests as it takes.
    fn read_many(&self, ranges: &[(u64, usize)]) -> Result<Vec<Vec<u8>>> {
        ranges.iter().map(|&(at, len)| self.read(at, len)).collect()
    }

    /// Writes each of `writes`, then reads `reads`: over a bridge, all in
    /// one go, where they may land in any order. So no write may overlap
    /// another, and no read may depend on a write.
    fn batch(&self, writes: &[(u64, &[u8])], reads: &[(u64, usize)]) -> Result<Vec<Vec<u8>>> {
        in_order(self, writes, reads)
    }

    /// Where values were found, when this memory keeps them.
    fn places(&self) -> Option<&Places> {
        None
    }

    fn u32(&self, at: u64) -> Result<u32> {
        Ok(u32::from_le_bytes(self.read(at, 4)?.try_into().unwrap()))
    }

    fn u64(&self, at: u64) -> Result<u64> {
        Ok(u64::from_le_bytes(self.read(at, 8)?.try_into().unwrap()))
    }

    /// The value at `field` of the `T` at `of`, in one read.
    fn get<T, V: Plain>(&self, of: At<T>, field: Field<T, V>) -> Result<V> {
        let (at, len) = field.span(of);
        Ok(V::from_bytes(&self.read(at, len)?))
    }

    fn set<T, V: Plain>(&self, of: At<T>, field: Field<T, V>, value: V) -> Result<()> {
        self.write(field.span(of).0, &value.bytes())
    }

    /// What `path` leads to from the `T` at `of`, a read for each step.
    fn along<T, U, const N: usize>(&self, of: At<T>, path: Path<T, U, N>) -> Result<At<U>> {
        let mut at = of.addr();
        for step in path.steps() {
            at = self.u64(at + step as u64)?;
        }
        Ok(at.into())
    }
}

/// [`Memory::batch`] one step at a time, in order.
fn in_order(
    mem: &(impl Memory + ?Sized),
    writes: &[(u64, &[u8])],
    reads: &[(u64, usize)],
) -> Result<Vec<Vec<u8>>> {
    for &(at, data) in writes {
        mem.write(at, data)?;
    }
    mem.read_many(reads)
}

impl<M: Memory + ?Sized> Memory for &M {
    fn read(&self, at: u64, len: usize) -> Result<Vec<u8>> {
        (**self).read(at, len)
    }

    fn write(&self, at: u64, data: &[u8]) -> Result<()> {
        (**self).write(at, data)
    }

    fn write_late(&self, at: u64, data: &[u8]) -> Result<()> {
        (**self).write_late(at, data)
    }

    fn read_many(&self, ranges: &[(u64, usize)]) -> Result<Vec<Vec<u8>>> {
        (**self).read_many(ranges)
    }

    fn batch(&self, writes: &[(u64, &[u8])], reads: &[(u64, usize)]) -> Result<Vec<Vec<u8>>> {
        (**self).batch(writes, reads)
    }

    fn places(&self) -> Option<&Places> {
        (**self).places()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Value {
    pub kind: &'static str,
    pub hash: u32,
    /// The value's bytes, one item per element for arrays.
    pub items: Vec<Vec<u8>>,
}

fn word(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

fn quad(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().unwrap())
}

/// The most one request reads or writes, so none stalls the game.
const CHUNK: usize = 1 << 20;

/// `size` bytes in pieces of at most [`CHUNK`]: each one's offset and
/// length.
fn chunks(size: usize) -> impl Iterator<Item = (usize, usize)> {
    (0..size)
        .step_by(CHUNK)
        .map(move |from| (from, CHUNK.min(size - from)))
}

/// A table map's pairs: each hash, and the entry it goes by.
fn map_pairs(map: &[u8]) -> impl Iterator<Item = (u32, u32)> + '_ {
    (map.as_chunks::<8>().0.iter()).map(|p| (word(p, 0), word(p, 4)))
}

/// The global holding the GameData manager, found through the inlined bool
/// getter in `code`, which is loaded at `base`.
pub fn global(code: &[u8], base: u64) -> Option<u64> {
    let w = |at| word(code, at);
    (20..=code.len().checked_sub(28)?).step_by(4).find_map(|p| {
        let ldr = w(p);
        let getter = ldr & 0xffc0_03ff == 0xf940_0108
            && w(p + 4) == 0xf940_0108
            && w(p + 8) >> 24 == 0x37
            && w(p + 12) == 0xf940_1109
            && w(p + 16) >> 24 == 0xb4
            && w(p + 20) == 0xb940_2d0a
            && w(p + 24) >> 24 == 0x34;
        if !getter {
            return None;
        }
        let at = (p - 20..p)
            .step_by(4)
            .rev()
            .find(|&a| w(a) & 0x9f00_001f == 0x9000_0008)?;
        let adrp = w(at);
        let pages = ((adrp >> 29) & 3) | (((adrp >> 5) & 0x7ffff) << 2);
        let pages = i64::from(((pages << 11) as i32) >> 11);
        let page = ((base + at as u64) & !0xfff).wrapping_add_signed(pages << 12);
        Some(page + u64::from((ldr >> 10) & 0xfff) * 8)
    })
}

/// GameData's manager, given the global from [`global`].
fn manager(mem: &impl Memory, global: u64) -> Result<u64> {
    mem.u64(mem.u64(global)?)
}

/// Where `row`'s table sits in the manager.
fn table(manager: u64, row: &Row) -> At<Table> {
    let tables = At::<Manager>::from(manager).within(Manager::TABLES);
    tables.nth(row.0)
}

/// Where `row`'s table keeps the pointer to its entries.
fn entries_pointer(manager: u64, row: &Row) -> u64 {
    Table::ROWS.span(table(manager, row)).0
}

/// Every mapped value, in manager order, given the global from [`global`].
pub fn snapshot(mem: &impl Memory, global: u64) -> Result<Vec<Value>> {
    values(mem, manager(mem, global)?)
}

/// The per-placement flags (Bool64bitKey) that are true, given the global
/// from [`global`].
pub fn keys(mem: &impl Memory, global: u64) -> Result<BTreeSet<u64>> {
    keys_of(mem, manager(mem, global)?)
}

/// Where the per-placement flags' entries sit, and all of them
/// ([`zootr_hook::keys`]).
fn key_entries(mem: &impl Memory, manager: u64) -> Result<(u64, Vec<u8>)> {
    let manager = At::<Manager>::from(manager);
    let count = mem.get(manager, Manager::KEY_COUNT)? as usize;
    let at = mem.get(manager, Manager::KEYS)?.addr();
    Ok((at, mem.read(at, sized(KEYED, count * Key::SIZE)?)?))
}

fn keys_of(mem: &impl Memory, manager: u64) -> Result<BTreeSet<u64>> {
    let (_, entries) = key_entries(mem, manager)?;
    let (entries, _) = entries.as_chunks::<{ Key::SIZE }>();
    Ok((entries.iter())
        .filter(|e| Key::VALUE.read(&e[..]) != 0)
        .map(|e| Key::PLACED.read(e))
        .collect())
}

/// Where placement `key`'s own flag keeps its value, and that value, given
/// the global from [`global`]. `None` when GameData has no entry for it.
pub fn key_value(mem: &impl Memory, global: u64, key: u64) -> Result<Option<(u64, u8)>> {
    let (at, entries) = key_entries(mem, manager(mem, global)?)?;
    Ok(find(&entries, key).map(|i| {
        let value = i * Key::SIZE + Key::VALUE.at();
        (at + value as u64, entries[value])
    }))
}

/// Every value in the type tables, in three requests over a bridge: the
/// table headers, every map and entry list, then every value kept outside
/// its entry.
fn values(mem: &impl Memory, manager: u64) -> Result<Vec<Value>> {
    let slots = TYPES.iter().map(|row| row.0).max().unwrap_or(0) + 1;
    let tables = At::<Manager>::from(manager).within(Manager::TABLES);
    let heads = mem.read(tables.addr(), Table::SIZE * slots)?;
    let mut lists = Vec::new();
    for row in TYPES.iter() {
        let &(_, kind, stride, _) = row;
        let head = &heads[Table::SIZE * row.0..];
        let count = Table::COUNT.read(head) as usize;
        let cap = Table::MAP_SIZE.read(head) as usize;
        lists.push((Table::MAP.read(head).addr(), sized(kind, cap * 8)?));
        lists.push((Table::ROWS.read(head).addr(), sized(kind, count * stride)?));
    }
    let lists = mem.read_many(&lists)?;
    let mut found = Vec::new();
    for (row, [map, entries]) in TYPES.iter().zip(lists.as_chunks::<2>().0) {
        let &(_, kind, stride, shape) = row;
        let entries = entries.chunks_exact(stride);
        let mut hashes = vec![0; entries.len()];
        for (hash, i) in map_pairs(map) {
            let i = i as usize;
            if hash != 0 && i < hashes.len() {
                hashes[i] = hash;
            }
        }
        for (e, hash) in entries.zip(hashes).filter(|(_, hash)| *hash != 0) {
            found.push((kind, hash, e, shape, outside(kind, e, shape)?));
        }
    }
    let ranges: Vec<_> = (found.iter()).filter_map(|f| f.4).collect();
    let mut kept = mem.read_many(&ranges)?.into_iter();
    (found.into_iter())
        .map(|(kind, hash, e, shape, at)| {
            let bytes = if at.is_some() {
                kept.next().unwrap_or_default()
            } else {
                Vec::new()
            };
            let items = value_of(kind, e, shape, &bytes);
            Ok(Value { kind, hash, items })
        })
        .collect()
}

fn sized(kind: &str, len: usize) -> Result<usize> {
    if len > MAX {
        bail!("a {kind} read of {len} bytes; is this the 1.1.1 update?");
    }
    Ok(len)
}

/// The current value of entry `e`.
fn items(mem: &impl Memory, kind: &str, e: &[u8], shape: Shape) -> Result<Vec<Vec<u8>>> {
    let bytes = match outside(kind, e, shape)? {
        Some((at, len)) => mem.read(at, len)?,
        None => Vec::new(),
    };
    Ok(value_of(kind, e, shape, &bytes))
}

/// Where entry `e` keeps its value, when that's outside the entry.
fn outside(kind: &str, e: &[u8], shape: Shape) -> Result<Option<(u64, usize)>> {
    Ok(match shape {
        Inline(..) => None,
        Blob(at) => {
            let e = &e[at..];
            Some((
                Binary::BYTES.read(e).addr(),
                sized(kind, Binary::SIZE.read(e))?,
            ))
        }
        List(at, width, _) => {
            let e = &e[at..];
            Some((
                Values::VALUES.read(e).addr(),
                sized(kind, Values::LEN.read(e).saturating_mul(width))?,
            ))
        }
    })
}

/// Entry `e`'s value, given the `bytes` that [`outside`] points at.
fn value_of(kind: &str, e: &[u8], shape: Shape, bytes: &[u8]) -> Vec<Vec<u8>> {
    match shape {
        Inline(at, len) => vec![text(kind, &e[at..at + len])],
        Blob(_) => vec![bytes.to_vec()],
        List(_, width, skip) => (bytes.chunks_exact(width))
            .map(|x| text(kind, &x[skip..]))
            .collect(),
    }
}

/// Text cut at its terminator, so leftovers past it don't count as changes.
/// Other values pass through.
fn text(kind: &str, b: &[u8]) -> Vec<u8> {
    let end = if kind.starts_with("WString") {
        b.as_chunks::<2>()
            .0
            .iter()
            .position(|&c| c == [0, 0])
            .map(|i| i * 2)
    } else if kind.starts_with("String") {
        b.iter().position(|&c| c == 0)
    } else {
        None
    };
    b[..end.unwrap_or(b.len())].to_vec()
}

/// The text in `b` up to its first NUL, or all of it without one.
pub(crate) fn cstr(b: &[u8]) -> Cow<'_, str> {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end])
}

fn show(gd: &GameData, kind: &str, b: &[u8]) -> String {
    let text = value::decode(gd, kind, b);
    match value::input(kind) {
        value::Input::Text => format!("{text:?}"),
        value::Input::Vector => format!("({})", text.replace(',', ", ")),
        _ => text,
    }
}

/// Each value that changed from `was` to `now` and `wanted` keeps. Arrays
/// get a row per changed element.
pub fn changes(
    gd: &GameData,
    was: &[Value],
    now: &[Value],
    mut wanted: impl FnMut(u32) -> bool,
) -> Vec<Change> {
    let mut out = Vec::new();
    for (a, b) in was.iter().zip(now) {
        if a.hash != b.hash || a.items == b.items || !wanted(b.hash) {
            continue;
        }
        let kind = b.kind;
        let row = |change: String| Change::new(gd, b.hash, kind, change);
        let moved = |x: &[u8], y: &[u8]| format!("{} -> {}", show(gd, kind, x), show(gd, kind, y));
        if kind == "Binary" {
            out.push(row(savefile::bytes(&a.items[0], &b.items[0])));
        } else if !kind.ends_with("Array") {
            out.push(row(moved(&a.items[0], &b.items[0])));
        } else {
            let (n, m) = (a.items.len(), b.items.len());
            if n != m {
                out.push(row(format!("{n} -> {m} items")));
            }
            out.extend(
                a.items
                    .iter()
                    .zip(&b.items)
                    .enumerate()
                    .filter(|(_, (x, y))| x != y)
                    .map(|(i, (x, y))| row(moved(x, y)).at(i)),
            );
        }
    }
    out
}

/// `[mm:ss]` for a time in seconds.
pub fn stamp(secs: u64) -> String {
    format!("[{:02}:{:02}]", secs / 60, secs % 60)
}

/// The processes started from `app`, and whether one was started with an
/// env line.
pub(crate) use mach::{pids, started_with};

pub mod actors;
mod bridge;
mod deadline;
mod exps;
mod game;
pub mod heaps;
mod hex;
mod lookup;
mod mach;
#[cfg(windows)]
mod pipe;
mod poll;
pub mod search;
mod setting;
pub mod snap;
pub mod swim;

pub use bridge::{Bridge, CLOSED, FULL, GONE, PATIENCE, Refused, Unanswered};
pub use deadline::{Deadline, GRACE, OutOfTime, is_final};
pub use exps::{ExpOp, exp_ops, flags};
pub use game::{Game, Main, NATIVE_MAIN, NotSigned, SLOW, STARTING, Unsupported, never_attaches};
pub(crate) use hex::hex;
// A name's hash is GameData's own: the crates below read it too.
pub use lookup::{
    Places, Unheld, bools, held_bools, inline, int, locate, nonzero, read, read_as, set, value,
    value_with, write_as,
};
pub use poll::{Baseline, Noise, Poll, texts, words};
pub use setting::{Failed, Set, set_named};
pub use zootr_game::gamedata::hash;

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::BTreeMap;

    use anyhow::Context;

    use super::*;

    /// Memory in mapped blocks, each a start and its bytes.
    pub(crate) struct Fake(std::cell::RefCell<Vec<(u64, Vec<u8>)>>);

    impl Fake {
        pub(crate) fn new(blocks: Vec<(u64, Vec<u8>)>) -> Self {
            Self(std::cell::RefCell::new(blocks))
        }

        /// Its blocks, each a start and its bytes.
        pub(crate) fn blocks(self) -> Vec<(u64, Vec<u8>)> {
            self.0.into_inner()
        }

        /// The block holding `at`, and how far into it `at` is.
        fn find<T>(&self, at: u64, f: impl FnOnce(&mut Vec<u8>, usize) -> Result<T>) -> Result<T> {
            let mut blocks = self.0.borrow_mut();
            let (start, bytes) = (blocks.iter_mut())
                .find(|(s, b)| (*s..*s + b.len() as u64).contains(&at))
                .context("unmapped")?;
            let from = (at - *start) as usize;
            f(bytes, from)
        }
    }

    impl Memory for Fake {
        fn read(&self, at: u64, len: usize) -> Result<Vec<u8>> {
            if len == 0 {
                return Ok(Vec::new());
            }
            self.find(at, |bytes, from| {
                Ok(bytes.get(from..from + len).context("short")?.to_vec())
            })
        }

        fn write(&self, at: u64, data: &[u8]) -> Result<()> {
            self.find(at, |bytes, from| {
                (bytes.get_mut(from..from + data.len()).context("short")?).copy_from_slice(data);
                Ok(())
            })
        }
    }

    fn put(b: &mut [u8], at: usize, v: &[u8]) {
        b[at..at + v.len()].copy_from_slice(v);
    }

    #[test]
    fn a_field_reads_and_writes_at_its_struct() {
        use zootr_hook::layout::actor::{Actor, Components, Controller};
        let (link, parts) = (At::<Actor>::new(0x1000), At::<Components>::new(0x2000));
        let mem = Fake::new(vec![(0x1000, vec![0; 0x400]), (0x2000, vec![0; 0x100])]);
        mem.set(link, Actor::COMPONENTS, parts).unwrap();
        mem.set(link, Actor::POSITION, [1.0, 2.0, 3.0]).unwrap();
        assert_eq!(mem.u64(0x1000 + 0x270).unwrap(), 0x2000);
        assert_eq!(mem.get(link, Actor::COMPONENTS).unwrap(), parts);
        assert_eq!(mem.get(link, Actor::POSITION).unwrap(), [1.0, 2.0, 3.0]);
        // A pointer at each step's place, each back into the same block.
        for (from, to) in [
            (0x50, 0x2060),
            (0x80, 0x2090),
            (0xa0, 0x20b0),
            (0xb8, 0x20f0),
        ] {
            mem.write(0x2000 + from, &u64::to_le_bytes(to)).unwrap();
        }
        let controller: At<Controller> = mem.along(parts, Components::CONTROLLER).unwrap();
        assert_eq!(controller.addr(), 0x20f0);
        assert!(
            mem.get(controller, Controller::FALLING).is_err(),
            "unmapped"
        );
    }

    /// A game whose tables hold these entries. Each map lists its entries
    /// backwards, so a snapshot has to go by the map. Pointers in entries
    /// lead into `heap`.
    pub(crate) fn game(tables: &[(usize, Vec<Vec<u8>>)], heap: &[(u64, Vec<u8>)]) -> Fake {
        keyed(tables, heap, &[])
    }

    /// As much of the manager as a fake game holds.
    pub(crate) const HEAD: usize = Manager::KEYS.end();

    /// [`game`], with these per-placement flags and whether each is set.
    pub(crate) fn keyed(
        tables: &[(usize, Vec<Vec<u8>>)],
        heap: &[(u64, Vec<u8>)],
        keys: &[(u64, bool)],
    ) -> Fake {
        let mut manager = vec![0; HEAD];
        let at = 0x80000u64;
        let count = (keys.len() as u32).to_le_bytes();
        put(&mut manager, Manager::KEY_COUNT.at(), &count);
        put(&mut manager, Manager::KEYS.at(), &at.to_le_bytes());
        let entries = (keys.iter()).flat_map(|&(k, on)| {
            let mut e = [0u8; Key::SIZE];
            put(&mut e, Key::PLACED.at(), &k.to_le_bytes());
            e[Key::VALUE.at()] = on.into();
            e
        });
        let mut mem = vec![
            (0x1000, 0x2000u64.to_le_bytes().into()),
            (0x2000, 0x3000u64.to_le_bytes().into()),
        ];
        for (n, (slot, entries)) in tables.iter().enumerate() {
            let table = &mut manager[Manager::TABLES.nth(*slot, Table::SIZE).at()..];
            let at = 0x10000 * (n as u64 + 1);
            let count = entries.len() as u32;
            put(table, Table::COUNT.at(), &count.to_le_bytes());
            put(table, Table::ROWS.at(), &at.to_le_bytes());
            put(table, Table::MAP.at(), &(at + 0x8000).to_le_bytes());
            put(table, Table::MAP_SIZE.at(), &(count * 2).to_le_bytes());
            let map: Vec<u8> = (0..count)
                .rev()
                .flat_map(|i| [hash(*slot, i), i])
                .chain((0..count * 2).map(|_| 0))
                .flat_map(u32::to_le_bytes)
                .collect();
            mem.push((at, entries.concat()));
            mem.push((at + 0x8000, map));
        }
        mem.push((0x3000, manager));
        mem.push((at, entries.collect()));
        mem.extend(heap.iter().cloned());
        Fake::new(mem)
    }

    /// A game holding these values, each a type's name, a hash and the bytes
    /// of its current value.
    pub(crate) fn holding(values: &[(&str, u32, &[u8])]) -> Fake {
        let mut tables = BTreeMap::<usize, Vec<(u32, Vec<u8>)>>::new();
        for &(kind, hash, bytes) in values {
            let row = TYPES.iter().find(|t| t.1 == kind).unwrap();
            let Inline(at, _) = row.3 else {
                panic!("{kind} isn't held inline");
            };
            let held = entry(row.0, &[(at, bytes)]);
            tables.entry(row.0).or_default().push((hash, held));
        }
        let entries: Vec<_> = (tables.iter())
            .map(|(&slot, held)| (slot, held.iter().map(|h| h.1.clone()).collect()))
            .collect();
        let fake = game(&entries, &[]);
        // Each table's map, which lists its entries backwards.
        for (n, held) in tables.values().enumerate() {
            let map = 0x10000 * (n as u64 + 1) + 0x8000;
            for (i, (hash, _)) in held.iter().rev().enumerate() {
                fake.write(map + i as u64 * 8, &hash.to_le_bytes()).unwrap();
            }
        }
        fake
    }

    pub(crate) fn hash(slot: usize, i: u32) -> u32 {
        0xa000 | (slot as u32) << 4 | i
    }

    /// An entry of `slot`'s type with these bytes set.
    pub(crate) fn entry(slot: usize, fields: &[(usize, &[u8])]) -> Vec<u8> {
        let (_, _, stride, _) = TYPES.iter().find(|t| t.0 == slot).unwrap();
        let mut e = vec![0; *stride];
        for (at, v) in fields {
            put(&mut e, *at, v);
        }
        e
    }

    pub(crate) fn ints(values: [u32; 2]) -> Fake {
        let e = values.map(|v| entry(2, &[(0x1c, &v.to_le_bytes())]));
        game(&[(2, e.into())], &[])
    }

    #[test]
    fn the_getter_pattern_resolves_its_global() {
        let base = 0x1_0000_0000;
        // adrp x8, +3 pages (immlo 3, immhi 0); ldr x8, [x8, #0x180].
        let adrp = 0x9000_0008 | 3 << 29;
        let ldr = 0xf940_0108 | (0x180 / 8) << 10;
        let code = [
            0xd503_201f, // nop, so the pattern isn't at the very start
            0xd503_201f,
            0xd503_201f,
            0xd503_201f,
            adrp,
            ldr,
            0xf940_0108,
            0x3700_0009,
            0xf940_1109,
            0xb400_0009,
            0xb940_2d0a,
            0x3400_000a,
        ]
        .map(u32::to_le_bytes)
        .concat();
        assert_eq!(global(&code, base), Some(base + 0x3000 + 0x180));
        assert_eq!(global(&code[..40], base), None);
    }

    #[test]
    fn a_snapshot_names_values_by_their_map_slot() {
        let values = snapshot(&ints([5, 7]), 0x1000).unwrap();
        let int = |i, raw: u32| Value {
            kind: "Int",
            hash: hash(2, i),
            items: vec![raw.to_le_bytes().into()],
        };
        assert_eq!(values, [int(0, 5), int(1, 7)]);
    }

    #[test]
    fn changes_list_what_moved() {
        let gd = GameData::default();
        let was = snapshot(&ints([5, 7]), 0x1000).unwrap();
        let now = snapshot(&ints([5, 8]), 0x1000).unwrap();
        let change = Change::new(&gd, hash(2, 1), "Int", "7 -> 8");
        assert_eq!(changes(&gd, &was, &now, |_| true), [change]);
        assert!(changes(&gd, &was, &now, |h| h != hash(2, 1)).is_empty());
    }

    /// One entry of every shape, with values that differ between `n` 0 and 1.
    fn shapes(n: usize) -> Fake {
        let pick = |a: &'static [u8], b: &'static [u8]| [a, b][n];
        let floats = |z: f32| [1f32, 2.0, z].map(f32::to_le_bytes).concat();
        let utf16 = |s: &str| {
            s.encode_utf16()
                .flat_map(u16::to_le_bytes)
                .collect::<Vec<u8>>()
        };
        let mut slot = vec![0; 0x50];
        put(&mut slot, 0xc, pick(b"a", b"b"));
        let list = |len: u64, at: u64| [len, at].map(u64::to_le_bytes).concat();
        game(
            &[
                (0, vec![entry(0, &[(0x16, pick(&[0], &[1]))])]),
                (3, vec![entry(3, &[(0x20, &list(3, 0x171000))])]),
                (10, vec![entry(10, &[(0x24, &floats([3.0, 4.0][n]))])]),
                (
                    16,
                    vec![
                        entry(16, &[(0x74, pick(b"Kokiri\0xx", b"\0okiri\0yy"))]),
                        entry(16, &[(0x74, pick(b"\0abc", b"\0xyz"))]),
                    ],
                ),
                (17, vec![entry(17, &[(0x70, &list(1, 0x172000))])]),
                (18, vec![entry(18, &[(0x20, &list(0x170000, 4))])]),
                (22, vec![entry(22, &[(0x20, &[-1i64, 5][n].to_le_bytes())])]),
                (26, vec![entry(26, &[(0x54, &utf16(["Hi", "Ho"][n]))])]),
            ],
            &[
                (0x170000, pick(&[1, 2, 3, 4], &[1, 2, 9, 4]).into()),
                (0x171000, [1, [7, 8][n], 3].map(u32::to_le_bytes).concat()),
                (0x172000, slot),
            ],
        )
    }

    #[test]
    fn every_shape_shows_its_change() {
        needs_names!();
        let gd = GameData::default();
        let [was, now] = [0, 1].map(|n| snapshot(&shapes(n), 0x1000).unwrap());
        let row = |slot, i, kind, change| Change::new(&gd, hash(slot, i), kind, change);
        let element = |slot, i, kind, change| row(slot, 0, kind, change).at(i as usize);
        assert_eq!(
            changes(&gd, &was, &now, |_| true),
            [
                row(0, 0, "Bool", "false -> true"),
                element(3, 1, field::INT_ARRAY, "7 -> 8"),
                row(10, 0, "Vector3", "(1, 2, 3) -> (1, 2, 4)"),
                row(16, 0, "String64", "\"Kokiri\" -> \"\""),
                element(17, 0, field::STRING64_ARRAY, "\"a\" -> \"b\""),
                row(18, 0, "Binary", "4 -> 4 bytes, changed at 2"),
                row(22, 0, "Int64", "-1 -> 5"),
                row(26, 0, field::W_STRING16, "\"Hi\" -> \"Ho\""),
            ]
        );
    }

    /// Memory that counts requests: a read, or a whole `read_many`.
    struct Counted(Fake, std::cell::Cell<usize>);

    impl Memory for Counted {
        fn read(&self, at: u64, len: usize) -> Result<Vec<u8>> {
            self.1.set(self.1.get() + 1);
            self.0.read(at, len)
        }

        fn read_many(&self, ranges: &[(u64, usize)]) -> Result<Vec<Vec<u8>>> {
            self.1.set(self.1.get() + 1);
            ranges
                .iter()
                .map(|&(at, len)| self.0.read(at, len))
                .collect()
        }

        fn write(&self, _: u64, _: &[u8]) -> Result<()> {
            bail!("read only")
        }
    }

    #[test]
    fn a_snapshot_takes_three_requests_whatever_it_holds() {
        let (plain, counted) = (shapes(0), Counted(shapes(0), Default::default()));
        let manager = manager(&plain, 0x1000).unwrap();
        let want = values(&plain, manager).unwrap();
        assert_eq!(values(&counted, manager).unwrap(), want);
        // The table headers, then every map and entry list, then every
        // value kept outside its entry.
        assert_eq!(counted.1.get(), 3);
    }

    /// Memory that moves to the next game on every snapshot.
    pub(crate) struct Flip(pub Vec<Fake>, pub std::cell::Cell<usize>);

    impl Memory for Flip {
        fn read(&self, at: u64, len: usize) -> Result<Vec<u8>> {
            let n = self.1.get();
            // The manager pointer is the first read of a snapshot.
            if at == 0x1000 {
                self.1.set(n + 1);
            }
            self.0[n % self.0.len()].read(at, len)
        }

        fn write(&self, _: u64, _: &[u8]) -> Result<()> {
            bail!("read only")
        }
    }
}
