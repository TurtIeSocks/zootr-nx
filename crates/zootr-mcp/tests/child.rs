//! The built server as a child, spoken to in raw JSON-RPC over pipes.
#![cfg(unix)]

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::thread::sleep;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// Well inside the SDK's 5 s drain, so the stop didn't wait for it.
const SOON: Duration = Duration::from_secs(2);
const PATIENCE: Duration = Duration::from_secs(10);

/// The server as a child, killed if a test ends before it does.
struct Served {
    child: std::process::Child,
    input: Option<ChildStdin>,
    out: Receiver<String>,
}

impl Served {
    fn start() -> Self {
        // No tool that reaches the queue is called, so neither is read.
        Self::run(&[
            "serve",
            "--starts",
            "fake-starts",
            "--session",
            "fake-session",
        ])
    }

    /// The server run with `args`.
    fn run(args: &[&str]) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_zootr-mcp"))
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let input = child.stdin.take();
        let lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let (send, out) = channel();
        std::thread::spawn(move || {
            for line in lines.map_while(Result::ok) {
                let _ = send.send(line);
            }
        });
        Self { child, input, out }
    }

    /// The server with its standard error broken: a pipe nobody reads,
    /// as when the connection it was served over is gone.
    fn deaf() -> Self {
        let mut served = Self::start();
        served.child.stderr = None;
        served
    }

    fn send(&mut self, message: Value) {
        let input = self.input.as_mut().unwrap();
        writeln!(input, "{message}").unwrap();
        input.flush().unwrap();
    }

    /// The next line on the protocol stream.
    fn line(&self) -> String {
        self.out.recv_timeout(PATIENCE).unwrap()
    }

    /// Initialize the session, as a client does first.
    fn begin(&mut self) {
        self.send(json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "test", "version": "0" },
            },
        }));
        protocol(&self.line());
        self.send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
    }

    fn signal(&self, signal: i32) {
        let pid = self.child.id() as i32;
        // SAFETY: a signal to our own child, which isn't reaped until `ended`.
        assert_eq!(unsafe { libc::kill(pid, signal) }, 0);
    }

    /// How it exited, the rest of its protocol stream, and its standard
    /// error.
    fn ended(&mut self, within: Duration) -> (ExitStatus, Vec<String>, String) {
        let start = Instant::now();
        let status = loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                break status;
            }
            assert!(start.elapsed() < within, "still running after {within:?}");
            sleep(Duration::from_millis(10));
        };
        let mut err = String::new();
        if let Some(stderr) = self.child.stderr.as_mut() {
            stderr.read_to_string(&mut err).unwrap();
        }
        let rest = self.out.iter().collect();
        (status, rest, err)
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// `line`, read as a JSON-RPC message.
fn protocol(line: &str) -> Value {
    let message: Value = serde_json::from_str(line).unwrap_or_else(|_| {
        panic!("not JSON-RPC on the protocol stream: {line}");
    });
    assert_eq!(message["jsonrpc"], "2.0", "{line}");
    message
}

/// A lead that sends a signal keeps its end of the input open.
#[test]
fn a_signal_stops_the_relay_while_its_input_is_open() {
    let mut relay = Served::run(&[
        "relay",
        "--starts",
        "fake-starts",
        "--wrapper",
        "fake-wrapper",
    ]);
    relay.begin();
    relay.signal(libc::SIGTERM);
    let (status, _, _) = relay.ended(PATIENCE);
    assert!(status.success(), "{status}");
}

#[test]
fn a_closed_input_stops_the_server_once_and_its_print_stays_off_the_stream() {
    let mut served = Served::start();
    served.begin();
    served.send(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }));
    let listed = protocol(&served.line());
    let tools = listed["result"]["tools"].as_array().unwrap();
    let names: Vec<_> = tools.iter().map(|tool| tool["name"].clone()).collect();
    let kept: Value = serde_json::from_str(include_str!("../tools.json")).unwrap();
    let all: Vec<_> = kept
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].clone())
        .collect();
    assert_eq!(names, all, "the release tool list");
    served.input = None;
    let (status, rest, err) = served.ended(PATIENCE);
    assert!(status.success(), "{status}\n{err}");
    rest.iter().for_each(|line| drop(protocol(line)));
    let stopped = "zootr-mcp stopped: the client closed the connection";
    assert_eq!(err.matches(stopped).count(), 1, "{err}");
}

#[test]
fn sigterm_stops_the_server_at_once_and_once_and_its_print_stays_off_the_stream() {
    let mut served = Served::start();
    served.begin();
    served.signal(libc::SIGTERM);
    let start = Instant::now();
    sleep(Duration::from_millis(100));
    served.signal(libc::SIGINT);
    let (status, rest, err) = served.ended(PATIENCE);
    assert!(start.elapsed() < SOON, "{:?}", start.elapsed());
    assert!(status.success(), "{status}\n{err}");
    rest.iter().for_each(|line| drop(protocol(line)));
    // On a starved machine both signals may be waiting by the time the
    // server looks, and either may be the one it names.
    let stops = err.matches("zootr-mcp stopped: SIG").count();
    assert_eq!(err.matches("zootr-mcp stopped:").count(), 1, "{err}");
    assert_eq!(stops, 1, "{err}");
}

#[test]
fn with_standard_error_broken_a_closed_input_still_stops_the_server_cleanly() {
    let mut served = Served::deaf();
    served.begin();
    served.input = None;
    let (status, ..) = served.ended(PATIENCE);
    assert!(status.success(), "{status}");
}

#[test]
fn with_standard_error_broken_sigterm_still_stops_the_server_cleanly_at_once() {
    let mut served = Served::deaf();
    served.begin();
    served.signal(libc::SIGTERM);
    let (status, ..) = served.ended(SOON);
    assert!(status.success(), "{status}");
}

#[test]
fn sighup_with_the_input_open_stops_the_server_once() {
    let mut served = Served::start();
    served.begin();
    served.signal(libc::SIGHUP);
    let (status, rest, err) = served.ended(SOON);
    assert!(status.success(), "{status}\n{err}");
    rest.iter().for_each(|line| drop(protocol(line)));
    assert_eq!(err.matches("zootr-mcp stopped:").count(), 1, "{err}");
    assert_eq!(err.matches("zootr-mcp stopped: SIGHUP").count(), 1, "{err}");
}

#[test]
fn a_closed_input_then_sigterm_and_sighup_at_once_stop_the_server_once() {
    let mut served = Served::start();
    served.begin();
    served.input = None;
    served.signal(libc::SIGTERM);
    served.signal(libc::SIGHUP);
    let (status, rest, err) = served.ended(SOON);
    assert!(status.success(), "{status}\n{err}");
    rest.iter().for_each(|line| drop(protocol(line)));
    // Whichever is seen first names the stop; the others change nothing.
    assert_eq!(err.matches("zootr-mcp stopped:").count(), 1, "{err}");
}

#[test]
fn sigint_stops_the_server_once_and_names_itself() {
    let mut served = Served::start();
    served.begin();
    served.signal(libc::SIGINT);
    let (status, _, err) = served.ended(SOON);
    assert!(status.success(), "{status}\n{err}");
    assert_eq!(err.matches("zootr-mcp stopped: SIGINT").count(), 1, "{err}");
}
