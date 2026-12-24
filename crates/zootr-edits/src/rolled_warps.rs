//! What a seed's rolled warps rewrite: each song's call in the warp songs'
//! flow and the prompt it asks, and each owl's map change.

use anyhow::{Result, ensure};
use ounce_formats::{EventKind, Flowchart, Value};
use ounce_romfs::Romfs;

use crate::entrances::Start;
use crate::entrances::warps::{OWLS, SONGS, Warps};
use crate::flows::{self, BANC_CHANGE, Rewrites};
use crate::known::{FlowName, entry, field, map, scene};
use crate::text::{Copies, CopyLine, Says};

/// The warp songs' flow: one call to its warp per song.
const OCARINA: &FlowName = scene::SY_OCARINA;
/// Each song's new prompt, by its place in [`SONGS`].
const PROMPT: &str = "Rando_WarpSong";

/// Rewrite the flows `warps` moves. A song or an owl that didn't roll
/// keeps its flow as it is.
pub fn write(romfs: &Romfs, out: &mut Rewrites, warps: &Warps) -> Result<()> {
    if !warps.songs.is_empty() {
        flows::edit(romfs, out, OCARINA, |f| songs(f, warps))?;
    }
    for owl in &OWLS {
        let Some(to) = warps.owl(owl.ride) else {
            continue;
        };
        // The lake owl's landing is a cutscene, not a map change, unless
        // his skip already made it one.
        let current = flows::current(romfs, out, owl.flow)?;
        if flows::running(&current, BANC_CHANGE).is_empty() {
            crate::cutscenes::lake_ride(romfs, out)?;
        }
        flows::edit(romfs, out, owl.flow, |f| {
            let at = flows::only(f, BANC_CHANGE)?;
            aim(flows::params_mut(&mut f.events[at as usize].kind), to)
        })?;
    }
    Ok(())
}

/// Each rolled song's call aimed at its landing and asking its own
/// prompt. The child's Requiem after the Spirit Temple's sage scene lands
/// on the Colossus's pad, where that scene's boot plays.
fn songs(f: &mut Flowchart, warps: &Warps) -> Result<()> {
    let calls = f.matching(|e| {
        matches!(e, EventKind::SubFlow { entry_point, .. } if entry_point == entry::OCARINA_WARP.get())
    });
    ensure!(
        calls.len() == SONGS.len(),
        "{} calls its warp {} times",
        f.name,
        calls.len()
    );
    for at in calls {
        let params = flows::params_mut(&mut f.events[at as usize].kind);
        let song = flows::param(params, field::NEXT_START_POS)
            .unwrap_or_default()
            .to_owned();
        let Some(i) = SONGS.iter().position(|s| s.pad.get() == song) else {
            anyhow::bail!("{OCARINA} warps to {song}, no song's pad");
        };
        let Some(landing) = warps.songs.get(&song) else {
            continue;
        };
        for (key, value) in [
            (field::CHILD_BANC, &landing.child.map),
            (field::ADULT_BANC, &landing.adult.map),
            (field::NEXT_START_POS, &landing.child.spot),
            (field::MESSAGE_ID, &prompt(i)),
        ] {
            flows::set(params, key, flows::string(value))?;
        }
    }
    let sage = |(_, p): &(u16, &ounce_formats::Params)| {
        flows::param(p, field::BOOT_EVENT_NAME)
            == Some(scene::SAGE_OF_SPIRIT_OCARINA_BACK_TIME_TEMPLE.get())
    };
    let [(at, _)] = flows::events(f, BANC_CHANGE)
        .into_iter()
        .filter(sage)
        .collect::<Vec<_>>()[..]
    else {
        anyhow::bail!("{OCARINA} has no one sage's warp back");
    };
    let params = flows::params_mut(&mut f.events[at as usize].kind);
    flows::set(
        params,
        field::NEXT_BANC,
        flows::string(map::DESERT_COLOSSUS_CHILD),
    )?;
    flows::set(
        params,
        field::NEXT_START_POS,
        flows::string(crate::known::field::SPIRIT_REQUIEM),
    )?;
    Ok(())
}

/// A map change's params set to land at `to`, booting as an arrival there
/// does.
fn aim(params: &mut ounce_formats::Params, to: &Start) -> Result<()> {
    flows::set(params, field::NEXT_BANC, flows::string(&to.map))?;
    flows::set(params, field::NEXT_START_POS, flows::string(&to.spot))?;
    flows::set(params, field::BOOT_EVENT_NAME, flows::string(to.boot()))?;
    flows::set(params, field::IS_ITEM_WARP, Value::Bool(vec![to.warp]))
}

