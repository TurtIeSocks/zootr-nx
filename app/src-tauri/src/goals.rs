//! The settings page's check on a goal as it's typed.

use serde::Serialize;
use specta::Type;
use zootr::goals::{Goal, MOST_WORDS};

/// What a goal's text makes: how it reads, or why it can't be one.
#[derive(Serialize, Type)]
#[serde(tag = "kind")]
pub(crate) enum GoalCheck {
    Reads {
        reads: String,
        /// The words it makes with each `N of` made into its ways.
        size: u32,
        /// The most it may make.
        most: u32,
    },
    Refused {
        error: String,
    },
}

/// Checks `text` as a goal.
#[tauri::command]
#[specta::specta]
pub(crate) fn goal_check(text: String) -> GoalCheck {
    match Goal::parse(&text) {
        Ok(goal) => GoalCheck::Reads {
            reads: goal.reads(),
            size: goal.size() as u32,
            most: MOST_WORDS as u32,
        },
        Err(e) => GoalCheck::Refused {
            error: format!("{e:#}"),
        },
    }
}
