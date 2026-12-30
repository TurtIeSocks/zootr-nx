//! `probe door-hints`: what an entrance hint could say of each shuffled way.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use ounce_formats::messages;
use ounce_romfs::Romfs;
use roead::sarc::Sarc;

use zootr_game::names::{AREAS, Names};
use zootr_game::world::Era;
use zootr_logic::entrances::Table;
use zootr_seed::hints::area::Arrivals;
use zootr_seed::hints::door;

/// Each way's two areas, then which can't be told apart by them, then the
/// longest line any three areas make in each language.
pub(super) fn run(romfs: &Romfs) -> Result<()> {
    let table = Table::read(romfs)?;
    let arrivals = Arrivals::read(romfs)?;
    let names = Names::load(romfs, [])?;
    let named = door::named(&table, &arrivals, false);
    let mut pairs: BTreeMap<(String, String), Vec<&str>> = BTreeMap::new();
    let (mut unplaced, mut by_age) = (0, Vec::new());
    println!("{} ways", named.len());
    for (i, ends) in &named {
        let exit = table.exit(*i);
        for era in Era::BOTH {
            if let Some((map, spot)) = exit.leads(era).filter(|s| !arrivals.placed(*s)) {
                let id = &exit.id;
                println!("  {id} leads to {map}/{spot}, which no file places");
                unplaced += 1;
            }
        }
        match ends {
            Some(n) => {
                println!("  {}: {} to {}", exit.row(), n.from, n.vanilla);
                let pair = (names.area(&n.from), names.area(&n.vanilla));
                pairs.entry(pair).or_default().push(exit.row());
            }
            None => {
                println!("  {}: differs by age", exit.row());
                by_age.push(exit.row());
            }
        }
    }
    println!("arrivals no file places: {unplaced}");
    println!("ways whose ends differ by age: {by_age:?}");
    println!("ways sharing their two names:");
    for ((from, to), rows) in pairs.iter().filter(|(_, r)| r.len() > 1) {
        println!("  {from} to {to}: {}", rows.join(", "));
    }
    let landing: Vec<&str> = (named.iter())
        .map(|(i, _)| table.exit(*i))
        .filter(|e| door::lands(e, &arrivals, |t, era| t.lands_at(era, era)).is_none())
        .map(|e| e.row())
        .collect();
    println!("targets landing in another area by age: {landing:?}");
    let froms: BTreeSet<_> = (named.iter().filter_map(|(_, n)| n.as_ref()))
        .map(|n| (n.from.as_str(), n.vanilla.as_str()))
        .collect();
    let tos: BTreeSet<&str> = froms.iter().map(|(_, to)| *to).collect();
    for rel in zootr_content::text::archives(romfs)? {
        let data = romfs.read(&rel)?;
        let sarc = Sarc::new(&data)?;
        let areas = messages(sarc.get_data(AREAS).unwrap_or_default())?;
        let missing: Vec<&&str> = (tos.iter())
            .filter(|a| areas.get(**a).is_none_or(String::is_empty))
            .collect();
        let name = |a: &str| areas.get(a).cloned().unwrap_or_default();
        let mut widest = (0, String::new());
        let mut shared: BTreeMap<(String, String), BTreeSet<_>> = BTreeMap::new();
        for &(from, vanilla) in &froms {
            let ends = (name(from), name(vanilla));
            for &to in &tos {
                let said = door::line(&rel, (from, &ends.0), (vanilla, &ends.1), (to, &name(to)));
                for line in said.lines() {
                    let wide = line.chars().count();
                    if wide > widest.0 {
                        widest = (wide, line.to_owned());
                    }
                }
            }
            shared.entry(ends).or_default().insert((from, vanilla));
        }
        let shared = shared.values().filter(|s| s.len() > 1).count();
        println!(
            "{rel}: widest line {} ({}), {shared} pairs named alike, no name for {missing:?}",
            widest.0, widest.1
        );
    }
    Ok(())
}
