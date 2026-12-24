//! The goal builder's commands: a goal setting's text as cards and back,
//! and a card on the starting inventory's grid.

use serde::Serialize;
use specta::Type;
use tauri::AppHandle;
use zootr_edits::inventory::Intent;
use zootr_edits::start_edits::seeded;
use zootr_ids::settings::Settings;
use zootr_logic::goals::{self, GoalCard, Opened};
use zootr_services::save_editor::ItemsView;
use zootr_services::save_editor::goals::{self as goal_grid, GoalCards, GoalStep, ShownCard};

use crate::Res;
use crate::save_editor::with_layout;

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
        let cards = match goals::cards(&text) {
            Opened::Cards(cards) => cards,
            Opened::ReadOnly { reads, why } => return Ok(GoalCards::ReadOnly { reads, why }),
        };
        let pouch = seeded(grid.pouch.clone(), &goal_grid::dealing(&settings))?;
        let barred = zootr_ids::settings::barred(&settings);
        let shown = cards.into_iter().map(|card| {
            let view = goal_grid::view(gd, &grid.inv, &pouch, &card, &barred)?;
            Ok(ShownCard::new(card, &view))
        });
        Ok(GoalCards::Cards {
            cards: shown.collect::<anyhow::Result<_>>()?,
        })
    })
    .await
}

/// `cards` as a goal setting's text.
#[tauri::command]
#[specta::specta]
pub(crate) fn goal_text(cards: Vec<GoalCard>) -> Res<String> {
    goals::cards_text(&cards).map_err(|e| format!("{e:#}"))
}

/// `card` on the grid, as a seed with `settings` deals it.
#[tauri::command]
#[specta::specta]
pub(crate) async fn goal_view(app: AppHandle, card: GoalCard, settings: Settings) -> Res<GoalView> {
    with_layout(app, move |_, gd, grid| {
        let pouch = seeded(grid.pouch.clone(), &goal_grid::dealing(&settings))?;
        let barred = zootr_ids::settings::barred(&settings);
        Ok(GoalView {
            items: goal_grid::view(gd, &grid.inv, &pouch, &card, &barred)?,
            steps: goal_grid::steps(),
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
        let pouch = seeded(grid.pouch.clone(), &goal_grid::dealing(&settings))?;
        goal_grid::click(gd, &grid.inv, &pouch, &card, at as usize, intent)
    })
    .await
}
