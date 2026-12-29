//! JSON with an entry a line, for the generated files the repo keeps. A
//! change to an entry then shows as its own line, not as one of the thirty
//! that a line for each brace gives it.

use serde_json::Value;

/// The longest entry kept on one line.
const WIDE: usize = 600;

/// How many plain values make a list of every check, which other files
/// have a line each for.
const EVERY: usize = 1000;

/// `value` as JSON: an entry that fits [`WIDE`] stays whole, as does a
/// list of [`EVERY`] check, and a longer one opens.
pub fn text(value: &Value) -> String {
    let mut text = write(value, 0);
    text.push('\n');
    text
}

fn write(value: &Value, depth: usize) -> String {
    let whole = value.to_string();
    if depth > 0 && whole.len() <= WIDE {
        return whole;
    }
    let ([open, close], entries): (_, Vec<String>) = match value {
        Value::Array(a) if a.len() < EVERY || a.iter().any(|v| v.is_array() || v.is_object()) => {
            (["[", "]"], a.iter().map(|v| write(v, depth + 1)).collect())
        }
        Value::Object(o) => {
            let entry = |(k, v): (&String, &Value)| {
                format!("{}: {}", Value::from(k.as_str()), write(v, depth + 1))
            };
            (["{", "}"], o.iter().map(entry).collect())
        }
        _ => return whole,
    };
    if entries.is_empty() {
        return whole;
    }
    let indent = " ".repeat(depth);
    let entries = entries.join(&format!(",\n{indent} "));
    format!("{open}\n{indent} {entries}\n{indent}{close}")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_long_entry_opens_and_a_short_one_or_every_check_takes_a_line() {
        let long = "x".repeat(WIDE);
        let every = vec![7; EVERY];
        let value = json!({ "a": [{ "b": 1 }, { "c": [long, 2] }], "d": every, "e": {} });
        let text = text(&value);
        assert_eq!(serde_json::from_str::<Value>(&text).unwrap(), value);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines[..5],
            ["{", " \"a\": [", "  {\"b\":1},", "  {", "   \"c\": ["]
        );
        assert!(lines[5].starts_with("    \"x"));
        assert_eq!(lines[6..10], ["    2", "   ]", "  }", " ],"]);
        assert!(lines[10].starts_with(" \"d\": [7,7,") && lines[10].ends_with("7],"));
        assert_eq!(lines[11..], [" \"e\": {}", "}"]);
    }
}
