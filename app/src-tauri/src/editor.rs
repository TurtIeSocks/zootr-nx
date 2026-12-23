//! Opening a logic file at a line for the map's dev mode: the Developer
//! Tools' editor command, a template with `{path}` and `{line}` split into
//! words as a shell would and run with no shell, or the system's default
//! app without it.

use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use zootr_game::platform;

/// Opens `path` at `line` with `template`, or in the system's default app
/// for its kind when `template` is blank.
pub(crate) fn open(template: &str, path: &Path, line: u32) -> Result<()> {
    if template.trim().is_empty() {
        return platform::open_file(path)
            .with_context(|| format!("Couldn't open {}", path.display()));
    }
    let words = command(template, &path.to_string_lossy(), line)?;
    let (program, args) = words.split_first().context("The editor command is empty")?;
    let mut child = (platform::command(program).args(args).spawn())
        .with_context(|| format!("Couldn't run the editor command's `{program}`"))?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// The words of `template`, `{path}` and `{line}` filled in each, so a
/// path with spaces stays one word.
fn command(template: &str, path: &str, line: u32) -> Result<Vec<String>> {
    ensure!(
        template.contains("{path}"),
        "The editor command has no {{path}}"
    );
    let line = line.to_string();
    Ok((split(template)?.into_iter())
        .map(|w| w.replace("{path}", path).replace("{line}", &line))
        .collect())
}

/// `text` split into words as a POSIX shell splits them: blanks between,
/// `'...'` kept as it is, `"..."` with `\` escaping `"`, `\`, `$` and a
/// backquote, and `\` outside quotes keeping the next character.
fn split(text: &str) -> Result<Vec<String>> {
    let mut words = vec![];
    let mut word: Option<String> = None;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            c if c.is_whitespace() => words.extend(word.take()),
            '\'' => {
                let w = word.get_or_insert_with(String::new);
                loop {
                    match chars.next() {
                        Some('\'') => break,
                        Some(c) => w.push(c),
                        None => bail!("The editor command has an unclosed '"),
                    }
                }
            }
            '"' => {
                let w = word.get_or_insert_with(String::new);
                loop {
                    match chars.next() {
                        Some('"') => break,
                        Some('\\') => match chars.next() {
                            Some(c @ ('"' | '\\' | '$' | '`')) => w.push(c),
                            Some(c) => w.extend(['\\', c]),
                            None => bail!("The editor command has an unclosed \""),
                        },
                        Some(c) => w.push(c),
                        None => bail!("The editor command has an unclosed \""),
                    }
                }
            }
            '\\' => {
                let next = chars.next().context("The editor command ends in \\")?;
                word.get_or_insert_with(String::new).push(next);
            }
            c => word.get_or_insert_with(String::new).push(c),
        }
    }
    words.extend(word);
    Ok(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_split_as_a_shell_splits_them() {
        assert_eq!(
            split("code  -g {path}:{line}").unwrap(),
            ["code", "-g", "{path}:{line}"]
        );
        assert_eq!(
            split(r#"'/Applications/My Editor' "a \"b\" \x" c\ d ''"#).unwrap(),
            ["/Applications/My Editor", r#"a "b" \x"#, "c d", ""]
        );
        assert!(split("zed 'open").is_err());
        assert!(split("zed \"open").is_err());
        assert!(split("zed \\").is_err());
        assert!(split("  ").unwrap().is_empty());
    }

    #[test]
    fn the_path_and_line_fill_in_whole() {
        let got = command("subl {path}:{line}", "/a b/checks.toml", 12).unwrap();
        assert_eq!(got, ["subl", "/a b/checks.toml:12"]);
        let got = command("idea --line {line} {path}", "/x.toml", 3).unwrap();
        assert_eq!(got, ["idea", "--line", "3", "/x.toml"]);
        assert!(command("code -g", "/x.toml", 1).is_err());
    }
}
