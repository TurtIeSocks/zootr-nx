//! What a custom goal reads: every word one takes as the rules it asks at
//! each count, every group, and how much of a goal the app takes. Each
//! player's world parses their own goal and puts its rule where the
//! export left a `goal` (`goals.py`).

use serde_json::{Value, json};
use zootr_logic::goals::{Goal, words};
use zootr_logic::lang::{GROUPS, MOST_WAYS, MOST_WORDS};

use super::super::{CUSTOM, goal_forces, seed::open};
use super::*;

/// The least counts each word is read at: past Link's twenty hearts, whose
/// pieces and containers split another way at each count.
const COUNTS: u32 = 24;

/// Every word's rules and every group, for `goals.py`. `base` is the
/// settings every option is left open over.
pub(super) fn table(rules: &mut Rules, dump: &Dump, base: &Seed) -> Result<Value> {
    // An item only a goal names stays filler for every other player: each
    // world raises its own (`ZnxWorld.create_item`).
    let used = std::mem::take(&mut rules.used);
    let given = rules.item_settings.values().flatten().map(|(_, n)| *n);
    let given = given.chain(rules.start.items.values().copied()).max();
    let counts = COUNTS.max(given.unwrap_or(0) + 2);
    let open = open();
    let mut each = serde_json::Map::new();
    for word in words() {
        let mut read = |text: &str| -> Result<Value> {
            let need = dump.goal(&Goal::parse(text)?, &base.dealt.new_game, &open)?;
            let [child, adult] = [Era::Child, Era::Adult].map(|era| rules.rule(&need, era));
            ensure!(child == adult, "goal word `{text}` asks an age");
            Ok(child)
        };
        let mut row = json!({ "counted": word.counted });
        row["rules"] = match word.counted {
            true => steady(
                (1..=counts)
                    .map(|n| read(&format!("{}*{n}", word.text)))
                    .collect::<Result<_>>()?,
            )
            .with_context(|| format!("goal word `{}`", word.text))?
            .into(),
            false => json!([read(&word.text)?]),
        };
        let forces: Vec<Setting> = goal_forces(&word.text).collect();
        if !forces.is_empty() {
            row["forces"] = json!(forces);
        }
        each.insert(word.text, row);
    }
    rules.used = used;
    let gates: serde_json::Map<String, Value> = (CUSTOM.iter())
        .map(|(pick, goal)| (goal.to_string(), json!(At::Pick(*pick).word())))
        .collect();
    let groups: BTreeMap<&str, Vec<&str>> = (GROUPS.iter())
        .map(|(name, parts)| (*name, parts.concat()))
        .collect();
    Ok(json!({
        "gates": gates, "words": each, "groups": groups,
        "most": { "ways": MOST_WAYS, "words": MOST_WORDS },
    }))
}

/// `rules`, a word's at each count from 1, up to the last that isn't the
/// one before it with one more of each item: past it, every count is.
fn steady(mut rules: Vec<Value>) -> Result<Vec<Value>> {
    let odd = rules.windows(2).rposition(|two| more(&two[0]) != two[1]);
    let last = odd.map_or(1, |at| at + 2);
    ensure!(last < rules.len(), "its count never settles");
    rules.truncate(last);
    Ok(rules)
}

/// `rule` asking one more of each item (`goals.more`).
fn more(rule: &Value) -> Value {
    let mut out = rule.clone();
    match &mut out {
        Value::Object(o) => {
            for key in ["all", "any"] {
                if let Some(Value::Array(parts)) = o.get_mut(key) {
                    parts.iter_mut().for_each(|p| *p = more(p));
                }
            }
            if let Some(count) = o.get_mut("count") {
                *count = json!(count.as_u64().unwrap_or(0) + 1);
            }
            out
        }
        _ => out,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hold(count: u32) -> Value {
        json!({ "items": ["Fake Token"], "count": count })
    }

    #[test]
    fn a_word_that_only_counts_is_written_once() {
        let rules = steady((1..=5).map(hold).collect()).unwrap();
        assert_eq!(rules, [hold(1)]);
    }

    /// Link starts with two, so the first count that asks for one is 3.
    #[test]
    fn counts_link_starts_with_are_written_out() {
        let held = [true.into(), true.into()];
        let rules = steady(held.into_iter().chain((1..=3).map(hold)).collect()).unwrap();
        assert_eq!(rules, [true.into(), true.into(), hold(1)]);
    }

    #[test]
    fn a_count_that_never_settles_is_refused() {
        assert!(steady(vec![hold(1), hold(2), true.into()]).is_err());
    }
}
