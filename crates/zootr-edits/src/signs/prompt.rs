//! A still sign's prompt, once its solid part is nobody's
//! ([`super::leave_solid`]). The game offers a read, a lock or a look only
//! with a clear line from Link to a point on the sign. The sign's own part
//! doesn't block that line, but nobody's does, and some of these signs have
//! their point inside it: Link stood at Hyrule Field's stone with no prompt
//! (played, 2026-12-28).

use std::collections::BTreeSet;

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc, BymlMap, Fields, murmur3};
use ounce_romfs::{ActorPack, ModBuilder, PARENT, actor_path, pack_file, pack_path, work};

use super::Sign;
use crate::actors::{bytes, doc, path_of, resolved, with_ref};
use crate::known::field;

/// What a copied param's name gains. Signs that keep their solid parts share
/// some of these params, and the game keeps whichever pack's copy loads
/// first.
const OWN: &str = "_Rando_Still";

/// `path`'s copy.
fn copy_of(path: &str) -> Result<String> {
    let (stem, kind) = path.split_once('.').context("a param with no kind")?;
    Ok(format!("{stem}{OWN}.{kind}"))
}

/// The list under `key` in `param`.
fn list<'a>(param: &'a mut BymlMap, key: &str) -> Result<&'a mut Vec<Byml>> {
    let list = param.get_mut(key).with_context(|| format!("no {key}"))?;
    Ok(list.as_mut_array()?)
}

/// Whether `check` asks for a clear line.
fn is_line(check: &Byml) -> bool {
    check.look(field::CHECK_TYPE) == Some(&Byml::U32(murmur3(field::LINE)))
}

/// `pack`'s client param at `path` with no check for a clear line, its
/// parents merged in so none brings theirs back.
fn client(pack: &ActorPack, path: &str) -> Result<BymlMap> {
    let mut param = resolved(pack, path)?;
    param.remove(PARENT);
    list(&mut param, field::CHECK_LIST)?.retain(|c| !is_line(c));
    Ok(param)
}

/// Copies of `pack`'s sender and of each client param it lists, the clients
/// with no check for a clear line: each copy's source, and what it holds.
fn copies(pack: &ActorPack) -> Result<Vec<(String, BymlDoc)>> {
    let sender = path_of(pack, field::ATTENTION_SENDER_REF)?;
    let mut param = BymlDoc::parse(bytes(pack, &sender)?)?;
    let mut out = vec![];
    for named in list(param.root.as_mut_map()?, field::CLIENT_LIST)? {
        let path = pack_path(named.as_string()?);
        let like = BymlDoc::parse(bytes(pack, &path)?)?;
        *named = Byml::String(work(&copy_of(&path)?).into());
        out.push((path.clone(), doc(client(pack, &path)?, &like)));
    }
    out.push((sender, param));
    Ok(out)
}

/// Have the prompts of each still sign's kind among `signs`, and of its
/// marked copy, look past what's in the way. Runs after the marked copies
/// are written, which it reads back.
pub fn write(builder: &mut ModBuilder, signs: &[Sign]) -> Result<()> {
    let kinds: BTreeSet<&str> = (signs.iter().filter(|s| s.still))
        .map(|s| s.actor.as_str())
        .collect();
    for kind in kinds {
        let copy = crate::marks::marked(kind)?;
        for name in [kind, &copy] {
            see_past(builder, name, kind).with_context(|| format!("{name}'s prompt"))?;
        }
    }
    Ok(())
}

