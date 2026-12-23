//! The RSDB tables a stand-in adds its rows to: the actor's, its game
//! actor's and its pouch's, each keyed by actor name.

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlDoc, BymlMap};
use ounce_romfs::{ModBuilder, Romfs};

use super::{
    ACTOR_INFO, ANIMATIONS, BUYING, GAME_ACTOR_INFO, HEAPS, MODEL_FIELDS, POUCH_ACTOR_INFO,
};
use crate::known::{Name, field, flag};
use crate::rsdb;

/// The deal of an item the game stores and counts no other way.
pub const PLAIN_DEAL: &str = "None";
/// The pouch page the items Link wears are on.
const EQUIPMENT: &str = "Equipment";
/// The deal of the instruments Link plays, which he holds in his hand
/// rather than carries.
const INSTRUMENT: &str = "Ocarina";
/// What a pickup's pouch add puts on Link, each naming an actor.
const WORN: [&Name; 2] = [field::CHILD_EQUIPMENT, field::ADULT_EQUIPMENT];

/// `row`'s `key`, as text.
fn text<'a>(row: &'a BymlMap, key: &Name) -> Option<&'a str> {
    row.get(key.get())
        .and_then(|v| v.as_string().ok())
        .map(|v| v.as_str())
}

/// The RSDB tables that key a row by actor.
pub struct Tables {
    pub actor: BymlDoc,
    pub game: BymlDoc,
    pub pouch: BymlDoc,
    /// Whether anything changed a row, so `write` has tables to write.
    dirty: bool,
}

/// A pouch row's id, as [`Tables::edit_pouch`] hands rows over.
fn row_id_of(row: &BymlMap) -> Option<&str> {
    row.get(rsdb::ROW_ID)
        .and_then(|v| v.as_string().ok())
        .map(|s| s.as_str())
}

pub fn row_id(row: &Byml) -> &str {
    row.as_map()
        .ok()
        .and_then(|m| m.get(rsdb::ROW_ID))
        .and_then(|v| v.as_string().ok())
        .map_or("", |s| s.as_str())
}

/// Where row `id` sits in `rows`, sorted by id.
fn position(rows: &[Byml], id: &str) -> Result<usize> {
    let at = rows.partition_point(|r| row_id(r) < id);
    let found = rows.get(at).is_some_and(|r| row_id(r) == id);
    found.then_some(at).with_context(|| format!("no row {id}"))
}

pub fn row(doc: &BymlDoc, id: &str) -> Result<BymlMap> {
    let rows = doc.root.as_array()?;
    Ok(rows[position(rows, id)?].as_map()?.clone())
}

/// The flow and the entry an `EventSetting` row runs.
pub fn target(events: &BymlDoc, id: &str) -> Result<(String, String)> {
    let (flow, entry) = runs(events, id)?;
    let entry = entry.with_context(|| format!("{id} has no {}", field::ENTRY_POINT_NAME))?;
    Ok((flow, entry))
}

/// The flow an `EventSetting` row runs, and its entry when it names one:
/// a row naming none runs the flow's first.
pub fn runs(events: &BymlDoc, id: &str) -> Result<(String, Option<String>)> {
    let row = row(events, id)?;
    let text = |key: &str| {
        row.get(key)
            .and_then(|v| v.as_string().ok())
            .map(|s| s.to_string())
    };
    let file = text(field::FLOWCHART_FILE_NAME)
        .with_context(|| format!("{id} has no {}", field::FLOWCHART_FILE_NAME))?;
    Ok((
        ounce_formats::paths::stem(&file).to_owned(),
        text(field::ENTRY_POINT_NAME),
    ))
}

pub fn insert(doc: &mut BymlDoc, id: &str, mut row: BymlMap) -> Result<()> {
    row.insert(rsdb::ROW_ID.into(), Byml::String(id.into()));
    let rows = doc.root.as_mut_array()?;
    let at = rows.partition_point(|r| row_id(r) < id);
    ensure!(
        rows.get(at).is_none_or(|r| row_id(r) != id),
        "a row {id} already"
    );
    rows.insert(at, Byml::Map(row));
    Ok(())
}

