//! A box that starts an event as Link walks into it, added to a map as data.

use anyhow::{Context, Result};
use ounce_formats::Byml;

use crate::checks::{self, SCALE, placement, referring, triple};
use crate::entrances::set_module;
use crate::known::{self, actor, field, module};

/// How far under its floor a box starts: Link's body only meets one that
/// starts at his feet or lower.
const UNDER: f32 = 0.5;

pub(super) struct EventBox<'a> {
    /// What its parts are named after.
    pub name: &'a str,
    /// The middle of its floor.
    pub at: [f32; 3],
    /// Its widths, and its height over the floor.
    pub size: [f32; 3],
    pub event: &'a str,
    /// The BoolExp it stands on.
    pub gate: &'a str,
}

impl EventBox<'_> {
    /// Put it in `root`, a map's Banc.
    pub fn place(&self, root: &mut Byml) -> Result<()> {
        let [spot, starts, group] =
            ["Spot", "Starts", "Group"].map(|part| known::hash(&format!("{}_{part}", self.name)));
        let ([x, floor, z], [wide, high, deep]) = (self.at, self.size);
        let (at, flat) = (|| triple([x, floor - UNDER, z]), || triple([0.0; 3]));
        // It reaches its scale to each side, and up from where it's placed.
        let zone = triple([wide / 2.0, high + UNDER, deep / 2.0]);
        let zone = vec![(SCALE, zone)];
        let zone = placement(actor::AREA.get(), spot, at(), flat(), zone);
        let event = Byml::from_iter([(field::REQUEST_EVENT_NAME.get(), Byml::from(self.event))]);
        let request = actor::EVENT_REQUEST_ACTOR.get();
        let event = vec![(checks::DYNAMIC, event)];
        let mut request = placement(request, starts, at(), flat(), event);
        // Logic runs it, so its gate is read as the map loads.
        checks::gate_eager(&mut request, self.gate, false)?;
        checks::actor_list(root)?
            .context("no actors")?
            .extend([zone, request]);

        let slot = |id: &known::Name, hash| referring(id.get(), id.get(), hash);
        let references = vec![
            slot(field::AREA_6674, spot),
            slot(
                field::FIELD_AND_DUNGEON_ENTRANCE_EVENT_REQUEST_ACTOR_57CF,
                starts,
            ),
        ];
        let module = set_module(module::COMMON_FIELD_DUNGEON_ENTRANCE_SET_BAD1.get())?;
        let group = Byml::from_iter([
            (field::HASH.get(), Byml::U64(group)),
            ("Logic", module.into()),
            ("References", Byml::Array(references)),
        ]);
        let groups = root.as_mut_map()?.get_mut(field::AI_GROUPS.get());
        let groups = groups.context("no logic groups")?;
        groups.as_mut_array()?.push(group);
        Ok(())
    }
}
