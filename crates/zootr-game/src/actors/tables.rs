//! The RSDB tables a stand-in adds its rows to: the actor's, its game
//! actor's and its pouch's, each keyed by actor name.

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlDoc, BymlMap, Fields};
use ounce_romfs::{ModBuilder, Romfs};

use super::{
    ACTOR_INFO, ANIMATIONS, BUYING, GAME_ACTOR_INFO, HEAPS, MODEL_FIELDS, POUCH_ACTOR_INFO,
    pouch_actor,
};
use crate::known::{ItemName, Name, field};
use crate::rsdb::{self, insert, number, row, row_mut};

/// The deal of an item the game stores and counts no other way.
pub const PLAIN_DEAL: &str = "None";
/// The pouch page the items Link wears are on.
const EQUIPMENT: &str = "Equipment";
/// The deal of the instruments Link plays, which he holds in his hand
/// rather than carries.
const INSTRUMENT: &str = "Ocarina";
/// What a pickup's pouch add puts on Link, each naming an actor.
const WORN: [&Name; 2] = [field::CHILD_EQUIPMENT, field::ADULT_EQUIPMENT];

/// The RSDB tables that key a row by actor.
pub struct Tables {
    pub actor: BymlDoc,
    pub game: BymlDoc,
    pub pouch: BymlDoc,
    /// Whether anything changed a row, so `write` has tables to write.
    dirty: bool,
}

/// The flow and the entry an `EventSetting` row runs.
pub fn target(events: &BymlDoc, id: &str) -> Result<(String, String)> {
    let (flow, entry) = runs(events, id)?;
    let entry = entry.with_context(|| format!("{id} has no {}", field::ENTRY_POINT_NAME))?;
    Ok((flow, entry))
}

/// The flow an `EventSetting` row runs, and its entry when it names one:
/// a row naming none, or an empty one, runs the flow's first.
pub fn runs(events: &BymlDoc, id: &str) -> Result<(String, Option<String>)> {
    let row = row(events, id)?;
    let text = |key: &str| {
        let held = row.text(key).filter(|s| !s.is_empty());
        held.map(|s| s.to_string())
    };
    let file = text(field::FLOWCHART_FILE_NAME)
        .with_context(|| format!("{id} has no {}", field::FLOWCHART_FILE_NAME))?;
    Ok((
        ounce_formats::paths::stem(&file).to_owned(),
        text(field::ENTRY_POINT_NAME),
    ))
}

/// `row` takes `theirs`'s `fields` and heaps big enough for its model.
fn take_model(row: &mut BymlMap, theirs: &BymlMap, fields: &[impl AsRef<str>]) {
    for field in fields {
        let field = field.as_ref();
        match theirs.get(field) {
            Some(v) => row.insert(field.into(), v.clone()),
            None => row.remove(field),
        };
    }
    for heap in HEAPS {
        if let Some(v) = theirs.get(heap.get())
            && row
                .get(heap.get())
                .is_none_or(|own| number(own) < number(v))
        {
            row.insert(heap.get().into(), v.clone());
        }
    }
}

/// `pouch`, an item's own pouch row, names the actor that item wears for
/// both ages when it names neither. A row naming neither is an item the
/// game never hands out as a pickup — the Master Sword's, which Link pulls
/// from its pedestal, and each ocarina's, which Saria and the pedestal hand
/// over — and a stand-in built from it wrote the worn name and made no
/// actor, so Link had the item equipped with nothing in his hand until a
/// reload (#915, and the ocarinas the same way). A row on another page needs
/// none: what a select item puts in Link's hand comes from its own deal.
/// The instruments are the exception to that: they're on the KeyItem page
/// and Link still holds them, and each is the only kind of item whose own
/// pack names the actor it wears (`Game/OcarinaParam`'s `HolderActorName`),
/// which the game only makes once it makes the item. Naming the item is what
/// makes a stand-in's take make both.
fn name_worn(pouch: &mut BymlMap, item: &ItemName) {
    if WORN.iter().any(|key| pouch.get(key.get()).is_some()) {
        return;
    }
    let worn = pouch.text(field::POUCH_TAB_CATEGORY) == Some(EQUIPMENT)
        || pouch.text(field::POUCH_SPECIAL_DEAL) == Some(INSTRUMENT);
    if !worn {
        return;
    }
    let actor = ounce_romfs::actor_ref(item);
    for key in WORN {
        pouch.insert(key.get().into(), Byml::String(actor.clone().into()));
    }
}

