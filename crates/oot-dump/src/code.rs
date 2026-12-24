//! Our own source as code alone, for the scans that look for what it uses.

/// `text`, some Rust, with no comment and nothing inside its quotes. Each
/// newline stays, so what's left is on its own line.
pub(crate) fn code(text: &str) -> String {
    let mut code = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(['/', '"', '\'']) {
        code.push_str(&rest[..at]);
        rest = &rest[at..];
        // What opens here, what of it goes, and what closes it.
        let (open, gone, close) = match rest.as_bytes()[0] {
            b'"' => {
                let gone = string(&rest[1..], hashes(&code));
                ("\"", gone, "\"")
            }
            b'\'' => match char_literal(&rest[1..]) {
                Some(gone) => ("'", gone, "'"),
                None => ("'", 0, ""),
            },
            _ => match comment(rest) {
                Some(gone) => ("", gone, ""),
                None => ("/", 0, ""),
            },
        };
        let (inside, after) = rest[open.len()..].split_at(gone);
        // One the file ends in has no close.
        let (close, after) = after.split_at(close.len().min(after.len()));
        code.push_str(open);
        code.extend(inside.matches('\n'));
        code.push_str(close);
        rest = after;
    }
    code + rest
}

/// How long the comment `text` starts with is, its newline left out.
fn comment(text: &str) -> Option<usize> {
    if text.starts_with("//") {
        return Some(text.find('\n').unwrap_or(text.len()));
    }
    if !text.starts_with("/*") {
        return None;
    }
    // One comment can hold another.
    let (mut at, mut open) = (2, 1);
    while open > 0 {
        let rest = &text[at..];
        let Some(end) = rest.find("*/") else {
            return Some(text.len());
        };
        match rest[..end].find("/*") {
            Some(start) => (at, open) = (at + start + 2, open + 1),
            None => (at, open) = (at + end + 2, open - 1),
        }
    }
    Some(at)
}

/// How many `#` the raw string about to open after `code` closes with.
/// `None` for a string that isn't raw.
fn hashes(code: &str) -> Option<usize> {
    let before = code.trim_end_matches('#');
    matches!(word_before(before), "r" | "br" | "cr").then(|| code.len() - before.len())
}

/// How long the inside of the string `text` starts in is.
fn string(text: &str, raw: Option<usize>) -> usize {
    let end = match raw {
        Some(hashes) => text.find(&format!("\"{}", "#".repeat(hashes))),
        None => unescaped(text, '"'),
    };
    end.unwrap_or(text.len())
}

/// How long the inside of the char `text` starts in is. `None` where the
/// quote before it starts a lifetime.
fn char_literal(text: &str) -> Option<usize> {
    let first = text.chars().next()?;
    match first {
        '\\' => unescaped(text, '\''),
        _ => text[first.len_utf8()..]
            .starts_with('\'')
            .then_some(first.len_utf8()),
    }
}

/// Where the first `end` with no backslash before it is.
fn unescaped(text: &str, end: char) -> Option<usize> {
    let mut chars = text.char_indices();
    while let Some((at, c)) = chars.next() {
        if c == '\\' {
            chars.next();
        } else if c == end {
            return Some(at);
        }
    }
    None
}

/// The line `at` is on in `code`.
pub(crate) fn line(code: &str, at: usize) -> usize {
    code[..at].matches('\n').count() + 1
}

/// Whether `c` can be part of a name in code.
pub fn in_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The word `text` ends in, empty when it ends in none.
pub(crate) fn word_before(text: &str) -> &str {
    &text[text.trim_end_matches(in_word).len()..]
}

/// The word `text` starts with, empty when it starts with none.
pub(crate) fn word_after(text: &str) -> &str {
    &text[..text.len() - text.trim_start_matches(in_word).len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_go_and_their_newlines_stay() {
        assert_eq!(code("a // b\nc /* d\n/* e */ f */ g"), "a \nc \n g");
        assert_eq!(code("a / b; // \"c\nd"), "a / b; \nd");
    }

    #[test]
    fn a_string_keeps_its_quotes_alone() {
        assert_eq!(
            code(r#"f("a // b\\", "\"c", b"d") // e"#),
            r#"f("", "", b"") "#
        );
        assert_eq!(code("f(\"a\nb\", c)"), "f(\"\n\", c)");
    }

    #[test]
    fn a_raw_string_ends_at_its_own_hashes() {
        assert_eq!(
            code(r###"f(r"a\", 1, r#"b "c" "#, 2)"###),
            r###"f(r"", 1, r#""#, 2)"###
        );
        assert_eq!(code("br##\"a\"# b\"##; c"), "br##\"\"##; c");
    }

    #[test]
    fn a_quote_in_a_char_opens_no_string() {
        assert_eq!(code(r#"['"', '\'', '\\', 'a'] b"#), "['', '', '', ''] b");
        assert_eq!(code("fn f<'a>(x: &'a str) {}"), "fn f<'a>(x: &'a str) {}");
    }
}
