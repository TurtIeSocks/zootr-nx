//! The editor's writes to a hand-owned place (hand-owned places spec,
//! C1): links, zones, checks, switches and exits, and marking them
//! reviewed, each writing the checkout's drawn files all or nothing;
//! and the rule box's words and check (C2).

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr_logic::rules::chips::Needs;
use zootr_logic::rules::rooms::draw::{self, Back, Entry, LinkChange, LinkEdit, NewLink, Rule};
use zootr_logic::rules::rooms::edit::LinkAt;
use zootr_logic::rules::rooms::{Ends, Key};
use zootr_logic::rules::rule_box;
use zootr_seed::links;
use zootr_services::config::Config;

use super::DevLogics;
use super::undo::{DevTurn, saved};
use crate::{Res, blocking};

/// A link as the front end names it: the room at `leaf`, the part it
/// leaves from, the room and part it goes to, and its way.
#[derive(Clone, Deserialize, Serialize, Type)]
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

/// Which links a change to one reaches.
#[derive(Deserialize, Type)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum DevBack {
    /// The link back too, while the two are a pair.
    Paired,
    /// The link back too, whatever it says now.
    Too,
    Alone,
}

impl From<DevBack> for Back {
    fn from(back: DevBack) -> Self {
        match back {
            DevBack::Paired => Back::Paired,
            DevBack::Too => Back::Too,
            DevBack::Alone => Back::Alone,
        }
    }
}

/// A change to a link: each field given is set, the rest kept.
#[derive(Deserialize, Type)]
pub(crate) struct DevLinkChange {
    #[specta(optional)]
    needs: Option<Needs>,
    #[specta(optional)]
    why: Option<String>,
    /// The way to keep or take. None: the one its rule says, once that
    /// changes.
    #[specta(optional)]
    via: Option<String>,
    #[specta(optional)]
    off: Option<bool>,
}

/// Saves `edit` in the checkout, kept to undo.
pub(super) fn relink(app: &AppHandle, edit: &LinkEdit) -> anyhow::Result<DevTurn> {
    let what = match edit {
        LinkEdit::Draft(..) => "new links",
        _ => "link change",
    };
    let (_, id) = saved(app, what, |dir| {
        links::save(dir, edit, || Config::load()?.romfs())
    })?;
    DevTurn::of(app, id, what)
}

/// Adds the link `at` with its rule and note, and the link back when
/// `both`. A walk goes the way its rule says.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_add_link(
    app: AppHandle,
    at: DevLinkAt,
    needs: Needs,
    why: String,
    both: bool,
) -> Res<DevTurn> {
    blocking(move || {
        relink(
            &app,
            &LinkEdit::Add(NewLink {
                at: at.at()?,
                needs: &needs.text(),
                why: why.trim(),
                both,
            }),
        )
    })
    .await
}

/// Changes link `at`, and the link back as `back` says.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_change_link(
    app: AppHandle,
    at: DevLinkAt,
    change: DevLinkChange,
    back: DevBack,
) -> Res<()> {
    blocking(move || {
        let change = LinkChange {
            needs: given(change.needs.map(|n| n.text())),
            why: given(change.why),
            via: given(change.via).map(|v| v.parse()).transpose()?,
            off: change.off,
            back: back.into(),
        };
        relink(&app, &LinkEdit::Change(at.at()?, change)).map(drop)
    })
    .await
}

/// Makes link `at` go both ways, or one way.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_set_both(app: AppHandle, at: DevLinkAt, both: bool) -> Res<()> {
    blocking(move || relink(&app, &LinkEdit::Both(at.at()?, both)).map(drop)).await
}

/// Makes link `at` one of both ages, or each age's its own.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_set_ages(app: AppHandle, at: DevLinkAt, both: bool) -> Res<()> {
    blocking(move || relink(&app, &LinkEdit::Ages(at.at()?, both)).map(drop)).await
}

/// Puts link `at`'s arrow on the map at `ends`, x and z, or with none where
/// the map picks.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_place_link(
    app: AppHandle,
    at: DevLinkAt,
    ends: Option<Ends>,
) -> Res<DevTurn> {
    blocking(move || relink(&app, &LinkEdit::Place(at.at()?, ends))).await
}

/// Deletes link `at`, and the link back while the two are a pair.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_delete_link(app: AppHandle, at: DevLinkAt) -> Res<()> {
    blocking(move || relink(&app, &LinkEdit::Delete(at.at()?)).map(drop)).await
}

/// Deletes zone `zone` of the room at `leaf`, on both maps when it's of
/// both ages, refused while a link names it.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_delete_zone(app: AppHandle, leaf: String, zone: String) -> Res<DevTurn> {
    blocking(move || {
        let zone = zone.parse()?;
        let what = "zone's deletion";
        let (_, edit) = saved(&app, what, |dir| {
            for z in draw::zones_of(dir, &leaf, zone)? {
                draw::delete_zone(dir, &z.leaf, z.key)?;
            }
            Ok(())
        })?;
        DevTurn::of(&app, edit, what)
    })
    .await
}

/// Sets check `hash`, standing in part `part` of the room at `leaf`: a
/// rule of its own with its note, or its kind's with none, and its zone.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_set_check(
    app: AppHandle,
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
        let hash = crate::check_hash(&hash)?;
        saved(&app, "check change", |dir| {
            draw::set_check(dir, &leaf, hash, part, &to, zone)
        })
        .map(drop)
    })
    .await
}

/// Sets switch `hash` of the room at `leaf`: its rule and its zone.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_set_switch(
    app: AppHandle,
    leaf: String,
    hash: u32,
    needs: String,
    zone: String,
) -> Res<()> {
    blocking(move || {
        let zone = zone.parse()?;
        saved(&app, "switch change", |dir| {
            draw::set_switch(dir, &leaf, hash, needs.trim(), zone)
        })
        .map(drop)
    })
    .await
}

/// Names switch `hash` of the room at `leaf` in words.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_name_switch(
    app: AppHandle,
    leaf: String,
    hash: u32,
    name: String,
) -> Res<()> {
    blocking(move || {
        saved(&app, "name", |dir| {
            draw::name_switch(dir, &leaf, hash, &name)
        })
        .map(drop)
    })
    .await
}

/// Puts exit `hash` of the room at `leaf` in zone `zone`.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_set_exit_zone(
    app: AppHandle,
    leaf: String,
    hash: u32,
    zone: String,
) -> Res<()> {
    blocking(move || {
        let zone = zone.parse()?;
        saved(&app, "exit's zone", |dir| {
            draw::set_exit_zone(dir, &leaf, hash, zone)
        })
        .map(drop)
    })
    .await
}

/// Marks `entry` reviewed.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_review(app: AppHandle, entry: DevEntry) -> Res<()> {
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
        saved(&app, "review", |dir| draw::review(dir, &entry)).map(drop)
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
