//! A new call that plays a stream of its own: a copy of an asset call,
//! with asset params naming the new stream.

use super::*;

/// `file` with user `to` given a call `name` that plays a stream of that
/// name: a copy of user `from`'s asset call `key`, with asset params of its
/// own, in which every name that was `key` is `name`. `name` joins the
/// file's names, and the params go at the end of their table, the tables
/// after them moved. `to` must not have `name`.
pub fn add_asset(file: &[u8], from: &str, key: &str, to: &str, name: &str) -> Result<Vec<u8>> {
    let a = user(file, from)?;
    let root = find(file, &a, key)?.with_context(|| format!("{from} has no {key}"))?;
    let r = Reader(file);
    let at = a.calls + root * CALL;
    ensure!(
        r.u16(at + CALL_FLAGS)? & IS_CONTAINER == 0,
        "{from}'s {key} isn't an asset"
    );
    let param = r.u32(at + PARAM)?;
    let (out, named) = with_name(file, name)?;
    let (out, own) = with_asset_param(&out, param, key, named)?;
    let mut out = copy_call(&out, from, key, to, name)?;
    let b = user(&out, to)?;
    let i = find(&out, &b, name)?.context("the copied call is missing")?;
    put(&mut out, b.calls + i * CALL + PARAM, &own.to_le_bytes());
    Ok(out)
}

/// `file` with `name` among its names, and its offset there. The names
/// run to the end of the file, so a new one goes on the end.
fn with_name(file: &[u8], name: &str) -> Result<(Vec<u8>, u32)> {
    if let Ok(at) = name_offset(file, name) {
        return Ok((file.to_vec(), at as u32));
    }
    let names = Reader(file).ptr(NAMES)?;
    let mut out = file.to_vec();
    let at = out.len() - names;
    out.extend_from_slice(name.as_bytes());
    out.push(0);
    sized(&mut out);
    Ok((out, u32::try_from(at)?))
}

/// The header's positions of the tables after the asset params, which an
/// insert at their end moves: trigger overwrite params, local property
/// names, the extra region, conditions and names.
const AFTER_ASSET_PARAMS: [usize; 5] = [0x18, LOCAL_REFS, 0x40, CONDITIONS, NAMES];
const NUM_PARAMS: usize = 0x0C;

/// `file` with a copy of the asset params at `param`, each name that was
/// `key` naming the name at `named` instead, added at the end of their
/// table, and the copy's place from the table's start.
fn with_asset_param(file: &[u8], param: u32, key: &str, named: u32) -> Result<(Vec<u8>, u32)> {
    let r = Reader(file);
    let at = asset_params(file)? + param as usize;
    let mask = r.u64(at)?;
    let fields = mask.count_ones() as usize;
    let mut record = file
        .get(at..at + 8 + 4 * fields)
        .context("params cut short")?
        .to_vec();
    let mut renamed = 0;
    for i in 0..fields {
        let value = r.u32(at + 8 + 4 * i)?;
        if value >> 24 == 1 && name_at(file, (value & 0xff_ffff) as usize)? == key.as_bytes() {
            put(&mut record, 8 + 4 * i, &((1 << 24) | named).to_le_bytes());
            renamed += 1;
        }
    }
    ensure!(renamed > 0, "{key}'s params never name it");
    let (out, places) = with_records(file, &[record])?;
    Ok((out, places[0]))
}

/// `file` with `records` (each a u64 mask, then a u32 per field set) at the
/// end of its asset params, and each one's place from the table's start.
pub(super) fn with_records(file: &[u8], records: &[Vec<u8>]) -> Result<(Vec<u8>, Vec<u32>)> {
    let r = Reader(file);
    let start = asset_params(file)?;
    let mut end = start;
    for _ in 0..r.u32(NUM_ASSET_PARAMS)? {
        end += 8 + 4 * r.u64(end)?.count_ones() as usize;
    }
    ensure!(
        end == r.ptr(0x18)?,
        "the asset params don't end where the next table starts"
    );
    let (mut added, mut places) = (Vec::new(), Vec::new());
    for record in records {
        places.push(u32::try_from(end - start + added.len())?);
        added.extend_from_slice(record);
    }
    let (grown, fields) = (added.len(), (added.len() - 8 * records.len()) / 4);
    let mut out = file.to_vec();
    out.splice(end..end, added);
    for header_at in user_offsets(file)?.chain(AFTER_ASSET_PARAMS) {
        let offset = r.ptr(header_at)?;
        ensure!(offset >= end, "a table before the asset params' end");
        put(
            &mut out,
            header_at,
            &((offset + grown) as u64).to_le_bytes(),
        );
    }
    for (at, more) in [(NUM_PARAMS, fields), (NUM_ASSET_PARAMS, records.len())] {
        put(&mut out, at, &(r.u32(at)? + more as u32).to_le_bytes());
    }
    sized(&mut out);
    Ok((out, places))
}
