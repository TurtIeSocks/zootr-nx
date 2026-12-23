//! What `zootr app` asks a running app, one line of JSON each way.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Names the instance's folder, and turns the hands on in a debug build.
pub const HANDS: &str = "ZOOTR_HANDS";

/// The page's dev server, for Vite and the app both.
pub const PORT: &str = "ZOOTR_DEV_PORT";

/// The socket's name in the instance's folder.
pub const SOCKET: &str = "socket";

#[derive(Debug, Serialize, Deserialize)]
pub struct Ask {
    /// The label of the window it's for.
    pub window: String,
    pub what: What,
}

/// A place on the page, in CSS pixels from its top left.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct At {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum What {
    /// Its [`State`].
    State,
    /// The value of a JavaScript expression, awaited.
    Eval(String),
    /// The page as a PNG, written to this path.
    Shot(PathBuf),
    Hover(At),
    Click(At),
    Drag {
        from: At,
        to: At,
    },
    /// Down by this many pixels, up when negative.
    Scroll {
        at: At,
        by: i32,
    },
    /// Text, to whatever has focus on the page.
    Type(String),
    Quit,
}

pub type Answer = Result<serde_json::Value, String>;

/// Whether the app stayed out of the way, since it started.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct State {
    /// It's the active app now.
    pub active: bool,
    /// One of its windows has the keyboard now.
    pub has_key: bool,
    /// Times a window was made key.
    pub took_key: usize,
    /// Keys, clicks and scrolls the system sent it. Dropped, and only
    /// counted: they were meant for another app.
    pub strays: usize,
    pub windows: Vec<Window>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Window {
    pub label: String,
    /// The page wants it shown.
    pub shown: bool,
    /// Someone at the Mac could see it.
    pub in_sight: bool,
}
