//! The editor's writes to a hand-owned place (hand-owned places spec,
//! C1): links, zones, checks, switches and exits, and marking them
//! reviewed, each writing the checkout's drawn files all or nothing;
//! and the rule box's words and check (C2).

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr_logic::rules::rooms::draw::{self, Entry, LinkChange, NewLink, Rule};
use zootr_logic::rules::rooms::edit::LinkAt;
use zootr_logic::rules::rooms::{Key, Point};
use zootr_logic::rules::rule_box;

use super::{DevLogics, checkout};
use crate::{Res, blocking};

/// A link as the front end names it: the room at `leaf`, the part it
/// leaves from, the room and part it goes to, and its way.
#[derive(Deserialize, Type)]
pub(crate) struct DevLinkAt {
    pub(super) leaf: String,
    pub(super) from: String,
    pub(super) to: u32,
    pub(super) to_part: String,
    pub(super) via: String,
}

impl DevLinkAt {
    /// The link, its way and parts read as a room file writes them.
    pub(super) fn at(&self) -> anyhow::Result<LinkAt<'_>> {
        let via = self.via.parse()?;
        Ok(LinkAt {
            leaf: &self.leaf,
            from: self.from.parse()?,
            to: self.to,
            to_part: self.to_part.parse()?,
            via,
        })
    }
}

/// An entry to mark reviewed.
#[derive(Deserialize, Type)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub(crate) enum DevEntry {
    Link {
        at: DevLinkAt,
    },
    Check {
        leaf: String,
        hash: String,
        part: String,
    },
    Switch {
        leaf: String,
        hash: u32,
    },
    /// Every entry of the room at `leaf`.
    Room {
        leaf: String,
    },
}

/// `s` trimmed, or nothing when that leaves nothing.
pub(super) fn given(s: Option<String>) -> Option<String> {
    s.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

/// Adds the link `at` with its rule and note, and the link back when
/// `both`.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_add_link(at: DevLinkAt, needs: String, why: String, both: bool) -> Res<()> {
    blocking(move || {
        let new = NewLink {
            at: at.at()?,
            needs: needs.trim(),
            why: why.trim(),
            both,
        };
        draw::add_link(&checkout()?, &new).map(drop)
    })
    .await
}

/// Changes link `at`: each of its rule, note, way and switch given is
/// set, the link back with it while the two are a pair.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_change_link(
    at: DevLinkAt,
    needs: Option<String>,
    why: Option<String>,
    via: Option<String>,
    off: Option<bool>,
) -> Res<()> {
    blocking(move || {
        let via = given(via).map(|v| v.parse()).transpose()?;
        let change = LinkChange {
            needs: given(needs),
            why: given(why),
            via,
            off,
        };
        draw::change_link(&checkout()?, &at.at()?, &change).map(drop)
    })
    .await
}

/// Makes link `at` go both ways, or one way.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_set_both(at: DevLinkAt, both: bool) -> Res<()> {
    blocking(move || draw::set_both(&checkout()?, &at.at()?, both).map(drop)).await
}

/// Deletes link `at`, and the link back while the two are a pair.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_delete_link(at: DevLinkAt) -> Res<()> {
    blocking(move || draw::delete_link(&checkout()?, &at.at()?).map(drop)).await
}

/// Adds a zone named `name` to the room at `leaf`, its spot `at`.
/// Returns its key.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_add_zone(leaf: String, name: String, at: [f32; 3]) -> Res<String> {
    blocking(move || {
        let key = draw::add_zone(&checkout()?, &leaf, &name, Point(at))?;
        Ok(key.to_string())
    })
    .await
}

/// Deletes zone `zone` of the room at `leaf`, refused while a link names
/// it.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_delete_zone(leaf: String, zone: String) -> Res<()> {
    blocking(move || draw::delete_zone(&checkout()?, &leaf, zone.parse()?).map(drop)).await
}

/// Sets check `hash`, standing in part `part` of the room at `leaf`: a
/// rule of its own with its note, or its kind's with none, and its zone.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_set_check(
    leaf: String,
    hash: String,
    part: String,
    needs: Option<String>,
    why: Option<String>,
    zone: String,
) -> Res<()> {
    blocking(move || {
        let to = match given(needs) {
            Some(needs) => Rule::Own {
                needs,
                why: given(why).unwrap_or_default(),
            },
            None => Rule::Kind,
        };
        let (part, zone): (Key, Key) = (part.parse()?, zone.parse()?);
        draw::set_check(
            &checkout()?,
            &leaf,
            crate::check_hash(&hash)?,
            part,
            &to,
            zone,
        )
        .map(drop)
    })
    .await
}

/// Sets switch `hash` of the room at `leaf`: its rule and its zone.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_set_switch(
    leaf: String,
    hash: u32,
    needs: String,
    zone: String,
) -> Res<()> {
    blocking(move || {
        draw::set_switch(&checkout()?, &leaf, hash, needs.trim(), zone.parse()?).map(drop)
    })
    .await
}

/// Puts exit `hash` of the room at `leaf` in zone `zone`.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_set_exit_zone(leaf: String, hash: u32, zone: String) -> Res<()> {
    blocking(move || draw::set_exit_zone(&checkout()?, &leaf, hash, zone.parse()?).map(drop)).await
}

/// Marks `entry` reviewed.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_review(entry: DevEntry) -> Res<()> {
    blocking(move || {
        let entry = match &entry {
            DevEntry::Link { at } => Entry::Link(at.at()?),
            DevEntry::Check { leaf, hash, part } => Entry::Check {
                leaf,
                hash: crate::check_hash(hash)?,
                part: part.parse()?,
            },
            DevEntry::Switch { leaf, hash } => Entry::Switch { leaf, hash: *hash },
            DevEntry::Room { leaf } => Entry::Room(leaf),
        };
        draw::review(&checkout()?, &entry).map(drop)
    })
    .await
}

/// A word a rule may say, with what it means.
#[derive(Serialize, Type)]
pub(crate) struct RuleWord {
    word: String,
    doc: String,
}

/// What a rule in place `place` may say: the needs words, each ability
/// with what it stands for, the place's switches by name and its key
/// doors.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_rule_words(app: AppHandle, place: String) -> Res<Vec<RuleWord>> {
    blocking(move || {
        let (logic, _) = app.state::<DevLogics>().logic()?;
        let words = rule_box::words(&logic.book, &place)?;
        Ok((words.into_iter())
            .map(|w| RuleWord {
                word: w.word,
                doc: w.doc,
            })
            .collect())
    })
    .await
}

/// The first thing rule `text` says in place `place` that doesn't read,
/// or nothing when it reads.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_rule_check(
    app: AppHandle,
    place: String,
    text: String,
) -> Res<Option<String>> {
    blocking(move || {
        let (logic, _) = app.state::<DevLogics>().logic()?;
        let refused = rule_box::check(&logic.book, &place, &text).err();
        Ok(refused.map(|e| format!("{e:#}")))
    })
    .await
}
