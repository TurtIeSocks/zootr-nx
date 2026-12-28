//! What a file's users hold: their calls, trees, triggers and the names
//! their asset params play.

use super::*;

/// A user's call, as [`calls`] reads it.
pub struct Call {
    /// Where it is in the file.
    pub at: usize,
    /// Where its params are: an asset's record from [`asset_params`] on, a
    /// container's from its user's container params on.
    pub param: u32,
    /// Whether it's a container, whose children [`call_children`] gives.
    pub container: bool,
}

impl Call {
    /// Where its params' offset is kept: written with another asset's
    /// offset, the call plays that asset.
    pub fn param_at(&self) -> usize {
        self.at + PARAM
    }
}

/// `user`'s calls, in their order.
pub fn calls(file: &[u8], user_name: &str) -> Result<Vec<Call>> {
    let (r, u) = (Reader(file), user(file, user_name)?);
    (0..u.count)
        .map(|i| {
            let at = u.calls + i * CALL;
            Ok(Call {
                at,
                param: r.u32(at + PARAM)?,
                container: is_container(file, at)?,
            })
        })
        .collect()
}

/// The calls right under `user`'s call `i`, by index.
pub fn call_children(file: &[u8], user_name: &str, i: usize) -> Result<std::ops::Range<usize>> {
    children(file, &user(file, user_name)?, i)
}

/// Where the asset param records start, in the file: after the param
/// definitions, which give their own size.
pub fn asset_params(file: &[u8]) -> Result<usize> {
    known(file)?;
    let r = Reader(file);
    let defines = offsets_at(file)? + 8 * r.u32(NUM_USER)? as usize;
    Ok(defines + r.offset(defines)?)
}

/// An asset's param record: a u64 mask of the fields set, then a u32 per
/// set field.
#[derive(Clone)]
pub(super) struct Record {
    pub(super) mask: u64,
    pub(super) words: Vec<u32>,
}

impl Record {
    /// The record at `at` in the file.
    pub(super) fn read(file: &[u8], at: usize) -> Result<Self> {
        let r = Reader(file);
        let mask = r.u64(at)?;
        let words = (0..mask.count_ones() as usize).map(|i| r.u32(at + 8 + 4 * i));
        Ok(Self {
            mask,
            words: words.collect::<Result<_>>()?,
        })
    }

    /// Has each name that was `key` name the one at `named` instead.
    pub(super) fn rename(&mut self, file: &[u8], key: &str, named: u32) -> Result<()> {
        let mut renamed = false;
        for value in &mut self.words {
            if *value >> 24 == 1 && name_at(file, (*value & 0xff_ffff) as usize)? == key.as_bytes()
            {
                *value = (1 << 24) | named;
                renamed = true;
            }
        }
        ensure!(renamed, "{key}'s params never name it");
        Ok(())
    }

    /// Which of its words the field `bit` is, or would be.
    fn place(&self, bit: u32) -> usize {
        (self.mask & ((1 << bit) - 1)).count_ones() as usize
    }

    /// The word of the field `bit`, if it's set.
    pub(super) fn get(&self, bit: u32) -> Option<u32> {
        (self.mask & (1 << bit) != 0).then(|| self.words[self.place(bit)])
    }

    /// Sets the field `bit` to `word`.
    pub(super) fn set(&mut self, bit: u32, word: u32) {
        let place = self.place(bit);
        match self.get(bit) {
            Some(_) => self.words[place] = word,
            None => self.words.insert(place, word),
        }
        self.mask |= 1 << bit;
    }

    /// How many bytes it takes.
    pub(super) fn size(&self) -> usize {
        8 + 4 * self.words.len()
    }

    pub(super) fn bytes(&self) -> Vec<u8> {
        let words = self.words.iter().flat_map(|w| w.to_le_bytes());
        self.mask.to_le_bytes().into_iter().chain(words).collect()
    }
}

/// The names an asset's param record holds (its asset, its bone), by
/// field bit: a name is a word of `(1 << 24) + its offset in the names`.
pub fn asset_names(file: &[u8], param: u32) -> Result<Vec<(u32, &str)>> {
    let record = Record::read(file, asset_params(file)? + param as usize)?;
    let mut names = vec![];
    let bits = (0..64).filter(|b| record.mask & (1 << b) != 0);
    for (bit, value) in bits.zip(record.words) {
        if value >> 24 == 1 {
            let name = name_at(file, (value & 0xff_ffff) as usize)?;
            names.push((bit, std::str::from_utf8(name)?));
        }
    }
    Ok(names)
}

/// Whether `user`'s call `key`, or a call under it, plays an asset not
/// named `blank`. A user without the call plays nothing.
pub fn plays(file: &[u8], user_name: &str, key: &str, blank: &str) -> Result<bool> {
    let u = user(file, user_name)?;
    let Some(root) = find(file, &u, key)? else {
        return Ok(false);
    };
    for i in tree(file, &u, root)? {
        let call = u.calls + i * CALL;
        if is_container(file, call)? {
            continue;
        }
        let names = asset_names(file, Reader(file).u32(call + PARAM)?)?;
        if names.iter().all(|(_, name)| *name != blank) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The direct values, as raw words: what an asset param's field indexes,
/// a float for a size. They follow the local property names and enum
/// names.
pub fn direct_values(file: &[u8]) -> Result<Vec<u32>> {
    known(file)?;
    let (r, at) = (Reader(file), direct_values_at(file)?);
    (0..r.offset(NUM_DIRECT)?)
        .map(|i| r.u32(at + 4 * i))
        .collect()
}

/// Where the direct values start, in the file.
pub(super) fn direct_values_at(file: &[u8]) -> Result<usize> {
    let r = Reader(file);
    let refs = r.offset(NUM_LOCAL_NAMES)? + r.offset(NUM_LOCAL_ENUMS)?;
    Ok(r.ptr(LOCAL_REFS)? + LOCAL_REF * refs)
}

/// The names of `user`'s calls, in their order.
pub fn call_names<'a>(file: &'a [u8], user_name: &str) -> Result<Vec<&'a str>> {
    let u = user(file, user_name)?;
    (0..u.count).map(|i| u.name(file, i)).collect()
}

/// The names of the call `key` of `user` and every call under it, each
/// container's children together after it.
pub fn tree_names<'a>(file: &'a [u8], user_name: &str, key: &str) -> Result<Vec<&'a str>> {
    let u = user(file, user_name)?;
    let root = find(file, &u, key)?.with_context(|| format!("{user_name} has no {key}"))?;
    (tree(file, &u, root)?.into_iter())
        .map(|i| u.name(file, i))
        .collect()
}

/// The name of the call each of `user`'s action and property triggers
/// plays, in their order.
pub fn trigger_names<'a>(file: &'a [u8], user_name: &str) -> Result<Vec<&'a str>> {
    let u = user(file, user_name)?;
    (trigger_calls(file, &u)?.into_iter())
        .map(|at| u.name(file, trigger_call(file, &u, at)?))
        .collect()
}

/// The names of the calls right under `user`'s container `key`, in order.
pub fn child_names<'a>(file: &'a [u8], user_name: &str, key: &str) -> Result<Vec<&'a str>> {
    let u = user(file, user_name)?;
    let at = find(file, &u, key)?.with_context(|| format!("{user_name} has no {key}"))?;
    (children(file, &u, at)?).map(|i| u.name(file, i)).collect()
}
