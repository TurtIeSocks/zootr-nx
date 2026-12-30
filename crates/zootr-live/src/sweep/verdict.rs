//! How a spot went: its verdict and the evidence behind it.

use std::fmt;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::nav::act::Used;

/// How a spot went.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "verdict", content = "why", rename_all = "snake_case")]
pub enum Verdict {
    /// The dealt item landed and the event ended.
    Pass,
    /// Another item landed: its value's name.
    WrongItem(String),
    /// The get window and what Link got disagree: what each showed.
    Mismatch(String),
    /// The item of a neighbouring pot, crate or rock landed: the sword's
    /// swing broke it as well as the holder. Or Link walked into another
    /// check's on the way. The harness's fault, not the game's, and the
    /// dealt item's own holder may have given its item.
    Neighbour(String),
    /// The game gave its stand-in for an item Link can't use yet, as it
    /// does in an unrandomized game: what it gave.
    Substituted(String),
    /// The dealt item landed, and the checks got don't fit it: another
    /// moved, or its own didn't tick.
    Ticks(String),
    /// The event ended and no item landed.
    Nothing,
    /// An event played and nothing came of it, after the judge's turns.
    Stall,
    /// The game quit or stopped answering.
    Crash(String),
    /// The judge named one.
    Bug(String),
    /// The enemies the holder's gate waits on died for real and its latch
    /// (these values) never set: the game's own path is broken.
    DiedNoLatch(String),
    /// The harness couldn't set the spot up. Its fault, not the game's.
    SetupFailed(String),
    /// Out of scope, or no trigger known.
    NotSwept(String),
}

impl Verdict {
    /// Whether the game needs a restart before the next spot.
    pub fn broke(&self) -> bool {
        matches!(self, Verdict::Crash(_) | Verdict::Stall | Verdict::Bug(_))
    }
}

/// The verdict as its row names it, then why, when it says.
impl fmt::Display for Verdict {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let row = serde_json::to_value(self).map_err(|_| fmt::Error)?;
        f.write_str(row["verdict"].as_str().ok_or(fmt::Error)?)?;
        match row["why"].as_str() {
            Some(why) if !why.is_empty() => write!(f, ": {why}"),
            _ => Ok(()),
        }
    }
}

/// A spot's verdict and its evidence.
#[derive(Clone, Debug, Serialize)]
pub struct Swept {
    pub verdict: Verdict,
    #[serde(flatten)]
    pub evidence: Evidence,
}

/// What a spot's sweep saw on its way to the verdict.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Evidence {
    /// The judge's answers, in order.
    pub judge: Vec<String>,
    pub shots: Vec<PathBuf>,
    /// What changed in GameData, one line each.
    pub changes: Vec<String>,
    /// How the walk to the holder and its use went, for a spot opened or
    /// talked to.
    pub used: Option<Used>,
    /// How the enemies the holder's gate waits on were beaten, when it
    /// waits on any.
    pub kill: Option<Kill>,
    /// What went wrong on the way without ending the spot.
    pub notes: Vec<String>,
}

/// How a spot's foes were beaten.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kill {
    /// For real: their deaths ran and set the latch.
    Killed,
    /// A kill didn't take, so the latch was written: the deaths' code
    /// never ran.
    LatchedNotKilled,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verdicts_serialize_with_their_reason() {
        let v = serde_json::to_value(Verdict::WrongItem("IsGet.Item_A".into())).unwrap();
        assert_eq!(
            v,
            serde_json::json!({"verdict": "wrong_item", "why": "IsGet.Item_A"})
        );
        let v = serde_json::to_value(Verdict::Neighbour("Item_A".into())).unwrap();
        assert_eq!(
            v,
            serde_json::json!({"verdict": "neighbour", "why": "Item_A"})
        );
        let v = serde_json::to_value(Verdict::Pass).unwrap();
        assert_eq!(v, serde_json::json!({"verdict": "pass"}));
        assert!(Verdict::Stall.broke() && !Verdict::Nothing.broke());
    }

    #[test]
    fn a_swept_row_keeps_its_evidence_beside_its_verdict() {
        let swept = Swept {
            verdict: Verdict::Pass,
            evidence: Evidence {
                kill: Some(Kill::Killed),
                ..Evidence::default()
            },
        };
        let v = serde_json::to_value(swept).unwrap();
        assert_eq!(v["verdict"]["verdict"], "pass");
        assert_eq!(v["kill"], "killed");
        assert!(v["used"].is_null() && v["judge"].as_array().unwrap().is_empty());
    }
}
