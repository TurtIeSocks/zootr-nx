//! `zootr dev age`: what switching Link's age did.

use std::fmt;

use serde::Serialize;

use super::Place;

/// How Link's age was switched, with the hook's word for it.
#[derive(Serialize)]
pub enum Aged {
    /// The map has no other-age twin: Link swapped where he stands.
    InPlace {
        done: &'static str,
        child: bool,
        /// How far the swap moved him, in m.
        moved: f32,
    },
    /// Link landed at an arrival point of the other age.
    To { done: &'static str, place: Place },
}

impl fmt::Display for Aged {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Aged::InPlace { done, child, moved } => {
                let age = if *child { "child" } else { "adult" };
                write!(f, "{done}: {age}, moved {moved:.2} m")
            }
            Aged::To { done, place } => write!(f, "{done}, to {place}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_age_switch_says_where_it_left_link() {
        let in_place = |child| Aged::InPlace {
            done: "swapped in place",
            child,
            moved: 1.5,
        };
        assert_eq!(
            in_place(true).to_string(),
            "swapped in place: child, moved 1.50 m"
        );
        assert_eq!(
            in_place(false).to_string(),
            "swapped in place: adult, moved 1.50 m"
        );
        let to = Aged::To {
            done: "sent",
            place: Place::parse("FakeHill_Adult/FakeGate").unwrap(),
        };
        assert_eq!(to.to_string(), "sent, to FakeHill_Adult/FakeGate");
    }
}
