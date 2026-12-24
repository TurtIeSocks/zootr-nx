//! `zootr turn serve`: the queue as a keyed service. Each connection asks
//! one thing. A `wait` or a sweep's start is answered once it's granted,
//! and a ticker lapses idle holds and hands out freed games meanwhile.

use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};

use zootr_game::durable;

use crate::config::Config;

use super::baked::{self, Bake};
use super::queue::Queue;
use super::remote::{Answer, Ask, QUICK, Request, ServeConfig, TurnConfig};

/// How often the ticker looks for lapsed holds and freed games, and how
/// long a waiter sleeps between looks when nothing wakes it.
const TICK: Duration = Duration::from_secs(5);

/// How long the service rests after a connection it couldn't take.
const REST: Duration = Duration::from_millis(100);

/// The longest request read, in bytes.
const LONGEST: u64 = 64 * 1024;

struct Shared {
    queue: Mutex<Queue>,
    changed: Condvar,
    serve: ServeConfig,
    key: String,
    /// Where each game's build lists the patches it baked in.
    bakes: Vec<Bake>,
    /// The queue as last saved, so one that hasn't changed isn't written
    /// again.
    saved: Mutex<Vec<u8>>,
}

/// The memory this machine has available, in kB, read where the queue
/// runs: the machine the builds run on. `None` where `/proc/meminfo` is
/// missing, which holds no build back.
fn mem_available_kb() -> Option<u64> {
    let info = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = info.lines().find_map(|l| l.strip_prefix("MemAvailable:"))?;
    line.split_whitespace().next()?.parse().ok()
}

fn now() -> i64 {
    zootr_game::clock::now() as i64
}

impl Shared {
    /// The free memory a build waits for, unless the service is told
    /// not to look.
    fn memory(&self) -> Option<u64> {
        self.serve.check_memory.then(mem_available_kb).flatten()
    }

    /// Written whole ([`durable::replace`]), so a kill mid-write never
    /// leaves a half-written queue.
    fn save(&self, q: &Queue) {
        let json = serde_json::to_vec_pretty(q).expect("a queue serializes");
        let mut saved = self.saved.lock().expect("the saved queue's lock");
        if *saved == json {
            return;
        }
        match durable::replace(&self.serve.state, &json) {
            Ok(()) => *saved = json,
            Err(e) => eprintln!("saving the queue to {}: {e}", self.serve.state.display()),
        }
    }

    /// Lapse, grant and save, then wake every waiter to look again.
    fn tick(&self, q: &mut Queue) {
        for g in q.tick(now(), self.serve.lease, self.serve.yield_cap) {
            println!("{} gets {}", g.session, g.game);
        }
        self.save(q);
        self.changed.notify_all();
    }

    fn answer(&self, ask: Ask, gone: impl Fn() -> bool) -> Result<Answer> {
        let mut q = self.queue.lock().expect("the queue lock");
        let mut answer = Answer::default();
        match ask {
            Ask::Status => answer.queue = Some(q.clone()),
            Ask::Join {
                session,
                note,
                urgent,
                both,
                on,
                patch,
            } => {
                answer.place = Some(q.join_patch(
                    &session,
                    &note,
                    urgent,
                    both,
                    on.as_deref(),
                    patch.as_deref(),
                    now(),
                )?)
            }
            Ask::Wait { session } => loop {
                let held: Vec<_> = q.holds(&session).map(|g| g.name.as_str()).collect();
                if !held.is_empty() {
                    answer.game = Some(held.join(", "));
                    break;
                }
                if !q.waiting.iter().any(|w| w.session == session) {
                    bail!("{session} isn't in line: `zootr turn join` first");
                }
                ensure!(!gone(), "the asker hung up");
                q = self
                    .changed
                    .wait_timeout(q, TICK)
                    .expect("the queue lock")
                    .0;
            },
            Ask::Free { session } => answer.yes = Some(q.free(&session)),
            Ask::Renew {
                session,
                here,
                look,
            } => {
                answer.game = Some(match look {
                    true => q.look(&session, &here)?,
                    false => q.renew(&session, &here, now())?,
                })
            }
            Ask::Take { game } => q.take(&game, now())?,
            Ask::Leave { game } => q.leave(&game)?,
            Ask::Reserve { game, session } => q.reserve(&game, session.as_deref())?,
            Ask::SweepStart { game, name } => {
                loop {
                    // A sweep nobody waits on would hold the game for good.
                    ensure!(!gone(), "the asker hung up");
                    if q.sweep_start(&game, &name, now())? {
                        break;
                    }
                    q = self
                        .changed
                        .wait_timeout(q, TICK)
                        .expect("the queue lock")
                        .0;
                }
                answer.yes = Some(true);
            }
            Ask::SweepYields { game, name } => {
                answer.yes = Some(q.sweep_yields(&game, &name, now()))
            }
            Ask::SweepDone { game, name } => q.sweep_done(&game, &name)?,
            Ask::BuildStart {
                name,
                machine,
                note,
            } => answer.yes = Some(q.build_start(&name, &machine, &note, now(), self.memory())?),
            Ask::BuildRenew { name } => q.build_renew(&name, now())?,
            Ask::BuildDone { name } => q.build_done(&name),
        }
        self.tick(&mut q);
        Ok(answer)
    }

