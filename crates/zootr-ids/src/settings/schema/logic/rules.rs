//! The Logic section: how items are placed and where Link's story starts.

use crate::settings::{
    self, AdultStory, ChildStory, Logic, Place, Role, Setting, SettingDef, StartingAge, place,
};

use super::LOGIC_GROUP;

pub(crate) const LOGIC_PLACE: Place = place::rows(
    Role::Rules,
    LOGIC_GROUP,
    "Logic",
    "How items are placed and where Link's story starts",
);

pub(super) fn defs() -> Vec<SettingDef> {
    vec![
        settings::choice(
            Setting::Logic,
            LOGIC_PLACE,
            "Logic",
            "Glitchless places each item where Link can reach it without that item, so a seed can always be beaten. No logic places items anywhere, so a seed may not be",
            Logic::label,
        ),
        settings::forcing(
            settings::choice(
                Setting::StartingAge,
                LOGIC_PLACE,
                "Starting Age",
                "How old Link is on a new file. Adult wakes in the Temple of Time, and opens the Door of Time and the forest, so he can go back to child and walk out. He holds the Master Sword only when the start inventory does: otherwise the pedestal gives its check on his first pull back to adult. Random rolls one from the seed, and opens the door and the forest only when it rolls adult",
                StartingAge::label,
            ),
            StartingAge::forces,
        ),
        settings::toggle(
            Setting::RedeadsNeedSunsSong,
            LOGIC_PLACE,
            "ReDeads Need Sun's Song",
            "Logic asks for the Sun's Song, and an ocarina to play it on, before it sends Link into a room or grave with ReDeads or Gibdos: the song freezes them. The ReDeads out in the open, as in the ruined Market, ask for nothing. Off, logic expects him past them all without it",
        ),
        settings::choice(
            Setting::ChildStoryNeeds,
            LOGIC_PLACE,
            "Child Story Needs",
            "What brings Zelda's escape over the drawbridge once Link has met her, and with it the gifts in the moat that open a Closed Door of Time. Bosses: Gohma, King Dodongo and Barinade beaten, in any order. Stones: the three Spiritual Stones held, wherever he found them",
            ChildStory::label,
        ),
        settings::choice(
            Setting::AdultStoryNeeds,
            LOGIC_PLACE,
            "Adult Story Needs",
            "What brings the scenes that follow the adult temples. Bosses: Phantom Ganon beaten brings Sheik's Prelude of Light, he, Volvagia and Morpha set Kakariko on fire, where Sheik teaches the Nocturne of Shadow, and Bongo Bongo and Twinrova bring Zelda's Light Arrows. Medallions: those bosses' own medallions held, wherever Link found them. Lake Hylia, Zora's Domain and Kokiri Forest still change once their bosses are beaten",
            AdultStory::label,
        ),
    ]
}
