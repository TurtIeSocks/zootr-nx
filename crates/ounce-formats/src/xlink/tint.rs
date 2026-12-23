//! An asset call in a color: its effect multiplied by a red, a green and a
//! blue its asset params give it.

use super::read::direct_values_at;
use super::*;

/// The fields that hold a tint's red, green and blue, as bits of a
/// record's mask.
const RGB: std::ops::Range<u32> = 20..23;
const RGB_MASK: u64 = 0b111 << RGB.start;
/// The trigger overwrite params: a u32 mask, then a u32 per field set.
const OVERWRITES: usize = 0x18;
const NUM_OVERWRITES: usize = 0x14;

/// A color for one of a user's asset calls, in linear light. Above 1 it's
/// brighter than the effect is by itself.
pub struct Tint<'a> {
    pub user: &'a str,
    pub call: &'a str,
    pub rgb: [f32; 3],
}

/// `file` with each of `tints`' calls playing a copy of its asset params
/// that holds its color, so no other call that shared them is tinted. The
/// colors go in direct values nothing reads. Fails on a call that already
/// has a tint.
pub fn tint_calls(file: &[u8], tints: &[Tint]) -> Result<Vec<u8>> {
    let mut out = file.to_vec();
    let mut values = Values::read(file)?;
    let mut records = Vec::new();
    for tint in tints {
        let (mask, fields) = record(file, tint.user, tint.call)?;
        ensure!(
            mask & RGB_MASK == 0,
            "{}'s {} already has a tint",
            tint.user,
            tint.call
        );
        let before = (mask & ((1 << RGB.start) - 1)).count_ones() as usize;
        let mut words = fields;
        for (i, v) in tint.rgb.into_iter().enumerate() {
            words.insert(before + i, values.index(v, &mut out)?);
        }
        let words = words.iter().flat_map(|w| w.to_le_bytes());
        records
            .push(((mask | RGB_MASK).to_le_bytes().into_iter().chain(words)).collect::<Vec<_>>());
    }
    // The tables after the records hold u64s, so they move by whole ones:
    // a record of an odd number of fields goes in once more, unread.
    if !records.concat().len().is_multiple_of(8) {
        let odd = records.iter().find(|r| !r.len().is_multiple_of(8));
        records.push(odd.expect("an odd sum has an odd part").clone());
    }
    let (mut out, places) = asset::with_records(&out, &records)?;
    for (tint, place) in tints.iter().zip(places) {
        let u = user(&out, tint.user)?;
        let i = find(&out, &u, tint.call)?.expect("found above");
        put(&mut out, u.calls + i * CALL + PARAM, &place.to_le_bytes());
    }
    Ok(out)
}

/// The tint on `user_name`'s asset call `call`, if it has one.
pub fn tint_of(file: &[u8], user_name: &str, call: &str) -> Result<Option<[f32; 3]>> {
    let (mask, fields) = record(file, user_name, call)?;
    if mask & RGB_MASK != RGB_MASK {
        return Ok(None);
    }
    let before = (mask & ((1 << RGB.start) - 1)).count_ones() as usize;
    let values = direct_values(file)?;
    let mut rgb = [0.0; 3];
    for (channel, &word) in rgb.iter_mut().zip(&fields[before..]) {
        let value = values.get(word as usize);
        *channel = f32::from_bits(*value.context("a tint that's no direct value")?);
    }
    Ok(Some(rgb))
}

/// The asset params of `user_name`'s call `call`: their mask, and a word
/// for each field set.
fn record(file: &[u8], user_name: &str, call: &str) -> Result<(u64, Vec<u32>)> {
    let (r, u) = (Reader(file), user(file, user_name)?);
    let i = find(file, &u, call)?.with_context(|| format!("{user_name} has no {call}"))?;
    let at = u.calls + i * CALL;
    ensure!(
        r.u16(at + CALL_FLAGS)? & IS_CONTAINER == 0,
        "{user_name}'s {call} isn't an asset"
    );
    let at = asset_params(file)? + r.offset(at + PARAM)?;
    let mask = r.u64(at)?;
    let fields = (0..mask.count_ones() as usize).map(|i| r.u32(at + 8 + 4 * i));
    Ok((mask, fields.collect::<Result<_>>()?))
}