/// [`write`] for the pack of `name`, which is `kind` or its marked copy.
fn see_past(builder: &mut ModBuilder, name: &str, kind: &str) -> Result<()> {
    let pack = builder.pack(name)?;
    let mut writer = pack.writer();
    for (path, copy) in copies(&pack)? {
        let (at, data) = (copy_of(&path)?, copy.to_binary());
        // Kinds share some params, and so their copies.
        if !builder.has_entry(&at) {
            builder.add_scaled_entry(&at, &path, bytes(&pack, &path)?.len(), data.len())?;
        }
        writer.add_file(at, data);
    }
    let sender = copy_of(&path_of(&pack, field::ATTENTION_SENDER_REF)?)?;
    // A marked copy's pack holds its host's param too, and the game keeps
    // whichever loads first.
    for at in BTreeSet::from([actor_path(name), actor_path(kind)]) {
        let old = bytes(&pack, &at)?;
        let param = BymlDoc::parse(old)?;
        let new = with_ref(param.root.as_map()?, field::ATTENTION_SENDER_REF, &sender)?;
        let new = doc(new, &param).to_binary();
        if at == actor_path(name) {
            builder.resize(&at, old.len(), new.len())?;
        }
        writer.add_file(at, new);
    }
    builder.write(&pack_file(name), &writer.to_binary())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::actor;
    use crate::signs::find;

    /// Each prompt `pack` offers, and whether it needs a clear line.
    fn prompts(pack: &ActorPack) -> Vec<(String, bool)> {
        let sender = path_of(pack, field::ATTENTION_SENDER_REF).unwrap();
        let mut sender = resolved(pack, &sender).unwrap();
        let clients = list(&mut sender, field::CLIENT_LIST).unwrap();
        (clients.iter())
            .map(|c| {
                let path = pack_path(c.as_string().unwrap());
                let mut param = resolved(pack, &path).unwrap();
                let checks = list(&mut param, field::CHECK_LIST).unwrap();
                assert!(checks.iter().any(|c| !is_line(c)), "{path} is always on");
                let line = checks.iter().any(is_line);
                (path, line)
            })
            .collect()
    }

    /// Neither look of a still sign needs a clear line, and one that keeps
    /// its solid part still does.
    #[test]
    fn a_still_sign_s_prompt_looks_past_its_solid_part() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let signs = find(&romfs).unwrap();
        let still: Vec<Sign> = signs.into_iter().filter(|s| s.still).collect();
        let dir = scratch::dir("zootr-sign-prompt");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        for kind in still.iter().map(|s| &s.actor).collect::<BTreeSet<_>>() {
            let host = ActorPack::load(&romfs, kind).unwrap();
            let name = crate::marks::marked(kind).unwrap();
            let param = BymlDoc::parse(bytes(&host, &actor_path(kind)).unwrap()).unwrap();
            let file = crate::actors::CopyFile {
                path: actor_path(&name),
                doc: param,
                like: actor_path(kind),
            };
            crate::actors::write_clone(&mut builder, &host, &name, [file]).unwrap();
        }
        write(&mut builder, &still).unwrap();
        for sign in &still {
            for name in [
                sign.actor.clone(),
                crate::marks::marked(&sign.actor).unwrap(),
            ] {
                let host = ActorPack::load(&romfs, &sign.actor).unwrap();
                let pack = builder.pack(&name).unwrap();
                let (was, now) = (prompts(&host), prompts(&pack));
                assert_eq!(was.len(), now.len(), "{name}");
                for ((old, _), (new, line)) in was.iter().zip(&now) {
                    assert!(!line, "{name}: {new}");
                    assert_eq!(*new, copy_of(old).unwrap(), "{name}");
                    assert!(builder.has_entry(new), "{name}: {new} has no size");
                    // The shared one, which other signs read, is as it was.
                    assert_eq!(pack.raw(old), host.raw(old), "{name}: {old}");
                }
                let kept = bytes(&pack, &actor_path(&sign.actor)).unwrap();
                let hosts = builder.pack(&sign.actor).unwrap();
                assert_eq!(Some(kept), hosts.raw(&actor_path(&sign.actor)), "{name}");
            }
        }
        let post = ActorPack::load(&romfs, actor::OBJ_GUIDE_POST_A_01).unwrap();
        assert!(prompts(&post).iter().any(|(_, line)| *line));
    }
}
