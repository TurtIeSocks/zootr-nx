//! A user's own tables: its calls, triggers and local properties, and the
//! names and offsets they're read through.

use super::*;

/// A user's tables, as offsets into the file.
pub(super) struct User {
    pub(super) base: usize,
    pub(super) calls: usize,
    pub(super) count: usize,
    pub(super) ids: usize,
    pub(super) containers: usize,
    pub(super) triggers: usize,
}

impl User {
    /// Call `i`'s name, as text.
    pub(super) fn name<'a>(&self, file: &'a [u8], i: usize) -> Result<&'a str> {
        let name = call_name(file, self.calls + i * CALL)?;
        Ok(std::str::from_utf8(name)?)
    }
}

/// The call `root` of `user` and every call under it, by index, each
/// container's children together after it.
pub(super) fn tree(file: &[u8], user: &User, root: usize) -> Result<Vec<usize>> {
    let mut order = vec![root];
    let mut i = 0;
    while i < order.len() {
        order.extend(children(file, user, order[i])?);
        ensure!(order.len() <= user.count, "a container under itself");
        i += 1;
    }
    Ok(order)
}

/// The calls right under `user`'s call `i`: none unless it's a container.
pub(super) fn children(file: &[u8], user: &User, i: usize) -> Result<std::ops::Range<usize>> {
    let r = Reader(file);
    let call = user.calls + i * CALL;
    if !is_container(file, call)? {
        return Ok(0..0);
    }
    let at = container_at(file, user, call)?;
    let (first, last) = (r.i32(at + FIRST)?, r.i32(at + LAST)?);
    ensure!(
        0 <= first && first <= last && (last as usize) < user.count,
        "a container's children past its user's calls"
    );
    Ok(first as usize..last as usize + 1)
}

pub(super) fn user(file: &[u8], name: &str) -> Result<User> {
    known(file)?;
    let r = Reader(file);
    let count = r.u32(NUM_USER)? as usize;
    let hash = crc32(name.as_bytes());
    let index = (user_hashes(file)?.binary_search(&hash))
        .ok()
        .with_context(|| format!("no XLink2 user {name}"))?;
    let base = r.u64(offsets_at(file)? + 8 * index)? as usize;
    let defines = offsets_at(file)? + 8 * count;
    let user_params = r.u32(defines + 4)? as usize;
    let locals = r.u16(base + LOCALS)? as usize;
    let calls_count = r.u32(base + NUM_CALL)? as usize;
    let ids = base + USER_HEADER + 8 * locals + 4 * user_params;
    let calls = align4(ids + 2 * calls_count);
    Ok(User {
        base,
        calls,
        count: calls_count,
        ids,
        containers: calls + CALL * calls_count,
        triggers: base + r.u64(base + TRIGGERS)? as usize,
    })
}

/// Where each of `user`'s triggers keeps its call, in the file. Always
/// triggers aren't read yet, so a user with any is refused.
pub(super) fn trigger_calls(file: &[u8], user: &User) -> Result<Vec<usize>> {
    let (_, always) = trigger_table(file, user, ALWAYS_TRIGGERS)?;
    ensure!(always == 0, "always triggers aren't read yet");
    let mut calls = Vec::new();
    for t in [ACTION_TRIGGERS, PROPERTY_TRIGGERS] {
        let (at, count) = trigger_table(file, user, t)?;
        calls.extend((0..count).map(|k| at + k * TRIGGER_TABLES[t] + TRIGGER_CALL));
    }
    Ok(calls)
}

/// Where `user`'s trigger table `t` is in the file, and its count.
pub(super) fn trigger_table(file: &[u8], user: &User, t: usize) -> Result<(usize, usize)> {
    let r = Reader(file);
    let count =
        |t: usize| -> Result<usize> { Ok(r.u32(user.base + TRIGGER_COUNTS + 4 * t)? as usize) };
    let mut at = user.triggers;
    for (before, size) in TRIGGER_TABLES[..t].iter().enumerate() {
        at += size * count(before)?;
    }
    Ok((at, count(t)?))
}

/// The index of the call a trigger of `user` keeps at `at`.
pub(super) fn trigger_call(file: &[u8], user: &User, at: usize) -> Result<usize> {
    let call = Reader(file).u64(at)? as usize;
    ensure!(
        call.is_multiple_of(CALL) && call / CALL < user.count,
        "a trigger's call past its user's"
    );
    Ok(call / CALL)
}