    fn handle(&self, stream: TcpStream) -> Result<()> {
        let line = asked(&stream, QUICK)?;
        // Nor does one that never reads its answer.
        stream.set_write_timeout(Some(QUICK))?;
        let answer = match serde_json::from_str::<Request>(&line) {
            Err(e) => Answer::refused(format!("not a request: {e}")),
            Ok(r) if r.key != self.key => Answer::refused("wrong key".into()),
            Ok(r) => self
                .answer(r.ask, || hung_up(&stream))
                .unwrap_or_else(|e| Answer::refused(format!("{e:#}"))),
        };
        let mut reply = serde_json::to_string(&answer)?;
        reply.push('\n');
        (&stream).write_all(reply.as_bytes())?;
        Ok(())
    }
}

/// The line `stream` asks, at most [`LONGEST`] bytes of it, refused when
/// it isn't all there `within` the time: a client that never asks, or
/// trickles its request, doesn't keep a thread.
fn asked(stream: &TcpStream, within: Duration) -> Result<String> {
    let until = Instant::now() + within;
    let mut reader = BufReader::new(stream.take(LONGEST));
    let mut line = Vec::new();
    while !line.ends_with(b"\n") {
        let left = until.saturating_duration_since(Instant::now());
        ensure!(!left.is_zero(), "the asker took too long");
        stream.set_read_timeout(Some(left))?;
        let more = reader.fill_buf()?;
        if more.is_empty() {
            break;
        }
        let end = more.iter().position(|&b| b == b'\n');
        let used = end.map_or(more.len(), |at| at + 1);
        line.extend_from_slice(&more[..used]);
        reader.consume(used);
    }
    Ok(String::from_utf8(line)?)
}

/// Whether the asker closed its end: it asks nothing more, so a read
/// finds the end of the stream rather than nothing yet.
fn hung_up(stream: &TcpStream) -> bool {
    let _ = stream.set_nonblocking(true);
    let read = stream.peek(&mut [0]);
    let _ = stream.set_nonblocking(false);
    match read {
        Ok(read) => read == 0,
        Err(e) => e.kind() != ErrorKind::WouldBlock,
    }
}

impl Answer {
    fn refused(error: String) -> Self {
        Self {
            error: Some(error),
            ..Self::default()
        }
    }
}

/// Run the queue for `turn`'s games until killed, keeping it in the
/// state file between restarts.
pub fn serve(turn: &TurnConfig) -> Result<()> {
    let serve = turn
        .serve
        .as_ref()
        .context("no `serve` in the config's `turn`")?;
    let listener = TcpListener::bind(&serve.listen)
        .with_context(|| format!("listening on {}", serve.listen))?;
    println!(
        "turn queue on {} for {}",
        serve.listen,
        turn.games.join(", ")
    );
    // Without a readable config the queue still runs, with no preference.
    let bakes = Config::load_all()
        .map(|c| baked::bakes(&c.targets, &turn.here))
        .unwrap_or_default();
    serve_on(listener, turn, bakes)
}