impl Tables {
    /// The game's own three tables.
    pub fn load(romfs: &Romfs) -> Result<Self> {
        let load = |rel: &str| BymlDoc::parse(&romfs.read(rel)?).with_context(|| rel.to_owned());
        Ok(Self {
            actor: load(ACTOR_INFO)?,
            game: load(GAME_ACTOR_INFO)?,
            pouch: load(POUCH_ACTOR_INFO)?,
            dirty: false,
        })
    }

    /// Rows for `name`: the template's actor facts with the item's model,
    /// and the item's pouch facts, at `price` if it has one. A shelf grants
    /// by name and keeps the item's row as it is; a pickup's pouch add is
    /// what puts the item on Link, so its row names what the item wears.
    pub fn add(
        &mut self,
        name: &str,
        template: &str,
        item: &ItemName,
        price: Option<i32>,
    ) -> Result<()> {
        let mut actor = row(&self.actor, template)?;
        take_model(&mut actor, &row(&self.actor, item)?, &MODEL_FIELDS);
        insert(&mut self.actor, name, actor)?;
        let game = row(&self.game, template)?;
        insert(&mut self.game, name, game)?;
        let mut pouch = row(&self.pouch, item)?;
        if let Some(price) = price {
            pouch.insert(BUYING.get().into(), Byml::I32(price));
        } else {
            name_worn(&mut pouch, item);
        }
        insert(&mut self.pouch, name, pouch)?;
        self.dirty = true;
        Ok(())
    }

    /// `name`'s row shows `model`, a copy of `like`'s model.
    pub fn show(&mut self, name: &str, like: &str, model: &str) -> Result<()> {
        self.show_at(name, like, model, model)
    }

    /// [`Self::show`], naming `fmdb` in model project `project`.
    pub fn show_at(&mut self, name: &str, like: &str, project: &str, fmdb: &str) -> Result<()> {
        self.take(name, like, &MODEL_FIELDS[1..])?;
        self.point_at(name, project, fmdb)
    }

    /// `name`'s row names `model`, its own fields otherwise kept.
    pub fn point(&mut self, name: &str, model: &str) -> Result<()> {
        self.point_at(name, model, model)
    }

    /// `name`'s row names `fmdb` in model project `project`.
    pub fn point_at(&mut self, name: &str, project: &str, fmdb: &str) -> Result<()> {
        let mut actor = row(&self.actor, name)?;
        actor.insert(field::FMDB_NAME.get().into(), Byml::String(fmdb.into()));
        actor.insert(
            field::MODEL_PROJECT_NAME.get().into(),
            Byml::String(project.into()),
        );
        self.replace(name, actor)
    }

    /// `name`'s row takes `like`'s `fields`, and heaps big enough for both.
    pub fn take(&mut self, name: &str, like: &str, fields: &[impl AsRef<str>]) -> Result<()> {
        let mut actor = row(&self.actor, name)?;
        take_model(&mut actor, &row(&self.actor, like)?, fields);
        self.replace(name, actor)
    }

    /// `name`'s row with room for `like`'s heaps besides its own: an
    /// actor taking on another's parts as well as its model.
    pub fn add_heaps(&mut self, name: &str, like: &str) -> Result<()> {
        let mut actor = row(&self.actor, name)?;
        let theirs = row(&self.actor, like)?;
        for heap in HEAPS {
            let sum = number(actor.get(heap.get()).unwrap_or(&Byml::I32(0)))
                + number(theirs.get(heap.get()).unwrap_or(&Byml::I32(0)));
            let value = match actor.get(heap.get()) {
                Some(Byml::U32(_)) => Byml::U32(sum.try_into()?),
                _ => Byml::I32(sum.try_into()?),
            };
            actor.insert(heap.get().into(), value);
        }
        self.replace(name, actor)
    }

