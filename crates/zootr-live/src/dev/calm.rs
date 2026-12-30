//! Asking again while an event refuses a request.

use anyhow::Result;

use super::{EventPlaying, Unpicked};

/// How many times a request refused for an event is asked again.
const AGAIN: usize = 3;

/// `ask`, and again after `calm` while it's refused for an event: Navi or
/// an enemy's scene can start between one request and the next. A scene
/// that holds Link still leaves the request where it was: Sheik's by the
/// Spirit Temple (other machine, 2026-12-30). Both are handed `with`, what
/// they both need.
pub(crate) fn calmly<C, T>(
    with: &mut C,
    mut ask: impl FnMut(&mut C) -> Result<T>,
    mut calm: impl FnMut(&mut C) -> Result<()>,
) -> Result<T> {
    for _ in 0..AGAIN {
        match ask(with) {
            Err(e) if e.is::<EventPlaying>() || e.is::<Unpicked>() => calm(with)?,
            done => return done,
        }
    }
    ask(with)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_refused_for_an_event_waits_and_goes_again() {
        // What was asked, and how often Link was calmed.
        let mut counts = (0, 0);
        let got = calmly(
            &mut counts,
            |(asks, _)| {
                *asks += 1;
                match *asks {
                    1 => Err(anyhow::Error::new(EventPlaying).context("refused")),
                    2 => Err(Unpicked.into()),
                    n => Ok(n),
                }
            },
            |(_, calms)| {
                *calms += 1;
                Ok(())
            },
        );
        assert_eq!(got.unwrap(), 3);
        assert_eq!(counts.1, 2);
        let loading = |_: &mut ()| Err::<(), _>(anyhow::anyhow!("a map is loading"));
        let other = calmly(&mut (), loading, |_| Ok(()));
        assert!(other.is_err(), "only an event is waited out");
    }
}
