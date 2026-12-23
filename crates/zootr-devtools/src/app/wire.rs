//! What `zootr app` asks a running app, one line of JSON each way.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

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

/// What an input is aimed at.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Target {
    At(At),
    /// One thing on the page, by its mark (`@12`) or the name it shows.
    Named(String),
}

impl From<At> for Target {
    fn from(at: At) -> Self {
        Self::At(at)
    }
}

/// One thing on the page, as [`What::See`] lists it.
#[derive(Debug, Serialize, Deserialize)]
pub struct Mark {
    /// `@12`: it, until the page is seen again.
    pub at: String,
    pub role: String,
    pub name: String,
    pub state: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum What {
    /// Its [`State`].
    State,
    /// The value of a JavaScript expression, awaited.
    Eval(String),
    /// A [`Mark`] for each thing on the page.
    See,
    /// The page as a PNG, or only what's `of`, written to a path.
    Shot {
        to: PathBuf,
        of: Option<Target>,
    },
    Hover(Target),
    Click(Target),
    Drag {
        from: Target,
        to: Target,
    },
    /// Down by this many pixels, up when negative.
    Scroll {
        at: Target,
        by: i32,
    },
    /// Text, to whatever has focus on the page.
    Type(String),
    /// One key with others held: `cmd+k`.
    Key(String),
    /// Sets a dropdown or a color.
    Pick {
        target: String,
        value: String,
    },
    /// Once this text is on the page.
    Wait(String),
    /// What the page said to its console since it loaded.
    Console,
    /// Sizes the window's page, in CSS pixels.
    Size {
        width: f64,
        height: f64,
    },
    /// What the next open or save dialog gives back. Without one it's
    /// cancelled.
    Answer(PathBuf),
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
