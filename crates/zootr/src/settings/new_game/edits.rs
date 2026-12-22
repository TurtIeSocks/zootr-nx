//! The default edits a new save's choices make: the starting inventory's,
//! the forest's, the bridge's, the trials' and Met Zelda's.

use super::*;

/// The default edits the starting inventory, forest, bridge, trials and Met
/// Zelda make, before any edits of the player's own.
pub(super) fn choice_edits(
    start: &starting::Start,
    forest: OpenForest,
    bridge: Bridge,
    trials: Trials,
    met_zelda: bool,
) -> Vec<String> {
    [
        start.defaults(),
        presets::forest(forest),
        match bridge {
            Bridge::Open => crate::bridge::open(),
            _ => vec![],
        },
        match trials {
            Trials::Done => crate::bridge::trials_done(),
            Trials::AllSix => vec![],
        },
        if met_zelda {
            presets::met_zelda()
        } else {
            vec![]
        },
    ]
    .concat()
}

#[cfg(test)]
mod tests {
    use super::super::tests::unshuffled_abilities;
    use super::*;
    use crate::cutscenes::played_set;

    /// The defaults `settings` add over a new game's own.
    fn added(settings: &Settings) -> (NewGame, Vec<String>) {
        let base = NewGame::from_settings(&Settings::new(), &[]).unwrap();
        let game = NewGame::from_settings(settings, &[]).unwrap();
        let added = (game.defaults.iter())
            .filter(|d| !base.defaults.contains(d))
            .cloned()
            .collect();
        (game, added)
    }

    /// Whether `edit` moves a quest step of `challenge`.
    fn steps(edit: &str, challenge: &crate::known::Name) -> bool {
        edit.starts_with(&format!("{}=", crate::steps::saved(challenge)))
    }

    #[test]
    fn an_open_bridge_writes_only_the_played_flag() {
        needs_names!();
        let open = Settings::from([(Setting::RainbowBridge, Bridge::Open.into())]);
        let (game, added) = added(&open);
        let played = played_set(crate::known::field::GANON_CASTLE_ADULT_FIELD_RAINBOW);
        assert_eq!(added, [played]);
        assert_eq!(game.bridge, Bridge::Open);
        assert!(game.give == unshuffled_abilities() && game.progress.is_empty());
        for quest in [
            crate::known::flow::ALL_SAGE,
            crate::known::flow::DEFEAT_GANON,
        ] {
            assert!(!game.defaults.iter().any(|d| steps(d, quest)), "{quest}");
        }
    }

    #[test]
    fn trials_done_write_only_the_barrier_state() {
        needs_names!();
        let done = Settings::from([(Setting::GanonsTrials, Trials::Done.into())]);
        let (game, added) = added(&done);
        let field = crate::known::field::INSIDE_GANON_CASTLE_DUNGEON_BARRIER_COUNT;
        assert!(added.contains(&format!("{field}=0")));
        let clear = crate::known::field::INSIDE_GANON_CASTLE_IS_ALL_BARRIER_CLEAR;
        assert!(added.contains(&format!("{clear}=true")));
        for trial in ["Light", "Forest", "Water", "Shadow", "Fire", "Spirit"] {
            let removed = format!("InsideGanonCastle_Dungeon_BarrierRemove_{trial}");
            let played = played_set(&removed);
            assert!(added.contains(&played), "{trial}");
            assert!(added.contains(&format!("{removed}=true")), "{trial}");
        }
        let tower = crate::known::flag::HAVE_PLAYED_EVENT_DM_INSIDE_GANON_CASTLE_0090;
        assert!(added.contains(&format!("{tower}=true")));
        assert_eq!(added.len(), 15, "{added:?}");
        assert_eq!(game.trials, Trials::Done);
        assert!(game.give == unshuffled_abilities() && game.progress.is_empty());
        let quest = crate::known::flow::DEFEAT_GANON;
        assert!(!game.defaults.iter().any(|d| steps(d, quest)));
        let bridge = crate::known::field::GANON_CASTLE_ADULT_FIELD_RAINBOW;
        assert!(!game.defaults.iter().any(|d| d.contains(&**bridge)));
    }
}
