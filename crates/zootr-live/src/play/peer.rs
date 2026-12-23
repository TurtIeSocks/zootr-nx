//! The process that called listen on a game's socket, and ending it: for a
//! game that stays up after it was asked to quit. Found from the socket's
//! peer credentials, or by the socket it holds, never by a process's name.
//! Linux only.

#[cfg(not(target_os = "linux"))]
use std::path::Path;

#[cfg(not(target_os = "linux"))]
use anyhow::Result;

#[cfg(target_os = "linux")]
pub(super) use linux::{end, holds, peer};

#[cfg(not(target_os = "linux"))]
pub(super) fn peer(socket: &Path) -> Result<u32> {
    anyhow::bail!("can't tell who listens on {} here", socket.display())
}

#[cfg(not(target_os = "linux"))]
pub(super) fn holds(pid: u32, socket: &Path) -> Result<bool> {
    anyhow::bail!(
        "can't tell whether process {pid} holds {} here",
        socket.display()
    )
}

#[cfg(not(target_os = "linux"))]
pub(super) fn end(pid: u32) -> Result<()> {
    anyhow::bail!("can't end process {pid} here")
}

#[cfg(target_os = "linux")]
mod linux {
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::MetadataExt;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    use anyhow::{Context, Result, bail, ensure};

    use zootr_game::platform::reach;

    /// How long a process gets to go after the polite signal.
    const POLITE: Duration = Duration::from_secs(5);
    /// How long it gets after the hard one.
    const HARD: Duration = Duration::from_secs(2);
    /// How often a waiting end looks again.
    const LOOK: Duration = Duration::from_millis(50);
    /// The flag `/proc/net/unix` gives a listening socket (`__SO_ACCEPTCON`).
    const ACCEPTS: u32 = 0x10000;
    /// The type `/proc/net/unix` gives a stream socket (`SOCK_STREAM`).
    const STREAM: &str = "0001";

    /// The process that called listen on `socket`, read from the peer
    /// credentials of a connection to it. Refused unless it runs as this
    /// process's user. A queue too full to connect is passed to [`holder`].
    pub(in super::super) fn peer(socket: &Path) -> Result<u32> {
        let stream = match reach::connect(socket, reach::CONNECT) {
            Ok(stream) => stream,
            Err(e) if reach::full(&e) => return holder(socket),
            Err(e) => {
                let lost = format!("the game's process on {} can't be found", socket.display());
                return Err(e).context(lost);
            }
        };
        let mut cred = libc::ucred {
            pid: 0,
            uid: 0,
            gid: 0,
        };
        let mut len = size_of::<libc::ucred>() as libc::socklen_t;
        // SAFETY: `cred` is a `ucred` and `len` its size, what SO_PEERCRED fills.
        let got = unsafe {
            libc::getsockopt(
                stream.as_raw_fd(),
                libc::SOL_SOCKET,
                libc::SO_PEERCRED,
                (&raw mut cred).cast(),
                &mut len,
            )
        };
        ensure!(
            got == 0,
            "reading who listens on {}: {}",
            socket.display(),
            std::io::Error::last_os_error()
        );
        ensure!(cred.pid > 0, "no process listens on {}", socket.display());
        ensure!(
            owned(cred.uid),
            "process {} listening on {} runs as user {}, not {}",
            cred.pid,
            socket.display(),
            cred.uid,
            me()
        );
        Ok(cred.pid as u32)
    }

    /// This process's user.
    fn me() -> u32 {
        // SAFETY: getuid only reads this process's user.
        unsafe { libc::getuid() }
    }

    /// Whether `uid` is this process's user: no other user's process is
    /// ended, whatever this one may read or signal.
    fn owned(uid: u32) -> bool {
        uid == me()
    }