    /// `name`'s row plays `animations`.
    pub fn animate(&mut self, name: &str, animations: Byml) -> Result<()> {
        let mut actor = row(&self.actor, name)?;
        actor.insert(ANIMATIONS.get().into(), animations);
        self.replace(name, actor)
    }

    /// `actor` becomes `name`'s actor row.
    pub fn replace(&mut self, name: &str, actor: BymlMap) -> Result<()> {
        *row_mut(&mut self.actor, name)? = actor;
        self.dirty = true;
        Ok(())
    }

    /// `name`'s actor and game actor rows, changed by `edit`.
    pub fn edit(
        &mut self,
        name: &str,
        edit: impl FnOnce(&mut BymlMap, &mut BymlMap),
    ) -> Result<()> {
        edit(
            row_mut(&mut self.actor, name)?,
            row_mut(&mut self.game, name)?,
        );
        self.dirty = true;
        Ok(())
    }

    /// `name`'s break sets its key, as a grass tuft's or a pot's does. The
    /// game asks its game actor's row, not its pack: without this a broken
    /// actor's key stays off and it stands again at the next load.
    pub fn keep_broken(&mut self, name: &str) -> Result<()> {
        let row = row_mut(&mut self.game, name)?;
        row.insert(field::IS_RESPAWN.get().into(), Byml::Bool(true));
        self.dirty = true;
        Ok(())
    }

    /// Rows for `name`, an actor like `like` in every way but its name.
    pub fn copy(&mut self, name: &str, like: &str) -> Result<()> {
        let (actor, game) = (row(&self.actor, like)?, row(&self.game, like)?);
        insert(&mut self.actor, name, actor)?;
        insert(&mut self.game, name, game)?;
        self.dirty = true;
        Ok(())
    }

    /// Rows for `name`, an item like `like` in every way but its name: its
    /// pouch row too, so it counts as `like` does once Link has it.
    pub fn copy_item(&mut self, name: &ItemName, like: &ItemName) -> Result<()> {
        self.copy(name, like)?;
        self.copy_pouch(name, like)
    }

    /// `name`'s actor row answers to its own name. A copied row answers to
    /// its source's, and the game asks that field who an actor is.
    pub fn name_itself(&mut self, name: &str) -> Result<()> {
        let row = row_mut(&mut self.actor, name)?;
        row.insert(field::ACTOR_NAME.get().into(), Byml::String(name.into()));
        self.dirty = true;
        Ok(())
    }

    /// `name`'s pouch row, `like`'s.
    pub fn copy_pouch(&mut self, name: &ItemName, like: &ItemName) -> Result<()> {
        let pouch = row(&self.pouch, like)?;
        insert(&mut self.pouch, name, pouch)?;
        self.dirty = true;
        Ok(())
    }

    /// The pouch rows of `names` take the deal of an item the game stores
    /// and counts no other way. Every one of them needs a row.
    pub fn plain_deal(&mut self, names: &[ItemName]) -> Result<()> {
        let changed = self.edit_pouch(|row| {
            let hit = row
                .text(rsdb::ROW_ID)
                .is_some_and(|id| names.iter().any(|n| n == id));
            if hit {
                row.insert(field::POUCH_SPECIAL_DEAL.get().into(), PLAIN_DEAL.into());
            }
            hit
        })?;
        ensure!(
            changed == names.len(),
            "{changed} pouch rows for {} items: {names:?}",
            names.len()
        );
        Ok(())
    }

    /// `name`'s ammo counter shows `cap` beside the count. The game shows a
    /// cap only where the row names a bag, so it names itself: a row the
    /// game can look up, and no bag comes with it.
    pub fn count_to(&mut self, name: &ItemName, cap: i32) -> Result<()> {
        let row =
            row_mut(&mut self.pouch, name).with_context(|| format!("{name} has no pouch row"))?;
        row.insert(field::FIXED_MAX_NUM.get().into(), Byml::I32(cap));
        row.insert(field::SMALL_BAG_ACTOR.get().into(), pouch_actor(name));
        self.dirty = true;
        Ok(())
    }

