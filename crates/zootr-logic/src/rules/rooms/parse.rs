//! A room file read: its keys unique, its knowledge well shaped, each
//! of its rules parsed.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, bail, ensure};

use super::{Entry, Expr, RoomFile};
use crate::rules::{defeat, friendly, parse};

pub(in crate::rules) fn unique<T: Entry>(list: &[T]) -> Result<()> {
    let mut seen = BTreeMap::new();
    for e in list {
        if let Some(other) = seen.insert(e.key(), e.origin()) {
            bail!("two entries for {}, at {other} and {}", e.key(), e.origin());
        }
    }
    Ok(())
}

pub(in crate::rules) fn rule(needs: &str) -> Result<Expr> {
    let mut expr = parse(needs)?;
    friendly::words(&mut expr)?;
    super::locks::shaped(&expr)?;
    Ok(expr)
}

/// Check `file`'s keys are unique and its knowledge well shaped, and parse
/// each of its rules.
pub(super) fn parse_rules(file: &mut RoomFile) -> Result<()> {
    unique(&file.link)?;
    unique(&file.spot_link)?;
    // A check may stand in several parts, once in each.
    let mut seen = BTreeSet::new();
    for c in &file.check {
        ensure!(
            seen.insert((c.hash, c.part)),
            "{}: two entries for {}",
            c.origin,
            c.key()
        );
    }
    unique(&file.flag)?;
    unique(&file.knowledge)?;
    unique(&file.bean)?;
    unique(&file.rupee)?;
    unique(&file.level)?;
    fn at<T: Entry>(e: &T) -> String {
        format!("{}: {}", e.origin(), e.key())
    }
    for k in &file.knowledge {
        k.shaped().with_context(|| at(k))?;
    }
    for p in &file.part {
        p.outlined().with_context(|| p.origin.to_string())?;
    }
    for l in &mut file.link {
        l.expr = rule(&l.needs).with_context(|| at(l))?;
        if l.off {
            l.expr = Expr::Word(crate::rules::NEVER.to_owned());
        }
    }
    for l in &mut file.spot_link {
        l.expr = rule(&l.needs).with_context(|| at(l))?;
    }
    for c in &mut file.check {
        ensure!(
            c.own() == !c.why.is_empty(),
            "{}: `needs` and `why` come together, or neither for its kind's need",
            at(c)
        );
        if !c.own() {
            continue;
        }
        c.expr = rule(&c.needs).with_context(|| at(c))?;
        defeat::scope(&mut c.expr, &c.hash.to_string());
    }
    for f in &mut file.flag {
        f.expr = rule(&f.needs).with_context(|| at(f))?;
        let asks = defeat::scope(&mut f.expr, &defeat::flag_scope(f.hash));
        ensure!(
            asks || f.defeats.is_empty(),
            "{}: `defeats` without `defeat`",
            at(f)
        );
    }
    for b in &mut file.bean {
        b.expr = rule(&b.needs).with_context(|| at(b))?;
    }
    for r in &mut file.rupee {
        r.expr = rule(&r.needs).with_context(|| at(r))?;
    }
    for l in &mut file.level {
        l.expr = rule(&l.needs).with_context(|| at(l))?;
    }
    Ok(())
}

/// Every check of `file` has a rule of its own: only a moved place's
/// drawn file leaves one to its kind (hand-owned places spec, A1).
pub(super) fn own_rules(file: &RoomFile) -> Result<()> {
    match file.check.iter().find(|c| !c.own()) {
        Some(c) => bail!(
            "{}: {} has no `needs`: only a moved place's drawn check takes its kind's",
            c.origin,
            c.key()
        ),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use crate::rules::rooms::load::tests::{PARTS, base, loaded};

    /// A link switched off loads as `never` and keeps its own rule in
    /// the file, which must still read (hand-owned places spec, A3).
    #[test]
    fn a_link_switched_off_needs_never_and_keeps_its_rule() {
        let off = PARTS.replacen(
            "needs = \"hookshot\"\n        via = \"hookshot\"",
            "needs = \"hookshot\"\n        off = true\n        via = \"hookshot\"",
            1,
        );
        let rooms = loaded(&[base(&off)]).unwrap();
        let link = &rooms[0].file.link[0];
        assert!(link.off);
        assert_eq!(
            (link.needs.as_str(), link.expr.to_string()),
            ("hookshot", "never".into())
        );
        assert!(!rooms[0].file.link[1].off);
        assert_eq!(rooms[0].file.link[1].expr.to_string(), "always");
        let unread = off.replacen("needs = \"hookshot\"", "needs = \"(hookshot\"", 1);
        assert!(loaded(&[base(&unread)]).is_err());
    }

    /// A zone's outline and its floor come together, with a height for each
    /// corner or none, and logic reads none of them (hand-owned places
    /// spec, A4).
    #[test]
    fn a_parts_outline_names_its_floor() {
        let with = |lines: &str| {
            PARTS.replacen(
                "why = \"fake ledge\"",
                &format!("why = \"fake ledge\"\n{lines}"),
                1,
            )
        };
        let drawn = with("outline = [[[0, 0], [4, 0], [4, 5]]]\nfloor = \"B1\"");
        let rooms = loaded(&[base(&drawn)]).unwrap();
        let part = &rooms[0].file.part[0];
        let corners: Vec<usize> = part.outline.iter().map(Vec::len).collect();
        assert_eq!((corners, part.floor.as_deref()), (vec![3], Some("B1")));
        let y = part.at.0[1];
        assert_eq!(part.corner_heights(), [[y; 3]], "its spot's");
        let high =
            with("outline = [[[0, 0], [4, 0], [4, 5]]]\nheights = [[1, 2.5, 3]]\nfloor = \"B1\"");
        let rooms = loaded(&[base(&high)]).unwrap();
        assert_eq!(rooms[0].file.part[0].corner_heights(), [[1.0, 2.5, 3.0]]);
        assert!(
            loaded(&[base(PARTS)]).unwrap()[0].file.part[0]
                .outline
                .is_empty()
        );
        for bad in [
            "outline = [[[0, 0], [4, 0], [4, 5]]]",
            "floor = \"B1\"",
            "outline = [[[0, 0], [4, 0]]]\nfloor = \"B1\"",
            "outline = [[[0, 0], [4, 0], [4, 5]], []]\nfloor = \"B1\"",
            "outline = [[[0, 0], [4, 0], [4, 5]]]\nfloor = \"B1\"\nheights = [[1, 2]]",
            "heights = [[1, 2, 3]]",
        ] {
            assert!(loaded(&[base(&with(bad))]).is_err(), "{bad}");
        }
    }
}
