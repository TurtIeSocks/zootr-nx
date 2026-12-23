//! A gift's prize standing on show by its giver, a prop of its own: the
//! potion shop's bottle, the milk on Talon's crate. A dealt gift stands
//! there as a stand-in that only shows the dealt item, and the giver's flow
//! names that one wherever it named the prop.

use anyhow::{Context, Result, ensure};
use ounce_formats::{Flowchart, Value};
use ounce_romfs::{ActorPack, ModBuilder, Romfs};

use crate::actors::Tables;
use crate::checks;
use crate::flows;
use crate::known::ActorName;
use crate::made::Items;
use crate::progressive::Lines;
use crate::shows;
use crate::standins::{self, StandIn};

/// A prop showing a gift's vanilla item.
pub(super) struct Prop {
    /// The prop's actor.
    pub actor: &'static ActorName,
    /// Its placement.
    pub hash: u64,
    /// The stand-in that stands there for whatever the seed deals the gift.
    pub stand_in: &'static str,
}

impl Prop {
    /// Have the prop show `item`, as a stand-in built on it. Returns the
    /// fields its placement takes.
    pub fn write(
        &self,
        romfs: &Romfs,
        builder: &mut ModBuilder,
        tables: &mut Tables,
        item: &str,
        items: &Items,
    ) -> Result<Vec<String>> {
        let shown = shows::shown(item, Lines::of(items));
        let placed = StandIn {
            name: self.stand_in,
            // Built on the placed pickup's template, not on the prop's own
            // pack: the potion shop's is a weapon's, and a weapon actor
            // carrying this item's equipment tables crashed the Market as it
            // loaded (Mac, 2026-12-10).
            template: ActorPack::load(romfs, crate::pickups::TEMPLATES[0])?,
            item: items.pack(romfs, shown)?,
            price: None,
            // Shown like a shop shelf item, standing where the prop stood.
            stand: standins::Stand::ShelfAt(ActorPack::load(romfs, self.actor)?),
            // The giver hands the gift over itself: the prop only shows it,
            // offering no take and granting nothing.
            display: true,
        }
        .build(builder, tables)
        .with_context(|| format!("{}'s stand-in for {shown}", self.actor))?;
        let hash = self.hash;
        let mut fields = vec![format!("{hash}.{}={}", checks::GYAML, self.stand_in)];
        fields.extend(placed.fields(hash));
        Ok(fields)
    }

    /// Name the stand-in wherever `flow` names the prop: as one of its
    /// actors, and in each param naming an actor by its name.
    pub fn bind(&self, flow: &mut Flowchart) -> Result<()> {
        let prop = self.actor.get();
        let mut bound = 0;
        for actor in flow.actors.iter_mut().filter(|a| a.name == prop) {
            actor.name = self.stand_in.into();
            bound += 1;
        }
        for event in &mut flow.events {
            if flows::params_of(&event.kind).is_none() {
                continue;
            }
            for (key, value) in flows::params_mut(&mut event.kind).iter_mut() {
                if key.ends_with("ActorName") && value.as_str() == Some(prop) {
                    *value = Value::String(vec![self.stand_in.into()]);
                    bound += 1;
                }
            }
        }
        ensure!(bound > 0, "{} never names {prop}", flow.name);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use ounce_romfs::{ActorPack, ModBuilder};

    use super::super::{cucco, potion};
    use super::*;
    use crate::actors;
    use crate::known::{field, item};
    use crate::settings::NewGame;

    /// Every prop a gift shows its prize on.
    const PROPS: [&Prop; 2] = [&potion::PROP, &cucco::PROP];

    #[test]
    fn each_stand_in_takes_its_prop_s_place_and_only_shows_the_item() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for prop in PROPS {
            let name = prop.stand_in;
            let dir = scratch::dir("zootr-gift-prop");
            let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
            let mut tables = Tables::load(&romfs).unwrap();
            let fields = (prop.write(
                &romfs,
                &mut builder,
                &mut tables,
                item::BOOMERANG.get(),
                &Items::new(&NewGame::default(), &[]),
            ))
            .unwrap();
            let gyaml = format!("{}.{}={name}", prop.hash, checks::GYAML);
            assert!(fields.contains(&gyaml), "{fields:#?}");
            tables.write(&mut builder).unwrap();
            builder.finish().unwrap();
            // The stand-in is an actor of its own, with a row in each table.
            let pack = crate::game::read_built(&romfs, &dir, &format!("Pack/Actor/{name}.pack.zs"));
            assert!(!pack.is_empty(), "{name}");
            actors::row(&tables.actor, name).unwrap();
            actors::row(&tables.game, name).unwrap();
            // It only shows the item: a sender with no clients in it, so no
            // take offers, and no pouch content of its own to grant.
            let pack = ActorPack::from_bytes(name, pack).unwrap();
            let sender = actors::path_of(&pack, field::ATTENTION_SENDER_REF).unwrap();
            let param = pack.resolve(&sender).unwrap().unwrap();
            match param.get(field::CLIENT_LIST.get()) {
                Some(ounce_formats::Byml::Array(list)) => assert!(list.is_empty(), "{name}"),
                other => panic!("{name}'s sender's client list: {other:?}"),
            }
            let own = format!(
                "Component/{}/{name}.game__component__PouchContentParam.bgyml",
                field::POUCH_CONTENT_PARAM,
            );
            assert!(pack.files().iter().all(|f| f != &own), "{own}");
            // The template's own pouch content stands in place of one.
            let pouch = actors::path_of(&pack, actors::POUCH).unwrap();
            assert!(pack.resolve(&pouch).unwrap().is_some(), "{pouch}");
        }
    }
}
