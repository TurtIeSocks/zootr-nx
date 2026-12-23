//! The holders that are no check (`non-checks.toml`): no player name,
//! never dealt. Each has a label to read it by, which is never a check's
//! name (logic layout spec, "Names once").

use std::collections::BTreeMap;

use anyhow::{Context, Result, bail, ensure};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::rules::data::{Lines, Origin};

/// The labels' file, at the data root.
pub(in crate::rules) const FILE: &str = "non-checks.toml";

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(in crate::rules) struct File {
    #[serde(default)]
    #[schemars(with = "Vec<Holder>")]
    holder: Vec<toml::Spanned<Holder>>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Holder {
    hash: u64,
    label: String,
}

/// Each holder's label, by hash, from the labels' file among `files`: no
/// hash labeled twice, and none players have a name for.
pub(super) fn read(files: &[(&str, &str)]) -> Result<BTreeMap<u64, String>> {
    let mut out = BTreeMap::new();
    let Some(&(path, text)) = files.iter().find(|(p, _)| *p == FILE) else {
        return Ok(out);
    };
    let lines = Lines::new(path, text);
    let file: File = toml::from_str(text).with_context(|| path.to_owned())?;
    let mut origins: BTreeMap<u64, Origin> = BTreeMap::new();
    for holder in file.holder {
        let (holder, origin) = lines.take(holder);
        let hash = holder.hash;
        ensure!(
            crate::check_names::of(hash).is_none(),
            "{origin}: {hash} is a check, named in a checks.toml, so it has no label"
        );
        if let Some(other) = origins.insert(hash, origin.clone()) {
            bail!("holder {hash} is labeled twice, at {other} and {origin}");
        }
        out.insert(hash, holder.label);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_labels_read() {
        let text = crate::rules::data::built_in(FILE);
        let labels = read(&[(FILE, text)]).unwrap();
        assert!(labels.len() > 50, "{}", labels.len());
    }

    #[test]
    fn a_holder_labeled_twice_is_refused_where_both_are() {
        let text = "[[holder]]\nhash = 1\nlabel = \"a\"\n\n[[holder]]\nhash = 1\nlabel = \"b\"\n";
        let err = read(&[(FILE, text)]).err().unwrap().to_string();
        assert!(
            err.contains("non-checks.toml:1 and non-checks.toml:5"),
            "{err}"
        );
    }

    #[test]
    fn a_check_players_name_has_no_label() {
        needs_names!();
        let (&hash, _) = crate::check_names::all().first_key_value().unwrap();
        let text = format!("[[holder]]\nhash = {hash}\nlabel = \"a\"\n");
        assert!(read(&[(FILE, &text)]).is_err());
    }

    #[test]
    fn a_name_is_no_label() {
        let text = "[[holder]]\nhash = 1\nname = \"a\"\n";
        assert!(read(&[(FILE, text)]).is_err());
    }
}
