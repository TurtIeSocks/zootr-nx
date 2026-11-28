//! A chest that changes size keeps its get event, and Mido's chests' event
//! runs the small chest flow: it sets a Navi flag, then the small chest's
//! get. The big chest plays none of that flow's lid animations, so a grown
//! one stood shut through the get and opened after it. Each small chest
//! flow event a placement names gets a twin in the big chest flow: the same
//! setters, then the big chest's `Success`. A chest that grew names the
//! twin.

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{Byml, EventKind, Flowchart, Link, Romfs};

use crate::checks::{self, DYNAMIC, GYAML, Size, str_field};
use crate::chest_levels::{self, Base};
use crate::flows::{self, Model, Rewrites};
use crate::known::{actor, field, flow};
use crate::rsdb::{self, Events, Runs};

/// The big chest flow, and the small one each twin stands in for.
const BIG: &crate::known::Name = flow::SY_TREASUREBOX;
const SMALL: &crate::known::Name = flow::SY_TREASUREBOX_SMALL;

/// The big chest flow's twin of `base`: its event, and the entry it runs.
/// Named for its base's entry, so it's a `Success_` entry too
/// ([`chest_levels::bases`]).
fn twin(base: &Base) -> String {
    format!("{}_Zootr_Big", base.entry)
}

/// The small chest flow events placements name, besides its default.
pub struct Twins(Vec<Base>);

impl Twins {
    pub fn load(romfs: &Romfs) -> Result<Self> {
        let small = |b: &Base| b.flow == **SMALL && b.entry != **flow::SUCCESS;
        let bases = chest_levels::bases(&rsdb::events(romfs)?);
        Ok(Self(bases.into_iter().filter(small).collect()))
    }

    /// What each twin runs, as [`rsdb::events`] lists it.
    pub fn runs(&self) -> impl Iterator<Item = (String, Runs)> + '_ {
        self.0.iter().map(|b| {
            let name = twin(b);
            (name.clone(), (BIG.get().to_owned(), Some(name)))
        })
    }

    /// Add each twin's entry to the big chest flow: its base's setters, then
    /// the big chest's `Success`.
    pub fn write(&self, romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
        if self.0.is_empty() {
            return Ok(());
        }
        let small = flows::timeline(romfs, SMALL)?;
        for base in &self.0 {
            let setters = setters(&small, &base.entry)?;
            flows::edit(romfs, rewrites, BIG, |f| entry(f, &twin(base), &setters))
                .with_context(|| format!("{}'s twin", base.event))?;
        }
        Ok(())
    }

    /// Add each twin's event row, like the big chest's own get event's.
    pub fn events(&self, romfs: &Romfs, events: &mut Events) -> Result<()> {
        if self.0.is_empty() {
            return Ok(());
        }
        let big = chest_levels::default(romfs, actor::OBJ_T_BOX_A_02, &mut Default::default())?;
        let like = big.context("the big chest names no get event")?;
        for base in &self.0 {
            events.copy(&twin(base), &like)?;
        }
        Ok(())
    }

    /// Name, as the get event of each chest in `root` bigger than small,
    /// the twin of the small chest event it names. Run after resizing.
    /// Returns how many were named.
    pub fn name(&self, root: &mut Byml) -> Result<usize> {
        let mut named = 0;
        for actor in checks::actors_mut(root)? {
            let size = str_field(actor, GYAML).and_then(checks::size_of);
            if size.is_none_or(|s| s == Size::Small) {
                continue;
            }
            let Some(dynamic) = actor.as_mut_map()?.get_mut(DYNAMIC) else {
                continue;
            };
            let event = str_field(dynamic, field::GET_EVENT_NAME);
            let Some(base) = self.0.iter().find(|b| Some(b.event.as_str()) == event) else {
                continue;
            };
            let name = Byml::String(twin(base).into());
            (dynamic.as_mut_map()?).insert(field::GET_EVENT_NAME.get().into(), name);
            named += 1;
        }
        Ok(named)
    }
}

/// The setters small chest flow `f`'s `entry` runs before its call to
/// `Success_`.
fn setters(f: &Flowchart, entry: &str) -> Result<Vec<Model>> {
    let at = f.entry_points.iter().find(|e| e.name == entry);
    let mut next = at.with_context(|| format!("no entry {entry}"))?.main;
    let mut setters = Vec::new();
    while let Some(e) = next {
        match &f.events[e as usize].kind {
            EventKind::Action { next: n, .. } => {
                setters.push(flows::model(f, flows::SET_BOOL, e)?);
                next = *n;
            }
            EventKind::SubFlow { entry_point, .. } if *entry_point == **flow::SUCCESS_ => {
                return Ok(setters);
            }
            _ => bail!("{entry} runs event {e} before its get, not a setter"),
        }
    }
    bail!("{entry} never calls {}", flow::SUCCESS_.get())
}

