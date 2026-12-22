//! Each Great Fairy's offering at Great Fairy Prices. Her fountain's flow
//! asks for it (`EventQueryHasRuppe`) and takes it (a call to Din's `Pay`),
//! each once, and every line naming it shows an Int whose default is the
//! offering. A price is seed data: the flow's two numbers and the Int's
//! default.

use anyhow::{Result, ensure};
use ounce_formats::{EventKind, Flowchart, Params, Value};
use ounce_romfs::Romfs;

use crate::flows::{self, Rewrites};
use crate::known::{field, flow, scene};
use crate::prices::Asking;
use crate::shops::{OFFERINGS, Offering};

/// Each Great Fairy's offering on this seed, where it isn't her own.
fn moved(asking: &Asking) -> impl Iterator<Item = (&'static Offering, i32)> + '_ {
    (OFFERINGS.iter())
        .map(|o| (o, asking.of(o.hash(), o.rupees)))
        .filter(|(o, price)| *price != o.rupees)
}

/// Make each fountain ask and take its fairy's price.
pub(crate) fn write(romfs: &Romfs, rewrites: &mut Rewrites, asking: &Asking) -> Result<()> {
    for (o, price) in moved(asking) {
        flows::edit(romfs, rewrites, o.flow, |f| reprice(f, o.rupees, price))?;
    }
    Ok(())
}

/// The GameData defaults that show each fairy's price in her lines, as
/// `name=value` edits.
pub(crate) fn defaults(asking: &Asking) -> Vec<String> {
    moved(asking)
        .map(|(o, price)| format!("{}={price}", o.shown))
        .collect()
}

/// Ask `to` rupees where `f` asks and takes `from`.
fn reprice(f: &mut Flowchart, from: i32, to: i32) -> Result<()> {
    let asks = flows::running(f, (field::POUCH_SYSTEM_ACTOR, field::EVENT_QUERY_HAS_RUPPE));
    let pays = paying(f);
    ensure!(
        asks.len() == 1 && pays.len() == 1,
        "{} asks {} times and pays {} times, not once each",
        f.name,
        asks.len(),
        pays.len()
    );
    for (at, was, now) in [(asks[0], from, to), (pays[0], -from, -to)] {
        let params = flows::params_mut(&mut f.events[at as usize].kind);
        ensure!(
            value(params) == Some(was),
            "{} event {at} asks {:?}, not {was}",
            f.name,
            value(params)
        );
        flows::set(params, field::VALUE, Value::Int(vec![now]))?;
    }
    Ok(())
}

/// The calls in `f` to `Pay`, which Din's flow holds and every fountain
/// calls. `Pay` goes by its hash: the names read from the dump skip words
/// under four letters.
fn paying(f: &Flowchart) -> Vec<u16> {
    let din = scene::FAIRY_FOUNTAIN_DIN.get();
    (0u16..)
        .zip(&f.events)
        .filter(|(_, e)| match &e.kind {
            EventKind::SubFlow {
                flowchart,
                entry_point,
                ..
            } => {
                let callee = if flowchart.is_empty() {
                    &f.name
                } else {
                    flowchart
                };
                callee == din && crate::known::hash(entry_point) == flow::PAY.0
            }
            _ => false,
        })
        .map(|(i, _)| i)
        .collect()
}

/// An event's `Value`, an Int.
fn value(params: &Params) -> Option<i32> {
    params.iter().find_map(|(k, v)| match v {
        Value::Int(v) if k == field::VALUE.get() => v.first().copied(),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::prices::{Part, Prices, Pricing, Seller};
    use crate::settings::{self, Settings};

    fn fixed(rupees: i32) -> Asking {
        let settings: Settings = [
            (Seller::Fairy.id(Part::Mode).to_owned(), json!("fixed")),
            (Seller::Fairy.id(Part::Fixed).to_owned(), json!(rupees)),
        ]
        .into_iter()
        .collect();
        Pricing::on(
            Prices::read(&settings::schema(), &settings, Seller::Fairy),
            7,
        )
    }

    #[test]
    fn a_fairy_s_own_price_writes_nothing() {
        assert!(defaults(&Asking::vanilla()).is_empty());
        let fifty = fixed(50);
        let shown: Vec<_> = defaults(&fifty);
        // The Great Fairy of Power asks 50 already.
        assert_eq!(shown.len(), OFFERINGS.len() - 1);
        assert!(shown.iter().all(|d| d.ends_with("=50")), "{shown:?}");
    }

    #[test]
    fn each_fountain_asks_and_takes_the_seed_s_price() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut rewrites = Rewrites::new();
        write(&romfs, &mut rewrites, &fixed(5)).unwrap();
        for o in &OFFERINGS {
            // Only her lines read the Int her price shows by: no flow sets it.
            let own = flows::render(&flows::load(&romfs, o.flow).unwrap().unwrap());
            assert!(
                !OFFERINGS.iter().any(|s| own.contains(s.shown.get())),
                "{}",
                o.flow
            );
            let f = flows::current(&romfs, &rewrites, o.flow).unwrap();
            let lines = flows::render(&f);
            let asks = format!("{}(Value=5)", field::EVENT_QUERY_HAS_RUPPE);
            assert!(lines.contains(&asks), "{}", o.flow);
            let pays = paying(&f);
            assert_eq!(pays.len(), 1, "{}", o.flow);
            let kind = &f.events[pays[0] as usize].kind;
            let EventKind::SubFlow { params, .. } = kind else {
                unreachable!()
            };
            assert_eq!(value(params), Some(-5), "{}", o.flow);
        }
    }
}
