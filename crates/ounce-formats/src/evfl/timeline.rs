//! A timeline, a cutscene's tracks. No code reads its clips: only its
//! actors' names, which are edited in the file's own bytes.

use anyhow::{Context, Result, ensure};

use super::{ACTOR_LEN, MAGIC, VERSION};
use crate::reader::Reader;

/// Field offsets from the file's start.
const RELOCATIONS: usize = 0x18;
const FILE_LEN: usize = 0x1C;
const TIMELINE_COUNT: usize = 0x22;
const TIMELINES: usize = 0x38;
/// Field offsets from the timeline's start.
const POOL: usize = 4;
const ACTOR_COUNT: usize = 0x14;
const ACTORS: usize = 0x28;
/// How many strings the pool counts, from its start.
const POOL_COUNT: usize = 0x10;
/// Field offsets from the relocation table's start: where it is, and how
/// much of the file its one section covers.
const TABLE_AT: usize = 4;
const TABLE_COVERS: usize = 0x1C;

/// Where the file's one timeline starts.
fn start(r: &Reader) -> Result<usize> {
    ensure!(r.bytes(0, 8)? == MAGIC, "not a BFEVFL");
    ensure!(r.bytes(8, 4)? == VERSION, "another BFEVFL version");
    let count = r.u16(TIMELINE_COUNT)?;
    ensure!(count == 1, "expected one timeline, found {count}");
    let at = r.ptr(r.ptr(TIMELINES)?)?;
    ensure!(r.bytes(at, 4)? == b"TLIN", "no TLIN at {at:#x}");
    Ok(at)
}

/// The timeline's actors in order, each where its entry starts and its name.
fn entries(r: &Reader) -> Result<Vec<(usize, String)>> {
    let timeline = start(r)?;
    let first = r.ptr(timeline + ACTORS)?;
    (0..r.u16(timeline + ACTOR_COUNT)? as usize)
        .map(|i| first + i * ACTOR_LEN)
        .map(|at| Ok((at, r.string_at(at)?)))
        .collect()
}

/// The names of a timeline's actors, in order.
pub fn timeline_actors(data: &[u8]) -> Result<Vec<String>> {
    let names = entries(&Reader(data))?.into_iter().map(|(_, name)| name);
    Ok(names.collect())
}

/// Name each of a timeline's actors called `was` `to` instead. Its clips
/// go by the entry, so they play on the new actor. The name joins the end of
/// the string pool, and only the relocation table after it moves.
pub fn rename_timeline_actor(data: &mut Vec<u8>, was: &str, to: &str) -> Result<()> {
    let r = Reader(data);
    let pool = start(&r)? + r.u32(start(&r)? + POOL)? as usize;
    ensure!(r.bytes(pool, 4)? == b"STR ", "no STR at {pool:#x}");
    let count = r.u32(pool + POOL_COUNT)?;
    let mut entries = entries(&r)?;
    entries.retain(|(_, name)| name == was);
    ensure!(!entries.is_empty(), "no actor {was} in the timeline");
    let table = r.u32(RELOCATIONS)? as usize;
    ensure!(r.bytes(table, 4)? == b"RELT", "no RELT at {table:#x}");
    let covers = r.u32(table + TABLE_COVERS)? as usize;
    ensure!(covers <= table, "the relocation table covers itself");
    let len = u16::try_from(to.len()).context("a name too long")?;

    let mut relocations = data.split_off(table);
    data.truncate(covers);
    data.resize(covers.next_multiple_of(2), 0);
    let name = data.len();
    data.extend(len.to_le_bytes());
    data.extend(to.as_bytes());
    data.push(0);
    data.resize(data.len().next_multiple_of(2), 0);
    let covers = data.len();
    data.resize(covers.next_multiple_of(8), 0);
    let table = data.len();
    put(&mut relocations, TABLE_AT, table as u32);
    put(&mut relocations, TABLE_COVERS, covers as u32);
    data.extend(relocations);
    let len = data.len() as u32;
    put(data, RELOCATIONS, table as u32);
    put(data, FILE_LEN, len);
    put(data, pool + POOL_COUNT, count + 1);
    for (at, _) in entries {
        data[at..at + 8].copy_from_slice(&(name as u64).to_le_bytes());
    }
    Ok(())
}