    /// Whether process `pid`, of this user, holds the socket listening on
    /// `socket`: that socket's inode, from `/proc/net/unix`, is among its
    /// open files. A process that's gone holds none.
    pub(in super::super) fn holds(pid: u32, socket: &Path) -> Result<bool> {
        let links = links(socket)?;
        let gone = |e: &std::io::Error| e.kind() == std::io::ErrorKind::NotFound;
        let held = match std::fs::metadata(format!("/proc/{pid}")) {
            Ok(process) if !owned(process.uid()) => Ok(false),
            Ok(_) => held(pid, &links),
            Err(e) => Err(e),
        };
        match held {
            Err(e) if gone(&e) => Ok(false),
            held => held.with_context(|| format!("reading /proc/{pid}/fd")),
        }
    }

    /// The one process of this user holding the socket listening on
    /// `socket`. Only its owner and open descriptors are read: no name,
    /// command line or pid file. A search cut short finds nothing.
    fn holder(socket: &Path) -> Result<u32> {
        let own = std::fs::read_link("/proc/self").context("reading /proc/self")?;
        ensure!(
            own == Path::new(&std::process::id().to_string()),
            "/proc shows another pid namespace, so its processes aren't searched"
        );
        let links = listening(socket)?;
        let (mut pids, mut unread) = (Vec::new(), 0);
        for entry in std::fs::read_dir("/proc").context("reading /proc")? {
            let entry = entry.context("reading /proc")?;
            let Some(pid) = entry.file_name().to_str().and_then(|n| n.parse().ok()) else {
                continue;
            };
            let mine = std::fs::metadata(entry.path()).map(|m| owned(m.uid()));
            match mine.and_then(|mine| Ok(mine && held(pid, &links)?)) {
                Ok(true) => pids.push(pid),
                Ok(false) => {}
                Err(e) if skipped(&e) => unread += 1,
                Err(e) => return Err(e).with_context(|| format!("reading process {pid}")),
            }
        }
        pids.sort_unstable();
        match pids[..] {
            [pid] => Ok(pid),
            [] => bail!(
                "none of this user's processes whose descriptors could be read holds \
                the socket listening on {}, and {unread} couldn't be read",
                socket.display()
            ),
            _ => bail!(
                "processes {pids:?} all hold the socket listening on {}",
                socket.display()
            ),
        }
    }

    /// Whether a read of a process failed because it is gone or not this
    /// process's to read.
    fn skipped(e: &std::io::Error) -> bool {
        use std::io::ErrorKind::{NotFound, PermissionDenied};
        matches!(e.kind(), NotFound | PermissionDenied)
    }

    /// The open-file links of the sockets listening on `socket`, at least
    /// one.
    fn listening(socket: &Path) -> Result<Vec<PathBuf>> {
        let links = links(socket)?;
        ensure!(
            !links.is_empty(),
            "no socket listens on {} in /proc/net/unix",
            socket.display()
        );
        Ok(links)
    }

    /// The open-file links (`socket:[INODE]`) of the sockets listening on
    /// `socket`, if any.
    fn links(socket: &Path) -> Result<Vec<PathBuf>> {
        let table = std::fs::read_to_string("/proc/net/unix")
            .context("reading the listening sockets in /proc/net/unix")?;
        Ok((listeners(&table, socket).iter())
            .map(|i| format!("socket:[{i}]").into())
            .collect())
    }