/// A file's direct values, and which of them something reads.
struct Values {
    at: usize,
    words: Vec<u32>,
    read: Vec<bool>,
}

impl Values {
    fn read(file: &[u8]) -> Result<Self> {
        let r = Reader(file);
        let words = direct_values(file)?;
        let mut read = vec![false; words.len()];
        // A param's top byte says its kind: 0 is a direct value's index.
        let mut mark = |at: usize, n: usize| -> Result<()> {
            for i in 0..n {
                if let Some(read) = read.get_mut(r.offset(at + 4 * i)?) {
                    *read = true;
                }
            }
            Ok(())
        };
        let mut at = asset_params(file)?;
        for _ in 0..r.u32(NUM_ASSET_PARAMS)? {
            let n = r.u64(at)?.count_ones() as usize;
            mark(at + 8, n)?;
            at += 8 + 4 * n;
        }
        let mut at = r.ptr(OVERWRITES)?;
        for _ in 0..r.u32(NUM_OVERWRITES)? {
            let n = r.u32(at)?.count_ones() as usize;
            mark(at + 4, n)?;
            at += 4 + 4 * n;
        }
        let user_params = r.offset(offsets_at(file)? + 8 * r.offset(NUM_USER)? + 4)?;
        for offset in user_offsets(file)? {
            let base = r.ptr(offset)?;
            let locals = r.u16(base + LOCALS)? as usize;
            mark(base + USER_HEADER + LOCAL * locals, user_params)?;
        }
        Ok(Self {
            at: direct_values_at(file)?,
            words,
            read,
        })
    }