fn put(data: &mut [u8], at: usize, v: u32) {
    data[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIMELINE: usize = 0x50;
    const FIRST: usize = TIMELINE + 0x30;

    /// A timeline of three actors, two of one name, laid out as the game's
    /// files are.
    fn sample() -> Vec<u8> {
        let mut d = vec![0; FIRST + 3 * ACTOR_LEN];
        let ptr = |d: &mut Vec<u8>, at: usize, to: usize| {
            d[at..at + 8].copy_from_slice(&(to as u64).to_le_bytes());
        };
        d[..8].copy_from_slice(MAGIC);
        d[8..12].copy_from_slice(&VERSION);
        d[TIMELINE_COUNT] = 1;
        ptr(&mut d, TIMELINES, 0x48);
        ptr(&mut d, 0x48, TIMELINE);
        d[TIMELINE..TIMELINE + 4].copy_from_slice(b"TLIN");
        d[TIMELINE + ACTOR_COUNT] = 3;
        ptr(&mut d, TIMELINE + ACTORS, FIRST);
        let pool = d.len();
        put(&mut d, TIMELINE + POOL, (pool - TIMELINE) as u32);
        d.extend(b"STR ");
        d.resize(pool + 0x14, 0);
        put(&mut d, pool + POOL_COUNT, 2);
        for (name, actors) in [("FakeProp", &[0, 2][..]), ("FakeGiver", &[1])] {
            d.resize(d.len().next_multiple_of(2), 0);
            let at = d.len();
            for i in actors {
                ptr(&mut d, FIRST + i * ACTOR_LEN, at);
            }
            d.extend((name.len() as u16).to_le_bytes());
            d.extend(name.as_bytes());
            d.push(0);
        }
        d.resize(d.len().next_multiple_of(2), 0);
        let covers = d.len();
        d.resize(covers.next_multiple_of(8), 0);
        let table = d.len();
        d.extend(b"RELT");
        d.resize(table + 0x30, 7);
        put(&mut d, table + TABLE_AT, table as u32);
        put(&mut d, table + TABLE_COVERS, covers as u32);
        let len = d.len() as u32;
        put(&mut d, RELOCATIONS, table as u32);
        put(&mut d, FILE_LEN, len);
        d
    }

    #[test]
    fn a_renamed_actor_is_renamed_wherever_it_s_listed() {
        let mut data = sample();
        let names = timeline_actors(&data).unwrap();
        assert_eq!(names, ["FakeProp", "FakeGiver", "FakeProp"]);
        let tail = data[data.len() - 0x10..].to_vec();
        rename_timeline_actor(&mut data, "FakeProp", "FakeLongerProp").unwrap();
        let names = timeline_actors(&data).unwrap();
        assert_eq!(names, ["FakeLongerProp", "FakeGiver", "FakeLongerProp"]);

        // The table moved whole, and the header and it both say where to.
        let r = Reader(&data);
        let table = r.u32(RELOCATIONS).unwrap() as usize;
        assert_eq!(table % 8, 0);
        assert_eq!(r.bytes(table, 4).unwrap(), b"RELT");
        assert_eq!(r.u32(table + TABLE_AT).unwrap() as usize, table);
        assert_eq!(r.u32(FILE_LEN).unwrap() as usize, data.len());
        assert_eq!(data[data.len() - 0x10..], tail);
        // The new name lies in what the table covers.
        let name = r.ptr(FIRST).unwrap();
        assert!(name + 2 + "FakeLongerProp".len() < r.u32(table + TABLE_COVERS).unwrap() as usize);
    }

    #[test]
    fn an_actor_the_timeline_lacks_is_an_error() {
        let mut data = sample();
        assert!(rename_timeline_actor(&mut data, "FakeOther", "FakeProp").is_err());
        assert_eq!(data, sample());
    }
}
