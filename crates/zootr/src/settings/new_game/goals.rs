//! The seed's goals: the bridge's, Ganon's Boss Key's and the win's.

use super::*;
use crate::goals::Goal;

/// `text`, a goal `from_settings` already parsed or a preset's.
fn goal(text: &str) -> Goal {
    Goal::parse(text).expect("checked by from_settings, or a preset's own")
}

impl NewGame {
    /// The goal that raises the bridge, Random rolled off the seed.
    pub fn bridge_goal(&self) -> Option<Goal> {
        (self.bridge.goal_text(&self.bridge_custom, self.seed)).map(|t| goal(&t))
    }

    /// The win's goal with Triforce Hunt. `None`: Link wins by beating
    /// Ganon.
    pub fn win_goal(&self) -> Option<Goal> {
        self.hunt.map(crate::hunt::Hunt::goal)
    }

    /// The goal that gives Ganon's Boss Key, Random rolled off the seed.
    pub fn key_goal(&self) -> Option<Goal> {
        (self.ganons_boss_key.goal_text(&self.key_custom, self.seed)).map(|t| goal(&t))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hunt::Hunt;

    fn hunt(pieces: Option<(u32, u32)>) -> Result<NewGame> {
        let mut settings =
            Settings::from([(Setting::WinCondition, WinCondition::TriforceHunt.into())]);
        if let Some((total, needed)) = pieces {
            settings.set(Setting::TriforcePieces, total);
            settings.set(Setting::TriforcePiecesNeeded, needed);
        }
        NewGame::from_settings(&settings, &[])
    }

    #[test]
    fn link_wins_by_beating_ganon_unless_the_hunt_is_chosen() {
        let game = NewGame::from_settings(&Settings::default(), &[]).unwrap();
        assert_eq!((game.hunt, game.win_goal()), (None, None));
        assert_eq!(hunt(None).unwrap().hunt, Hunt::new(30, 20).ok());
        assert_eq!(hunt(Some((5, 4))).unwrap().hunt, Hunt::new(5, 4).ok());
        let err = hunt(Some((5, 6))).unwrap_err().to_string();
        assert!(err.contains('5') && err.contains('6'), "{err}");
    }

    #[test]
    fn a_custom_bridge_can_count_pieces() {
        let settings = Settings::from([
            (Setting::RainbowBridge, Bridge::Custom.into()),
            (Setting::BridgeGoal, "item:triforce-piece*20".into()),
        ]);
        let game = NewGame::from_settings(&settings, &[]).unwrap();
        assert_eq!(game.bridge_goal(), Some(goal("item:triforce-piece*20")));
    }
}
