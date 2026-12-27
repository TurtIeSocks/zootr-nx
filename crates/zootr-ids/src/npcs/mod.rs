//! The people whose souls a seed can shuffle (NPC souls spec): each one's
//! soul, the group whose setting puts it in the pool, and what rests on them, which
//! logic asks the soul for.

use oot_api::{Ability, Check};

use crate::joined::{alone, joined};
use crate::known::{ActorName, ItemName};
use crate::settings::{NewGame, Setting};
use crate::vocab::{Event, Item};

mod crowds;
mod games;
mod merchants;
mod quests;
mod story;

/// The people whose souls one setting shuffles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    /// The people the story meets.
    Story,
    /// Those with a quest or a trade of their own.
    Quests,
    /// Those with a game to play.
    Games,
    /// Those who sell.
    Merchants,
    /// Everyone else.
    Others,
}

impl Group {
    /// Every group, in [`NPCS`]' order.
    pub const ALL: [Self; 5] = [
        Self::Story,
        Self::Quests,
        Self::Games,
        Self::Merchants,
        Self::Others,
    ];

    /// The toggle that puts its people's souls in the pool.
    pub const fn setting(self) -> Setting {
        match self {
            Self::Story => Setting::NpcSoulsStory,
            Self::Quests => Setting::NpcSoulsQuests,
            Self::Games => Setting::NpcSoulsGames,
            Self::Merchants => Setting::NpcSoulsMerchants,
            Self::Others => Setting::NpcSoulsOthers,
        }
    }
}

/// Each group's setting, in [`Group::ALL`]'s order.
pub const SETTINGS: [Setting; Group::ALL.len()] = {
    let mut settings = [Group::ALL[0].setting(); Group::ALL.len()];
    let mut i = 0;
    while i < settings.len() {
        settings[i] = Group::ALL[i].setting();
        i += 1;
    }
    settings
};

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
    /// The group they're shuffled with.
    pub group: Group,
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

/// Everyone with a soul, in the order the tracker lists them: group by
/// group.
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
    /// Whether `new_game` shuffles their soul.
    pub fn shuffled(&self, new_game: &NewGame) -> bool {
        new_game.on.has(self.group.setting())
    }
}

/// The people whose souls `new_game` shuffles.
pub fn waiting(new_game: &NewGame) -> impl Iterator<Item = &'static Npc> + use<'_> {
    NPCS.iter().filter(|n| n.shuffled(new_game))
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
    use crate::settings::Words;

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
    fn each_setting_shuffles_its_own_group_alone() {
        let picked = |groups: &[Group]| {
            let new_game = NewGame {
                on: Words::of(groups.iter().map(|g| g.setting())),
                ..Default::default()
            };
            waiting(&new_game).map(|n| n.group).collect::<Vec<_>>()
        };
        assert!(picked(&[]).is_empty());
        for (group, count) in Group::ALL.into_iter().zip([13, 19, 7, 12, 13]) {
            assert_eq!(picked(&[group]), vec![group; count]);
        }
        let apart = picked(&[Group::Story, Group::Merchants]);
        assert_eq!(apart.len(), 13 + 12);
        assert_eq!(picked(&Group::ALL).len(), COUNT);
    }

    #[test]
    fn nothing_rests_on_a_person_twice() {
        for n in &NPCS {
            let twice = |r: &Rests| n.rests.iter().filter(|o| o.what == r.what).count() > 1;
            assert!(!n.rests.iter().any(twice), "{}", n.english);
        }
    }
}
