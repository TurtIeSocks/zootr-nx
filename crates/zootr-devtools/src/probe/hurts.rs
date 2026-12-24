//! `probe hurts`: what each kind of hit does to an enemy, from its damage
//! table, with the damage types named. Which of Link's weapons beat it.
//! The table and the damage are the logic's model ([`zootr_logic::damage`]).

use std::collections::BTreeSet;

use anyhow::{Result, ensure};
use ounce_romfs::Romfs;

use zootr_game::actors::ENEMY;
use zootr_game::checks::banc_files;
use zootr_logic::damage::{Rule, joined, named, rule, table};

/// `actor`'s Life and how each damage type multiplies a hit, lowest first,
/// then its exceptions (a Light Arrow kills a Stalfos outright).
fn hurts(romfs: &Romfs, actor: &str, by_link: bool) -> Result<()> {
    let Some(t) = table(romfs, actor)? else {
        println!("{actor}: no damage table");
        return Ok(());
    };
    let mut rates: Vec<(String, f32)> = t.rates.iter().map(|(k, v)| (named(*k), *v)).collect();
    rates.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
    let life = t.life.map_or_else(|| "none".into(), |l| l.to_string());
    println!("{actor}: Life {life}");
    let shown: Vec<String> = rates.iter().map(|(n, r)| format!("{n} {r}")).collect();
    println!("  rates: {}", shown.join(", "));
    for ex in &t.exceptions {
        let says = rule(ex.rule).map_or("unknown rule", Rule::says);
        for c in &ex.conditions {
            println!(
                "  except types {} attributes {} elements {}: rule #{:08x} ({says}), add {}, rate {} ({})",
                joined(&c.types),
                joined(&c.attributes),
                joined(&c.elements),
                ex.rule,
                ex.add,
                ex.rate,
                ex.text,
            );
        }
    }
    if let Some((damage, kills)) = t.shockwave {
        let kills = if kills { ", kills outright" } else { "" };
        println!("  hammer shockwave: damage {damage}{kills}");
    }
    if by_link {
        super::strikes::print(romfs, &t)?;
    }
    Ok(())
}

/// `actors`, then every enemy placed in `map`'s files, each once. With
/// `by_link`, each of Link's attacks against each.
pub(super) fn print(
    romfs: &Romfs,
    actors: &[String],
    map: Option<String>,
    by_link: bool,
) -> Result<()> {
    let mut all: BTreeSet<String> = actors.iter().cloned().collect();
    if let Some(file) = map {
        ensure!(
            banc_files(romfs)?.iter().any(|r| r.contains(&file)),
            "no Banc file has {file} in its path"
        );
        let filter = super::filter::Filter {
            gyaml: Some(ENEMY.into()),
            file: Some(file),
            ..Default::default()
        };
        let hits = super::filter::hits(romfs, &filter)?
            .into_iter()
            .map(|h| h.gyaml);
        all.extend(hits.filter(|g| g.starts_with(ENEMY)));
    }
    all.iter().try_for_each(|a| hurts(romfs, a, by_link))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_actor_or_map_that_matches_nothing_is_refused() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        assert!(print(&romfs, &["FakeActor".into()], None, false).is_err());
        assert!(print(&romfs, &[], Some("FakeNowhere".into()), false).is_err());
    }
}
