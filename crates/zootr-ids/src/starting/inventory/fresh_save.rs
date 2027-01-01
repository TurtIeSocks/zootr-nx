//! What a start writes into a fresh save: the GameData defaults, the Status
//! edits, and the quest step the Scarecrow's quest starts at.

use crate::gamedata::got_flag;
use crate::grid::{NUT_BAGS, STICK_BAGS};
use crate::known::{FlagName, ItemName, flag, item};
use crate::saved::{self, MAX_HEARTS, RUPEES};
use crate::savefile::Edit;
use crate::steps;
use crate::vocab::Item;
use oot_api::{Step, SubEventGetScarecrow};

use super::{BASE_HEARTS, LIFE_PER_HEART, RUPEE_WORD, Start};

/// Ammo whose first pickup also gives its bag, with that bag's tiers. A
/// bag held from the start marks its ammo got, or the menu hides the slot
/// and the first pickup shows its first-time text, as though no bag were
/// held.
const BAGGED: [(&ItemName, [&ItemName; 3]); 2] =
    [(item::DEKU_NUT, NUT_BAGS), (item::DEKU_STICK, STICK_BAGS)];

/// Set as the child plays for Bonooru. Until then the adult's playing is
/// free play to him.
const LISTENS: &FlagName = flag::ASK_BONOORU_LISTENTOTHESONG;
/// The Scarecrow's quest with the child's half done.
const RECORDED: Step = SubEventGetScarecrow::IntoTheFuture;

impl Start {
    /// GameData default edits for a seed: the rupees, and the ammo a held
    /// bag marks got (`BAGGED`). A new game sets its own health, so heart
    /// containers are granted.
    pub fn defaults(&self) -> Vec<String> {
        let rupees = self.0.get(RUPEE_WORD);
        (rupees.iter())
            .map(|n| format!("{RUPEES}={n}"))
            .chain(self.bagged())
            .chain(self.plays_for_pierre().then(|| format!("{LISTENS}=true")))
            .collect()
    }

    /// The quest steps it moves, as `(challenge, step)`: the Scarecrow's
    /// Song starts with the child's half done, one step before the adult
    /// plays for Bonooru. Past that step Bonooru gives nothing.
    pub fn progress(&self) -> Vec<(String, String)> {
        (self.plays_for_pierre())
            .then(|| steps::named(RECORDED))
            .into_iter()
            .collect()
    }

    /// Whether it holds the Scarecrow's Song. The hook teaches its melody
    /// the first time the ocarina comes out (`songs::GIVEN_MELODY`).
    fn plays_for_pierre(&self) -> bool {
        self.holds(Item::ScarecrowsSong)
    }

    /// The ammo a held bag marks got (`BAGGED`), as default edits.
    pub fn bagged(&self) -> impl Iterator<Item = String> + '_ {
        (BAGGED.iter())
            .filter(|(_, bags)| bags.iter().any(|b| self.in_slot(b) > 0))
            .map(|(ammo, _)| format!("{}=true", got_flag(ammo)))
    }

    /// The Status edits the panel's save takes: its hearts past a new
    /// game's, with health full, and the rupees.
    pub fn status(&self) -> Vec<Edit> {
        let quarters = self.hearts() * LIFE_PER_HEART;
        let hearts = (self.hearts() > BASE_HEARTS)
            .then_some([(MAX_HEARTS, quarters), (saved::HEARTS, quarters)]);
        let rupees = self.0.get(RUPEE_WORD).map(|&n| (RUPEES, n));
        (hearts.into_iter().flatten().chain(rupees))
            .map(|(id, n)| Edit {
                hash: id.id(),
                index: 0,
                value: n.to_string(),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::saved::RUPEES;
    use crate::starting::inventory;

    /// One saved by `words`, whatever they are.
    fn saved(words: &[(&str, i32)]) -> Start {
        Start(words.iter().map(|&(w, n)| (w.to_owned(), n)).collect())
    }

    /// The song alone calls Pierre, but Bonooru needs the child's half done
    /// and the quest short of its end to teach it (live, 2026-12-17).
    #[test]
    fn the_scarecrows_song_starts_with_the_childs_half_done() {
        needs_names!();
        let with = Start::of(&[Item::ScarecrowsSong]);
        assert_eq!(with.owned(), [*item::MELODY_SCARECROW_SONG]);
        assert_eq!(with.defaults(), [format!("{LISTENS}=true")]);
        assert_eq!(with.progress(), [steps::named(RECORDED)]);
        let without = Start::of(&[Item::SongOfStorms]);
        assert!(without.defaults().is_empty() && without.progress().is_empty());
    }

    #[test]
    fn rupees_are_a_default_by_hash() {
        let s = saved(&[(inventory::HEARTS, 5), (RUPEE_WORD, 99)]);
        assert_eq!(s.defaults(), [format!("{RUPEES}=99")]);
        assert_eq!(crate::savefile::hash_of(&RUPEES.to_string()), RUPEES.id());
    }

    #[test]
    fn a_starting_nut_or_stick_bag_marks_its_ammo_got() {
        let got = |a: &ItemName| format!("{}=true", got_flag(a));
        assert!(
            Start::counted(&[(Item::NutBag, 1)])
                .defaults()
                .contains(&got(item::DEKU_NUT))
        );
        let big = Start::counted(&[(Item::BigStickBag, 1)]).defaults();
        assert!(big.contains(&got(item::DEKU_STICK)));
        assert!(!big.contains(&got(item::DEKU_NUT)));
        assert!(Start::counted(&[(Item::BombBag, 1)]).defaults().is_empty());
    }
}
