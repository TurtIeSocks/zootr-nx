//! Whether a value holds to a schema: draft 7's rules, for the keywords
//! our schemas use. One it doesn't know panics, so a new one can't go
//! unread.

use std::collections::BTreeMap;

use regex::Regex;
use serde_json::{Map, Value};

/// A schema file, whose `$ref`s are its own definitions.
pub struct Schema {
    pub root: Value,
    /// Each `pattern` in it, read once.
    patterns: BTreeMap<String, Regex>,
}

impl Schema {
    pub fn new(root: Value) -> Schema {
        let mut patterns = BTreeMap::new();
        let mut left = vec![&root];
        while let Some(part) = left.pop() {
            if let Some(pattern) = part.get("pattern").and_then(Value::as_str) {
                let read = Regex::new(pattern).expect("a pattern reads");
                patterns.insert(pattern.to_owned(), read);
            }
            left.extend(part.as_object().into_iter().flat_map(Map::values));
            left.extend(part.as_array().into_iter().flatten());
        }
        Schema { root, patterns }
    }

    /// What is wrong in `value`, a line each.
    pub fn errors(&self, value: &Value) -> Vec<String> {
        self.under(&self.root, value, "")
    }

    /// What is wrong in `value`, found at `at`, by the part `schema`.
    fn under(&self, schema: &Value, value: &Value, at: &str) -> Vec<String> {
        let schema = match schema {
            Value::Bool(true) => return vec![],
            Value::Bool(false) => return vec![format!("{at}: nothing goes here")],
            schema => schema.as_object().expect("a schema is a table"),
        };
        // Draft 7 reads nothing beside a `$ref`.
        if let Some(to) = schema.get("$ref") {
            let to = to.as_str().and_then(|to| to.strip_prefix('#'));
            let to = to.and_then(|to| self.root.pointer(to));
            return self.under(to.expect("a $ref is to a definition"), value, at);
        }
        (schema.iter())
            .flat_map(|(keyword, asked)| self.keyword(schema, keyword, asked, value, at))
            .collect()
    }

    /// What `keyword` of `schema`, set to `asked`, finds wrong.
    fn keyword(
        &self,
        schema: &Map<String, Value>,
        keyword: &str,
        asked: &Value,
        value: &Value,
        at: &str,
    ) -> Vec<String> {
        let holds = |schema: &Value| self.under(schema, value, at).is_empty();
        let list = || asked.as_array().expect("a list").iter();
        let items = value.as_array().map(Vec::as_slice).unwrap_or_default();
        let number = || asked.as_f64().expect("a number");
        let refused = match keyword {
            "type" => match asked {
                Value::Array(_) => !list().any(|t| is(value, t)),
                one => !is(value, one),
            },
            "enum" => !list().any(|v| v == value),
            "const" => asked != value,
            "minimum" => value.as_f64().is_some_and(|n| n < number()),
            "pattern" => {
                let pattern = &self.patterns[asked.as_str().expect("a pattern")];
                value.as_str().is_some_and(|text| !pattern.is_match(text))
            }
            "minItems" => value.is_array() && (items.len() as f64) < number(),
            "maxItems" => items.len() as f64 > number(),
            "anyOf" => !list().any(holds),
            "oneOf" => list().filter(|one| holds(one)).count() != 1,
            "allOf" => return list().flat_map(|one| self.under(one, value, at)).collect(),
            "if" => {
                let then = schema.get(if holds(asked) { "then" } else { "else" });
                return then.map_or(vec![], |then| self.under(then, value, at));
            }
            "items" => {
                let each = items.iter().enumerate();
                return each
                    .flat_map(|(n, item)| self.under(asked, item, &format!("{at}/{n}")))
                    .collect();
            }
            "required" => {
                let Some(table) = value.as_object() else {
                    return vec![];
                };
                return list()
                    .filter(|key| !table.contains_key(key.as_str().expect("a key")))
                    .map(|key| format!("{at}: no {key}"))
                    .collect();
            }
            "properties" | "additionalProperties" => {
                let named = schema.get("properties").and_then(Value::as_object);
                let own = |key: &str| named.and_then(|named| named.get(key));
                return (value.as_object().into_iter().flatten())
                    .filter_map(|(key, value)| match (keyword, own(key)) {
                        ("properties", Some(own)) => Some((key, value, own)),
                        ("additionalProperties", None) => Some((key, value, asked)),
                        _ => None,
                    })
                    .flat_map(|(key, value, own)| self.under(own, value, &format!("{at}/{key}")))
                    .collect();
            }
            // Read with `if`.
            "then" | "else" => false,
            // For whoever reads or completes it. A format is a note too.
            "$schema" | "title" | "description" | "default" | "definitions" | "format"
            | "x-taplo" => false,
            other => panic!("{other}: a keyword `holds.rs` doesn't know"),
        };
        if refused {
            vec![format!("{at}: {value} isn't what `{keyword}` asks")]
        } else {
            vec![]
        }
    }
}

/// Whether `value` is of draft 7's type `name`.
fn is(value: &Value, name: &Value) -> bool {
    match name.as_str().expect("a type") {
        "null" => value.is_null(),
        "boolean" => value.is_boolean(),
        "string" => value.is_string(),
        "array" => value.is_array(),
        "object" => value.is_object(),
        "number" => value.is_number(),
        "integer" => value.is_i64() || value.is_u64() || value.as_f64().is_some_and(whole),
        other => panic!("{other}: a type draft 7 doesn't have"),
    }
}

/// Whether `n` has no fraction.
fn whole(n: f64) -> bool {
    n.fract() == 0.0
}
