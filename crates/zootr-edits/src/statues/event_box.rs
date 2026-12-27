//! A box that starts an event as Link walks into it, added to a map as data.

use anyhow::{Context, Result};
use ounce_formats::Byml;

use crate::checks::{self, SCALE, placement, referring, triple};
use crate::entrances::set_module;
use crate::known::{self, actor, field, module};

pub(super) struct EventBox<'a> {
    /// What its parts are named after.
    pub name: &'a str,
    pub at: [f32; 3],
    /// Its widths.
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
        let (at, flat) = (|| triple(self.at), || triple([0.0; 3]));
        let zone = vec![(SCALE, triple(self.size))];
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
