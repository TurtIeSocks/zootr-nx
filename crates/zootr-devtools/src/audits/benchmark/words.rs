//! What the benchmark reads off a hand entry's words (derive benchmark
//! spec): how strong its label is, from its evidence, and the cause of a
//! non-match, from what the stricter need has that the other lacks.

use std::collections::BTreeSet;

use oot_api::Ability;

use zootr_logic::rules::Expr;

/// How strong a hand entry is as a label, from its evidence.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Label {
    /// A line is a playtest the maintainer verified by hand.
    Verified,
    /// A line is a playtest or play.
    Play,
    /// No play, and a line is game data.
    Data,
    /// No play or data: Archipelago or Ship, with or without a guide.
    Refs,
    /// None of those: a guide alone, a call, or no evidence.
    Other,
}

impl Label {
    pub const ALL: [Label; 5] = [
        Label::Verified,
        Label::Play,
        Label::Data,
        Label::Refs,
        Label::Other,
    ];

    pub fn word(self) -> &'static str {
        match self {
            Label::Verified => "verified",
            Label::Play => "play",
            Label::Data => "data",
            Label::Refs => "refs",
            Label::Other => "other",
        }
    }

    /// The strongest kind among `evidence`'s lines.
    pub fn of(evidence: &[String]) -> Label {
        let lines: Vec<String> = evidence.iter().map(|l| l.trim().to_lowercase()).collect();
        let any = |f: fn(&str) -> bool| lines.iter().any(|l| f(l));
        if any(verified) {
            Label::Verified
        } else if any(play) {
            Label::Play
        } else if any(data) {
            Label::Data
        } else if any(refs) {
            Label::Refs
        } else {
            Label::Other
        }
    }
}

/// A line from play: `playtest 2026-11-29, ...`, `play (2026-12-07, ...)`,
/// `Played ...`, a live run, or a dated playtest cited inside the line.
fn play(line: &str) -> bool {
    line.starts_with("play")
        || line.starts_with("live 20")
        || line.contains("playtest 20")
        || line.contains("playtest (20")
}

/// A playtest the maintainer verified: `playtest 2026-12-08, the maintainer`.
fn verified(line: &str) -> bool {
    play(line) && line.contains("the maintainer")
}

/// A line from the game's data, read directly or through a tool on it.
fn data(line: &str) -> bool {
    ["game data", "data:", "flagmap", "logic explain"]
        .iter()
        .any(|p| line.starts_with(p))
}

/// A line from the references.
fn refs(line: &str) -> bool {
    ["archipelago", "ship", "both references"]
        .iter()
        .any(|p| line.starts_with(p))
}

/// What derive would have to model to match, by the words a need adds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cause {
    Songs,
    Enemies,
    Flags,
    Reach,
    Hazards,
    Blocks,
    Events,
    Geometry,
    /// Words none of the above names, or the same words joined otherwise.
    Other,
}

impl Cause {
    pub const ALL: [Cause; 9] = [
        Cause::Songs,
        Cause::Enemies,
        Cause::Flags,
        Cause::Reach,
        Cause::Hazards,
        Cause::Blocks,
        Cause::Events,
        Cause::Geometry,
        Cause::Other,
    ];

    pub fn word(self) -> &'static str {
        match self {
            Cause::Songs => "songs",
            Cause::Enemies => "enemies",
            Cause::Flags => "flags",
            Cause::Reach => "reach",
            Cause::Hazards => "hazards",
            Cause::Blocks => "blocks",
            Cause::Events => "events",
            Cause::Geometry => "geometry",
            Cause::Other => "other",
        }
    }

    /// The cause of a non-match: `never` in the stricter need `more` is
    /// geometry (a doorway or a gap). Else the first cause, in the
    /// spec's order, among the words `more` has that `less` lacks, or
    /// among all of `more`'s when it adds none.
    pub fn of(more: &Expr, less: &Expr) -> Cause {
        let m: BTreeSet<&str> = more.words().collect();
        let l: BTreeSet<&str> = less.words().collect();
        if m.contains("never") {
            return Cause::Geometry;
        }
        let added: BTreeSet<&str> = m.difference(&l).copied().collect();
        let from = if added.is_empty() { &m } else { &added };
        (from.iter().filter_map(|w| word(w)).min()).unwrap_or(Cause::Other)
    }
}

