//! The dogs whose souls are shuffled (dogs spec). Until Link holds a dog's,
//! its statue ([`crate::statues`]) stands where it would, at the hours it
//! would be out.

use anyhow::{Context, Result};
use oot_api::Placement;
use ounce_formats::ainb::{File, Value};
use ounce_formats::murmur3;
use ounce_romfs::ModBuilder;
use zootr_ids::dogs::{Dog, RICHARDS_PLACES};
use zootr_logic::dog_spots;

use super::{Dogs, place, richard};
use crate::gamedata::Op;
use crate::graphs::{link_from, logic};
use crate::known::{ModuleName, Name, field, map, module};
use crate::settings::NewGame;
use crate::shows::{and, not};
use crate::statues::{self, Person, When};

/// The Bool true at the hours the Market's dogs are out, which no BoolExp
/// can work out: only a graph reads the clock.
const OUT: &str = "Rando_DogsOut";

/// From when to when, in hours, as the strays' schedule has them.
const HOURS: [i32; 2] = [21, 5];

/// A graph of the Market's that sets a Bool by the hour, for the man who
/// runs there. It's always running.
const CLOCK: &ModuleName = module::HRL_MARKET_CHILD_RUNNING_NPC_PREFAB_ECDC;

impl Dogs {
    /// Each dog `new_game` holds back, wherever a map places it.
    pub fn people(&self, new_game: &NewGame) -> Vec<Person> {
        let one = |&dog: &Dog| {
            let mut there = match self.roam {
                true => self.roaming(dog),
                false => self.in_the_market(dog),
            };
            if dog == Dog::Richard {
                let home = Placement::MarketRichardAtHome.hash();
                there.push((home, stone(not(self.lost()))));
            }
            let who = (dog.host(), dog.soul().actor);
            let person = move |(hash, when)| {
                let person = statues::placed(new_game, hash, who)?;
                Some(person.waiting(when))
            };
            there.into_iter().filter_map(person)
        };
        Dog::ALL.iter().flat_map(one).collect()
    }

    /// Whether the seed keeps [`OUT`]: roaming dogs are out all day.
    fn timed(&self) -> bool {
        self.souls && !self.roam
    }

    /// The Bools the seed adds that every load clears.
    pub fn cleared_flags(&self) -> Vec<String> {
        self.timed().then(|| OUT.to_owned()).into_iter().collect()
    }

    /// Keeps [`OUT`] by the clock.
    pub(super) fn keep_hours(&self, builder: &mut ModBuilder) -> Result<()> {
        if !self.timed() {
            return Ok(());
        }
        let rel = logic(CLOCK);
        let new = clocked(&builder.read(&rel)?).with_context(|| rel.clone())?;
        builder.write(&rel, &new)
    }

    /// Whether Richard is missing: the gate is open, and he isn't home yet.
    fn lost(&self) -> Vec<Op> {
        richard::lost(&self.gate)
    }

    /// Whether the game has Richard in its place `n` tonight.
    fn drawn(&self, n: usize) -> Vec<Op> {
        and(flag(richard::APPEARS[n]), self.lost())
    }

    /// Whether `dog` is a stray left out tonight for Richard.
    fn left_out(&self, dog: Dog) -> Option<Vec<Op>> {
        let n = richard::LEFT_OUT.iter().position(|d| *d == dog)?;
        (!self.hunt).then(|| self.drawn(n))
    }

    fn in_the_market(&self, dog: Dog) -> Vec<(u64, When)> {
        let when = |more: Option<Vec<Op>>| stone(more.into_iter().fold(flag(OUT), and));
        match dog.stray() {
            Some(stray) => vec![(stray.placed.hash(), when(self.left_out(dog).map(not)))],
            None => (RICHARDS_PLACES.iter().enumerate())
                .map(|(n, place)| (place.hash(), when(Some(self.drawn(n)))))
                .collect(),
        }
    }

    fn roaming(&self, dog: Dog) -> Vec<(u64, When)> {
        let stands = self.spots.get(&dog).into_iter().flat_map(|s| &s.stands);
        let maps = stands.filter_map(|s| Some(dog_spots::place(s).ok()?.0));
        // The Market's own of a stray is the game's.
        let (own, ours): (Vec<_>, Vec<_>) =
            maps.partition(|m| *m == *map::MARKET_CHILD && dog.stray().is_some());
        let mut there = vec![];
        if let Some(stray) = dog.stray().filter(|_| !own.is_empty()) {
            let out = self.left_out(dog);
            let out = out.map(|out| not(and(out, flag(&Dog::Richard.found()))));
            there.push((stray.placed.hash(), stone(out.unwrap_or_default())));
        }
        if !ours.is_empty() {
            let both = match dog {
                Dog::Richard => and(flag(&self.gate), not(flag(&Dog::Richard.found()))),
                _ => vec![],
            };
            let when = When {
                both,
                stone: vec![],
            };
            there.push((place::placed_as(dog), when));
        }
        there
    }
}

