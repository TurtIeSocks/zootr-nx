//! Object kinds: what each placed object and enemy needs and does, in
//! `baseline/kinds.toml` from `zootr logic derive --kinds`, with
//! `confirmed/kinds.toml` laid over it (room reach spec).

use anyhow::{Context, Result};
use serde::Deserialize;

use super::Expr;
use super::data::{Lines, Origin, debug_but_origin, placed};
use super::files::always;
use super::rooms::{Entry, overlay, rule, unique};

/// The file's name in each tier's folder.
pub const FILE: &str = "kinds.toml";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KindFile {
    #[serde(default)]
    kind: Vec<toml::Spanned<Kind>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kind {
    /// The actor name's hash.
    pub hash: u32,
    pub name: String,
    /// What getting past or using one needs.
    pub uses: String,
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
    uses,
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
        self.sets == Sets::Flag && self.uses == super::HIT
    }

    /// A copy that uses `uses`, for `why`: one placement's own rule, like
    /// a web a stick lit nearby burns.
    pub fn using(&self, uses: String, why: String) -> Result<Self> {
        Ok(Self {
            hash: self.hash,
            name: self.name.clone(),
            expr: rule(&uses).with_context(|| self.key())?,
            uses,
            sets: self.sets,
            why,
            guess: self.guess,
            evidence: self.evidence.clone(),
            origin: self.origin.clone(),
        })
    }
}

/// What a kind does once used.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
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
        k.expr = rule(&k.uses).with_context(|| format!("{}: {}", k.origin, k.key()))?;
    }
    Ok(kinds)
}

/// The folders under the data root the kinds files sit in, until they
/// move to `actors/`.
const TIERS: [&str; 2] = ["baseline/", "confirmed/"];

/// Whether the data file at `path` is a kinds file.
pub(super) fn claims(path: &str) -> bool {
    TIERS.iter().any(|t| path.strip_prefix(t) == Some(FILE))
}

/// The kinds, confirmed over baseline, from the room files' list.
pub(super) fn load(files: &[(&str, &str)]) -> Result<Vec<Kind>> {
    let file = |tier: &str| {
        let path = format!("{tier}{FILE}");
        let text = files.iter().find(|(n, _)| *n == path).map(|(_, t)| *t);
        text.map(|t| (path, t))
    };
    let [baseline, confirmed] = TIERS;
    let mut kinds = match file(baseline) {
        Some((path, t)) => parse(&path, t).with_context(|| format!("logic/{path}"))?,
        None => Vec::new(),
    };
    if let Some((path, t)) = file(confirmed) {
        let at = || format!("logic/{path}");
        let confirmed = parse(&path, t).with_context(at)?;
        overlay(&mut kinds, confirmed).with_context(at)?;
    }
    Ok(kinds)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = r#"
        [[kind]]
        hash = 0x5e6f7a8b
        name = "Fake Web A 02"
        uses = "explosives or fire"
        sets = "opens"
        why = "full damage from Bomb, Fire"
        [[kind]]
        hash = 0x00000001
        name = "Fake Eye"
        uses = "slingshot"
        sets = "flag"
        why = "its name"
        guess = true
    "#;

    #[test]
    fn a_confirmed_kind_replaces_its_baseline_entry() {
        let confirmed = r#"
            [[kind]]
            hash = 1
            name = "Fake Eye"
            uses = "slingshot or bow"
            sets = "flag"
            why = "live: bow hit it"
            evidence = ["fake-trace"]
        "#;
        let kinds = load(&[
            ("baseline/kinds.toml", BASE),
            ("confirmed/kinds.toml", confirmed),
        ])
        .unwrap();
        let eye = kinds.iter().find(|k| k.hash == 1).unwrap();
        assert_eq!((eye.uses.as_str(), eye.guess), ("slingshot or bow", false));
        assert_eq!(eye.origin.to_string(), "confirmed/kinds.toml:2");
        assert_eq!(kinds[0].origin.to_string(), "baseline/kinds.toml:2");
        assert_eq!(kinds[0].sets, Sets::Opens);
    }

    #[test]
    fn a_confirmed_kind_the_baseline_lacks_is_an_error() {
        let orphan = r#"
            [[kind]]
            hash = 2
            name = "Fake Gone"
            uses = "always"
            sets = "none"
            why = "gone"
            evidence = ["fake-trace"]
        "#;
        let err = load(&[
            ("baseline/kinds.toml", BASE),
            ("confirmed/kinds.toml", orphan),
        ])
        .unwrap_err();
        let err = format!("{err:#}");
        assert!(
            err.contains("confirmed/kinds.toml:2: confirmed kind #00000002 has no baseline entry"),
            "{err}"
        );
    }
}