/// The cause a word stands for, if any.
fn word(word: &str) -> Option<Cause> {
    let head = word.split_once(':').map_or(word, |(h, _)| h);
    let Some(ability) = Ability::from_word(head) else {
        return Some(match head {
            // An enemy with no kill word of its own yet, too.
            w if w.starts_with("kill-") => Cause::Enemies,
            // The water's level, set by the Lullaby at a marker.
            "water" => Cause::Songs,
            "defeat" | "own" => Cause::Enemies,
            "flag" => Cause::Flags,
            "event" | "beat" => Cause::Events,
            "child" | "adult" => Cause::Geometry,
            _ => return None,
        });
    };
    use Ability::*;
    Some(match ability {
        song if zootr_logic::melody::WORDS.contains(&song) => Cause::Songs,
        Boomerang | Slingshot | Bow | Shoot | Projectile | Melee | FlareDancer | StunScrub
        | BeatDekuScrub | KnockDown => Cause::Enemies,
        kill if kill.word().starts_with("kill-") => Cause::Enemies,
        FarSwitch => Cause::Flags,
        Hookshot | Longshot | HoverBoots => Cause::Reach,
        ZoraTunic | IronBoots | BlueFire | Lens | GoronTunic | MaskOfTruth => Cause::Hazards,
        Push | Smash | Explosives | Hammer | Bombs | Bombchus | Lift | SilverGauntlets
        | GoldGauntlets | GoronBracelet => Cause::Blocks,
        PassGerudoGuards | KakarikoGateOpen | TrialsCleared | Courtyard | FortressSide
        | MaskShop | ForestTrialOpen | FireTrialOpen | WaterTrialOpen | SpiritTrialOpen
        | ShadowTrialOpen | LightTrialOpen | ForestTrialCleared | FireTrialCleared
        | WaterTrialCleared | SpiritTrialCleared | ShadowTrialCleared | LightTrialCleared => {
            Cause::Events
        }
        Jump | Swim | Dive | SilverScale | CraterGap | ValleyCrossing => Cause::Geometry,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_logic::rules::parse;

    fn lines(ls: &[&str]) -> Vec<String> {
        ls.iter().map(|l| (*l).to_owned()).collect()
    }

    #[test]
    fn a_label_is_the_strongest_kind_of_evidence() {
        let ref_line = "Ship: the room's exit needs the hookshot";
        let data_line = "game data: a fire wall at 1.0, 2.0, 3.0";
        assert_eq!(Label::of(&lines(&[ref_line])), Label::Refs);
        assert_eq!(Label::of(&lines(&[ref_line, data_line])), Label::Data);
        let play_line = "playtest 2026-11-29, a slot: the wall held";
        assert_eq!(
            Label::of(&lines(&[ref_line, data_line, play_line])),
            Label::Play
        );
        let cited = "as Pot 1: playtest 2026-11-30 (a round) and both references";
        assert_eq!(Label::of(&lines(&[cited])), Label::Play);
        let guide = "guide (raw/fake/fake-temple.md:12): take the left door";
        assert_eq!(Label::of(&lines(&[guide])), Label::Other);
        assert_eq!(Label::of(&[]), Label::Other);
        let verified = "playtest 2026-12-08, the maintainer: the fake ledge needs the Hookshot";
        assert_eq!(Label::of(&lines(&[play_line, verified])), Label::Verified);
    }

    #[test]
    fn a_cause_is_read_off_the_words_the_stricter_need_adds() {
        let of = |more: &str, less: &str| Cause::of(&parse(more).unwrap(), &parse(less).unwrap());
        assert_eq!(of("hookshot and zeldas-lullaby", "hookshot"), Cause::Songs);
        assert_eq!(of("water:low and hookshot", "hookshot"), Cause::Songs);
        assert_eq!(of("flag:#0000002a or bow", "always"), Cause::Enemies);
        assert_eq!(of("flag:#0000002a", "always"), Cause::Flags);
        assert_eq!(of("kill-fake", "always"), Cause::Enemies);
        assert_eq!(of("never", "always"), Cause::Geometry);
        assert_eq!(of("push and lens", "lens or push"), Cause::Hazards);
        assert_eq!(of("event:fake-note", "always"), Cause::Events);
        assert_eq!(of("fake-word", "always"), Cause::Other);
    }
}