fn stone(stone: Vec<Op>) -> When {
    When {
        stone,
        ..When::default()
    }
}

fn flag(name: &str) -> Vec<Op> {
    vec![Op::Bool(murmur3(name))]
}

/// `module`, [`CLOCK`]'s, also setting [`OUT`]: its own chain once more, from
/// the hours to the Bool, for [`HOURS`].
fn clocked(module: &[u8]) -> Result<Vec<u8>> {
    let mut f = File::parse(module)?;
    let g = f.graph()?;
    let at = |class: &Name| f.find(class).with_context(|| format!("no {class}"));
    let hours = at(field::OPERATE_IS_IN_TIME_RANGE)?;
    let (all, ..) = link_from(&g, hours, field::BOOL)?;
    let sets = [
        at(field::TRIGGER_GAME_DATA_SET_BOOL_TRUE)?,
        at(field::TRIGGER_GAME_DATA_SET_BOOL_FALSE)?,
    ];
    let ours = f.duplicate(hours)?;
    for (name, hour) in [field::HOUR_A, field::HOUR_C].into_iter().zip(HOURS) {
        f.set_input(ours, name, &Value::Int(hour))?;
    }
    let all = (all, f.duplicate_reading(all, (hours, ours))?);
    for set in sets {
        let set = f.duplicate_reading(set, all)?;
        f.set_value(set, field::GAME_DATA_NAME_BOOL, OUT)?;
    }
    f.to_bytes()
}

#[cfg(test)]
mod tests {
    use ounce_formats::ainb::{Graph, check};

    use super::*;
    use crate::game::dev_dump;
    use crate::settings::{self, Setting, Words};

    #[test]
    fn the_market_says_when_its_dogs_are_out() {
        let Some(romfs) = dev_dump() else { return };
        let was = romfs.read(&logic(CLOCK)).unwrap();
        let module = clocked(&was).unwrap();
        check(&module).unwrap();
        let (was, g) = (Graph::parse(&was).unwrap(), Graph::parse(&module).unwrap());
        assert_eq!(g.nodes.len(), was.nodes.len() + 4);
        let from = |n: usize, input: &Name| {
            let [one] = &g.nodes[n].input(input).unwrap().sources[..] else {
                panic!("#{n} reads no one node");
            };
            (one.node, one.output.clone())
        };
        for (class, side) in [
            (field::TRIGGER_GAME_DATA_SET_BOOL_TRUE, field::TRUE),
            (field::TRIGGER_GAME_DATA_SET_BOOL_FALSE, field::FALSE),
        ] {
            let named = (class, field::GAME_DATA_NAME_BOOL);
            let sets = crate::graphs::node(&g, named, OUT).unwrap();
            let (all, output) = from(sets, field::IS_DRIVE);
            assert_eq!(output, side.get());
            let (hours, _) = from(all, field::BOOL_MULTI);
            let hour = |name| g.nodes[hours].input(name).unwrap().value.clone();
            assert_eq!(
                [hour(field::HOUR_A), hour(field::HOUR_C)],
                HOURS.map(Value::Int)
            );
        }
    }

    fn people(new_game: NewGame) -> Vec<Person> {
        Dogs::of(vec![], &new_game).people(&new_game)
    }

    #[test]
    fn each_dog_waits_wherever_its_placed() {
        assert!(people(NewGame::default()).is_empty());
        let on = Words::of([Setting::DogSouls]);
        // The 11 strays, Richard's three places and his owner's side.
        let vanilla = NewGame {
            on: on.clone(),
            ..NewGame::default()
        };
        assert_eq!(people(vanilla).len(), 15);
        for seed in 0..5 {
            let anywhere = NewGame {
                dogs: settings::Dogs::Anywhere,
                on: on.clone(),
                seed,
                ..NewGame::default()
            };
            let dogs = Dogs::of(vec![], &anywhere);
            assert!(dogs.cleared_flags().is_empty());
            assert!(people(anywhere).len() > Dog::ALL.len());
        }
    }
}
