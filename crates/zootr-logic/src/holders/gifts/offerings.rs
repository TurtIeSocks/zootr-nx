//! What a Great Fairy asks for her gift.

use std::sync::LazyLock;

use super::GIFTS;
use crate::known::{FlagName, FlowName, flag, scene};

/// A Great Fairy's offering: what she asks before her gift.
pub struct Offering {
    /// Her fountain's flow, which asks it (its `EventQueryHasRuppe`) and
    /// takes it (its call to `Pay`).
    pub flow: &'static FlowName,
    pub rupees: i32,
    /// The Int her lines show it by: its default is the offering.
    pub shown: &'static FlagName,
}

impl Offering {
    /// Her gift's check.
    pub fn hash(&self) -> u64 {
        (GIFTS.iter())
            .find(|g| g.flow == self.flow)
            .expect("each Great Fairy gives a gift")
            .hash()
    }
}

/// Each Great Fairy's offering.
pub const OFFERINGS: [Offering; 6] = [
    fairy(scene::FAIRY_FOUNTAIN_POWER, 50, flag::GREAT_FAIRY_PRICE2),
    fairy(scene::FAIRY_FOUNTAIN_DIN, 25, flag::GREAT_FAIRY_PRICE1),
    fairy(scene::FAIRY_FOUNTAIN_FRORE, 100, flag::GREAT_FAIRY_PRICE3),
    fairy(scene::FAIRY_FOUNTAIN_WISDOM, 200, flag::GREAT_FAIRY_PRICE4),
    fairy(scene::FAIRY_FOUNTAIN_NAYRU, 300, flag::GREAT_FAIRY_PRICE5),
    fairy(scene::FAIRY_FOUNTAIN_COURAGE, 500, flag::GREAT_FAIRY_PRICE6),
];

const fn fairy(flow: &'static FlowName, rupees: i32, shown: &'static FlagName) -> Offering {
    Offering {
        flow,
        rupees,
        shown,
    }
}

/// Each Great Fairy's check, by hash, and the offering she asks.
pub fn offerings() -> impl Iterator<Item = (u64, i32)> {
    static BY_HASH: LazyLock<[(u64, i32); OFFERINGS.len()]> =
        LazyLock::new(|| OFFERINGS.each_ref().map(|o| (o.hash(), o.rupees)));
    BY_HASH.iter().copied()
}

/// The offering the gift with check `hash` asks, if it's a Great Fairy's.
pub fn offering(hash: u64) -> Option<i32> {
    offerings()
        .find(|(h, _)| *h == hash)
        .map(|(_, rupees)| rupees)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::{entry, field};

    #[test]
    fn the_dearest_great_fairies_need_a_wallet() {
        let fairy = |flow| GIFTS.iter().find(|g| g.flow == flow).unwrap().hash();
        assert_eq!(offering(fairy(scene::FAIRY_FOUNTAIN_DIN)), Some(25));
        assert_eq!(offering(fairy(scene::FAIRY_FOUNTAIN_NAYRU)), Some(300));
        assert_eq!(offering(fairy(scene::KOKIRI_0155)), None);
        assert_eq!(offerings().count(), OFFERINGS.len());
    }

    #[test]
    fn each_offering_is_what_its_fairy_asks_and_shows() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = crate::gamedata::GameData::load(&romfs).unwrap();
        for o in &OFFERINGS {
            let f = crate::flows::load(&romfs, o.flow).unwrap().unwrap();
            let asks = format!("{}(Value={})", entry::EVENT_QUERY_HAS_RUPPE, o.rupees);
            let lines = crate::flows::render(&f);
            let all: Vec<_> = lines.lines().filter(|l| l.contains("HasRuppe")).collect();
            assert!(
                all.len() == 1 && all[0].contains(&asks),
                "{}: {all:?}",
                o.flow
            );
            let entry = gd.entry(crate::gamedata::hash(o.shown).unwrap()).unwrap();
            let shown = entry
                .as_map()
                .unwrap()
                .get(&**field::DEFAULT_VALUE)
                .unwrap();
            assert_eq!(crate::gamedata::int(shown).unwrap(), i64::from(o.rupees));
        }
    }
}
