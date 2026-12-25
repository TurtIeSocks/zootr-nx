//! The Fire Arrows' shot at Lake Hylia's sun before Morpha falls (the
//! `early-fire-arrows` preset).
//!
//! Two things keep it for after: rain hides the sun, and the quest the
//! shot plays starts only on the water quest's last step. The adult
//! fishing pond reads the rain's flag for a rain and a talk of its own, so
//! the flag stays as it is and the lake alone never makes its rain.

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc};
use ounce_romfs::ModBuilder;

use crate::graphs::{logic, nodes_made};
use crate::known::{field, flow, module};
use crate::rsdb;
use crate::steps::{self, CHALLENGES};

/// The adult lake without its rain, and the shot's quest waiting on no
/// flag, as the quests a new game starts with.
pub fn write(builder: &mut ModBuilder) -> Result<()> {
    let module = logic(module::HYRULE_FIELD_LAKE_HYLIA_ADULT_PREFAB_8C26);
    let dry = without_rain(&builder.read(&module)?)?;
    builder.write(&module, &dry)?;
    let rel = rsdb::path(CHALLENGES);
    let mut doc = BymlDoc::parse(&builder.read(&rel)?)?;
    waits_on_nothing(&mut doc.root)?;
    builder.write(&rel, &doc.to_binary())
}

fn without_rain(module: &[u8]) -> Result<Vec<u8>> {
    let class = field::ACTOR_LOGIC_WEATHER_PALETTE_CHANGE_AREA;
    let inputs = [field::LOGIC_CREATE, field::LOGIC_DELETE];
    let rain = (field::WEATHER_PALETTE_CHANGE_AREA_EAE9, false);
    nodes_made(module, class, inputs, &[rain])
}

fn waits_on_nothing(table: &mut Byml) -> Result<()> {
    let row = steps::row(table, flow::SUB_EVENT_GET_FIRE_ARROW)?;
    let flag = row.remove(field::DEPEND_FLAG_NAME.get());
    flag.context("the Fire Arrows' quest waits on no flag")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use ounce_formats::ainb::{Graph, Value};

    use oot_api::Check;

    use super::*;
    use crate::graphs::node;
    use crate::known::item;
    use crate::rules::{Book, Ctx, Have};
    use crate::settings::{Setting, Words};
    use crate::vocab::Beat;
    use crate::world::Era;

    #[test]
    fn the_adult_lake_never_makes_its_rain() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let module = logic(module::HYRULE_FIELD_LAKE_HYLIA_ADULT_PREFAB_8C26);
        let dry = without_rain(&romfs.read(&module).unwrap()).unwrap();
        let g = Graph::parse(&dry).unwrap();
        let class = field::ACTOR_LOGIC_WEATHER_PALETTE_CHANGE_AREA;
        let area = field::WEATHER_PALETTE_CHANGE_AREA_EAE9;
        let at = node(&g, (class, field::INSTANCE_NAME), area).unwrap();
        for input in [field::LOGIC_CREATE, field::LOGIC_DELETE] {
            let input = (g.nodes[at].inputs.iter()).find(|i| i.name == *input);
            let input = input.unwrap();
            assert!(input.sources.is_empty(), "{} reads a link", input.name);
            assert_eq!(input.value, Value::Bool(false), "{}", input.name);
        }
    }

    #[test]
    fn only_the_shot_s_quest_stops_waiting() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rel = rsdb::path(CHALLENGES);
        let mut doc = BymlDoc::parse(&romfs.read(&rel).unwrap()).unwrap();
        let before = doc.root.clone();
        waits_on_nothing(&mut doc.root).unwrap();
        let rows = before.as_array().unwrap().iter();
        let changed: Vec<&str> = rows
            .zip(doc.root.as_array().unwrap())
            .filter(|(was, is)| was != is)
            .map(|(was, _)| crate::actors::row_id(was))
            .collect();
        let [row] = changed[..] else {
            panic!("{changed:?}");
        };
        assert!(row.contains(&format!("/{}.", flow::SUB_EVENT_GET_FIRE_ARROW)));
        assert!(
            waits_on_nothing(&mut doc.root).is_err(),
            "nothing left to free"
        );
    }

    /// The setting stands in for Morpha in the shot alone: Link still needs a
    /// way to the island it falls on.
    #[test]
    fn the_early_shot_needs_the_bow_and_a_way_to_the_island() {
        needs_names!();
        const EARLY: Setting = Setting::EarlyFireArrows;
        const LAKE: Setting = Setting::LakeRefilled;
        const HOVER: Setting = Setting::TrickLakeBeanHover;
        let book = Book::built_in().unwrap();
        let gets = |on: &[Setting], items: &[&str]| {
            let ctx = Ctx {
                on: Words::of(on.iter().copied()),
                ..Ctx::for_checks()
            };
            let needs = &book.check(Check::LHSun.hash()).unwrap().needs;
            let mut have = Have::default();
            for i in items {
                have.add(i);
                // The bean's ride is a flag.
                have.set(i);
            }
            book.need(needs, &ctx).unwrap().met(&have, Era::Adult)
        };
        let (bow, morpha) = (item::RANGE_BOW.get(), Beat::Morpha.id());
        assert!(gets(&[], &[bow, &morpha]), "as the game has it");
        assert!(!gets(&[LAKE], &[bow]), "it still rains");
        assert!(!gets(&[EARLY], &[bow]), "a drained lake, and no way over");
        assert!(gets(&[EARLY, LAKE], &[bow]), "he swims over");
        assert!(!gets(&[EARLY, LAKE], &[]), "nothing to shoot with");
        let ride = [bow, "bean:lh", item::HOVER_BOOT.get()];
        assert!(gets(&[EARLY, HOVER], &ride), "off the bean's leaf");
        assert!(!gets(&[EARLY], &ride), "only as a trick");
        assert!(!gets(&[EARLY, HOVER], &ride[..2]), "the leaf alone");
    }
}
