//! The tracker's goal strip: each gate a seed's goal opens, and how far
//! Link is, from a save or the watcher's changes as the item grid reads
//! them.

use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use super::{Goal, GoalProgress, Term, never, terms};
use crate::gamedata::{GameData, Op};
use crate::savefile::Change;
use crate::settings::{Bridge, GanonsBossKey, NewGame, Setting};

/// What a seed's goal opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum Gate {
    Bridge,
    GanonsBossKey,
    Win,
}

/// Fails on a Custom goal of `new_game`'s that doesn't parse, naming why.
pub fn check_custom(new_game: &NewGame) -> Result<()> {
    let bridge = new_game.bridge == Bridge::Custom;
    let key = new_game.ganons_boss_key == GanonsBossKey::Custom;
    for (custom, id, text) in [
        (bridge, Setting::BridgeGoal, &new_game.bridge_custom),
        (key, Setting::GanonsBossKeyGoal, &new_game.key_custom),
    ] {
        if custom {
            let goal = Goal::parse(text).with_context(|| format!("{id}: `{text}`"))?;
            ensure!(
                !goal.finds_dogs(),
                "{id}: `{text}` counts dogs, which only Dog Hunt does"
            );
        }
    }
    Ok(())
}

/// `text`, a goal [`check_custom`] already parsed or a preset's.
fn asked(text: &str) -> Goal {
    Goal::parse(text).expect("checked with the new game, or a preset's own")
}

impl Gate {
    /// Every gate, the bridge first and the win last.
    const ALL: [Self; 3] = [Self::Bridge, Self::GanonsBossKey, Self::Win];

    /// The goal `new_game` opens it by, Random rolled off the seed. `None`:
    /// no goal does, as when Link wins by beating Ganon.
    pub fn goal(self, new_game: &NewGame) -> Option<Goal> {
        let seed = new_game.seed;
        match self {
            Self::Bridge => new_game.bridge.goal_text(&new_game.bridge_custom, seed),
            Self::GanonsBossKey => (new_game.ganons_boss_key).goal_text(&new_game.key_custom, seed),
            Self::Win => new_game.win(),
        }
        .map(|t| asked(&t))
    }

    /// The program the game reads it by in a seed of `new_game`: its goal's,
    /// or with none one that never holds.
    pub fn program(self, gd: &GameData, new_game: &NewGame) -> Result<Vec<Op>> {
        match self.goal(new_game) {
            Some(goal) => goal.program(gd),
            None => never(gd),
        }
    }
}

/// A seed's goal for one gate, as its report keeps it: Random's as rolled.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct SeedGoal {
    pub gate: Gate,
    pub text: String,
}

impl SeedGoal {
    /// `new_game`'s goals, the bridge's first and the win's last.
    pub fn of(new_game: &NewGame) -> Vec<Self> {
        let goals = Gate::ALL.into_iter();
        let goals = goals.filter_map(|gate| Some((gate, gate.goal(new_game)?)));
        let each = goals.map(|(gate, g)| SeedGoal {
            gate,
            text: g.text().into(),
        });
        each.collect()
    }
}

/// One gate's line on the strip.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct GoalLine {
    pub gate: Gate,
    pub progress: GoalProgress,
}

/// A seed's goals and the values their words read.
#[derive(Default)]
pub struct Strip {
    goals: Vec<(Gate, Goal)>,
    /// Each word's term, or why it has none.
    terms: HashMap<String, Result<Vec<Term>, String>>,
    /// The terms that read a Bool, which a save keeps as 0 or 1.
    bools: HashSet<u32>,
    values: HashMap<u32, u32>,
}

impl Strip {
    /// The strip for `goals`. A goal that no longer parses is left off.
    pub fn new(gd: &GameData, goals: &[SeedGoal]) -> Self {
        let goals: Vec<(Gate, Goal)> = (goals.iter())
            .filter_map(|g| Some((g.gate, Goal::parse(&g.text).ok()?)))
            .collect();
        let mut words = Vec::new();
        goals.iter().for_each(|(_, g)| g.part.words(&mut words));
        let terms = (words.into_iter())
            .map(|w| (w.to_string(), terms(gd, w).map_err(|e| format!("{e:#}"))))
            .collect();
        Self::of(goals, terms)
    }