/// The `i`th song's prompt, by its message ID.
fn prompt(i: usize) -> String {
    format!("{}:{PROMPT}_{i:02}", *crate::ocarina::TEXT)
}

/// Each rolled song's prompt, asking to warp where it lands.
pub fn captions(warps: &Warps) -> Option<Copies<'static>> {
    let new: Vec<CopyLine> = (SONGS.iter().enumerate())
        .filter_map(|(i, song)| {
            let landing = warps.songs.get(song.pad.get())?;
            Some(CopyLine {
                label: format!("{PROMPT}_{i:02}"),
                sources: vec![song.asks.into()],
                says: Says::Text(format!("Warp to {}?", landing.child.name)),
            })
        })
        .collect();
    (!new.is_empty()).then(|| Copies {
        file: &crate::ocarina::TEXT,
        new,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::Name;
    use crate::rng::Rng;

    fn rolled(romfs: &Romfs) -> Warps {
        let pool = crate::entrances::fixture::pool(romfs);
        let shuffle = crate::entrances::Shuffle {
            songs: true,
            owls: true,
            ..Default::default()
        };
        Warps::roll(&pool, &mut Rng::new(7), &shuffle, None)
    }

    #[test]
    fn each_song_warps_where_it_rolled_and_asks_for_it() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let warps = rolled(&romfs);
        let mut out = Rewrites::default();
        write(&romfs, &mut out, &warps).unwrap();
        let f = flows::current(&romfs, &out, OCARINA).unwrap();
        let mut seen = 0;
        for e in &f.events {
            let EventKind::SubFlow {
                params,
                entry_point,
                ..
            } = &e.kind
            else {
                continue;
            };
            if entry_point != entry::OCARINA_WARP.get() {
                continue;
            }
            let asks = flows::param(params, field::MESSAGE_ID).unwrap();
            let i = (0..SONGS.len()).find(|&i| prompt(i) == asks).unwrap();
            let landing = &warps.songs[SONGS[i].pad.get()];
            assert_eq!(
                flows::param(params, field::CHILD_BANC),
                Some(&*landing.child.map)
            );
            assert_eq!(
                flows::param(params, field::ADULT_BANC),
                Some(&*landing.adult.map)
            );
            assert_eq!(
                flows::param(params, field::NEXT_START_POS),
                Some(&*landing.child.spot)
            );
            seen += 1;
        }
        assert_eq!(seen, SONGS.len());
        // The sage's warp back keeps the Colossus's pad.
        let sage = flows::events(&f, BANC_CHANGE).into_iter().find(|(_, p)| {
            flows::param(p, field::BOOT_EVENT_NAME)
                == Some(scene::SAGE_OF_SPIRIT_OCARINA_BACK_TIME_TEMPLE.get())
        });
        let (_, sage) = sage.unwrap();
        assert_eq!(
            flows::param(sage, field::NEXT_BANC),
            Some(map::DESERT_COLOSSUS_CHILD.get())
        );
        let copies = captions(&warps).unwrap();
        assert_eq!(copies.new.len(), SONGS.len());
    }

    #[test]
    fn each_owl_lands_where_it_rolled_with_his_skip_or_without() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let warps = rolled(&romfs);
        for skip in [false, true] {
            let mut out = Rewrites::default();
            if skip {
                crate::cutscenes::lake_ride(&romfs, &mut out).unwrap();
            }
            write(&romfs, &mut out, &warps).unwrap();
            for owl in &OWLS {
                let to = warps.owl(owl.ride).unwrap();
                let f = flows::current(&romfs, &out, owl.flow).unwrap();
                let [at] = flows::running(&f, BANC_CHANGE)[..] else {
                    panic!("{} changes the map more than once", owl.ride);
                };
                let params = flows::params_of(&f.events[at as usize].kind).unwrap();
                let value = |key: &Name| flows::param(params, key).map(str::to_owned);
                assert_eq!(value(field::NEXT_BANC).as_ref(), Some(&to.map));
                assert_eq!(value(field::NEXT_START_POS).as_ref(), Some(&to.spot));
                assert_eq!(
                    value(field::BOOT_EVENT_NAME).as_deref(),
                    Some(to.boot().get())
                );
            }
        }
    }

    #[test]
    fn vanilla_warps_rewrite_nothing() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut out = Rewrites::default();
        write(&romfs, &mut out, &Warps::default()).unwrap();
        assert!(out.is_empty());
        assert!(captions(&Warps::default()).is_none());
    }
}
