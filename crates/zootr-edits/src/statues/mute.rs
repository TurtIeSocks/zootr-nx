//! People who stay themselves and say one line while their soul is missing,
//! since the game needs them where they are.
//!
//! What someone does and says is a row of their schedule, and the last row
//! whose flag holds wins. So each row gets a twin after them all, for while
//! the soul is missing too, that only talks and says the shared line. A
//! quest can swap in a schedule of its own: those get theirs too.

use std::sync::LazyLock;

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlDoc, EventKind, Fields, Value};
use ounce_romfs::{ModBuilder, Romfs};
use roead::sarc::{Sarc, SarcWriter};

use super::{people, schedule, waits};
use crate::actors::PARENT;
use crate::flows::{self, Rewrites};
use crate::gamedata::{GameData, Op};
use crate::known::{ActorName, ItemName, actor, entry, field, flow};
use crate::rsdb;
use crate::settings::NewGame;
use crate::shows;
use crate::text::{Copies, CopyLine, Says};

/// The event a silent person's talk runs, its flow's entry and its line.
const EVENT: &str = "Rando_SoulMissing";
/// The guards' line it copies.
const SOURCE: &str = "Talk_00";
/// The schedules quests swap in.
const QUESTS: &str = "Pack/AIScheduleParam.pack.zs";

pub(super) type Muted = (&'static ActorName, &'static ItemName);

pub(super) fn muted(new_game: &NewGame) -> Vec<Muted> {
    (people::muted())
        .filter(|(_, soul)| waits(new_game, soul))
        .collect()
}

fn text(s: &str) -> Byml {
    Byml::String(s.into())
}

/// One schedule's conditional rows.
fn rows(doc: &BymlDoc) -> Vec<Byml> {
    let list = doc.root.look(field::CONDITIONAL_SCHEDULE);
    let list = list.and_then(|l| l.as_array().ok());
    list.map(<[Byml]>::to_vec).unwrap_or_default()
}

/// The flag `row` is for, and whether it's for while that's off.
fn condition(row: &Byml) -> Result<(String, bool)> {
    let flag = row.look(field::CONDITION_FLAG);
    let flag = flag.context("a row with no flag")?.as_string()?.to_string();
    let back = row.look(field::IS_REVERSE_CONDITION);
    Ok((flag, back.is_some_and(|b| b.as_bool().unwrap_or(false))))
}

/// The BoolExp the twin of the usual row is on.
pub(super) fn missing(soul: &ItemName) -> String {
    format!("{EVENT}_{soul}")
}

/// The BoolExp the twin of the row on `flag` is on.
fn gate(soul: &ItemName, flag: &str, back: bool) -> String {
    let not = if back { "Not_" } else { "" };
    format!("{}_{not}{flag}", missing(soul))
}

/// The schedules quests give `actor` in `pack`, by file. A few say when
/// after the name, where another actor's name can go on too.
fn quests(romfs: &Romfs, pack: &Sarc, actor: &ActorName) -> Vec<(String, Vec<u8>)> {
    let theirs = |file: &str| {
        let Some((_, rest)) = file.split_once(&format!("_{actor}")) else {
            return false;
        };
        let more = rest.split(['.', '_']).nth(1).unwrap_or_default();
        rest.starts_with('.')
            || rest.starts_with('_') && !romfs.has(&schedule(&format!("{actor}_{more}")))
    };
    (pack.files())
        .filter_map(|f| Some((f.name()?.to_owned(), f.data.to_vec())))
        .filter(|(name, _)| theirs(name))
        .collect()
}

