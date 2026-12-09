//! A run's Logs page: the lines its `app.log` kept, which the page follows
//! with the run's live lines.

use std::path::{Path, PathBuf};

use serde::Serialize;
use specta::Type;

use crate::app_log::{self, Level, Line};
use crate::{Res, blocking};

/// What the run's Logs page opens on.
#[derive(Serialize, Type)]
pub(crate) struct RunLog {
    /// The lines its file holds, oldest first, numbered from 0.
    lines: Vec<Line>,
    /// Its file.
    file: PathBuf,
    /// The app's number for the next line: its live lines from this one
    /// on are newer than the file.
    after: u32,
}

/// Run `run`'s log so far, for its Logs page.
#[tauri::command]
#[specta::specta]
pub(crate) async fn run_log(run: String) -> Res<RunLog> {
    blocking(move || {
        let (file, text, after) = app_log::with_run_file(&run, read)?;
        Ok(RunLog {
            lines: parse(&text?, &run),
            file,
            after,
        })
    })
    .await
}

/// The file's text, empty while the run has logged nothing.
fn read(path: &Path) -> anyhow::Result<String> {
    match std::fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        got => Ok(got?),
    }
}

/// The lines of `text`, as the app log writes them. A line that isn't
/// one, like a panic's backtrace, belongs to the line before.
fn parse(text: &str, run: &str) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    for raw in text.lines() {
        match one(raw) {
            Some((time, level, said)) => lines.push(Line {
                seq: lines.len() as u32,
                time: time.into(),
                level,
                text: said.into(),
                run: Some(run.into()),
            }),
            None => match lines.last_mut() {
                Some(last) => {
                    last.text.push('\n');
                    last.text.push_str(raw);
                }
                None => continue,
            },
        }
    }
    lines
}

/// `HH:MM:SS  level  text`.
fn one(raw: &str) -> Option<(&str, Level, &str)> {
    let (time, rest) = raw.split_once("  ")?;
    let timed = time.len() == 8 && time.bytes().all(|b| b.is_ascii_digit() || b == b':');
    let (level, said) = rest.split_once(' ')?;
    let level = match level {
        "error" => Level::Error,
        "warn" => Level::Warn,
        "info" => Level::Info,
        "debug" => Level::Debug,
        _ => return None,
    };
    timed.then_some((time, level, said.trim_start()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_written_line_reads_back_and_a_backtrace_joins_its_line() {
        let text = "12:00:00  info   built at ~/x\n\
                    12:00:01  error  panicked at a.rs\n\
                    \x20 0: frame\n\
                    12:00:02  warn   slow  read\n";
        let lines = parse(text, "abcd1234");
        let got: Vec<_> = (lines.iter())
            .map(|l| (l.seq, l.time.as_str(), l.level, l.text.as_str()))
            .collect();
        assert_eq!(
            got,
            [
                (0, "12:00:00", Level::Info, "built at ~/x"),
                (1, "12:00:01", Level::Error, "panicked at a.rs\n  0: frame"),
                (2, "12:00:02", Level::Warn, "slow  read"),
            ]
        );
        assert!(lines.iter().all(|l| l.run.as_deref() == Some("abcd1234")));
    }

    #[test]
    fn a_run_that_logged_nothing_reads_empty() {
        let dir = scratch::dir("zootr-run-log");
        assert_eq!(read(&dir.join("app.log")).unwrap(), "");
        assert!(parse("", "abcd1234").is_empty());
    }
}
