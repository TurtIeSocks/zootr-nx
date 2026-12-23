//! `probe hurts --by-link`: each of Link's attacks (`player/attacks.toml`)
//! against one damage table, worked out the way `main` does (see
//! [`zootr_logic::damage::damage`]).

use anyhow::Result;
use ounce_romfs::Romfs;

use zootr_logic::damage::attacks::{Attack, Breaks, Landed, attacks, breaks, impact, land};
use zootr_logic::damage::{Hit, Table, damage, joined, named};

/// What `b` says in the table's `breaks` column.
fn verdict(b: Breaks) -> String {
    match b {
        Breaks::Never => "never (no Life)".into(),
        Breaks::Unknown => "? (no power)".into(),
        Breaks::No => "no".into(),
        Breaks::In(1) => "yes".into(),
        Breaks::In(n) => format!("{n} hits"),
        Breaks::Burns => "burns".into(),
    }
}

/// One row: the move, the age it was read for, what it carries, its
/// damage and whether it breaks `t`.
fn row(a: &Attack, kind: &str, age: &str, hit: &Hit, t: &Table) -> String {
    let dealt = damage(t, hit);
    let power = hit.power.map_or("?".into(), |p| p.to_string());
    let shown = dealt.map_or("?".into(), |d| d.to_string());
    format!(
        "    {:16} {:11} {:5} {:15} {:9} {:5} x{:<4} {:4} {:16} {}",
        a.item,
        kind,
        age,
        named(hit.ty),
        joined(&hit.elements),
        power,
        hit.multiplier,
        shown,
        verdict(breaks(t, hit, a.burns)),
        joined(&hit.attributes),
    )
}

/// `l`'s rows against `t`. Link's own moves are shown once when both
/// ages' packs agree.
fn rows(l: &Landed, t: &Table) -> Vec<String> {
    let a = l.attack;
    let mut out = vec![];
    let link = |age: &str| (l.hits.iter()).find(|(g, _)| *g == Some(age));
    let both = |h: Option<&(Option<&str>, Hit)>| h.map(|(_, h)| row(a, &a.kind, "both", h, t));
    let (child, adult) = (link("child"), link("adult"));
    if child.is_some() || adult.is_some() {
        match both(child) {
            Some(r) if both(child) == both(adult) => out.push(r),
            _ => out.extend(
                [child, adult]
                    .into_iter()
                    .flatten()
                    .map(|(age, h)| row(a, &a.kind, age.unwrap_or("-"), h, t)),
            ),
        }
    }
    let shared = l.hits.iter().filter(|(age, _)| age.is_none());
    out.extend(shared.map(|(_, h)| row(a, &a.kind, "-", h, t)));
    if l.hits.is_empty() {
        out.push(format!(
            "    {:16} {:11} not in its attack file",
            a.item, a.kind
        ));
    }
    if let Some(h) = impact(a, t) {
        out.push(row(a, &format!("{} impact", a.kind), "-", &h, t));
    }
    out
}

/// Each of Link's attacks against `t`.
pub(super) fn print(romfs: &Romfs, t: &Table) -> Result<()> {
    println!(
        "  Link's attacks: damage = floor((power + add) x rate x multiplier [x exception rate])"
    );
    println!(
        "    {:16} {:11} {:5} {:15} {:9} {:5} {:5} {:4} {:16} attributes",
        "item", "move", "age", "type", "elements", "power", "mult", "dmg", "breaks"
    );
    for l in land(romfs, &attacks().attack)? {
        for r in rows(&l, t) {
            println!("{r}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verdicts_count_hits_that_add_up() {
        assert_eq!(verdict(Breaks::In(1)), "yes");
        assert_eq!(verdict(Breaks::In(3)), "3 hits");
        assert_eq!(verdict(Breaks::No), "no");
        assert_eq!(verdict(Breaks::Never), "never (no Life)");
        assert_eq!(verdict(Breaks::Unknown), "? (no power)");
        assert_eq!(verdict(Breaks::Burns), "burns");
    }
}