/// Add to big chest flow `f` entry `name`: `setters`, then a copy of
/// `Success`.
fn entry(f: &mut Flowchart, name: &str, setters: &[Model]) -> Result<()> {
    flows::copy_entry(f, flow::SUCCESS, name)?;
    let at = f.entry_points.iter().position(|e| e.name == name);
    let at = at.context("the copy has no entry")?;
    for setter in setters.iter().rev() {
        let (actor, action) = f.action(&setter.actor, setter.name);
        let next = f.entry_points[at].main;
        let set = f.push(EventKind::Action {
            next,
            actor,
            action,
            params: setter.params.clone(),
        });
        f.link(Link::Entry(at), Some(set))?;
    }
    ensure!(!setters.is_empty(), "{name} sets nothing");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::item;

    fn twins(romfs: &Romfs) -> Twins {
        Twins::load(romfs).unwrap()
    }

    #[test]
    fn mido_s_event_is_the_one_twin() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let twins = twins(&romfs);
        assert_eq!(twins.0.len(), 1, "{:?}", twins.0);
        assert!(twins.0[0].entry.starts_with(flow::SUCCESS_.get()));
    }

    #[test]
    fn a_twin_sets_mido_s_flag_then_gets_by_the_big_chest() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let twins = twins(&romfs);
        let mut rewrites = Rewrites::default();
        twins.write(&romfs, &mut rewrites).unwrap();
        let small = flows::timeline(&romfs, SMALL).unwrap();
        let wanted = setters(&small, &twins.0[0].entry).unwrap();
        let big = flows::current(&romfs, &rewrites, BIG).unwrap();
        let name = twin(&twins.0[0]);
        let got = setters(&big, &name).unwrap();
        assert_eq!(got.len(), wanted.len());
        for (g, w) in got.iter().zip(&wanted) {
            assert_eq!(g.params, w.params);
        }
        let reached = flows::reachable(&big, &name).unwrap();
        let calls_success_ = reached.iter().any(|&e| {
            matches!(&big.events[e as usize].kind,
                EventKind::SubFlow { entry_point, .. } if *entry_point == **flow::SUCCESS_)
        });
        assert!(calls_success_, "{name} never gets");
    }

    #[test]
    fn each_twin_has_its_event_rows() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let twins = twins(&romfs);
        let mut events = Events::load(&romfs).unwrap();
        twins.events(&romfs, &mut events).unwrap();
        let rows = events.runs();
        for (name, runs) in twins.runs() {
            assert_eq!(rows.get(&name), Some(&runs), "{name}");
        }
    }

    /// A placed chest of `gyaml` running `event`.
    fn chest(gyaml: &str, event: &str) -> Byml {
        let dynamic = Byml::from_iter([
            (checks::DROP_ACTOR.get(), Byml::from(item::HOOKSHOT.get())),
            (field::GET_EVENT_NAME.get(), Byml::from(event)),
        ]);
        Byml::from_iter([(GYAML, gyaml.into()), (DYNAMIC, dynamic)])
    }

    #[test]
    fn only_a_grown_chest_names_the_twin() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let twins = twins(&romfs);
        let mido = twins.0[0].event.clone();
        let grown = twin(&twins.0[0]);
        let mut root = Byml::from_iter([(
            "Actors",
            Byml::from(vec![
                chest(actor::OBJ_T_BOX_A_01, &mido),
                chest(actor::OBJ_T_BOX_A_02, &mido),
                chest(actor::OBJ_T_BOX_A_03_NO_BAKE, &mido),
                chest(actor::OBJ_T_BOX_A_02, "FakeScene_Open"),
            ]),
        )]);
        assert_eq!(twins.name(&mut root).unwrap(), 2);
        let actors = checks::actors_mut(&mut root).unwrap();
        let named: Vec<&str> = (actors.iter())
            .map(|a| str_field(&a.as_map().unwrap()[DYNAMIC], field::GET_EVENT_NAME).unwrap())
            .collect();
        assert_eq!(named, [mido.as_str(), &grown, &grown, "FakeScene_Open"]);
    }
}