    /// Where `value` is among them: one already read, or one nothing read,
    /// set to it in `out`.
    fn index(&mut self, value: f32, out: &mut [u8]) -> Result<u32> {
        let word = value.to_bits();
        let same = |i: &usize| self.read[*i] && self.words[*i] == word;
        if let Some(i) = (0..self.words.len()).find(same) {
            return Ok(i as u32);
        }
        let free = self.read.iter().position(|read| !read);
        let i = free.context("every direct value is read already")?;
        (self.words[i], self.read[i]) = (word, true);
        put(out, self.at + 4 * i, &word.to_le_bytes());
        Ok(i as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NUM_PARAMS: usize = 0x0c;

    /// A file of two users, `Fake0` and `Fake1`, whose one call each,
    /// `Swing`, shares a record of a name and `1.0`. Its direct values are
    /// read by the record, an overwrite, a user's param and nothing, in
    /// that order: only `spare` of the last kind.
    fn file(spare: usize) -> Vec<u8> {
        let words = |words: &[u32]| {
            words
                .iter()
                .flat_map(|w| w.to_le_bytes())
                .collect::<Vec<_>>()
        };
        let mut names = ["Fake0", "Fake1"].map(|n| (crc32(n.as_bytes()), n));
        names.sort();
        let mut out = vec![0; USER_HASHES];
        let hashes = names.map(|(h, _)| h);
        out.extend(words(&hashes));
        let offsets = out.len();
        out.extend([0; 16]);
        // The param definitions: their size, then a user's param count.
        out.extend(words(&[8, 1]));
        let record = 1u64 | 1 << 10 | 1 << 29;
        out.extend(record.to_le_bytes());
        out.extend(words(&[1 << 24, 0, 5 << 24]));
        let overwrites = out.len();
        out.extend(words(&[1, 1]));
        let refs = out.len();
        let values = [1.0f32, 2.0, 3.0]
            .into_iter()
            .chain((0..spare).map(|_| 9.0));
        let values = values.map(f32::to_bits).collect::<Vec<_>>();
        out.extend(words(&values));
        let mut bases = Vec::new();
        for _ in names {
            out.resize(out.len().next_multiple_of(8), 0);
            let base = out.len();
            bases.push(base as u64);
            out.extend([0; USER_HEADER]);
            put(&mut out, base + NUM_CALL, &1u32.to_le_bytes());
            // Its param, its calls' order, then the call.
            out.extend(words(&[2, 0]));
            out.extend([0; CALL]);
        }
        let names_at = out.len();
        out.extend(b"Swing\0");
        for (i, base) in bases.iter().enumerate() {
            put(&mut out, offsets + 8 * i, &base.to_le_bytes());
        }
        for (at, v) in [
            (VERSION_AT, 0x24),
            (NUM_PARAMS, 3),
            (NUM_ASSET_PARAMS, 1),
            (NUM_OVERWRITES, 1),
            (NUM_DIRECT, values.len()),
            (NUM_USER, 2),
        ] {
            put(&mut out, at, &(v as u32).to_le_bytes());
        }
        for (at, v) in [
            (OVERWRITES, overwrites),
            (LOCAL_REFS, refs),
            (0x40, bases[0] as usize),
            (CONDITIONS, names_at),
            (NAMES, names_at),
        ] {
            put(&mut out, at, &(v as u64).to_le_bytes());
        }
        sized(&mut out);
        out
    }

    fn swing(user: &str, rgb: [f32; 3]) -> Tint<'_> {
        Tint {
            user,
            call: "Swing",
            rgb,
        }
    }

    #[test]
    fn a_tint_colors_its_own_call_alone() {
        let old = file(3);
        assert_eq!(tint_of(&old, "Fake0", "Swing").unwrap(), None);
        let new = tint_calls(&old, &[swing("Fake0", [4.0, 0.5, 0.25])]).unwrap();
        let tint = tint_of(&new, "Fake0", "Swing").unwrap();
        assert_eq!(tint, Some([4.0, 0.5, 0.25]));
        assert_eq!(tint_of(&new, "Fake1", "Swing").unwrap(), None);
        // What it played, it still plays.
        let param = |file: &[u8]| calls(file, "Fake0").unwrap()[0].param;
        let played = |file: &[u8]| {
            let names = asset_names(file, param(file)).unwrap();
            names
                .iter()
                .map(|(b, n)| (*b, n.to_string()))
                .collect::<Vec<_>>()
        };
        assert_eq!(played(&new), played(&old));
        let r = Reader(&new);
        assert_eq!(r.offset(DATA_SIZE).unwrap(), new.len());
        assert_eq!((new.len() - old.len()) % 8, 0);
    }

    #[test]
    fn a_tint_takes_only_values_nothing_reads() {
        let new = tint_calls(&file(3), &[swing("Fake0", [4.0, 0.5, 0.25])]).unwrap();
        let floats = |file: &[u8]| {
            let words = direct_values(file).unwrap();
            words.into_iter().map(f32::from_bits).collect::<Vec<_>>()
        };
        assert_eq!(floats(&new), [1.0, 2.0, 3.0, 4.0, 0.5, 0.25]);
        // A value it holds already is shared, so two tints fit here.
        let tints = [
            swing("Fake0", [4.0, 1.0, 1.0]),
            swing("Fake1", [1.0, 4.0, 0.5]),
        ];
        let both = tint_calls(&file(2), &tints).unwrap();
        assert_eq!(floats(&both), [1.0, 2.0, 3.0, 4.0, 0.5]);
        for t in tints {
            assert_eq!(tint_of(&both, t.user, t.call).unwrap(), Some(t.rgb));
        }
        assert!(tint_calls(&file(2), &[swing("Fake0", [4.0, 0.5, 0.25])]).is_err());
    }

    #[test]
    fn a_tinted_call_isnt_tinted_again() {
        let red = [swing("Fake0", [4.0, 0.5, 0.25])];
        let once = tint_calls(&file(3), &red).unwrap();
        assert!(tint_calls(&once, &red).is_err());
    }
}
