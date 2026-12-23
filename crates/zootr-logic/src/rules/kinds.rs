//! Object kinds: what each placed object and enemy needs and does, by
//! group under `actors/`: each group's `.derived.toml` from `zootr logic
//! derive --kinds`, with yours beside it laid over it (logic layout spec,
//! "Actor groups").

use anyhow::{Context, Result};
use schemars::JsonSchema;
use serde::Deserialize;

use super::Expr;
use super::data::{Lines, Origin, debug_but_origin, placed};
use super::files::always;
use super::rooms::{Entry, overlay, rule, unique};

/// The folder under the data root the kinds files sit in.
pub const DIR: &str = "actors/";

/// What an actor is, which says the file its kind is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    /// Anything Link fights.
    Enemies,
    /// What stands in the way: walls, boulders, webs, blocks.
    Obstacles,
    /// What Link stands on, climbs or hooks.
    Terrain,
    /// What holds an item the seed deals.
    Checks,
    /// What sets a flag when used.
    Switches,
    /// What's in a room but asks nothing of Link.
    Scenery,
}

impl Group {
    pub const ALL: [Group; 6] = [
        Group::Enemies,
        Group::Obstacles,
        Group::Terrain,
        Group::Checks,
        Group::Switches,
        Group::Scenery,
    ];