    /// `name` opens no ammo counter: the game shows one only for a row the
    /// pouch stocks.
    pub fn uncounted(&mut self, name: &ItemName) -> Result<()> {
        let row =
            row_mut(&mut self.pouch, name).with_context(|| format!("{name} has no pouch row"))?;
        row.remove(field::POUCH_STOCKABLE.get());
        self.dirty = true;
        Ok(())
    }

    /// `name`'s pouch row wears nothing: no equipment for either age and no
    /// shortcut, so owning it is all it does.
    pub fn wear_nothing(&mut self, name: &ItemName) -> Result<()> {
        let keys = [
            field::ACTION_GUIDE_TYPE,
            field::ADULT_EQUIPMENT,
            field::CHILD_EQUIPMENT,
        ];
        let row =
            row_mut(&mut self.pouch, name).with_context(|| format!("{name} has no pouch row"))?;
        for key in keys {
            row.remove(key.get());
        }
        self.dirty = true;
        Ok(())
    }

    /// `name`'s pouch row takes `like`'s deal.
    pub fn take_deal(&mut self, name: &ItemName, like: &ItemName) -> Result<()> {
        let key = field::POUCH_SPECIAL_DEAL.get();
        let deal = row(&self.pouch, like)?.get(key).cloned();
        let deal = deal.with_context(|| format!("{like} has no deal"))?;
        let row =
            row_mut(&mut self.pouch, name).with_context(|| format!("{name} has no pouch row"))?;
        row.insert(key.into(), deal);
        self.dirty = true;
        Ok(())
    }

    /// Hand `edit` every row of the pouch table, written with the rest.
    /// `edit` returns whether it changed the row. Returns how many changed.
    pub fn edit_pouch(&mut self, mut edit: impl FnMut(&mut BymlMap) -> bool) -> Result<usize> {
        let mut changed = 0;
        for row in self.pouch.root.as_mut_array()? {
            changed += edit(row.as_mut_map()?) as usize;
        }
        self.dirty |= changed > 0;
        Ok(changed)
    }

    /// Writes the tables if anything changed a row.
    pub fn write(&self, builder: &mut ModBuilder) -> Result<()> {
        if !self.dirty {
            return Ok(());
        }
        for (rel, doc) in [
            (ACTOR_INFO, &self.actor),
            (GAME_ACTOR_INFO, &self.game),
            (POUCH_ACTOR_INFO, &self.pouch),
        ] {
            builder.write(rel, &doc.to_binary())?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::item;

    /// A pickup stand-in `name` for `item`, and its pouch row.
    fn pickup(tables: &mut Tables, name: &str, item: &ItemName) -> BymlMap {
        let template = item::OBJ_SHIELD_DEKU.get();
        tables.add(name, template, item, None).unwrap();
        row(&tables.pouch, name).unwrap()
    }

    /// The actor `key`'s field in `row` names, as text.
    fn worn(row: &BymlMap, key: &Name) -> Option<String> {
        row.text(key).map(|v| v.to_string())
    }

    #[test]
    fn a_pickup_names_the_actor_link_wears() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut tables = Tables::load(&romfs).unwrap();
        // Vanilla never hands these out as a pickup, so their own rows name no
        // actor for either age. The ocarina sits on the KeyItem page rather
        // than Equipment.
        let bare = [
            ("Fake_Rando_1", item::WEAPON_SWORD_MASTER),
            ("Fake_Rando_2", item::OCARINA_TIME),
        ];
        for (name, item) in bare {
            for key in WORN {
                assert_eq!(worn(&row(&tables.pouch, item).unwrap(), key), None);
            }
            let own = ounce_romfs::actor_ref(item);
            let stand_in = pickup(&mut tables, name, item);
            for key in WORN {
                assert_eq!(worn(&stand_in, key).as_deref(), Some(own.as_str()), "{key}");
            }
        }
        // A row that names its own is left alone.
        let shield = item::WEAPON_SHIELD_DEKU;
        let item = row(&tables.pouch, shield).unwrap();
        let stand_in = pickup(&mut tables, "Fake_Rando_3", shield);
        for key in WORN {
            assert_eq!(worn(&stand_in, key), worn(&item, key), "{key}");
        }
    }
}
