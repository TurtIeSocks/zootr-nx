//! A dog's first greeting: it counts as found, and in a Dog Hunt the counter
//! shows how many are. The strays share one greeting, so each copy starts it
//! by an event of its own. Richard has one already.

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc, EventKind, Flowchart};
use ounce_romfs::{ActorPack, pack_path};
use zootr_ids::dogs::Dog;

use crate::actors::{CopyFile, TABLE, bytes, component, path_of, renamed, with_ref};
use crate::flows::{self, Bools, Rewrites, string};
use crate::grant::Models;
use crate::hunt::dog::DOG;
use crate::known::{actor, entry, field, flow};
use crate::rsdb;

/// Richard's own greeting, for his first one to call.
const RICHARD: &str = "Rando_RichardGreets";

/// `dog`'s own greeting.
fn event(dog: Dog) -> String {
    format!("{}_Follow_Rando_{}", flow::ANIMAL_DOG, dog.mark() as char)
}

/// What a first greeting adds to a flow.
pub(super) struct Counts<'a> {
    bools: Bools,
    /// The counter, in a hunt.
    models: Option<Models<'a>>,
}

impl<'a> Counts<'a> {
    pub fn load(rewrites: &Rewrites, models: Option<Models<'a>>) -> Result<Self> {
        let asks = rewrites.flow(actor::NPC_HYLIA_052_CHILD.flow())?;
        let bools = Bools::load(&asks)?;
        Ok(Self { bools, models })
    }

    /// `dog` counts as found. Returns the first event.
    pub fn mark(&self, flow: &mut Flowchart, dog: Dog) -> Result<u16> {
        let models = self.models.as_ref();
        let counted = models.map(|models| models.count(flow, string(DOG), None));
        self.bools
            .set(flow, string(&dog.found()), counted.transpose()?)
    }

    /// A first greeting of `dog`: `greets`, an entry of `flow`, then it
    /// counts. A greeting hides the counter, so it waits for the end.
    fn first(&self, flow: &mut Flowchart, dog: Dog, greets: &str) -> Result<u16> {
        let next = Some(self.mark(flow, dog)?);
        Ok(flow.push(EventKind::SubFlow {
            next,
            params: vec![],
            flowchart: String::new(),
            entry_point: greets.into(),
        }))
    }

    /// Each of `dogs` gets its own way into the strays' greeting, which marks
    /// it the first time.
    pub fn strays(&self, flow: &mut Flowchart, dogs: impl Iterator<Item = Dog>) -> Result<()> {
        let greets = flow.start(entry::INCORRECT)?;
        for dog in dogs {
            let first = self.first(flow, dog, entry::INCORRECT)?;
            let first = (self.bools).ask(flow, string(&dog.found()), greets, first)?;
            flow.add_entry(event(dog), first)?;
        }
        Ok(())
    }

    /// Richard, missing in the Market, counts after his own greeting:
    /// `missing` is the BoolExp true until then.
    pub fn richard(&self, flow: &mut Flowchart, missing: &str) -> Result<()> {
        let greets = flow.start(entry::CORRECT)?;
        flow.add_entry(RICHARD, greets)?;
        let first = self.first(flow, Dog::Richard, RICHARD)?;
        let is = flows::Model::first(flow, flows::IS_EXP)?;
        let missing = [(flows::GAME_DATA, string(missing))];
        let first = is.ask(flow, missing, first, greets)?;
        flow.set_start(entry::CORRECT, Some(first))
    }
}

/// The event rows of [`Counts::strays`].
pub(super) fn events(dogs: impl Iterator<Item = Dog>, events: &mut rsdb::Events) -> Result<()> {
    for dog in dogs {
        events.copy(&event(dog), flow::ANIMAL_DOG_FOLLOW_INCORRECT)?;
    }
    Ok(())
}

