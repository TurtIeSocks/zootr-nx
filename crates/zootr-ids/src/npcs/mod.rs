//! The people whose souls a seed can shuffle (NPC souls spec): each one's
//! soul, the pick that puts it in the pool, and what rests on them, which
//! logic asks the soul for.

use oot_api::{Ability, Check};

use crate::joined::{alone, joined};
use crate::known::{ActorName, ItemName};
use crate::settings::{NewGame, NpcSouls, Setting};
use crate::vocab::{Event, Item};

mod crowds;
mod games;
mod merchants;
mod quests;
mod story;

/// One person, or several who share a soul.
#[derive(Clone, Copy)]
pub struct Npc {
    /// Their soul, as the rules and a starting inventory call it.
    pub item: Item,
    /// Their soul's actor.
    pub actor: &'static ItemName,
    /// Them, as their soul shows them.
    pub shown: &'static ActorName,
    /// Their soul, as the item list calls it.
    pub english: &'static str,
    /// Who their soul's get says it wakes.
    pub wakes: &'static str,
    /// The first pick that shuffles it.
    pub since: NpcSouls,
    /// The rule word that asks for it.
    pub word: Ability,
    /// What Link gets from them, or from a scene they're in. A way they
    /// stand in asks [`Self::word`] on its own link.
    pub rests: &'static [Rests],
}

/// Something that rests on a person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rests {
    pub what: What,
    /// The preset that hands it over or skips it, soul or none.
    pub unless: Option<Setting>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Check(Check),
    /// The vanilla source of an item, while its check isn't dealt.
    Item(Item),
    /// The story event's source.
    Event(Event),
}

impl What {
    /// What its source gives, as a rule file's entry holds it.
    pub fn id(self) -> Option<String> {
        match self {
            Self::Check(_) => None,
            Self::Item(item) => item.held().map(|a| a.get().to_owned()),
            Self::Event(event) => Some(event.id()),
        }
    }
}

const fn check(check: Check) -> Rests {
    Rests::of(What::Check(check))
}

const fn item(item: Item) -> Rests {
    Rests::of(What::Item(item))
}

const fn event(event: Event) -> Rests {
    Rests::of(What::Event(event))
}

impl Rests {
    const fn of(what: What) -> Self {
        Self { what, unless: None }
    }

    /// This, but for a seed with `preset` on.
    const fn unless(self, preset: Setting) -> Self {
        Self {
            unless: Some(preset),
            ..self
        }
    }

    /// The rule that asks `word` for it.
    pub fn needs(&self, word: Ability) -> String {
        match self.unless {
            Some(preset) => format!("setting:{preset} or {word}"),
            None => word.to_string(),
        }
    }
}

/// How many people have a soul.
pub const COUNT: usize = NPCS.len();

/// Everyone with a soul, in the order the tracker lists them: a pick's own
/// people after the last one's.
pub const NPCS: [Npc; 64] = {
    let quests: [Npc; 32] = joined(&story::PEOPLE, &quests::PEOPLE);
    let games: [Npc; 39] = joined(&quests, &games::PEOPLE);
    let merchants: [Npc; 51] = joined(&games, &merchants::PEOPLE);
    joined(&merchants, &crowds::PEOPLE)
};

/// Each soul's actor, in [`NPCS`]' order.
pub const ACTORS: [&ItemName; COUNT] = {
    let mut actors = [NPCS[0].actor; COUNT];
    let mut i = 0;
    while i < COUNT {
        actors[i] = NPCS[i].actor;
        i += 1;
    }
    actors
};

/// [`ACTORS`] as each soul's only tier.
pub static TIERS: [[&ItemName; 1]; COUNT] = alone(ACTORS);

impl Npc {
    /// Whether `pick` shuffles their soul.
    pub fn shuffled(&self, pick: NpcSouls) -> bool {
        self.since as u8 <= pick as u8
    }
}

/// The people whose souls `new_game` shuffles.
pub fn waiting(new_game: &NewGame) -> impl Iterator<Item = &'static Npc> + use<> {
    let pick = new_game.npc_souls;
    NPCS.iter().filter(move |n| n.shuffled(pick))
}

/// Whoever `item` is the soul of.
pub fn woken_by(item: &ItemName) -> Option<&'static Npc> {
    NPCS.iter().find(|n| n.actor == item)
}

/// What the item list calls the soul `item`.
pub fn english(item: &ItemName) -> Option<&'static str> {
    woken_by(item).map(|n| n.english)
}

/// Whether `item` is a person's soul.
pub fn is_soul(item: &ItemName) -> bool {
    woken_by(item).is_some()
}

/// Everyone the check `hash` rests on, each with how.
pub fn behind_check(hash: u64) -> impl Iterator<Item = (&'static Npc, &'static Rests)> {
    behind(move |what| matches!(what, What::Check(c) if c.hash() == hash))
}

/// Everyone the vanilla source of `id` rests on, each with how: an item's
/// actor, or an event's id.
pub fn behind_source(id: &str) -> impl Iterator<Item = (&'static Npc, &'static Rests)> {
    behind(move |what| what.id().as_deref() == Some(id))
}

fn behind(is: impl Fn(What) -> bool) -> impl Iterator<Item = (&'static Npc, &'static Rests)> {
    let rests = |n: &'static Npc| n.rests.iter().map(move |r| (n, r));
    NPCS.iter().flat_map(rests).filter(move |(_, r)| is(r.what))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn no_two_souls_share_a_name() {
        let names: BTreeSet<&str> = (NPCS.iter())
            .flat_map(|n| {
                [
                    n.item.word(),
                    n.actor.get(),
                    n.english,
                    n.wakes,
                    n.word.word(),
                ]
            })
            .collect();
        assert_eq!(names.len(), 5 * COUNT);
    }

    #[test]
    fn the_rules_ask_for_the_soul_each_person_has() {
        for n in &NPCS {
            assert_eq!(n.item.held(), Some(n.actor), "{}", n.item);
            let slug = n.item.word().trim_end_matches("-soul");
            assert_eq!(n.word.word(), format!("soul-{slug}"));
        }
    }

    #[test]
    fn off_shuffles_nobody_and_each_pick_keeps_the_last_ones() {
        let picked = |pick| NPCS.iter().filter(|n| n.shuffled(pick)).count();
        assert_eq!(picked(NpcSouls::Off), 0);
        assert_eq!(picked(NpcSouls::Story), 13);
        assert_eq!(picked(NpcSouls::Quests), 32);
        assert_eq!(picked(NpcSouls::Games), 39);
        assert_eq!(picked(NpcSouls::Merchants), 51);
        assert_eq!(picked(NpcSouls::All), 64);
    }

    #[test]
    fn nothing_rests_on_a_person_twice() {
        for n in &NPCS {
            let twice = |r: &Rests| n.rests.iter().filter(|o| o.what == r.what).count() > 1;
            assert!(!n.rests.iter().any(twice), "{}", n.english);
        }
    }
}
