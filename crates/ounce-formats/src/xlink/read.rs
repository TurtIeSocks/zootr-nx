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
                container: r.u16(at + CALL_FLAGS)? & IS_CONTAINER != 0,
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
    let r = Reader(file);
    let defines = offsets_at(file)? + 8 * r.u32(NUM_USER)? as usize;
    Ok(defines + r.offset(defines)?)
}

/// The names an asset's param record holds (its asset, its bone), by
/// field bit: the record is a u64 mask of the fields set, then a u32 per
/// set field, a name being `(1 << 24) + its offset in the names`.
pub fn asset_names(file: &[u8], param: u32) -> Result<Vec<(u32, &str)>> {
    let r = Reader(file);
    let at = asset_params(file)? + param as usize;
    let mask = r.u64(at)?;
    let mut names = vec![];
    for (i, bit) in (0..64).filter(|b| mask & (1 << b) != 0).enumerate() {
        let value = r.u32(at + 8 + 4 * i)?;
        if value >> 24 == 1 {
            let name = name_at(file, (value & 0xff_ffff) as usize)?;
            names.push((bit, std::str::from_utf8(name)?));
        }
    }
    Ok(names)
}

/// The direct values, as raw words: what an asset param's field indexes,
/// a float for a size. They follow the local property names and enum
/// names.
pub fn direct_values(file: &[u8]) -> Result<Vec<u32>> {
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
    (0..u.count)
        .map(|i| Ok(std::str::from_utf8(call_name(file, u.calls + i * CALL)?)?))
        .collect()
}

/// The names of the call `key` of `user` and every call under it, each
/// container's children together after it.
pub fn tree_names<'a>(file: &'a [u8], user_name: &str, key: &str) -> Result<Vec<&'a str>> {
    let u = user(file, user_name)?;
    let root = find(file, &u, key)?.with_context(|| format!("{user_name} has no {key}"))?;
    (tree(file, &u, root)?.into_iter())
        .map(|i| Ok(std::str::from_utf8(call_name(file, u.calls + i * CALL)?)?))
        .collect()
}

/// The name of the call each of `user`'s action and property triggers
/// plays, in their order.
pub fn trigger_names<'a>(file: &'a [u8], user_name: &str) -> Result<Vec<&'a str>> {
    let u = user(file, user_name)?;
    (trigger_calls(file, &u)?.into_iter())
        .map(|at| {
            let call = trigger_call(file, &u, at)?;
            Ok(std::str::from_utf8(call_name(
                file,
                u.calls + call * CALL,
            )?)?)
        })
        .collect()
}

/// The names of the calls right under `user`'s container `key`, in order.
pub fn child_names<'a>(file: &'a [u8], user_name: &str, key: &str) -> Result<Vec<&'a str>> {
    let u = user(file, user_name)?;
    let at = find(file, &u, key)?.with_context(|| format!("{user_name} has no {key}"))?;
    (children(file, &u, at)?)
        .map(|i| Ok(std::str::from_utf8(call_name(file, u.calls + i * CALL)?)?))
        .collect()
}