    /// Whether process `pid` has one of `links` among its open files.
    fn held(pid: u32, links: &[PathBuf]) -> std::io::Result<bool> {
        for fd in std::fs::read_dir(format!("/proc/{pid}/fd"))? {
            match fd.and_then(|fd| std::fs::read_link(fd.path())) {
                Ok(link) if links.contains(&link) => return Ok(true),
                Ok(_) => {}
                // A descriptor closed while the folder was read.
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        Ok(false)
    }

    /// The inodes of the stream sockets in `table` (`/proc/net/unix`)
    /// listening on `socket`.
    fn listeners(table: &str, socket: &Path) -> Vec<u64> {
        let real = std::fs::canonicalize(socket).ok();
        let named = |path: &str| {
            Path::new(path) == socket || real.as_deref().is_some_and(|r| Path::new(path) == r)
        };
        (table.lines().skip(1))
            .filter_map(|line| {
                let ([.., flags, kind, _, inode], path) = columns(line)?;
                let flags = u32::from_str_radix(flags, 16).ok()?;
                let listening = flags & ACCEPTS != 0 && kind == STREAM && named(path);
                listening.then(|| inode.parse().ok()).flatten()
            })
            .collect()
    }

    /// The seven columns of a `/proc/net/unix` line, and its path as
    /// written. A line with no path has none.
    fn columns(line: &str) -> Option<([&str; 7], &str)> {
        let mut rest = line;
        let mut out = [""; 7];
        for column in &mut out {
            (*column, rest) = rest.trim_start().split_once(' ')?;
        }
        Some((out, rest))
    }

    /// End process `pid`: the polite signal, a wait, then the hard one.
    pub(in super::super) fn end(pid: u32) -> Result<()> {
        ensure!(
            pid > 1 && pid != std::process::id(),
            "won't end process {pid}"
        );
        let pid = libc::pid_t::try_from(pid)?;
        signal(pid, libc::SIGTERM)?;
        if !waited(pid, POLITE) {
            signal(pid, libc::SIGKILL)?;
            ensure!(waited(pid, HARD), "process {pid} outlived a hard kill");
        }
        Ok(())
    }

    /// Send `pid` signal `sig`. One already gone is as good.
    fn signal(pid: libc::pid_t, sig: libc::c_int) -> Result<()> {
        // SAFETY: kill takes any pid and signal, and only returns an error.
        if unsafe { libc::kill(pid, sig) } == 0 {
            return Ok(());
        }
        match std::io::Error::last_os_error() {
            e if e.raw_os_error() == Some(libc::ESRCH) => Ok(()),
            e => Err(anyhow::Error::new(e).context(format!("signalling process {pid}"))),
        }
    }

    /// Whether `pid` is gone within `within`, looking every [`LOOK`].
    fn waited(pid: libc::pid_t, within: Duration) -> bool {
        let start = Instant::now();
        while there(pid) {
            if start.elapsed() >= within {
                return false;
            }
            std::thread::sleep(LOOK);
        }
        true
    }

    /// Whether `pid` still runs: a zombie, dead and not yet reaped by its
    /// parent, doesn't.
    fn there(pid: libc::pid_t) -> bool {
        // SAFETY: signal 0 only asks whether the process is there.
        let signalled = unsafe { libc::kill(pid, 0) } == 0
            || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM);
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat"));
        signalled && stat.map_or(true, |s| state(&s) != Some('Z'))
    }

    /// The state letter in a `/proc/<pid>/stat` line, after the name in
    /// parentheses (which may hold any character).
    fn state(stat: &str) -> Option<char> {
        stat.rsplit_once(')')?.1.trim_start().chars().next()
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::play::peer::kids;

        #[test]
        fn the_peer_and_holder_of_a_socket_is_the_child_listening_on_it() {
            let (listening, socket) = kids::frozen("zootr-peer", 64);
            assert_eq!(peer(&socket).unwrap(), listening.id());
            assert!(holds(listening.id(), &socket).unwrap());
            let idle = kids::sleeping();
            assert!(!holds(idle.id(), &socket).unwrap());
            let was = listening.id();
            drop(listening);
            assert!(!holds(was, &socket).unwrap(), "gone");
            assert!(peer(&socket).is_err(), "nobody listens");
        }

        #[test]
        fn a_listening_socket_is_told_by_its_flag_and_path() {
            let table = "Num       RefCount Protocol Flags    Type St Inode Path\n\
                0000000000000000: 00000002 00000000 00010000 0001 01 101 /tmp/fake-game\n\
                0000000000000000: 00000003 00000000 00000000 0001 03 102 /tmp/fake-game\n\
                0000000000000000: 00000002 00000000 00010000 0001 01 103 /tmp/fake-other\n\
                0000000000000000: 00000002 00000000 00010000 0001 01 104\n\
                0000000000000000: 00000002 00000000 00010000 0001 01 105 /tmp/fake game\n\
                0000000000000000: 00000002 00000000 00010000 0001 01 106 @/tmp/fake-abstract\n\
                0000000000000000: 00000002 00000000 00010000 0001 01 107 /tmp/fake-game-two\n\
                0000000000000000: 00000002 00000000 00010000 0001 01 108 fake-relative\n\
                0000000000000000: 00000002 00000000 00010000 0002 01 109 /tmp/fake-dgram\n\
                0000000000000000: 00000002 00000000 00010000 0001 01   110 /tmp/fake-padded\n\
                0000000000000000: 00000002 00000000 00010000 0001 01 111 /tmp/fake  two\n";
            let of = |socket: &str| listeners(table, Path::new(socket));
            assert_eq!(of("/tmp/fake-game"), [101]);
            assert!(of("/tmp/fake-none").is_empty());
            assert_eq!(of("/tmp/fake game"), [105]);
            assert!(of("/tmp/fake").is_empty(), "a prefix is another path");
            assert_eq!(of("/tmp/fake-game-two"), [107]);
            assert!(of("/tmp/fake-abstract").is_empty(), "abstract isn't a file");
            assert!(of("/tmp/fake-relative").is_empty());
            assert!(of("fake-game").is_empty());
            assert!(of("/tmp/fake-dgram").is_empty(), "only a stream socket");
            assert_eq!(of("/tmp/fake-padded"), [110]);
            assert_eq!(of("/tmp/fake  two"), [111]);
            assert!(of("/tmp/fake two").is_empty(), "the path as written");
        }

        #[test]
        fn a_socket_nobody_listens_on_has_no_holder() {
            let (frozen, socket) = kids::frozen("zootr-peer-none", 0);
            drop(frozen);
            let err = format!("{:#}", holder(&socket).unwrap_err());
            assert!(err.contains("no socket listens"), "{err}");
            let never = socket.with_extension("never");
            let err = format!("{:#}", holder(&never).unwrap_err());
            assert!(err.contains("no socket listens"), "{err}");
        }

        #[test]
        fn another_user_is_never_this_one() {
            assert!(owned(me()));
            assert!(!owned(me() + 1));
        }

        #[test]
        fn a_child_ended_and_not_yet_reaped_counts_as_gone() {
            let kid = kids::sleeping();
            let start = Instant::now();
            end(kid.id()).unwrap();
            assert!(start.elapsed() < POLITE, "{:?}", start.elapsed());
            assert!(kid.gone(), "dead, not yet reaped");
            assert!(end(std::process::id()).is_err(), "never this process");
        }

        #[test]
        fn a_zombie_s_state_is_read_past_its_name() {
            assert_eq!(state("42 (fake game) Z 1 42"), Some('Z'));
            assert_eq!(state("42 (fake) (game) S 1 42"), Some('S'));
            assert_eq!(state("42 fake"), None);
        }
    }
}

/// Child processes for the tests, each ended and reaped when dropped,
/// whether its test passed or failed.
#[cfg(all(test, target_os = "linux"))]
pub(crate) mod kids {
    use std::io::{BufRead, BufReader};
    use std::os::unix::net::UnixStream;
    use std::os::unix::process::CommandExt;
    use std::path::{Path, PathBuf};
    use std::process::{Child, ChildStdout, Command, Stdio};
    use std::time::Duration;

