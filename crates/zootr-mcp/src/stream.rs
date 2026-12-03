//! The stream the server speaks over, and how serving ends.

use std::fmt;
use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};

use anyhow::{Result, ensure};
use rmcp::ServiceExt;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::runtime::{Handle, RuntimeFlavor};
use tokio::sync::oneshot;

use crate::server::Server;

/// How serving ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ended {
    /// The client closed the connection.
    Closed,
    Interrupted,
    Terminated,
    /// The login session the server ran in ended.
    HungUp,
    /// The session failed, for the reason given.
    Failed(String),
}

impl fmt::Display for Ended {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Ended::Closed => f.write_str("the client closed the connection"),
            Ended::Interrupted => f.write_str("SIGINT"),
            Ended::Terminated => f.write_str("SIGTERM"),
            Ended::HungUp => f.write_str("SIGHUP"),
            Ended::Failed(why) => write!(f, "the session failed: {why}"),
        }
    }
}

/// A reader that says when its input ends.
struct Watched<R> {
    reader: R,
    ended: Option<oneshot::Sender<()>>,
}

impl<R: AsyncRead + Unpin> AsyncRead for Watched<R> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let before = buf.filled().len();
        let read = Pin::new(&mut self.reader).poll_read(cx, buf);
        let at_end = match &read {
            Poll::Ready(Ok(())) => buf.filled().len() == before && buf.remaining() > 0,
            Poll::Ready(Err(_)) => true,
            Poll::Pending => false,
        };
        if let Some(ended) = self.ended.take_if(|_| at_end) {
            let _ = ended.send(());
        }
        read
    }
}

/// Serve `server` over `reader` and `writer` until the input ends, the
/// connection closes or `signal` comes. Then end the run at once, the
/// game it booted quit and its turn given back, and run `cleanup`, once.
/// On any runtime but a current-thread one it refuses to serve, and the
/// cleanup doesn't run.
pub async fn serve<R, W>(
    server: Server,
    reader: R,
    writer: W,
    signal: impl Future<Output = Ended>,
    cleanup: impl FnOnce(Ended),
) -> Result<Ended>
where
    R: AsyncRead + Send + Unpin + 'static,
    W: AsyncWrite + Send + Unpin + 'static,
{
    let flavor = Handle::current().runtime_flavor();
    ensure!(
        flavor == RuntimeFlavor::CurrentThread,
        "the server runs on a current-thread runtime only: there, calls take \
         their turns in the order they arrive"
    );
    let (ended, mut input_ended) = oneshot::channel();
    let reader = Watched {
        reader,
        ended: Some(ended),
    };
    let session = async {
        let running = server.clone().serve((reader, writer)).await?;
        running.waiting().await?;
        anyhow::Ok(())
    };
    let ended = tokio::select! {
        biased;
        _ = &mut input_ended => Ok(Ended::Closed),
        why = signal => Ok(why),
        served = session => served.map(|()| Ended::Closed),
    };
    // A handshake the input ended under is a close.
    let ended = ended.or_else(|err| input_ended.try_recv().map(|()| Ended::Closed).or(Err(err)));
    let why = match &ended {
        Ok(why) => why.clone(),
        Err(err) => Ended::Failed(format!("{err:#}")),
    };
    let _ = server.end(why.clone()).await;
    cleanup(why);
    ended
}

/// A copy of standard output for the protocol alone. Standard output
/// itself goes to standard error from here on, so a stray print can't
/// corrupt the stream.
#[cfg(unix)]
pub fn protocol_out() -> io::Result<tokio::fs::File> {
    use std::os::fd::AsFd;
    let out = io::stdout().as_fd().try_clone_to_owned()?;
    // SAFETY: dup2 only swaps which file descriptor 1 names.
    if unsafe { libc::dup2(libc::STDERR_FILENO, libc::STDOUT_FILENO) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(tokio::fs::File::from_std(std::fs::File::from(out)))
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use tokio::io::AsyncWriteExt;

    use super::*;

    #[tokio::test]
    async fn a_closed_input_ends_serving_and_runs_the_cleanup_once() {
        let (ours, theirs) = tokio::io::duplex(1024);
        let (reader, writer) = tokio::io::split(theirs);
        let cleanups = AtomicUsize::new(0);
        let cleanup = |why| {
            assert_eq!(why, Ended::Closed);
            cleanups.fetch_add(1, Ordering::SeqCst);
        };
        let server = crate::fake_world::served(Duration::from_secs(10), crate::fake_world::QUICK).0;
        let serving = serve(server, reader, writer, std::future::pending(), cleanup);
        drop(ours);
        let ended = tokio::time::timeout(Duration::from_secs(5), serving).await;
        assert_eq!(ended.unwrap().unwrap(), Ended::Closed);
        assert_eq!(cleanups.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn a_signal_ends_serving_and_runs_the_cleanup_once() {
        let (_ours, theirs) = tokio::io::duplex(1024);
        let (reader, writer) = tokio::io::split(theirs);
        let cleanups = AtomicUsize::new(0);
        let cleanup = |why| {
            assert_eq!(why, Ended::Terminated);
            cleanups.fetch_add(1, Ordering::SeqCst);
        };
        let server = crate::fake_world::served(Duration::from_secs(10), crate::fake_world::QUICK).0;
        let signal = async { Ended::Terminated };
        let ended = serve(server, reader, writer, signal, cleanup).await;
        assert_eq!(ended.unwrap(), Ended::Terminated);
        assert_eq!(cleanups.load(Ordering::SeqCst), 1);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn serving_on_a_runtime_of_many_threads_is_refused_with_why() {
        let (_ours, theirs) = tokio::io::duplex(1024);
        let (reader, writer) = tokio::io::split(theirs);
        let server = crate::fake_world::served(Duration::from_secs(10), crate::fake_world::QUICK).0;
        let never = std::future::pending();
        let err = serve(server, reader, writer, never, drop)
            .await
            .unwrap_err();
        assert!(
            err.to_string().contains("in the order they arrive"),
            "{err}"
        );
    }

    #[tokio::test]
    async fn a_session_that_fails_says_why_and_not_that_the_client_closed_it() {
        let (mut input, reader) = tokio::io::duplex(1024);
        // Nobody reads the server's output, so its first reply fails.
        let (_, writer) = tokio::io::duplex(1024);
        let not_initialize = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
        let line = format!("{not_initialize}\n");
        input.write_all(line.as_bytes()).await.unwrap();
        let said = std::sync::Mutex::new(None);
        let cleanup = |why| *said.lock().unwrap() = Some(why);
        let server = crate::fake_world::served(Duration::from_secs(10), crate::fake_world::QUICK).0;
        let serving = serve(server, reader, writer, std::future::pending(), cleanup);
        let ended = tokio::time::timeout(Duration::from_secs(5), serving).await;
        let err = ended.unwrap().unwrap_err();
        let Some(Ended::Failed(why)) = said.into_inner().unwrap() else {
            panic!("the cleanup wasn't told the session failed");
        };
        assert_eq!(why, format!("{err:#}"));
    }
}
