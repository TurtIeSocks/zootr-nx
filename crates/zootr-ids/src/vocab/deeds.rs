//! What Link has done: a boss defeat or a story event, what each promises
//! about a quest, and how the save says it's done.

use std::fmt;

use anyhow::{Result, bail};
use oot_api::{
    DoorOfTime, GetStoneOfFire, GetStoneOfForest, GetStoneOfWater, SageOfFire, SageOfForest,
    SageOfShadow, SageOfSpirit, SageOfWater, Step, SubEventGetScarecrow,
};

use crate::known::{field, flag, flow, scene};
use crate::typed::words;
use crate::{flags, steps};

/// A boss defeat's id starts with this. Only a vanilla source gives one,
/// and Link holds it like an item.
pub const BEAT: &str = "Beat_";
/// A story event's id, like a boss defeat's.
pub const EVENT: &str = "Event_";

/// Whether `word` is a boss defeat's or a story event's id.
pub fn is_deed_id(word: &str) -> bool {
    [BEAT, EVENT]
        .iter()
        .any(|p| word.len() > p.len() && word.starts_with(p))
}

words! {
    /// `beat:<word>`: a boss defeat, held like an item. The name is the boss's.
    Beat: Name {
        Barinade = "barinade": field::BARINADE;
        BongoBongo = "bongo-bongo": field::BONGO_BONGO;
        Gohma = "gohma": field::GOHMA;
        KingDodongo = "king-dodongo": field::KING_DODONGO;
        Morpha = "morpha": field::MORPHA;
        PhantomGanon = "phantom-ganon": field::PHANTOM_GANON;
        Twinrova = "twinrova": field::TWINROVA;
        Volvagia = "volvagia": field::VOLVAGIA;
    }
}

words! {
    /// `event:<word>`: a story event, held like an item. The name is the event's.
    Event: Name {
        /// The 1 Torch Jail's thief, whose Bool is set as she falls.
        BeatGerudoThief = "beat-gerudo-thief": flag::GERUDO_FORTRESS_DESTROY_GERUDO_THIEF_NPC_HYLIA_013_ADULT.name();
        CarpentersFreed = "carpenters-freed": flow::MEET_FOUR_CARPENTER_CLEAR_EVENT.name();
        FieldNote07 = "field-note-07": flag::HAVE_READ_HRL_FIELD_NOTE07.name();
        FieldNote11 = "field-note-11": flag::HAVE_READ_HRL_FIELD_NOTE11.name();
        JabuOpened = "jabu-opened": flag::JAB_JAB_OPENED_MOUTH.name();
        // King Zora has read Ruto's letter, which leaves its bottle empty.
        LetterRead = "letter-read": flag::GET_STONE_OF_WATER_READ_RUTO_LETTER.name();
        MetZelda = "met-zelda": flow::HYRULE_FIELD_DOOR_OF_TIME_SEND_OFF.name();
        MoatScene = "moat-scene": scene::MELODY_GET_TIME.name();
        PreludeScene = "prelude-scene": flag::MARKET_ADULT_GET_LIGHT_PRELUDE.name();
        // The child plays the song for Pierre at Lake Hylia, which asks for it.
        RecordedScarecrowsSong = "recorded-scarecrows-song": flag::ASK_BONOORU_LISTENTOTHESONG.name();
        // Adult Talon leaves Kakariko for his ranch.
        TalonHome = "talon-home": flag::KAKARIKO_VILLAGE_LEAVE_KAKARIKO_NPC_HYLIA_TALON_ADULT.name();
    }
}

impl Beat {
    /// The item Link holds once he has beaten the boss.
    pub fn id(self) -> String {
        format!("{BEAT}{}", self.name())
    }
}

impl Event {
    /// The item Link holds once the event is done.
    pub fn id(self) -> String {
        format!("{EVENT}{}", self.name())
    }
}

/// What Link has done, a boss defeat or a story event. It shows as its
/// rule word, `beat:gohma`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Deed {
    Beat(Beat),
    Event(Event),
}

impl Deed {
    /// The item Link holds once it's done.
    pub fn id(self) -> String {
        match self {
            Deed::Beat(beat) => beat.id(),
            Deed::Event(event) => event.id(),
        }
    }

    /// The deed item `id` stands for.
    pub fn from_id(id: &str) -> Option<Self> {
        let beat = || Beat::from_name(id.strip_prefix(BEAT)?).map(Deed::Beat);
        let event = || Event::from_name(id.strip_prefix(EVENT)?).map(Deed::Event);
        beat().or_else(event)
    }
}

impl fmt::Display for Deed {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Deed::Beat(beat) => write!(f, "beat:{beat}"),
            Deed::Event(event) => write!(f, "event:{event}"),
        }
    }
}

