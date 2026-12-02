//! The process at the far end of a game's socket, and ending it: for a game
//! that stays up after it was asked to quit. Found from the socket's peer
//! credentials only, never by a process's name. Linux only.

use std::path::Path;
#[cfg(target_os = "linux")]
use std::time::Duration;

use anyhow::Result;

/// How long a process gets to go after the polite signal.
#[cfg(target_os = "linux")]
const POLITE: Duration = Duration::from_secs(5);
/// How long it gets after the hard one.
#[cfg(target_os = "linux")]
const HARD: Duration = Duration::from_secs(2);
/// How often a waiting end looks again.
#[cfg(target_os = "linux")]
const LOOK: Duration = Duration::from_millis(50);

/// The id of the process listening on `socket`, read from the peer
/// credentials of a connection to it.
#[cfg(target_os = "linux")]
pub(super) fn peer(socket: &Path) -> Result<u32> {
    use std::os::fd::AsRawFd;

    use anyhow::{Context, ensure};

    let stream = std::os::unix::net::UnixStream::connect(socket)
        .with_context(|| format!("connecting to {}", socket.display()))?;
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
    Ok(cred.pid as u32)
}

#[cfg(not(target_os = "linux"))]
pub(super) fn peer(socket: &Path) -> Result<u32> {
    anyhow::bail!("can't tell who listens on {} here", socket.display())
}

/// End process `pid`: the polite signal, a wait, then the hard one.
#[cfg(target_os = "linux")]
pub(super) fn end(pid: u32) -> Result<()> {
    use anyhow::ensure;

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

#[cfg(not(target_os = "linux"))]
pub(super) fn end(pid: u32) -> Result<()> {
    anyhow::bail!("can't end process {pid} here")
}

/// Send `pid` signal `sig`. One already gone is as good.
#[cfg(target_os = "linux")]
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
#[cfg(target_os = "linux")]
fn waited(pid: libc::pid_t, within: Duration) -> bool {
    let start = std::time::Instant::now();
    loop {
        // SAFETY: signal 0 only asks whether the process is there.
        let there = unsafe { libc::kill(pid, 0) } == 0
            || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM);
        if !there {
            return true;
        }
        if start.elapsed() >= within {
            return false;
        }
        std::thread::sleep(LOOK);
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn the_peer_of_a_socket_is_the_process_listening_on_it() {
        let path = scratch::short("zootr-peer");
        let _ = std::fs::remove_file(&path);
        let _listening = std::os::unix::net::UnixListener::bind(&path).unwrap();
        assert_eq!(peer(&path).unwrap(), std::process::id());
        std::fs::remove_file(&path).unwrap();
        assert!(peer(&path).is_err(), "nobody listens");
    }

    #[test]
    fn ending_a_process_ends_it() {
        let mut child = std::process::Command::new("sleep")
            .arg("60")
            .spawn()
            .unwrap();
        let pid = child.id();
        // Reaped as soon as it goes, so it doesn't linger as a zombie.
        let reaped = std::thread::spawn(move || child.wait().unwrap());
        end(pid).unwrap();
        assert!(!reaped.join().unwrap().success());
        assert!(end(std::process::id()).is_err(), "never this process");
    }
}