    /// A child of the test leading a process group of its own, the pid of
    /// any process it forked, and the socket it listens on, if any. It is
    /// reaped only when dropped, so its group's id stays its own till then.
    pub struct Kid {
        child: Child,
        pub forked: Option<u32>,
        _socket: Option<scratch::Scratch>,
    }

    impl Kid {
        fn new(command: &mut Command, socket: Option<scratch::Scratch>) -> Self {
            Self {
                child: command.process_group(0).spawn().unwrap(),
                forked: None,
                _socket: socket,
            }
        }

        pub fn id(&self) -> u32 {
            self.child.id()
        }

        /// Whether the child has exited, read without reaping it.
        pub fn gone(&self) -> bool {
            // SAFETY: an all-zero siginfo_t is valid, and waitid fills it.
            let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
            let flags = libc::WEXITED | libc::WNOHANG | libc::WNOWAIT;
            // SAFETY: `info` is a siginfo_t, and the pid is this kid's child.
            let got = unsafe { libc::waitid(libc::P_PID, self.id(), &raw mut info, flags) };
            assert_eq!(got, 0, "{}", std::io::Error::last_os_error());
            // SAFETY: waitid filled `info`, and si_pid is 0 when nothing exited.
            let pid = unsafe { info.si_pid() };
            pid != 0
        }
    }

