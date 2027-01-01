//! The people whose souls a seed can shuffle (NPC souls spec): each one's
//! soul ([`crate::living`]), and what rests on them, which logic asks it for.

use oot_api::{Ability, Check};

use crate::joined::joined;
use crate::living::Soul;
use crate::settings::Setting;
use crate::vocab::{Event, Item};

mod crowds;
mod games;
mod hylians;
mod kokiri;
mod merchants;
mod quests;
mod story;

/// The toggle for each group of people's souls, in [`NPCS`]' order.
pub const SETTINGS: [Setting; 5] = [
    Setting::NpcSoulsStory,
    Setting::NpcSoulsQuests,
    Setting::NpcSoulsGames,
    Setting::NpcSoulsMerchants,
    Setting::NpcSoulsOthers,
];

/// One person, or several who share a soul.
#[derive(Clone, Copy)]
pub struct Npc {
    pub soul: Soul,
    /// What Link gets from them, or from a scene they're in. A way they
    /// stand in asks their soul's word on its own link.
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

/// Everyone with a soul, in the order the tracker lists them: setting by
/// setting.
pub const NPCS: [Npc; 108] = {
    let quests: [Npc; 33] = joined(&story::PEOPLE, &quests::PEOPLE);
    let games: [Npc; 40] = joined(&quests, &games::PEOPLE);
    let merchants: [Npc; 52] = joined(&games, &merchants::PEOPLE);
    let kokiri: [Npc; 61] = joined(&merchants, &kokiri::PEOPLE);
    let hylians: [Npc; 97] = joined(&kokiri, &hylians::PEOPLE);
    joined(&hylians, &crowds::PEOPLE)
};

/// Each soul word a saved start may still hold, and the souls it was split
/// into since. `starting::inventory::upgrade` reads it.
pub(crate) fn split_up() -> [(&'static str, Vec<Item>); 3] {
    let each = |people: &[Npc]| people.iter().map(|n| n.soul.item).collect();
    [
        (
            "skull-kids-soul",
            vec![Item::StumpSkullKidSoul, Item::OcarinaSkullKidsSoul],
        ),
        ("kokiri-soul", each(&kokiri::PEOPLE)),
        ("hylians-soul", each(&hylians::PEOPLE)),
    ]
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
    use super::*;
    use crate::living;
    use crate::settings::{NewGame, Words};

    #[test]
    fn each_setting_shuffles_its_own_people_alone() {
        let picked = |settings: &[Setting]| {
            let new_game = NewGame {
                on: Words::of(settings.iter().copied()),
                ..Default::default()
            };
            living::waiting(&new_game)
                .map(|s| s.setting)
                .collect::<Vec<_>>()
        };
        assert!(picked(&[]).is_empty());
        for (setting, count) in SETTINGS.into_iter().zip([13, 20, 7, 12, 56]) {
            assert_eq!(picked(&[setting]), vec![setting; count]);
        }
        let apart = picked(&[Setting::NpcSoulsStory, Setting::NpcSoulsMerchants]);
        assert_eq!(apart.len(), 13 + 12);
        assert_eq!(picked(&SETTINGS).len(), NPCS.len());
    }

    #[test]
    fn nothing_rests_on_a_person_twice() {
        for n in &NPCS {
            let twice = |r: &Rests| n.rests.iter().filter(|o| o.what == r.what).count() > 1;
            assert!(!n.rests.iter().any(twice), "{}", n.soul.english);
        }
    }
}