/// The params of `user`'s call `i`, a switch or a blend, which plays each
/// of its calls whose condition holds.
pub(super) fn cases_param(file: &[u8], user: &User, i: usize) -> Result<usize> {
    let call = user.calls + i * CALL;
    ensure!(is_container(file, call)?, "not a switch or a blend");
    let at = container_at(file, user, call)?;
    ensure!(
        [SWITCH, BLEND].contains(&Reader(file).u8(at)?),
        "not a switch or a blend"
    );
    Ok(at)
}

/// Whether the container whose params are at `at` picks by a property.
pub(super) fn by_property(file: &[u8], at: usize) -> Result<bool> {
    let r = Reader(file);
    Ok(match r.u8(at)? {
        SWITCH => true,
        BLEND => r.u8(at + BY_PROPERTY)? != 0,
        _ => false,
    })
}

/// The names of `user`'s local properties.
pub(super) fn local_names<'a>(file: &'a [u8], user: &User) -> Result<Vec<&'a [u8]>> {
    let r = Reader(file);
    (0..r.u16(user.base + LOCALS)? as usize)
        .map(|k| name_at(file, r.u32(user.base + USER_HEADER + LOCAL * k)? as usize))
        .collect()
}

/// The local property `user`'s call `i` reads, if it's a switch or a
/// blend by property and the property isn't global.
pub(super) fn local_property<'a>(
    file: &'a [u8],
    user: &User,
    i: usize,
) -> Result<Option<&'a [u8]>> {
    let r = Reader(file);
    let call = user.calls + i * CALL;
    if !is_container(file, call)? {
        return Ok(None);
    }
    let at = container_at(file, user, call)?;
    if !by_property(file, at)? || r.u16(at + LOCAL_INDEX)? == GLOBAL {
        return Ok(None);
    }
    Ok(Some(name_at(file, r.u64(at + PROPERTY)? as usize)?))
}

/// Where the params of `user`'s container call at `call` are, in the file.
pub(super) fn container_at(file: &[u8], user: &User, call: usize) -> Result<usize> {
    let param = Reader(file).ptr(call + PARAM)?;
    (user.containers.checked_add(param)).context("a container's params past the end")
}

/// The users, by their names' hashes, in order.
pub(super) fn user_hashes(file: &[u8]) -> Result<Vec<u32>> {
    let r = Reader(file);
    (0..r.u32(NUM_USER)? as usize)
        .map(|i| r.u32(USER_HASHES + 4 * i))
        .collect()
}

/// Where the users' offsets start, after their hashes.
pub(super) fn offsets_at(file: &[u8]) -> Result<usize> {
    let count = Reader(file).u32(NUM_USER)? as usize;
    Ok((USER_HASHES + 4 * count).next_multiple_of(8))
}

/// Where each user's offset is kept.
pub(super) fn user_offsets(file: &[u8]) -> Result<impl Iterator<Item = usize>> {
    let (at, count) = (offsets_at(file)?, Reader(file).u32(NUM_USER)? as usize);
    Ok((0..count).map(move |i| at + 8 * i))
}

pub(super) fn find(file: &[u8], user: &User, name: &str) -> Result<Option<usize>> {
    for i in 0..user.count {
        if call_name(file, user.calls + i * CALL)? == name.as_bytes() {
            return Ok(Some(i));
        }
    }
    Ok(None)
}

pub(super) fn call_name(file: &[u8], call: usize) -> Result<&[u8]> {
    name_at(file, Reader(file).u64(call + CALL_NAME)? as usize)
}

pub(super) fn name_at(file: &[u8], offset: usize) -> Result<&[u8]> {
    let r = Reader(file);
    let at = r.ptr(NAMES)?.checked_add(offset);
    r.nul_terminated(at.context("a name past the end")?)
}

/// `name`'s offset in the file's names, if it's among them.
pub(super) fn name_offset(file: &[u8], name: &str) -> Result<Option<usize>> {
    let names = Reader(file).u64(NAMES)? as usize;
    let table = file.get(names..).context("names past the end")?;
    let at = table
        .split(|&b| b == 0)
        .scan(0, |start, s| {
            let here = *start;
            *start += s.len() + 1;
            Some((here, s))
        })
        .find(|(_, s)| *s == name.as_bytes());
    Ok(at.map(|(at, _)| at))
}

pub(super) fn container_size(file: &[u8], at: usize) -> Result<usize> {
    let r = Reader(file);
    Ok(match r.u8(at)? {
        _ if by_property(file, at)? => 0x20,
        1..=4 => 0x10,
        kind => bail!("container type {kind} is not copied yet"),
    })
}

/// Whether the call at `at` is a container, not an asset.
pub(super) fn is_container(file: &[u8], at: usize) -> Result<bool> {
    Ok(Reader(file).u16(at + CALL_FLAGS)? & IS_CONTAINER != 0)
}