/// The BoolExps the twins are on.
pub fn exps(romfs: &Romfs, gd: &GameData, new_game: &NewGame) -> Result<Vec<(String, Vec<Op>)>> {
    let muted = muted(new_game);
    let mut out: Vec<(String, Vec<Op>)> = Vec::new();
    if muted.is_empty() {
        return Ok(out);
    }
    let pack = romfs.read(QUESTS)?;
    let pack = Sarc::new(&pack[..])?;
    for (actor, soul) in muted {
        let gone = shows::not(shows::owned(soul.get()));
        let mut add = |name: String, program: Vec<Op>| {
            if out.iter().all(|(n, _)| *n != name) {
                out.push((name, program));
            }
        };
        add(missing(soul), gone.clone());
        let mut docs = vec![BymlDoc::parse(&romfs.read(&schedule(actor.get()))?)?];
        for (_, data) in quests(romfs, &pack, actor) {
            docs.push(BymlDoc::parse(&data)?);
        }
        for row in docs.iter().flat_map(rows) {
            let (flag, back) = condition(&row)?;
            let own = vec![Op::read(gd, &flag)?];
            let own = if back { shows::not(own) } else { own };
            add(gate(soul, &flag, back), shows::and(own, gone.clone()));
        }
    }
    Ok(out)
}

/// Give each silent person's schedules their twins.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder, new_game: &NewGame) -> Result<()> {
    let muted = muted(new_game);
    if muted.is_empty() {
        return Ok(());
    }
    let pack = builder.read(QUESTS)?;
    let pack = Sarc::new(&pack[..])?;
    let mut packed = SarcWriter::from_sarc(&pack);
    let mut sizes = Vec::new();
    for (actor, soul) in muted {
        let path = schedule(actor.get());
        let (new, had, has) = quieted(&romfs.read(&path)?, soul)?;
        builder.write(&path, &new)?;
        sizes.push((path, had, has));
        for (file, data) in quests(romfs, &pack, actor) {
            let (new, had, has) = quieted(&data, soul)?;
            packed.add_file(file.as_str(), new);
            sizes.push((file, had, has));
        }
    }
    builder.write(QUESTS, &packed.to_binary())?;
    for (path, had, has) in sizes {
        // Its room goes by rows: the text of a flag's name isn't kept.
        builder.scale(&path, had, has)?;
    }
    Ok(())
}

/// `schedule` with its twins, and how many rows it had and has.
fn quieted(schedule: &[u8], soul: &ItemName) -> Result<(Vec<u8>, usize, usize)> {
    let mut doc = BymlDoc::parse(schedule)?;
    // A quest's can take all it says from another file.
    let parent = doc.root.look(PARENT).is_some();
    ensure!(!parent, "a schedule that takes from another");
    let mut all = rows(&doc);
    let own = all.len() + 1;
    let usual = doc.root.look(field::DEFAULT_SCHEDULE);
    let mut twins = vec![quiet(usual.context("no usual row")?, missing(soul))?];
    for row in &all {
        let (flag, back) = condition(row)?;
        twins.push(quiet(row, gate(soul, &flag, back))?);
    }
    all.extend(twins);
    let has = all.len() + 1;
    let root = doc.root.as_mut_map()?;
    root.insert(field::CONDITIONAL_SCHEDULE.get().into(), Byml::Array(all));
    Ok((doc.to_binary(), own, has))
}

/// `row` while `flag` holds, talking only to say the shared line. What it
/// runs each frame, like a race's course, it still does.
fn quiet(row: &Byml, flag: String) -> Result<Byml> {
    let entries = row.look(field::EVENT_ENTRY);
    let entries = entries.and_then(|l| l.as_array().ok()).unwrap_or_default();
    let is = |entry: &Byml, kind: &str| {
        let of = entry.look("$type").and_then(|t| t.as_string().ok());
        of.is_some_and(|t| t.ends_with(&format!("__{kind}")))
    };
    let mut said = Vec::new();
    for entry in entries {
        if is(entry, field::EACH_FRAME) {
            said.push(entry.clone());
        } else if is(entry, field::ON_PLAYER_TALK) {
            let mut entry = entry.clone();
            let event =
                format!("Work/Event/EventSetting/{EVENT}.engine__event__EventSettingParam.gyml");
            (entry.as_mut_map()?).insert(field::EVENT_NAME.get().into(), text(&event));
            said.push(entry);
        }
    }
    let mut row = row.clone();
    let map = row.as_mut_map()?;
    map.remove(&**field::IS_REVERSE_CONDITION);
    map.insert(field::CONDITION_FLAG.get().into(), text(&flag));
    map.insert(field::EVENT_ENTRY.get().into(), Byml::Array(said));
    Ok(row)
}

