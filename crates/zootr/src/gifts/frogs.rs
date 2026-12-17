//! The five songs the Zora's River frogs pay for, each a check of its own.

use super::*;

/// Where the frogs hear the song `heard` marks: its own call to the entry
/// that pays for a new song and then sets that Bool. A song they know goes
/// through it too, so the reward's own Bool keeps it to once.
pub(super) fn hear(flow: &Flowchart, heard: &Name) -> Result<u16> {
    let calls: Vec<u16> = (0u16..)
        .zip(&flow.events)
        .filter(|(_, e)| match &e.kind {
            EventKind::SubFlow {
                entry_point,
                params,
                ..
            } => {
                entry_point == flow::TEACH_NEW_MUSIC.get()
                    && param(params, GAME_DATA) == Some(heard.get())
            }
            _ => false,
        })
        .map(|(at, _)| at)
        .collect();
    let [call] = calls[..] else {
        bail!("{} hears {heard} in {} places", flow.name, calls.len());
    };
    Ok(call)
}
