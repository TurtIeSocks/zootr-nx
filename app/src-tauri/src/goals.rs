//! The goal builder's commands: a goal setting's text as cards and back,
//! and a card on the starting inventory's grid.

use serde::Serialize;
use specta::Type;
use tauri::AppHandle;
use zootr::goals::{self, GoalCard, GoalCards, GoalStep};
use zootr::inventory::Intent;
use zootr::save_editor::ItemsView;
use zootr::settings::Settings;

use crate::Res;
use crate::save_editor::{seeded, with_layout};

/// A card on the grid, and the steppers over its sections.
#[derive(Serialize, Type)]
pub(crate) struct GoalView {
    items: ItemsView,
    steps: Vec<GoalStep>,
}

/// A goal setting's `text` as cards, each saying what `settings` leave
/// out of it.
#[tauri::command]
#[specta::specta]
pub(crate) async fn goal_cards(app: AppHandle, text: String, settings: Settings) -> Res<GoalCards> {
    with_layout(app, move |_, gd, grid| {
        let mut out = goals::cards(&text);
        let GoalCards::Cards { cards } = &mut out else {
            return Ok(out);
        };
        let pouch = seeded(&grid.pouch, &goals::dealing(&settings))?;
        let barred = zootr::settings::barred(&settings);
        for shown in cards {
            let view = goals::card_view(gd, &grid.inv, &pouch, &shown.card, &barred)?;
            shown.left_out = goals::left_out(&view);
            shown.held = goals::card_held(&view);
        }
        Ok(out)
    })
    .await
}

/// `cards` as a goal setting's text.
#[tauri::command]
#[specta::specta]
pub(crate) fn goal_text(cards: Vec<GoalCard>) -> Res<String> {
    goals::card_text(&cards).map_err(|e| format!("{e:#}"))
}

/// `card` on the grid, as a seed with `settings` deals it.
#[tauri::command]
#[specta::specta]
pub(crate) async fn goal_view(app: AppHandle, card: GoalCard, settings: Settings) -> Res<GoalView> {
    with_layout(app, move |_, gd, grid| {
        let pouch = seeded(&grid.pouch, &goals::dealing(&settings))?;
        let barred = zootr::settings::barred(&settings);
        Ok(GoalView {
            items: goals::card_view(gd, &grid.inv, &pouch, &card, &barred)?,
            steps: goals::steps(),
        })
    })
    .await
}

/// `card` after a click on cell `at`, as a seed with `settings` deals it.
#[tauri::command]
#[specta::specta]
pub(crate) async fn goal_click(
    app: AppHandle,
    card: GoalCard,
    at: u32,
    intent: Intent,
    settings: Settings,
) -> Res<GoalCard> {
    with_layout(app, move |_, gd, grid| {
        let pouch = seeded(&grid.pouch, &goals::dealing(&settings))?;
        goals::card_click(gd, &grid.inv, &pouch, &card, at as usize, intent)
    })
    .await
}