pub fn number(b: &Byml) -> i64 {
    match b {
        Byml::I32(n) => *n as i64,
        Byml::U32(n) => *n as i64,
        Byml::I64(n) => *n,
        Byml::U64(n) => *n as i64,
        _ => 0,
    }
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
fn name_worn(pouch: &mut BymlMap, item: &str) {
    if WORN.iter().any(|key| pouch.get(key.get()).is_some()) {
        return;
    }
    let worn = text(pouch, field::POUCH_TAB_CATEGORY) == Some(EQUIPMENT)
        || text(pouch, field::POUCH_SPECIAL_DEAL) == Some(INSTRUMENT);
    if !worn {
        return;
    }
    let actor = format!("Work/Actor/{item}.engine__actor__ActorParam.gyml");
    for key in WORN {
        pouch.insert(key.get().into(), Byml::String(actor.clone().into()));
    }
}

impl Tables {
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
        item: &str,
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

    pub fn replace(&mut self, name: &str, actor: BymlMap) -> Result<()> {
        let rows = self.actor.root.as_mut_array()?;
        let at = position(rows, name)?;
        rows[at] = Byml::Map(actor);
        self.dirty = true;
        Ok(())
    }

    /// `name`'s break sets its key, as a grass tuft's or a pot's does. The
    /// game asks its game actor's row, not its pack: without this a broken
    /// actor's key stays off and it stands again at the next load.
    pub fn keep_broken(&mut self, name: &str) -> Result<()> {
        let rows = self.game.root.as_mut_array()?;
        let at = position(rows, name)?;
        let row = rows[at].as_mut_map()?;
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
    pub fn copy_item(&mut self, name: &str, like: &str) -> Result<()> {
        self.copy(name, like)?;
        self.copy_pouch(name, like)
    }

    /// `name`'s actor row answers to its own name. A copied row answers to
    /// its source's, and the game asks that field who an actor is.
    pub fn name_itself(&mut self, name: &str) -> Result<()> {
        let rows = self.actor.root.as_mut_array()?;
        let at = position(rows, name)?;
        let row = rows[at].as_mut_map()?;
        row.insert(flag::ACTOR_NAME.get().into(), Byml::String(name.into()));
        self.dirty = true;
        Ok(())
    }

    /// `name`'s pouch row, `like`'s.
    pub fn copy_pouch(&mut self, name: &str, like: &str) -> Result<()> {
        let pouch = row(&self.pouch, like)?;
        insert(&mut self.pouch, name, pouch)?;
        self.dirty = true;
        Ok(())
    }

    /// The pouch rows of `names` take the deal of an item the game stores
    /// and counts no other way. Every one of them needs a row.
    pub fn plain_deal(&mut self, names: &[String]) -> Result<()> {
        let changed = self.edit_pouch(|row| {
            let hit = row_id_of(row).is_some_and(|id| names.iter().any(|n| n == id));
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

    /// `name`'s pouch row wears nothing: no equipment for either age and no
    /// shortcut, so owning it is all it does.
    pub fn wear_nothing(&mut self, name: &str) -> Result<()> {
        let keys = [
            field::ACTION_GUIDE_TYPE,
            field::ADULT_EQUIPMENT,
            field::CHILD_EQUIPMENT,
        ];
        let changed = self.edit_pouch(|row| {
            let hit = row_id_of(row) == Some(name);
            if hit {
                for key in keys {
                    row.remove(key.get());
                }
            }
            hit
        })?;
        ensure!(changed == 1, "{name} has no pouch row");
        Ok(())
    }

    /// `name`'s pouch row takes `like`'s deal.
    pub fn take_deal(&mut self, name: &str, like: &str) -> Result<()> {
        let key = field::POUCH_SPECIAL_DEAL.get();
        let deal = row(&self.pouch, like)?.get(key).cloned();
        let deal = deal.with_context(|| format!("{like} has no deal"))?;
        let changed = self.edit_pouch(|row| {
            let hit = row_id_of(row) == Some(name);
            if hit {
                row.insert(key.into(), deal.clone());
            }
            hit
        })?;
        ensure!(changed == 1, "{name} has no pouch row");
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
    use crate::known::{actor, item};

    fn rows(ids: &[&str]) -> Vec<Byml> {
        let row = |id: &str| {
            let mut row = BymlMap::default();
            row.insert(rsdb::ROW_ID.into(), Byml::String(id.into()));
            Byml::Map(row)
        };
        ids.iter().map(|id| row(id)).collect()
    }

    #[test]
    fn a_missing_row_has_no_position_to_replace() {
        let rows = rows(&["FakeA", "FakeC"]);
        assert_eq!(position(&rows, "FakeA").unwrap(), 0);
        assert_eq!(position(&rows, "FakeC").unwrap(), 1);
        // Between rows and past the end, where `replace` once overwrote
        // FakeC or indexed out of bounds.
        assert!(position(&rows, "FakeB").is_err());
        assert!(position(&rows, "FakeD").is_err());
    }

    /// A pickup stand-in for `item`, and its pouch row.
    fn pickup(tables: &mut Tables, item: &str) -> BymlMap {
        let template = actor::OBJ_SHIELD_DEKU.get();
        tables.add("Fake_Rando_1", template, item, None).unwrap();
        row(&tables.pouch, "Fake_Rando_1").unwrap()
    }

    /// The actor `key`'s field in `row` names, as text.
    fn worn(row: &BymlMap, key: &Name) -> Option<String> {
        row.get(key.get())
            .and_then(|v| v.as_string().ok())
            .map(|v| v.to_string())
    }

    #[test]
    fn a_pickup_names_the_actor_its_equipment_wears() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let master = actor::WEAPON_SWORD_MASTER.get();
        let own = format!("Work/Actor/{master}.engine__actor__ActorParam.gyml");
        let mut tables = Tables::load(&romfs).unwrap();
        // Vanilla never hands the Master Sword out as a pickup, so its own
        // row names no actor for either age.
        for key in WORN {
            assert_eq!(worn(&row(&tables.pouch, master).unwrap(), key), None);
        }
        let stand_in = pickup(&mut tables, master);
        for key in WORN {
            assert_eq!(worn(&stand_in, key).as_deref(), Some(own.as_str()), "{key}");
        }
    }

    #[test]
    fn a_pickup_names_the_actor_an_instrument_wears() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let ocarina = item::OCARINA_TIME.get();
        let own = format!("Work/Actor/{ocarina}.engine__actor__ActorParam.gyml");
        let mut tables = Tables::load(&romfs).unwrap();
        // Saria and the pedestal hand the ocarinas over and no holder ever
        // finds one lying out, so their rows name no actor for either age,
        // and they sit on the KeyItem page rather than Equipment.
        for key in WORN {
            assert_eq!(worn(&row(&tables.pouch, ocarina).unwrap(), key), None);
        }
        let stand_in = pickup(&mut tables, ocarina);
        for key in WORN {
            assert_eq!(worn(&stand_in, key).as_deref(), Some(own.as_str()), "{key}");
        }
    }

    #[test]
    fn a_pickup_leaves_a_row_that_names_its_own_alone() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let shield = actor::WEAPON_SHIELD_DEKU.get();
        let mut tables = Tables::load(&romfs).unwrap();
        let item = row(&tables.pouch, shield).unwrap();
        let stand_in = pickup(&mut tables, shield);
        for key in WORN {
            assert_eq!(worn(&stand_in, key), worn(&item, key), "{key}");
        }
    }
}