fn serve_on(listener: TcpListener, turn: &TurnConfig, bakes: Vec<Bake>) -> Result<()> {
    let serve = turn
        .serve
        .clone()
        .context("no `serve` in the config's `turn`")?;
    // Only a missing file starts empty: the ticker saves within seconds,
    // so any other read error would wipe the queue on disk.
    let mut queue = match std::fs::read(&serve.state) {
        Ok(b) => serde_json::from_slice(&b)
            .with_context(|| format!("reading {}", serve.state.display()))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Queue::default(),
        Err(e) => return Err(e).with_context(|| format!("reading {}", serve.state.display())),
    };
    queue.configure(&turn.games);
    queue.loaded(now());
    queue.set_baked(&baked::read(&bakes));
    let shared = Arc::new(Shared {
        queue: Mutex::new(queue),
        changed: Condvar::new(),
        serve,
        key: turn.key()?,
        bakes,
        saved: Mutex::default(),
    });
    let ticker = Arc::clone(&shared);
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(TICK);
            // Read here alone, not for each request: a build takes minutes.
            let baked = baked::read(&ticker.bakes);
            let mut q = ticker.queue.lock().expect("the queue lock");
            q.set_baked(&baked);
            ticker.tick(&mut q);
        }
    });
    for stream in listener.incoming() {
        let Ok(stream) = stream else {
            // Out of sockets, the next one fails at once too.
            std::thread::sleep(REST);
            continue;
        };
        let shared = Arc::clone(&shared);
        std::thread::spawn(move || {
            if let Err(e) = shared.handle(stream) {
                eprintln!("a turn request: {e:#}");
            }
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::turn::remote::Ask;

    /// A service on a free local port, and a config that reaches it,
    /// keeping its files in a fresh folder named for the test.
    fn started(test: &str, games: &[&str]) -> (TurnConfig, scratch::Scratch) {
        let dir = scratch::dir(&format!("zootr-test-turn-{test}"));
        std::fs::create_dir_all(&dir).unwrap();
        let key_file = dir.join("key");
        std::fs::write(&key_file, "sesame\n").unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let turn = TurnConfig {
            url: format!("127.0.0.1:{port}"),
            key_file,
            games: games.iter().map(|g| g.to_string()).collect(),
            here: games[0].into(),
            serve: Some(ServeConfig {
                listen: format!("127.0.0.1:{port}"),
                state: dir.join("queue.json"),
                check_memory: false,
                ..ServeConfig::default()
            }),
        };
        let run = turn.clone();
        std::thread::spawn(move || serve_on(listener, &run, Vec::new()));
        (turn, dir)
    }

    fn join(turn: &TurnConfig, session: &str) -> Answer {
        let ask = Ask::Join {
            session: session.into(),
            note: "".into(),
            urgent: false,
            both: false,
            on: None,
            patch: None,
        };
        turn.ask(ask).unwrap()
    }

    #[test]
    fn a_session_joins_waits_is_granted_renews_and_frees() {
        let (turn, dir) = started("grant", &["near"]);
        assert_eq!(join(&turn, "a").place, Some(1));
        let wait = turn
            .ask(Ask::Wait {
                session: "a".into(),
            })
            .unwrap();
        assert_eq!(wait.game.as_deref(), Some("near"));
        let renew = turn
            .ask(Ask::Renew {
                session: "a".into(),
                here: "".into(),
                look: false,
            })
            .unwrap();
        assert_eq!(renew.game.as_deref(), Some("near"));
        assert_eq!(
            turn.ask(Ask::Free {
                session: "a".into()
            })
            .unwrap()
            .yes,
            Some(true)
        );
        let refused = turn
            .ask(Ask::Renew {
                session: "a".into(),
                here: "".into(),
                look: false,
            })
            .unwrap_err();
        assert!(refused.to_string().contains("isn't holding"), "{refused}");
        let kept: Queue =
            serde_json::from_slice(&std::fs::read(dir.join("queue.json")).unwrap()).unwrap();
        assert_eq!(kept.games[0].name, "near");
    }

    #[test]
    fn a_wait_returns_once_the_holder_frees_the_game() {
        let (turn, _dir) = started("wait", &["near"]);
        join(&turn, "a");
        turn.ask(Ask::Wait {
            session: "a".into(),
        })
        .unwrap();
        join(&turn, "b");
        let waiter = turn.clone();
        let wait = std::thread::spawn(move || {
            waiter.ask(Ask::Wait {
                session: "b".into(),
            })
        });
        std::thread::sleep(Duration::from_millis(200));
        assert!(!wait.is_finished());
        turn.ask(Ask::Free {
            session: "a".into(),
        })
        .unwrap();
        assert_eq!(wait.join().unwrap().unwrap().game.as_deref(), Some("near"));
    }

    #[test]
    fn a_both_wait_names_every_game_and_renew_names_this_machine_s() {
        let (turn, _dir) = started("both", &["near", "far"]);
        let ask = Ask::Join {
            session: "ab".into(),
            note: "".into(),
            urgent: false,
            both: true,
            on: None,
            patch: None,
        };
        turn.ask(ask).unwrap();
        let wait = turn.ask(Ask::Wait {
            session: "ab".into(),
        });
        assert_eq!(wait.unwrap().game.as_deref(), Some("near, far"));
        let renew = turn.ask(Ask::Renew {
            session: "ab".into(),
            here: "far".into(),
            look: false,
        });
        assert_eq!(renew.unwrap().game.as_deref(), Some("far"));
    }

    #[test]
    fn requests_and_a_queue_from_before_both_still_load() {
        let join = r#"{"op":"join","session":"a","note":"","urgent":false}"#;
        assert!(matches!(
            serde_json::from_str(join).unwrap(),
            Ask::Join {
                both: false,
                on: None,
                patch: None,
                ..
            }
        ));
        let renew: Ask = serde_json::from_str(r#"{"op":"renew","session":"a"}"#).unwrap();
        assert!(matches!(renew, Ask::Renew { here, .. } if here.is_empty()));
        let q = r#"{"games":[],"waiting":[{"session":"a","note":"","urgent":false,"since":0}]}"#;
        let waiter = &serde_json::from_str::<Queue>(q).unwrap().waiting[0];
        assert!(!waiter.both && waiter.on.is_none());
    }

    #[test]
    fn a_state_file_that_can_t_be_read_stops_the_service() {
        let (mut blocked, dir) = started("unreadable", &["near"]);
        let state = dir.join("blocked");
        std::fs::create_dir_all(&state).unwrap();
        blocked.serve.as_mut().unwrap().state = state;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let err = serve_on(listener, &blocked, Vec::new()).unwrap_err();
        assert!(err.to_string().contains("reading"), "{err:#}");
    }

    #[test]
    fn a_missing_key_file_isn_t_the_service_down_and_a_hang_up_is() {
        let (mut turn, dir) = started("nokey", &["near"]);
        turn.key_file = dir.join("missing");
        let err = turn.ask(Ask::Status).unwrap_err();
        assert!(!crate::turn::unreachable(&err), "{err:#}");
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let hangs_up = TurnConfig {
            url: listener.local_addr().unwrap().to_string(),
            key_file: dir.join("key"),
            ..turn
        };
        std::thread::spawn(move || drop(listener.accept()));
        let err = hangs_up.ask(Ask::Status).unwrap_err();
        assert!(crate::turn::unreachable(&err), "{err:#}");
    }

    #[test]
    fn a_wrong_key_is_refused() {
        let (mut turn, dir) = started("key", &["near"]);
        turn.key_file = dir.join("other");
        std::fs::write(&turn.key_file, "guess").unwrap();
        assert!(
            turn.ask(Ask::Status)
                .unwrap_err()
                .to_string()
                .contains("wrong key")
        );
    }

    #[test]
    fn a_refusal_counts_as_the_service_answering_and_a_closed_port_as_down() {
        let (turn, dir) = started("down", &["near"]);
        let refused = turn
            .ask(Ask::Renew {
                session: "a".into(),
                here: "".into(),
                look: false,
            })
            .unwrap_err();
        assert!(!crate::turn::unreachable(&refused), "{refused:#}");
        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let down = TurnConfig {
            url: format!("127.0.0.1:{port}"),
            ..turn
        };
        let _ = dir;
        assert!(crate::turn::unreachable(
            &down.ask(Ask::Status).unwrap_err()
        ));
    }

    #[test]
    fn a_build_runs_its_command_then_leaves() {
        let (turn, _dir) = started("build", &["other", "other-2"]);
        let cmd = ["sh", "-c", "exit 3"].map(String::from);
        let code = crate::turn::build::run(&turn, "dk", "other", "tests", &cmd).unwrap();
        assert_eq!(code, 3, "the command's own exit code");
        let q = turn.ask(Ask::Status).unwrap().queue.unwrap();
        assert!(q.builds.is_empty(), "done once the command stopped");
    }

    /// A queue that takes the first question and never answers it, as a
    /// host gone without closing its socket does, then answers the next.
    #[test]
    fn a_wait_the_service_went_quiet_on_is_asked_again() {
        let (turn, _dir) = started("quiet", &["near"]);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = listener.local_addr().unwrap().to_string();
        std::thread::spawn(move || {
            let mut kept = vec![];
            for stream in listener.incoming().take(2) {
                let stream = stream.unwrap();
                let mut line = String::new();
                BufReader::new(&stream).read_line(&mut line).unwrap();
                if !kept.is_empty() {
                    (&stream).write_all(b"{\"game\":\"near\"}\n").unwrap();
                }
                kept.push(stream);
            }
            std::thread::sleep(Duration::from_secs(30));
        });
        let turn = TurnConfig { url, ..turn };
        let (said, answer) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let session = "a".into();
            said.send(turn.ask(Ask::Wait { session }).map(|a| a.game))
        });
        let game = answer
            .recv_timeout(Duration::from_secs(5))
            .expect("asked again");
        assert_eq!(game.unwrap().as_deref(), Some("near"));
    }

    #[test]
    fn a_sweep_whose_asker_hung_up_never_starts() {
        let (turn, _dir) = started("hung-up", &["near"]);
        join(&turn, "a");
        let session = String::from("a");
        turn.ask(Ask::Wait {
            session: session.clone(),
        })
        .unwrap();
        let start = Request {
            key: "sesame".into(),
            ask: Ask::SweepStart {
                game: "near".into(),
                name: "fake".into(),
            },
        };
        let mut line = serde_json::to_string(&start).unwrap();
        line.push('\n');
        let stream = TcpStream::connect(&turn.url).unwrap();
        (&stream).write_all(line.as_bytes()).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        drop(stream);
        std::thread::sleep(Duration::from_millis(200));
        turn.ask(Ask::Free { session }).unwrap();
        std::thread::sleep(Duration::from_millis(500));
        let queue = turn.ask(Ask::Status).unwrap().queue.unwrap();
        assert!(queue.games[0].sweep.is_none(), "a sweep nobody waits on");
    }

    #[test]
    fn a_request_with_no_end_is_refused_at_the_longest() {
        let (turn, _dir) = started("long", &["near"]);
        let mut stream = TcpStream::connect(&turn.url).unwrap();
        (stream.set_read_timeout(Some(QUICK / 2))).unwrap();
        stream.write_all(&vec![b'a'; LONGEST as usize]).unwrap();
        let mut answer = String::new();
        let read = BufReader::new(&stream).read_line(&mut answer);
        assert!(answer.contains("not a request"), "{answer:?} {read:?}");
    }

    /// Each byte in time, the whole never done.
    #[test]
    fn an_asker_that_trickles_its_request_is_cut_off() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut slow = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (stream, _) = listener.accept().unwrap();
        std::thread::spawn(move || {
            for _ in 0..20 {
                let _ = slow.write_all(b"a");
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        assert!(asked(&stream, Duration::from_millis(400)).is_err());
    }

    /// A look changes nothing, so it writes nothing.
    #[test]
    fn a_status_leaves_the_saved_queue_alone() {
        let (turn, dir) = started("unchanged", &["near"]);
        let state = dir.join("queue.json");
        join(&turn, "a");
        assert!(state.exists(), "a change is saved");
        std::fs::remove_file(&state).unwrap();
        turn.ask(Ask::Status).unwrap();
        assert!(!state.exists(), "saved with nothing changed");
        join(&turn, "b");
        assert!(state.exists(), "the next change is saved");
    }
}
