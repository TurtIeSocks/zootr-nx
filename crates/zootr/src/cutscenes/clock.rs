//! The clock the skipped field arrival leaves behind.

use super::*;

/// A wait of one frame, which the field's own flow has.
pub(super) const WAIT: (&Name, &Name) = (field::EVENT_SYSTEM_ACTOR, flow::EVENT_WAIT);

/// Put a wait ahead of the time the skipped field arrival sets. The flag
/// just before it starts the game's clock, at 6:00, and the clock comes up
/// a moment later: set in the same frame, 7:30 was lost. The scene's own
/// loading kept the two apart.
pub(super) fn clock_first(f: &mut Flowchart) -> Result<()> {
    let wait = (flows::events(f, WAIT).into_iter())
        .find(|(_, p)| flows::int(p, "Frames") == Some(1))
        .with_context(|| format!("{} never waits a frame", f.name))?
        .0;
    let wait = f.events[wait as usize].kind.clone();
    for at in flows::running(f, WORLD) {
        let time = f.events[at as usize].kind.clone();
        let time = f.push(time);
        let mut wait = wait.clone();
        if let EventKind::Action { next, .. } = &mut wait {
            *next = Some(time);
        }
        f.events[at as usize].kind = wait;
    }
    Ok(())
}
