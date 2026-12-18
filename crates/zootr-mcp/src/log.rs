//! The run's log: one line a call, written to `log.txt` in the evidence
//! folder as the call ends, so a `tail -f` follows the run, and kept for
//! the report.

use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;
use serde_json::Value;

use crate::said::{Kind, Said};

/// One call, as it ended.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Called {
    /// The time of day it ended.
    pub time: String,
    pub tool: String,
    pub args: Value,
    pub kind: Kind,
    pub outcome: String,
    pub why: String,
    pub frame: Option<String>,
    /// What a vision model answered of the frame: `look`'s answers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answers: Option<Value>,
}

impl Called {
    /// Its line in `log.txt`: time, tool, arguments, kind and outcome,
    /// frame, then the answers when a vision model gave any.
    fn line(&self) -> String {
        let frame = self.frame.as_deref().unwrap_or("-");
        let (time, tool, args) = (&self.time, &self.tool, &self.args);
        let answers = (self.answers.as_ref()).map_or(String::new(), |a| format!("\t{a}"));
        format!(
            "{time}\t{tool}\t{args}\t{}: {}\t{frame}{answers}\n",
            self.kind, self.outcome
        )
    }
}

/// The calls so far, and what surprised the player.
pub(crate) struct Log {
    called: Mutex<Vec<Called>>,
    surprises: Mutex<Vec<String>>,
}

impl Log {
    pub fn new() -> Self {
        Self {
            called: Mutex::default(),
            surprises: Mutex::default(),
        }
    }

    /// The player's surprises, as `finish` lists them.
    pub fn surprised(&self, surprises: Vec<String>) {
        *self.surprises.lock().unwrap_or_else(|e| e.into_inner()) = surprises;
    }

    /// What surprised the player.
    pub fn surprises(&self) -> Vec<String> {
        self.surprises
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Keep `tool`'s call with `args`, which answered `said`, unless the
    /// run is `over`, and write its line to `to`, the calls before it too
    /// when the file is new. A line that can't be written is said on
    /// standard error: the call it logs still answers.
    pub fn write(&self, to: Option<PathBuf>, tool: &str, args: Value, said: &Said, over: bool) {
        let called = Called {
            time: jiff::Zoned::now().strftime("%T").to_string(),
            tool: tool.into(),
            args,
            kind: said.kind,
            outcome: said.outcome.clone(),
            why: said.why.clone(),
            frame: said.frame.clone(),
            answers: (said.evidence.as_ref()).and_then(|e| e.get("answers").cloned()),
        };
        let mut all = self.called.lock().unwrap_or_else(|e| e.into_inner());
        let Some(dir) = to else {
            if !over {
                all.push(called);
            }
            return;
        };
        let path = dir.join("log.txt");
        let lines: String = match path.exists() {
            true => called.line(),
            false => all.iter().chain([&called]).map(Called::line).collect(),
        };
        if !over {
            all.push(called);
        }
        drop(all);
        let written = std::fs::File::options()
            .create(true)
            .append(true)
            .open(&path)
            .and_then(|mut log| log.write_all(lines.as_bytes()));
        if let Err(e) = written {
            eprintln!("zootr-mcp: the log missed {tool}: {e:#}");
        }
    }

    /// Every call so far, in order.
    pub fn called(&self) -> Vec<Called> {
        self.called
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

#[cfg(test)]
mod tests {
    use std::future::pending;

    use serde_json::json;

    use crate::fake_world::{QUICK, call, client, served};

    #[tokio::test]
    async fn each_call_writes_its_line_as_it_ends() {
        let (server, world) = served(std::time::Duration::from_secs(10), QUICK);
        world.grant();
        let (client, ..) = client(server, pending()).await;
        let before = call(&client, "dismiss", json!({})).await;
        assert_eq!(before["outcome"], "no run", "{before}");
        assert!(
            !world.evidence().exists(),
            "a folder before the run had a slot"
        );
        call(&client, "start", json!({ "name": "fake-run" })).await;
        call(&client, "dismiss", json!({})).await;
        call(&client, "see", json!({ "frame": "f099" })).await;
        let log = std::fs::read_to_string(world.evidence().join("log.txt")).unwrap();
        let lines: Vec<Vec<&str>> = log.lines().map(|l| l.split('\t').collect()).collect();
        assert_eq!(lines.len(), 4, "{log}");
        assert_eq!(lines[0][1..4], ["dismiss", "{}", "refused: no run"]);
        let lines = &lines[1..];
        assert_eq!(
            lines[0][1..4],
            ["start", r#"{"name":"fake-run"}"#, "done: in play"]
        );
        assert_eq!(lines[1][1..], ["dismiss", "{}", "done: quiet", "f001"]);
        assert_eq!(
            lines[2][1..],
            ["see", r#"{"frame":"f099"}"#, "refused: unknown frame", "-"]
        );
        assert_eq!(lines[0][0].len(), "12:00:00".len(), "{log}");
        client.cancel().await.unwrap();
    }
}
