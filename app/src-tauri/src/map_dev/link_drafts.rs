//! What's drafted between a map's zones: the easiest way from each to each
//! other it has no link to, the checks Link fetches from one, and their save.

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr_derive::map::ground::{Place, Way};
use zootr_derive::nav::bounds::rooms_on;
use zootr_logic::lang::parse;
use zootr_logic::rules::rooms::draw::{
    DRAFTED, DraftLink, LinkEdit, covered, fetches_covered, linked,
};
use zootr_logic::rules::rooms::{Ends, Part, Room, Via, place_folder};
use zootr_logic::rules::rule_box;
use zootr_logic::shape::nearest_in;
use zootr_seed::map::shown::Shown;

use super::DevLogics;
use super::draw::{DevLinkAt, relink};
use super::fetch_drafts::{DevFetchDraft, checks};
use super::undo::DevTurn;
use crate::map_ground::paint::Drafting;
use crate::map_ground::{Found, found};
use crate::{Res, blocking};

/// How far an arrow reaches from the middle of its crossing, in m, at
/// least: a walk's two ends all but meet.
const REACH: f32 = 1.5;

/// A link drafted from a zone to another.
#[derive(Clone, Deserialize, Serialize, Type)]
pub(crate) struct DevLinkDraft {
    at: DevLinkAt,
    /// The room it leaves from.
    room: u32,
    needs: String,
    /// What it's drafted by, in words: its note.
    why: String,
    /// Where its arrow starts and stops, x and z, and how high each is.
    ends: Ends,
    heights: [f32; 2],
    /// Its rule was changed by hand, so it's listed whatever covers it.
    kept: bool,
}

/// All that's drafted on a map.
#[derive(Clone, Deserialize, Serialize, Type)]
pub(crate) struct DevDrafts {
    links: Vec<DevLinkDraft>,
    checks: Vec<DevFetchDraft>,
}

/// Which of a map's drafts the rest cover.
#[derive(Serialize, Type)]
pub(crate) struct DevCovered {
    links: Vec<bool>,
    checks: Vec<bool>,
}

/// `drafts` as the logic takes them.
fn links(drafts: &[DevLinkDraft]) -> anyhow::Result<Vec<DraftLink<'_>>> {
    (drafts.iter())
        .map(|d| {
            Ok(DraftLink {
                at: d.at.at()?,
                needs: d.needs.trim(),
                why: &d.why,
                ends: d.ends,
            })
        })
        .collect()
}

/// `way`'s note: its kind, how far across and how far up or down it is, and
/// what's in it.
fn said(way: &Way) -> String {
    let rise = way.land[1] - way.leave[1];
    let across = match way.via {
        Via::Ride => "off the leaf",
        _ => "across",
    };
    let far = (way.far > 0.0).then(|| format!("{:.1} m {across}", way.far));
    let high = (rise.abs() >= 0.5).then(|| {
        let to = if rise > 0.0 { "up" } else { "down" };
        format!("{:.1} m {to}", rise.abs())
    });
    let past = (way.past.iter()).map(|p| match p.wall {
        true => format!("past the invisible wall that goes with {}", p.name),
        false => format!("past {}", p.name),
    });
    let mut sizes: Vec<String> = far.into_iter().chain(high).chain(past).collect();
    sizes.dedup();
    match sizes.is_empty() {
        true => format!("{DRAFTED}{}", way.via.word()),
        false => format!("{DRAFTED}{}, {}", way.via.word(), sizes.join(", ")),
    }
}

/// Where the arrow of `way` from zone `from` to `to` starts and stops: long
/// enough to see, each end in its zone.
fn ends(way: &Way, from: &Part, to: &Part) -> Ends {
    let [a, b] = [way.leave, way.land].map(|[x, _, z]| [x, z]);
    // From the soil to where he gets off, however far the leaf goes.
    if way.via == Via::Ride {
        return [nearest_in(&from.outline, a), nearest_in(&to.outline, b)];
    }
    let along = [b[0] - a[0], b[1] - a[1]];
    let far = along[0].hypot(along[1]);
    let (along, far) = match far > 0.01 {
        true => (along, far),
        // Straight up or down: toward where it goes.
        false => {
            let to = [to.at.0[0] - a[0], to.at.0[2] - a[1]];
            (to, to[0].hypot(to[1]).max(0.01))
        }
    };
    let half = (a[0].midpoint(b[0]), a[1].midpoint(b[1]));
    let reach = REACH.max(along[0].hypot(along[1]).min(way.far) / 2.0) / far;
    let by = |t: f32| [half.0 + along[0] * t, half.1 + along[1] * t];
    [
        nearest_in(&from.outline, by(-reach)),
        nearest_in(&to.outline, by(reach)),
    ]
}

