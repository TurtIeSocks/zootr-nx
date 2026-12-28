//! A whole user under another name.

use super::*;

/// `file` with user `from` copied as a new user `to`, its calls and triggers
/// included. What they play is `from`'s.
pub fn copy_user(file: &[u8], from: &str, to: &str) -> Result<Vec<u8>> {
    let from = user(file, from)?.base;
    let r = Reader(file);
    let mut hashes = user_hashes(file)?;
    let mut bases = (user_offsets(file)?.map(|at| r.ptr(at))).collect::<Result<Vec<_>>>()?;
    let Err(place) = hashes.binary_search(&crc32(to.as_bytes())) else {
        bail!("{to} is a user already");
    };
    // The users run up to the conditions, and the copy goes after the last.
    let end = r.ptr(CONDITIONS)?;
    let past = bases.iter().filter(|&&base| base > from).min();
    let body = from..*past.unwrap_or(&end);
    ensure!(
        bases.iter().all(|&base| base < end),
        "a user past the conditions"
    );
    let tables = offsets_at(file)? + 8 * bases.len();
    hashes.insert(place, crc32(to.as_bytes()));
    bases.insert(place, end);

    let mut out = file[..USER_HASHES].to_vec();
    put_u32(&mut out, NUM_USER, hashes.len() as u32);
    out.extend(hashes.iter().flat_map(|hash| hash.to_le_bytes()));
    out.resize(out.len().next_multiple_of(8), 0);
    let grown = out.len() + 8 * bases.len() - tables;
    out.extend((bases.iter()).flat_map(|&base| ((base + grown) as u64).to_le_bytes()));
    out.extend_from_slice(&file[tables..end]);
    out.extend_from_slice(&file[body.clone()]);
    out.extend_from_slice(&file[end..]);
    for table in AFTER_ASSET_PARAMS {
        let at = r.ptr(table)?;
        let copy = if at < end { 0 } else { body.len() };
        put(&mut out, table, &((at + grown + copy) as u64).to_le_bytes());
    }
    sized(&mut out);
    Ok(out)
}