    /// The strip for `goals` whose words read what `terms` gives.
    fn of(goals: Vec<(Gate, Goal)>, terms: HashMap<String, Result<Vec<Term>, String>>) -> Self {
        let bools = (terms.values().flatten().flatten())
            .filter(|t| t.above.is_none())
            .map(|t| t.hash)
            .collect();
        Self {
            goals,
            terms,
            bools,
            values: HashMap::new(),
        }
    }

    fn hashes(&self) -> impl Iterator<Item = u32> + '_ {
        self.terms.values().flatten().flatten().map(|t| t.hash)
    }

    /// Takes the values a save or a running game holds.
    pub fn load(&mut self, value: impl Fn(u32) -> Option<u32>) {
        let read: Vec<(u32, u32)> = (self.hashes())
            .filter_map(|h| Some((h, value(h)?)))
            .collect();
        self.values.extend(read);
    }

    /// Takes one change the watcher saw. True when a goal's value changed.
    pub fn change(&mut self, change: &Change) -> bool {
        if !self.hashes().any(|h| h == change.hash) {
            return false;
        }
        let Some(value) = change.value() else {
            return false;
        };
        self.values.insert(change.hash, value as u32) != Some(value as u32)
    }

    /// Each gate's line. A value never read is its default: false, or 0.
    pub fn lines(&self) -> Vec<GoalLine> {
        let read = |h: u32| -> Result<String> {
            let v = self.values.get(&h).copied().unwrap_or(0);
            Ok(match self.bools.contains(&h) {
                true => (v != 0).to_string(),
                false => v.to_string(),
            })
        };
        let term = |w: &str| -> Result<Vec<Term>> {
            let found = self.terms.get(w).cloned();
            found
                .unwrap_or_else(|| Err(format!("`{w}` wasn't read")))
                .map_err(anyhow::Error::msg)
        };
        let each = self.goals.iter().map(|(gate, g)| GoalLine {
            gate: *gate,
            progress: g.progress(term, read),
        });
        each.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ounce_formats::murmur3;
    use zootr_ids::dogs::Dog;

    use crate::settings::{Bridge, Hunt, Setting, Settings, WinCondition};

    fn hunted(pieces: Option<(u32, u32)>) -> Result<NewGame> {
        let mut settings =
            Settings::from([(Setting::WinCondition, WinCondition::TriforceHunt.into())]);
        if let Some((total, needed)) = pieces {
            settings.set(Setting::TriforcePieces, total);
            settings.set(Setting::TriforcePiecesNeeded, needed);
        }
        NewGame::from_settings(&settings)
    }

    #[test]
    fn link_wins_by_beating_ganon_unless_the_hunt_is_chosen() {
        let game = NewGame::from_settings(&Settings::default()).unwrap();
        assert_eq!((game.hunt, Gate::Win.goal(&game)), (None, None));
        assert_eq!(hunted(None).unwrap().hunt, Hunt::new(30, 20).ok());
        assert_eq!(hunted(Some((5, 4))).unwrap().hunt, Hunt::new(5, 4).ok());
        let err = hunted(Some((5, 6))).unwrap_err().to_string();
        assert!(err.contains('5') && err.contains('6'), "{err}");
    }

    #[test]
    fn a_custom_bridge_can_count_pieces() {
        let settings = Settings::from([
            (Setting::RainbowBridge, Bridge::Custom.into()),
            (Setting::BridgeGoal, "item:triforce-piece*20".into()),
        ]);
        let game = NewGame::from_settings(&settings).unwrap();
        assert_eq!(
            Gate::Bridge.goal(&game),
            Some(asked("item:triforce-piece*20"))
        );
    }

    #[test]
    fn a_dog_hunt_is_won_by_finding_every_dog() {
        let settings = Settings::from([(Setting::WinCondition, WinCondition::DogHunt.into())]);
        let game = NewGame::from_settings(&settings).unwrap();
        assert_eq!(game.hunt, None);
        let goal = Gate::Win.goal(&game).unwrap();
        let words: Vec<String> = (Dog::ALL.iter())
            .map(|dog| format!("dog:{}", dog.word()))
            .collect();
        let found = |dog: &Dog| Term {
            hash: murmur3(dog.found()),
            above: None,
        };
        let terms = words.iter().zip(Dog::ALL);
        let terms = terms.map(|(w, dog)| (w.clone(), Ok(vec![found(dog)])));
        let mut s = Strip::of(vec![(Gate::Win, goal)], terms.collect());
        let last = murmur3(Dog::Richard.found());
        s.load(|h| Some((h != last).into()));
        assert!(!s.lines()[0].progress.met);
        s.load(|_| Some(1));
        assert!(s.lines()[0].progress.met);
    }

    #[test]
    fn a_custom_goal_counts_no_dogs() {
        for text in ["12 of dogs", "dog:richard"] {
            let settings = Settings::from([
                (Setting::RainbowBridge, Bridge::Custom.into()),
                (Setting::BridgeGoal, text.into()),
            ]);
            let game = NewGame::from_settings(&settings).unwrap();
            let err = format!("{:#}", check_custom(&game).unwrap_err());
            assert!(err.contains("which only Dog Hunt does"), "{err}");
        }
    }

    #[test]
    fn a_custom_goal_that_does_not_parse_fails_naming_its_setting() {
        let checked = |pick: Bridge, text: &str| {
            let settings = Settings::from([
                (Setting::RainbowBridge, pick.into()),
                (Setting::BridgeGoal, text.into()),
            ]);
            check_custom(&NewGame::from_settings(&settings).unwrap())
        };
        for text in ["", "item:"] {
            let err = checked(Bridge::Custom, text).unwrap_err().to_string();
            assert_eq!(err, format!("bridge-goal: `{text}`"));
            assert!(checked(Bridge::Open, text).is_ok(), "only Custom reads it");
        }
        assert!(checked(Bridge::Custom, "item:triforce-piece*20").is_ok());
    }

    /// A strip of `goals` whose words read the hashes `terms` gives.
    fn strip(goals: &[(Gate, &str)], terms: &[(&str, Term)]) -> Strip {
        let goals = (goals.iter())
            .map(|&(gate, t)| (gate, Goal::parse(t).unwrap()))
            .collect();
        let terms = (terms.iter())
            .map(|&(w, t)| (w.to_string(), Ok(vec![t])))
            .collect();
        Strip::of(goals, terms)
    }

    const GOHMA: Term = Term {
        hash: 1,
        above: Some(0),
    };
    const LENS: Term = Term {
        hash: 2,
        above: None,
    };

    /// The win's line shows the pieces held against those needed.
    #[test]
    fn the_win_counts_pieces_up_to_its_number() {
        let piece = Term {
            hash: crate::saved::TRIFORCE_PIECES.id(),
            above: Some(2),
        };
        let word = "item:triforce-piece*3";
        let mut s = strip(&[(Gate::Win, word)], &[(word, piece)]);
        s.load(|h| (h == piece.hash).then_some(2));
        let mark = &s.lines()[0].progress.parts[0];
        assert_eq!(mark.reads, "3 Triforce Pieces");
        let shown = (mark.now.as_deref(), mark.want.as_deref(), mark.met);
        assert_eq!(shown, (Some("2"), Some("3"), false));
        s.load(|_| Some(3));
        assert!(s.lines()[0].progress.met);
    }

    #[test]
    fn a_line_moves_with_the_save_and_each_change() {
        needs_names!();
        let goal = "beat:gohma and item:lens-of-truth";
        let mut s = strip(
            &[(Gate::Bridge, goal)],
            &[("beat:gohma", GOHMA), ("item:lens-of-truth", LENS)],
        );
        let line = &s.lines()[0];
        let reads: Vec<&str> = (line.progress.parts.iter())
            .map(|m| m.reads.as_str())
            .collect();
        assert_eq!(reads, ["Gohma beaten", "Lens of Truth"]);
        assert!(!line.progress.met, "nothing read is nothing held");
        s.load(|h| (h == GOHMA.hash).then_some(1));
        let marks = s.lines()[0].progress.parts.clone();
        assert_eq!(
            marks.iter().map(|m| m.met).collect::<Vec<_>>(),
            [true, false]
        );
        let lens = Change::new(
            &GameData::default(),
            LENS.hash,
            ounce_formats::BOOL,
            "false -> true",
        );
        assert!(s.change(&lens));
        assert!(!s.change(&lens), "the same value again changes nothing");
        assert!(s.lines()[0].progress.met);
    }
}