/// Drafts a link for each two zones of area `area` in `state` that have none
/// that way, for `jumps` % of Link's longest jump, and each check he fetches
/// from one, by the id `map_drafts_stop` stops it by. Nothing is saved.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_link_drafts(
    app: AppHandle,
    area: String,
    state: Shown,
    jumps: f32,
    id: u32,
) -> Res<DevDrafts> {
    let stop = app.state::<Drafting>().start(id);
    blocking(move || {
        let devs = app.state::<DevLogics>();
        let (logic, game) = (devs.book()?, devs.game()?);
        let mut zones: Vec<(&Room, &Part)> = vec![];
        let on = (area.as_str(), &state);
        let Found { ways, fetches } = found(
            &app,
            on,
            (&logic.book, &game.checks),
            jumps / 100.0,
            |map| {
                let parts = (rooms_on(&logic.book, map).into_iter())
                    .filter(|r| r.drawn)
                    .flat_map(|r| r.file.part.iter().map(move |p| (r, p)));
                let (had, places) = parts
                    .filter_map(|(r, p)| Some(((r, p), Place::of(&r.file, p)?)))
                    .unzip();
                zones = had;
                places
            },
            &stop,
        )?;
        let mut drafts = vec![];
        for way in &ways {
            let ((room, from), (far, to)) = (zones[way.from], zones[way.to]);
            let needs = parse(&way.needs)?;
            let via: Via = way.via.after(&needs, &needs);
            let at = DevLinkAt {
                leaf: room.leaf.clone(),
                from: from.key.to_string(),
                to: far.file.room,
                to_part: to.key.to_string(),
                via: via.word().into(),
            };
            // A link stays on its own map.
            if room.node != far.node || linked(room, &at.at()?) {
                continue;
            }
            drafts.push(DevLinkDraft {
                at,
                room: room.file.room,
                needs: way.needs.clone(),
                why: said(way),
                ends: ends(way, from, to),
                heights: [way.leave[1], way.land[1]],
                kept: false,
            });
        }
        let checks = (fetches.iter())
            .filter_map(|f| DevFetchDraft::of(&logic.book, &game.checks, f, zones[f.from]))
            .collect();
        Ok(DevDrafts {
            links: drafts,
            checks,
        })
    })
    .await
}

/// Which of `drafts`, all of one map, its links and the rest of them cover:
/// Link gets from the one end to the other, or to the check, without it, for no
/// more. None while a rule changed by hand doesn't read.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_covered_drafts(
    app: AppHandle,
    mut drafts: DevDrafts,
) -> Res<Option<DevCovered>> {
    blocking(move || {
        let logic = app.state::<DevLogics>().book()?;
        let changed = (drafts.links.iter_mut().filter(|d| d.kept))
            .map(|d| (d.at.leaf.as_str(), &mut d.needs))
            .chain(
                (drafts.checks.iter_mut())
                    .filter(|d| d.kept)
                    .map(DevFetchDraft::rule),
            );
        for (leaf, needs) in changed {
            let place = place_folder(leaf).unwrap_or_default();
            let Ok(read) = rule_box::check(&logic.book, place, needs) else {
                return Ok(None);
            };
            *needs = read;
        }
        let links = links(&drafts.links)?;
        let kept: Vec<bool> = drafts.links.iter().map(|d| d.kept).collect();
        let own: Vec<bool> = drafts.checks.iter().map(|d| d.kept).collect();
        let book = &logic.book;
        Ok(Some(DevCovered {
            checks: fetches_covered(book, &links, &checks(&drafts.checks)?, &own)?,
            links: covered(book, &links, &kept)?,
        }))
    })
    .await
}

/// Saves `drafts`, each a guess until it's reviewed, kept to undo as one.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_save_drafts(app: AppHandle, drafts: DevDrafts) -> Res<DevTurn> {
    blocking(move || {
        let edit = LinkEdit::Draft(&links(&drafts.links)?, &checks(&drafts.checks)?);
        relink(&app, &edit)
    })
    .await
}

#[cfg(test)]
mod tests {
    use zootr_derive::map::ground::Past;
    use zootr_logic::rules::rooms::{MAIN, Point};

    use super::*;

    fn square([x, z]: [f32; 2]) -> Part {
        Part {
            key: MAIN,
            at: Point([x + 5.0, 0.0, z + 5.0]),
            why: String::new(),
            region: None,
            evidence: vec![],
            outline: vec![vec![
                [x, z],
                [x + 10.0, z],
                [x + 10.0, z + 10.0],
                [x, z + 10.0],
            ]],
            heights: vec![],
            floor: None,
            other_age: None,
            origin: Default::default(),
        }
    }

    fn way(leave: [f32; 3], land: [f32; 3], far: f32) -> Way {
        Way {
            from: 0,
            to: 1,
            via: Via::Jump,
            leave,
            land,
            far,
            needs: "always".into(),
            past: vec![],
        }
    }

    /// A walk's arrow is long enough to see, and a jump's spans its gap.
    #[test]
    fn an_arrow_reaches_into_both_zones() {
        let (a, b) = (square([0.0, 0.0]), square([10.0, 0.0]));
        let walk = way([10.0, 0.0, 5.0], [10.0, 0.0, 5.0], 0.0);
        assert_eq!(ends(&walk, &a, &b), [[8.5, 5.0], [11.5, 5.0]]);
        let b = square([14.0, 0.0]);
        let jump = way([10.0, 0.0, 5.0], [14.0, -1.0, 5.0], 4.0);
        assert_eq!(ends(&jump, &a, &b), [[10.0, 5.0], [14.0, 5.0]]);
        assert_eq!(said(&jump), "Drafted: jump, 4.0 m across, 1.0 m down");
        let b = square([60.0, 0.0]);
        let ride = Way {
            via: Via::Ride,
            ..way([2.0, 0.0, 5.0], [61.0, 9.0, 5.0], 0.7)
        };
        assert_eq!(ends(&ride, &a, &b), [[2.0, 5.0], [61.0, 5.0]]);
        assert_eq!(said(&ride), "Drafted: ride, 0.7 m off the leaf, 9.0 m up");
    }

    /// What a rule clears is named: an invisible wall can't be seen.
    #[test]
    fn a_note_names_what_is_in_the_way() {
        let past = |wall| Past {
            hash: 1,
            name: "Rock".into(),
            wall,
        };
        let walk = Way {
            via: Via::Walk,
            past: vec![past(false), past(true)],
            ..way([0.0; 3], [0.0; 3], 0.0)
        };
        assert_eq!(
            said(&walk),
            "Drafted: walk, past Rock, past the invisible wall that goes with Rock"
        );
    }
}
