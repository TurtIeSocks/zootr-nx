//! What outlives one seed: the config and its targets, the history, the runs
//! and the saves they keep, installs, builds, and the turn on a game. It
//! names no window and no command line: the front ends call it.

pub mod asked;
pub mod boots;
pub mod build;
pub mod config;
pub mod copied;
pub mod history;
pub mod install;
pub mod kept;
pub mod playthroughs;
pub mod report_bundle;
pub mod save_editor;
pub mod tracking;
pub mod turn;