pub fn event(events: &mut rsdb::Events, new_game: &NewGame) -> Result<()> {
    match muted(new_game).is_empty() {
        true => Ok(()),
        false => events.copy(EVENT, flow::NPC_SECURITY_GUARD_D_T),
    }
}

/// The guards' shared talk again, saying our line.
pub fn talk(rewrites: &mut Rewrites, new_game: &NewGame) -> Result<()> {
    if muted(new_game).is_empty() {
        return Ok(());
    }
    rewrites.edit(flow::NPC_SECURITY_GUARD, |flow| {
        let start = flow.start(entry::TALK)?;
        let says = flow.next(start).context("no line")?;
        let line = flow.copy(says, None);
        let EventKind::Action { params, .. } = &mut flow.events[line as usize].kind else {
            anyhow::bail!("the line isn't an action");
        };
        let id = format!("{}:{EVENT}", *FILE);
        flows::set(params, field::MESSAGE_ID, Value::String(vec![id]))?;
        let head = flow.copy(start, Some(line));
        flow.add_entry(EVENT, head)
    })
}

/// The text file the guards' line is in.
static FILE: LazyLock<String> =
    LazyLock::new(|| format!("EventFlowMsg/{}", actor::NPC_HYLIA_SOLDIER_010_CHILD.get()));

pub fn captions(new_game: &NewGame) -> Option<Copies<'static>> {
    (!muted(new_game).is_empty()).then(|| Copies {
        file: &FILE,
        new: vec![CopyLine {
            label: EVENT.into(),
            sources: vec![SOURCE.into()],
            says: Says::Text("...\nTheir soul is missing.".into()),
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;

    #[test]
    fn a_quests_schedule_is_theirs_whatever_follows_the_name() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let pack = romfs.read(QUESTS).unwrap();
        let pack = Sarc::new(&pack[..]).unwrap();
        let found = |actor| quests(&romfs, &pack, actor).len();
        // Two of the rescue's steps, and the second again once it's done.
        assert_eq!(found(actor::NPC_GERUDO_001), 3);
        // Her adult self is someone else.
        assert_eq!(found(actor::NPC_GERUDO_002), 0);
    }

    #[test]
    fn a_silent_person_does_as_they_did_and_says_one_line() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let pack = romfs.read(QUESTS).unwrap();
        let pack = Sarc::new(&pack[..]).unwrap();
        for (actor, soul) in people::muted() {
            let mut all = quests(&romfs, &pack, actor);
            let own = schedule(actor.get());
            all.push((own.clone(), romfs.read(&own).unwrap()));
            for (file, data) in all {
                let before = BymlDoc::parse(&data).unwrap();
                let (new, had, has) = quieted(&data, soul).unwrap();
                let after = BymlDoc::parse(&new).unwrap();
                let (was, now) = (rows(&before), rows(&after));
                assert_eq!((had, has), (was.len() + 1, now.len() + 1), "{file}");
                assert_eq!(now[..was.len()], was, "{file}: with the soul");
                let twins = &now[was.len()..];
                let usual = before.root.look(field::DEFAULT_SCHEDULE).unwrap();
                assert_eq!(twins.len(), was.len() + 1);
                for (row, twin) in [usual].into_iter().chain(&was).zip(twins) {
                    let does = |r: &Byml| r.look(field::ACTION_SCHEDULE).cloned();
                    assert_eq!(does(row), does(twin), "{file}");
                    let said = twin.look(field::EVENT_ENTRY).unwrap();
                    for entry in said.as_array().unwrap() {
                        let event = entry.look(field::EVENT_NAME).unwrap();
                        let kept = entry.look("$type").unwrap().as_string().unwrap();
                        let ours = event.as_string().unwrap().contains(EVENT);
                        assert!(ours || kept.contains(field::EACH_FRAME.get()), "{file}");
                    }
                }
            }
        }
    }
}