/// `own`, the ActorParam of `dog`'s copy of `host`, greets by the dog's own
/// event. Returns the files that say so.
pub(super) fn greets(host: &ActorPack, dog: Dog, own: &mut CopyFile) -> Result<[CopyFile; 2]> {
    let doc = |path: &str| BymlDoc::parse(bytes(host, path)?);
    let table_at = path_of(host, TABLE)?;
    let mut table = doc(&table_at)?;
    let map = table.root.as_map()?.clone();
    let param_at = component(&map, field::DOG_PARAM).context("no DogParam")?;
    let param_at = pack_path(&param_at);
    let mut param = doc(&param_at)?;
    let greets = (param.root.as_mut_map()?).get_mut(field::FOLLOW_EVENT_NAME.get());
    let greets = greets.context("no greeting")?;
    let new = (greets.as_string()?).replace(flow::ANIMAL_DOG_FOLLOW_INCORRECT.get(), &event(dog));
    *greets = Byml::from(new.as_str());
    let [own_table, own_param] = [&table_at, &param_at].map(|at| renamed(at, &dog.copy()));
    table.root = Byml::Map(with_ref(&map, field::DOG_PARAM, &own_param)?);
    own.doc.root = Byml::Map(with_ref(own.doc.root.as_map()?, TABLE, &own_table)?);
    let file = |path, doc, like| CopyFile { path, doc, like };
    Ok([
        file(own_table, table, table_at),
        file(own_param, param, param_at),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flows::{GAME_DATA, GRANT, SET_BOOL, only, running, running_on};
    use zootr_content::notice::POPUP;

    /// `flow` from its start `from`, down each question's `case`.
    fn runs(flow: &Flowchart, from: &str, case: u32) -> Vec<u16> {
        let mut at = Some(flow.start(from).unwrap());
        let mut ran = vec![];
        while let Some(e) = at {
            ran.push(e);
            let kind = &flow.events[e as usize].kind;
            at = match kind {
                EventKind::Switch { .. } => kind.case(case),
                EventKind::Fork { join, .. } => Some(*join),
                _ => flow.next(e),
            };
        }
        ran
    }

    /// The dogs' flow, with `dogs` greeted in it, and Richard.
    fn greeted(hunt: bool, dogs: &[Dog]) -> Option<Flowchart> {
        let romfs = crate::game::dev_dump()?;
        let mut rewrites = Rewrites::new(&romfs);
        let charts = Models::load(&romfs).unwrap();
        let models = hunt.then(|| Models::of(charts.each_ref()).unwrap());
        let counts = Counts::load(&rewrites, models).unwrap();
        rewrites
            .edit(flow::ANIMAL_DOG, |flow| {
                counts.strays(flow, dogs.iter().copied())?;
                counts.richard(flow, "FakeMissing")
            })
            .unwrap();
        Some(rewrites.flow(flow::ANIMAL_DOG).unwrap())
    }

    #[test]
    fn a_dog_counts_once_and_greets_the_same_after() {
        let dogs = [Dog::Mochi, Dog::Noodle];
        let Some(flow) = greeted(true, &dogs) else {
            return;
        };
        let greets = flow.start(entry::INCORRECT).unwrap();
        let calls = flows::calls(&flow, entry::INCORRECT);
        for dog in dogs {
            let first = runs(&flow, &event(dog), EventKind::NO);
            let again = runs(&flow, &event(dog), EventKind::YES);
            let marks = running_on(&flow, SET_BOOL, GAME_DATA, &dog.found());
            let marks = flows::one(&flow, marks, "marks").unwrap();
            let count = |ran: &[u16], what| {
                let all = running(&flow, what);
                ran.iter().filter(|e| all.contains(e)).count()
            };
            assert!(first.contains(&marks) && !again.contains(&marks), "{dog}");
            assert_eq!([GRANT, POPUP].map(|w| count(&first, w)), [1, 1], "{dog}");
            assert_eq!([GRANT, POPUP].map(|w| count(&again, w)), [0, 0], "{dog}");
            // He greets first: the counter is hidden until he has.
            assert!(calls.contains(&first[1]) && first[2] == marks, "{dog}");
            assert_eq!(again[1], greets, "{dog}");
        }
        assert_eq!(running(&flow, GRANT).len(), 3);
        let richard = runs(&flow, entry::CORRECT, EventKind::YES);
        assert!(flows::calls(&flow, RICHARD).contains(&richard[1]));
        assert_eq!(
            runs(&flow, entry::CORRECT, EventKind::NO)[1..],
            runs(&flow, RICHARD, EventKind::NO)
        );
    }

    #[test]
    fn without_a_hunt_nothing_is_counted() {
        let Some(flow) = greeted(false, &[Dog::Mochi]) else {
            return;
        };
        assert!(only(&flow, GRANT).is_err() && only(&flow, POPUP).is_err());
        let marks = running_on(&flow, SET_BOOL, GAME_DATA, &Dog::Mochi.found());
        assert_eq!(marks.len(), 1);
    }
}
