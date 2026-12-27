//! The ways a link goes, and the one its rule says.

use anyhow::Result;
use oot_api::Ability;
use schemars::JsonSchema;
use serde::Deserialize;

use super::Expr;

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "kebab-case")]
pub enum Via {
    Walk,
    Door,
    Drop,
    Step,
    Climb,
    Crawl,
    Jump,
    Hover,
    Hookshot,
    Longshot,
    Swim,
    Dive,
    Sink,
    /// One way: the floor gives way under Link.
    Fall,
    /// A scene moves Link.
    Event,
    /// A moving floor carries Link along its rail.
    Ride,
}

impl Via {
    /// As a room file writes it.
    pub fn word(self) -> &'static str {
        match self {
            Via::Walk => "walk",
            Via::Door => "door",
            Via::Drop => "drop",
            Via::Step => "step",
            Via::Climb => "climb",
            Via::Crawl => "crawl",
            Via::Jump => "jump",
            Via::Hover => "hover",
            Via::Hookshot => "hookshot",
            Via::Longshot => "longshot",
            Via::Swim => "swim",
            Via::Dive => "dive",
            Via::Sink => "sink",
            Via::Fall => "fall",
            Via::Event => "event",
            Via::Ride => "ride",
        }
    }

    /// The way a rule says: that of the first word in it that names one.
    /// None where it names none, as `always` does.
    fn said(rule: &Expr) -> Option<Self> {
        const WORDS: [(Ability, Via); 9] = [
            (Ability::Jump, Via::Jump),
            (Ability::HoverJump, Via::Jump),
            (Ability::HoverBoots, Via::Hover),
            (Ability::Hookshot, Via::Hookshot),
            (Ability::Longshot, Via::Longshot),
            (Ability::Swim, Via::Swim),
            (Ability::Dive, Via::Dive),
            (Ability::IronBoots, Via::Sink),
            (Ability::Climb, Via::Climb),
        ];
        rule.words()
            .find_map(|w| WORDS.iter().find(|(a, _)| a.word() == w))
            .map(|&(_, via)| via)
    }

    /// The way a link of this one goes once its rule turns from `old` to
    /// `new`: the one `new` says. A rule doesn't say it's a door, a drop or
    /// another way through the place itself, so a link of those keeps its
    /// way, as does one whose old rule didn't say it either.
    pub fn after(self, old: &Expr, new: &Expr) -> Self {
        use Via::*;
        if matches!(self, Door | Drop | Step | Crawl | Fall | Event | Ride) {
            return self;
        }
        let said = Self::said(old) == Some(self);
        Self::said(new).unwrap_or(if said { Walk } else { self })
    }

    /// The ability word going this way takes on top of what stands on
    /// it: a crawl is a child's, a pull the hookshot's.
    pub fn tool(self) -> Option<&'static str> {
        match self {
            Via::Crawl => Some("child"),
            Via::Hover => Some(Ability::HoverBoots.word()),
            Via::Hookshot => Some(Ability::Hookshot.word()),
            Via::Longshot => Some(Ability::Longshot.word()),
            Via::Swim => Some(Ability::Swim.word()),
            Via::Sink => Some(Ability::IronBoots.word()),
            Via::Jump => Some(Ability::Jump.word()),
            _ => None,
        }
    }
}

impl std::str::FromStr for Via {
    type Err = anyhow::Error;

    /// A way by the word a room file writes ([`Via::word`]).
    fn from_str(s: &str) -> Result<Self> {
        Via::deserialize(serde::de::IntoDeserializer::into_deserializer(s))
            .map_err(|e: serde::de::value::Error| anyhow::anyhow!("{e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::super::rule;
    use super::*;

    fn after(via: Via, old: &str, new: &str) -> Via {
        via.after(&rule(old).unwrap(), &rule(new).unwrap())
    }

    /// The first word that names a way is the link's.
    #[test]
    fn a_walk_takes_the_way_its_rule_says() {
        for (needs, via) in [
            ("always", Via::Walk),
            ("bombs or bow", Via::Walk),
            ("dive", Via::Dive),
            ("hover-jump", Via::Jump),
            ("hover-jump or swim", Via::Jump),
            ("bombs and (swim or hover-boots)", Via::Swim),
            ("climb", Via::Climb),
            ("iron-boots", Via::Sink),
        ] {
            assert_eq!(after(Via::Walk, needs, needs), via, "{needs}");
        }
    }

    #[test]
    fn a_way_the_rule_says_goes_with_it_and_one_of_the_place_stays() {
        assert_eq!(after(Via::Swim, "swim", "hookshot"), Via::Hookshot);
        assert_eq!(after(Via::Swim, "swim", "always"), Via::Walk);
        assert_eq!(after(Via::Climb, "always", "bombs"), Via::Climb);
        assert_eq!(after(Via::Jump, "always", "swim"), Via::Swim);
        for via in [Via::Door, Via::Drop, Via::Fall, Via::Ride] {
            assert_eq!(after(via, "always", "hookshot"), via);
        }
    }
}