    impl Drop for Kid {
        fn drop(&mut self) {
            // SAFETY: the group is this unreaped child's, so its id is still ours.
            unsafe { libc::kill(-(self.id() as libc::pid_t), libc::SIGKILL) };
            let _ = self.child.wait();
        }
    }

    /// A game that listens on a socket of its own, with room for `queue`
    /// waiting connections, and never answers: it takes no connection, as a
    /// stopped game doesn't.
    pub fn frozen(name: &str, queue: u32) -> (Kid, PathBuf) {
        let (kid, path, _) = listening(name, queue, "time.sleep(600)\n");
        (kid, path)
    }

    /// A frozen game with a queue of 0 that forked once it listened: two
    /// processes hold its socket.
    pub fn forked(name: &str) -> (Kid, PathBuf) {
        let then = "if os.fork() == 0:\n\
            \x20   print(os.getpid(), flush=True)\n\
            time.sleep(600)\n";
        let (mut kid, path, mut said) = listening(name, 0, then);
        let mut line = String::new();
        said.read_line(&mut line).unwrap();
        kid.forked = Some(line.trim().parse().unwrap());
        (kid, path)
    }

    /// Connections to `socket` until its queue is full, kept open.
    pub fn fill(socket: &Path) -> Vec<UnixStream> {
        let mut held = Vec::new();
        loop {
            match zootr_game::platform::reach::connect(socket, Duration::ZERO) {
                Ok(stream) => held.push(stream),
                Err(e) if zootr_game::platform::reach::full(&e) => return held,
                Err(e) => panic!("{e}"),
            }
            assert!(held.len() < 8, "the queue never filled");
        }
    }

    /// A game that refuses every request and stays up.
    pub fn refusing(name: &str) -> (Kid, PathBuf) {
        let serve = "while True:\n\
            \x20   c, _ = s.accept()\n\
            \x20   for line in c.makefile():\n\
            \x20       no = {'id': json.loads(line)['id'], 'ok': False, 'error': 'refused', 'message': 'FakeNo'}\n\
            \x20       c.sendall((json.dumps(no) + '\\n').encode())\n\
            \x20   c.close()\n";
        let (kid, path, _) = listening(name, 64, serve);
        (kid, path)
    }

    /// A python3 child listening on `name` with room for `queue`, then
    /// running `then`, and what it says after. Seen to listen without a
    /// connect of its own.
    fn listening(name: &str, queue: u32, then: &str) -> (Kid, PathBuf, BufReader<ChildStdout>) {
        let socket = scratch::short(name);
        let script = format!(
            "import json, os, socket, sys, time\n\
            s = socket.socket(socket.AF_UNIX)\n\
            s.bind(sys.argv[1])\n\
            s.listen(int(sys.argv[2]))\n\
            print('listening', flush=True)\n\
            {then}"
        );
        let path = socket.to_path_buf();
        let mut python = Command::new("python3");
        python
            .args(["-c", &script])
            .arg(&path)
            .arg(queue.to_string());
        let mut kid = Kid::new(python.stdout(Stdio::piped()), Some(socket));
        let mut said = BufReader::new(kid.child.stdout.take().unwrap());
        let mut line = String::new();
        said.read_line(&mut line).unwrap();
        assert_eq!(line.trim(), "listening");
        (kid, path, said)
    }

    /// A child that holds nothing and sleeps.
    pub fn sleeping() -> Kid {
        Kid::new(Command::new("sleep").arg("600"), None)
    }
}