    pub fn word(self) -> &'static str {
        match self {
            Group::Enemies => "enemies",
            Group::Obstacles => "obstacles",
            Group::Terrain => "terrain",
            Group::Checks => "checks",
            Group::Switches => "switches",
            Group::Scenery => "scenery",
        }
    }

    /// Derive's file of the group, by its path in the data tree.
    pub fn derived(self) -> String {
        format!("{DIR}{}.derived.toml", self.word())
    }

    /// Your file of the group, by its path in the data tree.
    pub fn yours(self) -> String {
        format!("{DIR}{}.toml", self.word())
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct KindFile {
    #[serde(default)]
    #[schemars(with = "Vec<Kind>")]
    kind: Vec<toml::Spanned<Kind>>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Kind {
    /// The actor name's hash.
    pub hash: u32,
    pub name: String,
    /// What getting past or using one needs.
    pub needs: String,
    pub sets: Sets,
    /// For people reading the file: nothing reads it back.
    pub why: String,
    /// Settled by its name, not the game's data: a live test settles it.
    #[serde(default)]
    pub guess: bool,
    #[serde(default)]
    pub evidence: Vec<String>,
    #[serde(skip, default = "always")]
    pub expr: Expr,
    #[serde(skip)]
    pub origin: Origin,
}

debug_but_origin!(Kind {
    hash,
    name,
    needs,
    sets,
    why,
    guess,
    evidence,
    expr
});

placed!(Kind);

impl Kind {
    /// Whether it's a hit switch: a flag any attack sets, so where it
    /// hangs says which attacks reach it.
    pub fn hit(&self) -> bool {
        self.sets == Sets::Flag && self.needs == super::HIT.word()
    }

    /// A copy that needs `needs`, for `why`: one placement's own rule, like
    /// a web a stick lit nearby burns.
    pub fn needing(&self, needs: String, why: String) -> Result<Self> {
        Ok(Self {
            hash: self.hash,
            name: self.name.clone(),
            expr: rule(&needs).with_context(|| self.key())?,
            needs,
            sets: self.sets,
            why,
            guess: self.guess,
            evidence: self.evidence.clone(),
            origin: self.origin.clone(),
        })
    }
}

/// What a kind does once used.
#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq, Eq)]
pub enum Sets {
    /// Gone, or open: the way past it is free.
    #[serde(rename = "opens")]
    Opens,
    /// Sets a flag its placement's level logic reads.
    #[serde(rename = "flag")]
    Flag,
    /// The hookshot latches onto it.
    #[serde(rename = "target:hookshot")]
    TargetHookshot,
    /// Carries Link: it moves, rises, sinks or floats.
    #[serde(rename = "platform")]
    Platform,
    /// An enemy: beating it, with its room's others, sets the flag that
    /// clearing the room sets.
    #[serde(rename = "defeat")]
    Defeat,
    #[serde(rename = "none")]
    None,
}

impl Sets {
    pub fn word(self) -> &'static str {
        match self {
            Sets::Opens => "opens",
            Sets::Flag => "flag",
            Sets::TargetHookshot => "target:hookshot",
            Sets::Platform => "platform",
            Sets::Defeat => "defeat",
            Sets::None => "none",
        }
    }
}

impl Entry for Kind {
    fn key(&self) -> String {
        format!("kind #{:08x}", self.hash)
    }
    fn evidence(&self) -> &[String] {
        &self.evidence
    }
    fn origin(&self) -> &Origin {
        &self.origin
    }
}

fn parse(path: &str, text: &str) -> Result<Vec<Kind>> {
    let lines = Lines::new(path, text);
    let mut kinds = lines.place(toml::from_str::<KindFile>(text)?.kind);
    unique(&kinds)?;
    for k in &mut kinds {
        k.expr = rule(&k.needs).with_context(|| format!("{}: {}", k.origin, k.key()))?;
    }
    Ok(kinds)
}

/// Whether the data file at `path` is a kinds file.
pub(super) fn claims(path: &str) -> bool {
    (Group::ALL.iter()).any(|g| path == g.derived() || path == g.yours())
}

/// The kinds, yours over derived, from the data files' list. A kind of
/// yours sits in the group of what it does, and lays over its derived
/// kind by hash in whichever group derive filed that.
pub(super) fn load(files: &[(&str, &str)]) -> Result<Vec<Kind>> {
    let file = |path: String| {
        let text = files.iter().find(|(n, _)| *n == path).map(|(_, t)| *t);
        text.map(|t| (path, t))
    };
    let mut kinds = Vec::new();
    let mut yours = Vec::new();
    for g in Group::ALL {
        if let Some((path, t)) = file(g.derived()) {
            kinds.extend(parse(&path, t).with_context(|| format!("logic/{path}"))?);
        }
        if let Some((path, t)) = file(g.yours()) {
            yours.extend(parse(&path, t).with_context(|| format!("logic/{path}"))?);
        }
    }
    unique(&kinds)?;
    // Derive lists every kind by name in one order, whatever its group.
    kinds.sort_by(|a, b| (&a.name, a.hash).cmp(&(&b.name, b.hash)));
    // One overlay for every group, so a kind twice in yours is an error.
    overlay(&mut kinds, yours).with_context(|| format!("logic/{DIR}"))?;
    Ok(kinds)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = r#"
        [[kind]]
        hash = 0x5e6f7a8b
        name = "Fake Web A 02"
        needs = "explosives or fire"
        sets = "opens"
        why = "full damage from Bomb, Fire"
        [[kind]]
        hash = 0x00000001
        name = "Fake Eye"
        needs = "slingshot"
        sets = "flag"
        why = "its name"
        guess = true
    "#;

    #[test]
    fn a_kind_of_yours_replaces_its_derived_entry() {
        let confirmed = r#"
            [[kind]]
            hash = 1
            name = "Fake Eye"
            needs = "slingshot or bow"
            sets = "flag"
            why = "live: bow hit it"
            evidence = ["fake-trace"]
        "#;
        let kinds = load(&[
            ("actors/obstacles.derived.toml", BASE),
            ("actors/obstacles.toml", confirmed),
        ])
        .unwrap();
        let eye = kinds.iter().find(|k| k.hash == 1).unwrap();
        assert_eq!((eye.needs.as_str(), eye.guess), ("slingshot or bow", false));
        assert_eq!(eye.origin.to_string(), "actors/obstacles.toml:2");
        assert_eq!(
            kinds[1].origin.to_string(),
            "actors/obstacles.derived.toml:2"
        );
        assert_eq!(kinds[1].sets, Sets::Opens);
    }

    #[test]
    fn a_kind_of_yours_with_no_derived_entry_is_an_error() {
        let orphan = r#"
            [[kind]]
            hash = 2
            name = "Fake Gone"
            needs = "always"
            sets = "none"
            why = "gone"
            evidence = ["fake-trace"]
        "#;
        let err = load(&[
            ("actors/obstacles.derived.toml", BASE),
            ("actors/switches.toml", orphan),
        ])
        .unwrap_err();
        let err = format!("{err:#}");
        assert!(
            err.contains("actors/switches.toml:2: confirmed kind #00000002 has no baseline entry"),
            "{err}"
        );
    }

    #[test]
    fn the_groups_load_as_one_list_in_derives_order() {
        let web = "[[kind]]\nhash = 3\nname = \"Fake Bush\"\nneeds = \"always\"\nsets = \"none\"\nwhy = \"x\"\n";
        let kinds = load(&[
            ("actors/obstacles.derived.toml", BASE),
            ("actors/scenery.derived.toml", web),
        ])
        .unwrap();
        let names: Vec<&str> = kinds.iter().map(|k| k.name.as_str()).collect();
        assert_eq!(names, ["Fake Bush", "Fake Eye", "Fake Web A 02"]);
        assert_eq!(kinds[0].origin.to_string(), "actors/scenery.derived.toml:1");
    }

    #[test]
    fn a_kind_of_yours_lays_over_its_derived_kind_in_another_group() {
        let opens = r#"
            [[kind]]
            hash = 1
            name = "Fake Eye"
            needs = "bow"
            sets = "opens"
            why = "live"
            evidence = ["fake-trace"]
        "#;
        let kinds = load(&[
            ("actors/obstacles.toml", opens),
            ("actors/scenery.derived.toml", BASE),
        ])
        .unwrap();
        let eye = kinds.iter().find(|k| k.hash == 1).unwrap();
        assert_eq!(eye.origin.to_string(), "actors/obstacles.toml:2");
        assert_eq!(kinds.len(), 2);
    }

    #[test]
    fn a_kind_twice_in_yours_is_an_error() {
        let eye = "[[kind]]\nhash = 1\nname = \"Fake Eye\"\nneeds = \"bow\"\nsets = \"flag\"\nwhy = \"live\"\nevidence = [\"fake-trace\"]\n";
        let err = load(&[
            ("actors/obstacles.derived.toml", BASE),
            ("actors/obstacles.toml", eye),
            ("actors/switches.toml", eye),
        ])
        .unwrap_err();
        assert!(
            format!("{err:#}").contains("two entries for kind #00000001"),
            "{err:#}"
        );
    }
}