/// What a deed promises about a quest: once Link has done it, the quest
/// is at that step or past it. The quest gate audit reads it, and a test
/// checks each row against the flag map.
pub const IMPLIES: &[(Deed, Step)] = &[
    (Deed::Event(Event::MetZelda), DoorOfTime::Step02),
    (Deed::Event(Event::MoatScene), DoorOfTime::Step05),
    (Deed::Beat(Beat::PhantomGanon), SageOfForest::Complete),
    (Deed::Beat(Beat::Volvagia), SageOfFire::Complete),
    (Deed::Beat(Beat::Morpha), SageOfWater::Complete),
    (Deed::Beat(Beat::BongoBongo), SageOfShadow::Complete),
    (Deed::Beat(Beat::Twinrova), SageOfSpirit::Complete),
];

/// How the save shows a [`Deed`] done. The tracker reads it, so a check
/// behind an event Link hasn't done yet isn't shown available. A deed is
/// the boss or the event wherever it happens, so a boss fought behind
/// another dungeon's door reads the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Done {
    /// The quest at this step or past it.
    Step(Step),
    /// The [`Event`]'s own name is a saved Bool, set once done.
    Bool,
    /// The [`Event`]'s own name is a flow, done once it has played.
    Played,
}

/// The [`Done`] rows [`IMPLIES`] doesn't hold. Each Spiritual Stone's
/// quest reaches Complete in the scene after its boss's blue warp, not at
/// the kill, and Complete is what the Bombchu Bowling Alley, the Bombchu
/// Shop and the Door of Time read (#1391). They stay out of [`IMPLIES`],
/// which derive reads. The recording row is here rather than in [`IMPLIES`]:
/// the flag map finds no event node that promises the step for its name, so
/// the row can't be checked the way an `implies` row is.
const DONE: &[(Deed, Done)] = &[
    (
        Deed::Beat(Beat::Gohma),
        Done::Step(GetStoneOfForest::Complete),
    ),
    (
        Deed::Beat(Beat::KingDodongo),
        Done::Step(GetStoneOfFire::Complete),
    ),
    (
        Deed::Beat(Beat::Barinade),
        Done::Step(GetStoneOfWater::Complete),
    ),
    // What the valley reads since the seed points it at the clear event
    // (`carpenters::valley`).
    (Deed::Event(Event::CarpentersFreed), Done::Played),
    (Deed::Event(Event::BeatGerudoThief), Done::Bool),
    (Deed::Event(Event::FieldNote07), Done::Bool),
    (Deed::Event(Event::FieldNote11), Done::Bool),
    (Deed::Event(Event::JabuOpened), Done::Bool),
    (Deed::Event(Event::LetterRead), Done::Bool),
    (Deed::Event(Event::PreludeScene), Done::Bool),
    (Deed::Event(Event::TalonHome), Done::Bool),
    // The child played the song for Pierre: the quest is at that step or past
    // it, which is what the tracker reads before Bonooru's check is available.
    (
        Deed::Event(Event::RecordedScarecrowsSong),
        Done::Step(SubEventGetScarecrow::MeetPierre),
    ),
];

/// Each [`Deed`]'s [`Done`]: [`IMPLIES`]'s rows, then [`DONE`]'s.
pub fn done() -> impl Iterator<Item = (Deed, Done)> {
    let implied = IMPLIES.iter().map(|&(deed, step)| (deed, Done::Step(step)));
    implied.chain(DONE.iter().copied())
}

/// The save value that says `deed` is done as `done` reads it: a quest's
/// saved step, or a Bool.
pub fn done_key(deed: Deed, done: Done) -> Result<String> {
    let own = || match deed {
        Deed::Event(event) => Ok(event.name()),
        Deed::Beat(_) => bail!("{deed} has no event name"),
    };
    Ok(match done {
        Done::Step(step) => steps::saved(steps::quest(step)),
        Done::Bool => own()?.get().to_owned(),
        Done::Played => flags::played_flag(own()?.get()),
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::{game, gamedata};

    #[test]
    fn every_beat_and_event_says_how_the_save_shows_it_done() {
        let deeds: BTreeSet<Deed> = (Beat::ALL.iter().copied().map(Deed::Beat))
            .chain(Event::ALL.iter().copied().map(Deed::Event))
            .collect();
        let rows: Vec<Deed> = done().map(|(deed, _)| deed).collect();
        let listed: BTreeSet<Deed> = rows.iter().copied().collect();
        assert_eq!(rows.len(), listed.len(), "a deed twice");
        assert_eq!(listed, deeds);
    }

    /// Each [`done`] row's save value is in the game's data: a saved Bool,
    /// or a quest's saved step holding the row's step.
    #[test]
    fn every_done_row_reads_a_save_value_the_game_has() {
        let Some(romfs) = game::dev_dump() else {
            return;
        };
        let gd = gamedata::GameData::load(&romfs).unwrap();
        for (deed, done) in done() {
            let key = done_key(deed, done).unwrap();
            let hash = ounce_formats::murmur3(&key);
            match done {
                Done::Step(step) => {
                    let (step, steps) = (step.name(), gd.enum_values(&key).unwrap_or_default());
                    assert!(
                        steps.iter().any(|s| s == step),
                        "{deed}: {key} has no {step}"
                    );
                }
                Done::Bool | Done::Played => {
                    assert_eq!(gd.kind(hash), Some("Bool"), "{deed}: {key}");
                }
            }
        }
    }
}
