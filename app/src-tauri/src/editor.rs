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
    let program = words.first().context("The editor command is empty")?;
    platform::run_beside(&words)
        .with_context(|| format!("Couldn't run the editor command's `{program}`"))
}

/// The words of `template`, `{path}` and `{line}` filled in each, so a
/// path with spaces stays one word.
fn command(template: &str, path: &str, line: u32) -> Result<Vec<String>> {
    ensure!(
        template.contains("{path}"),
        "The editor command has no {{path}}"
    );
    let line = line.to_string();
    Ok((words(template, !cfg!(windows))?.into_iter())
        .map(|w| w.replace("{path}", path).replace("{line}", &line))
        .collect())
}

/// `text` split into words as a POSIX shell splits them: blanks between,
/// `'...'` kept as it is, `"..."` with `\` escaping `"`, `\`, `$` and a
/// backquote, and `\` outside quotes keeping the next character. Without
/// `escapes` a `\` is itself: Windows separates a path's folders with it.
fn words(text: &str, escapes: bool) -> Result<Vec<String>> {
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
                        Some('\\') if escapes => match chars.next() {
                            Some(c @ ('"' | '\\' | '$' | '`')) => w.push(c),
                            Some(c) => w.extend(['\\', c]),
                            None => bail!("The editor command has an unclosed \""),
                        },
                        Some(c) => w.push(c),
                        None => bail!("The editor command has an unclosed \""),
                    }
                }
            }
            '\\' if escapes => {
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
            words("code  -g {path}:{line}", true).unwrap(),
            ["code", "-g", "{path}:{line}"]
        );
        assert_eq!(
            words(r#"'/Applications/My Editor' "a \"b\" \x" c\ d ''"#, true).unwrap(),
            ["/Applications/My Editor", r#"a "b" \x"#, "c d", ""]
        );
        assert!(words("zed 'open", true).is_err());
        assert!(words("zed \"open", true).is_err());
        assert!(words("zed \\", true).is_err());
        assert!(words("  ", true).unwrap().is_empty());
    }

    /// A Windows path is written with the character other shells escape by.
    #[test]
    fn a_windows_path_keeps_its_backslashes() {
        assert_eq!(
            words(r#"C:\Fake\code.exe -g "C:\My Fake\" {path}"#, false).unwrap(),
            [r"C:\Fake\code.exe", "-g", r"C:\My Fake\", "{path}"]
        );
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
