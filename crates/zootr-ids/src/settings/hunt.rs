//! Triforce Hunt's numbers: the pieces in the pool, and those Link needs.

use anyhow::{Result, ensure};

/// The piece's goal word.
pub const PIECE_WORD: &str = "item:triforce-piece";

/// A seed's hunt: its pieces in the pool, and those Link needs to win.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hunt {
    pub total: u32,
    pub needed: u32,
}

impl Hunt {
    /// The most pieces a seed takes.
    pub const MOST: i32 = 100;
    /// The pieces a seed takes by default, and those Link needs.
    pub const TOTAL: i32 = 30;
    pub const NEEDED: i32 = 20;

    /// The hunt the settings ask for, refused when it needs more pieces
    /// than the pool holds.
    pub fn new(total: i32, needed: i32) -> Result<Self> {
        ensure!(
            needed <= total,
            "Triforce Hunt needs {needed} pieces, but the pool holds only {total}"
        );
        Ok(Self {
            total: total as u32,
            needed: needed as u32,
        })
    }

    /// The win in the goals' words.
    pub fn text(self) -> String {
        format!("{}*{}", PIECE_WORD, self.needed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hunt_needing_more_than_the_pool_holds_is_refused() {
        let err = Hunt::new(10, 11).unwrap_err().to_string();
        assert!(err.contains("11") && err.contains("10"), "{err}");
        assert_eq!(Hunt::new(10, 10).unwrap().text(), "item:triforce-piece*10");
    }
}
