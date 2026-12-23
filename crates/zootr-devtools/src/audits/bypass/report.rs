//! The bypass audit in words, as `zootr logic bypass` prints it.

use std::collections::BTreeMap;

use super::{Finding, List, Status, Verdict};

/// Each of `found` with what `list` says of it, short of those that hold or
/// that nothing reaches, then how many of each kind there are.
pub fn report(found: &[Finding], list: &List) -> String {
    let mut out = String::new();
    let mut count = BTreeMap::<&str, usize>::new();
    for f in found {
        let kind = match (&f.verdict, list.status(f)) {
            (Verdict::Holds, _) => "holds",
            (Verdict::Unreached, _) => "unreached",
            (Verdict::Unread(_), _) => "unread",
            (_, Some(Status::Ok)) => "ok",
            (_, Some(Status::Open)) => "open",
            (_, None) => "new",
        };
        *count.entry(kind).or_default() += 1;
        if !matches!(kind, "holds" | "unreached") {
            out += &format!("[{kind}] {f}");
        }
    }
    let counts: Vec<String> = count.iter().map(|(k, n)| format!("{n} {k}")).collect();
    out += &format!("{} gate-ages: {}\n", found.len(), counts.join(", "));
    out
}
