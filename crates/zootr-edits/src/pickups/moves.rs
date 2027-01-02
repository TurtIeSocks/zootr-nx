//! What each holder whose item changed places: the item's own pickup, or
//! a stand-in built for it, written into its placement field, a step at a
//! time when it shows one.

use std::collections::{BTreeSet, HashMap, HashSet};

use anyhow::{Context, Result};
use ounce_romfs::{ActorPack, ModBuilder, Romfs, pack_file};

use super::drops::{FLIES, pickup_for, template_for};
use super::{DROP, Kind, NEW, SILVER, SKULLTULAS, kind_of, placed, seats, stale, steps, water};
use crate::actors::Tables;
use crate::ammo;
use crate::checks::{self, Dropped, GYAML, ItemCheck};
use crate::holders::dream;
use crate::holders::links::Links;
use crate::known::{EFFECTS, ItemName, actor, item};
use crate::made::Items;
use crate::marks;
use crate::standins::chain::Then;
use crate::standins::{Placed, Stand, StandIn, placed_rise};

/// A holder whose item changed, and the actor its placement field names.
pub struct Moved<'a> {
    /// Where the item lies: the holder's own placement (each step's, for a
    /// tree or an enemy), a step's copy of it, or a boulder's seat (`seats`).
    pub hash: u64,
    /// The holder's own placement, its check's hash.
    pub of: u64,
    /// What the holder was.
    pub vanilla: &'a ItemName,
    /// The actor placed at its check: what a placed item's height meets.
    pub holder: &'a str,
    /// What it now holds.
    pub item: &'a ItemName,
    pub(super) field: &'static str,
    /// The actor placed there: the item's own pickup, or a stand-in built
    /// for it, named by its holder's number.
    pub actor: String,
    /// What a stand-in is built on.
    template: &'static str,
    pub(super) hovering: bool,
    /// Which step of its holder's it is, when the holder shows one a step
    /// at a time.
    pub step: Option<steps::Step>,
}

impl Moved<'_> {
    /// Whether `actor` is a stand-in that has to be built.
    pub(super) fn built(&self) -> bool {
        self.actor.starts_with(NEW) || self.actor.starts_with(stale::STEP)
    }

    /// Whether it's placed where it lies, not dropped there.
    pub(super) fn lies(&self) -> bool {
        self.field == GYAML
    }

    /// Whether it lies in water.
    pub(super) fn in_water(&self) -> bool {
        self.lies() && water::covers(self.of)
    }

    /// The actor whose look it has: the item's, or the pickup's when it's
    /// one of the game's.
    pub(super) fn shown(&self) -> &str {
        match self.built() {
            true => self.item,
            false => &self.actor,
        }
    }

    /// Whether only the step before it drops it, as it goes stale: a
    /// tree's or an enemy's step past the first, which no placement holds
    /// ([`super::in_turn`]).
    pub(super) fn chained(&self) -> bool {
        super::in_turn(self.holder) && self.step.as_ref().is_some_and(|s| s.k > 0)
    }

    /// The placement field naming `actor`: a lifter's drop goes in a table
    /// ([`marks::lifts`]).
    fn key(&self) -> &'static str {
        key(self.field, self.holder)
    }
}

/// The placement field naming what `holder` holds, its kind's `field`, or
/// a table when it's a drop of a holder that drops as it's lifted: a
/// placed drop falls on the lift.
fn key(field: &'static str, holder: &str) -> &'static str {
    match field == DROP && marks::lifts(holder) {
        true => marks::TABLE,
        false => field,
    }
}

/// Every holder in `checks` whose item in `drops` isn't its own, and each
/// step's placement past a holder's own when it shows them a step at a
/// time. Ammo still steps when a holder keeps its own drop, a boulder's
/// item always lies in its seat, and a silver rupee's spot always gets a
/// stand-in: the rupee placed there gives nothing of its own, even when
/// its puzzle's copy (its check's own item) lands back on it. So does an
/// item in water with nothing to show there ([`water`]), and a Fairy, which
/// would fly off ([`FLIES`]). A boulder's copy
/// lies in its check's own seat, so it's left out.
pub fn moved<'a>(
    checks: &'a [ItemCheck],
    drops: &'a HashMap<u64, Dropped>,
    progressive: crate::progressive::Lines,
    links: &Links,
) -> Vec<Moved<'a>> {
    let holders: BTreeSet<_> = checks
        .iter()
        .filter(|c| !seats::holds(c) || links.main(c.hash) == c.hash)
        .filter_map(|c| {
            Some((
                c.hash,
                &c.item,
                kind_of(c)?.field,
                seats::holds(c),
                SKULLTULAS.holds(c),
                SILVER.holds(c),
                super::placed(c),
                dream::is_check(c),
            ))
        })
        .collect();
    let mut out = Vec::new();
    for (n, (of, vanilla, field, seated, hovering, silver, holder, hall)) in
        holders.into_iter().enumerate()
    {
        let item = checks::item_at(drops, of, vanilla);
        let unseen = |item: &str| field == GYAML && water::covers(of) && water::dull(item);
        let flies = *item == *FLIES;
        let lies_as_is = item == vanilla && !seated && !silver && !flies && !unseen(item);
        if lies_as_is && ammo::need(item, progressive).is_none() {
            continue;
        }
        let in_turn = super::in_turn(holder);
        let lies = |placement, k| match seated {
            true => seats::seat(of, k),
            false if in_turn => of,
            false => placement,
        };
        let at = |hash, item, actor: String, step| Moved {
            hash,
            of,
            vanilla,
            holder,
            item,
            field,
            actor,
            template: if hovering {
                item::OBJ_TOKEN_GOLD
            } else {
                template_for(field)
            },
            hovering,
            step,
        };
        // A Skulltula always uses a hovering version of its reward, even
        // if the item has a pickup actor of its own that normally falls,
        // and one unseen in water a version that sparkles.
        let pickup = |item| {
            (!hovering)
                .then(|| pickup_for(item, field == DROP))
                .flatten()
                .filter(|pickup| !unseen(pickup))
        };
        let Some(steps) = steps::of(of, item, progressive, hall) else {
            let prefix = if hovering { stale::HOVER } else { NEW };
            let actor = pickup(item).unwrap_or_else(|| format!("{prefix}{n:03}"));
            out.push(at(lies(of, 0), item, actor, None));
            continue;
        };
        for (k, (placement, shows, step)) in steps.into_iter().enumerate() {
            let prefix = if hovering {
                stale::HOVER_STEP
            } else {
                stale::STEP
            };
            // Only a stand-in hands over to the next step, and tells which
            // holder a step it dropped is from.
            let own = pickup(shows).filter(|_| !in_turn);
            let actor = own.unwrap_or_else(|| format!("{prefix}{n:03}_{k}"));
            out.push(at(lies(placement, k), shows, actor, Some(step)));
        }
    }
    out
}

/// Each stand-in built for one holder, by the check whose gates its take
/// feeds (`taken`).
pub fn stand_ins(
    checks: &[ItemCheck],
    drops: &HashMap<u64, Dropped>,
    progressive: crate::progressive::Lines,
    links: &Links,
) -> Vec<(u64, String)> {
    let moved = moved(checks, drops, progressive, links).into_iter();
    let built = moved.filter(Moved::built);
    built.map(|m| (links.main(m.of), m.actor)).collect()
}

/// The actor `m` drops as it expires: its holder's next step, when `m` is
/// a breakable's step stand-in and not the top step. A lying step drops
/// nothing, since its next step is a placement of its own.
fn next_step<'a>(moved: &'a [Moved], m: &Moved) -> Option<&'a str> {
    let k = m.step.as_ref()?.k;
    let dropped = m.field == DROP && !m.hovering && m.actor.starts_with(stale::STEP);
    let next = |n: &&Moved| n.of == m.of && n.step.as_ref().is_some_and(|s| s.k == k + 1);
    dropped
        .then(|| moved.iter().find(next))?
        .map(|n| n.actor.as_str())
}

/// Build a pickup for each holder whose item changed, and return the
/// placement fields, as `HASH.PATH=VALUE`, that place it.
pub fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    checks: &[ItemCheck],
    drops: &HashMap<u64, Dropped>,
    items: &Items,
    links: &Links,
) -> Result<Vec<String>> {
    let lines = crate::progressive::Lines::of(items);
    let mut fields = Vec::new();
    let moved = moved(checks, drops, lines, links);
    let nexts: Vec<_> = moved.iter().map(|m| next_step(&moved, m)).collect();
    let pot = (nexts.iter().any(Option::is_some))
        .then(|| ActorPack::load(romfs, actor::OBJ_POT_A_01.get()))
        .transpose()?;
    let drop_ai = moved
        .iter()
        .any(|m| m.hovering)
        .then(|| ActorPack::load(romfs, super::drops::DROPPED))
        .transpose()?;
    let effects = (moved.iter().any(|m| m.built() && m.in_water()))
        .then(|| builder.read(EFFECTS))
        .transpose()?;
    // Many items share a holder or a template: each pack is read once.
    let mut read: HashMap<String, Vec<u8>> = HashMap::new();
    let mut load = |name: &str| -> Result<ActorPack> {
        if !read.contains_key(name) {
            read.insert(name.to_owned(), romfs.read(&pack_file(name))?);
        }
        ActorPack::from_bytes(name, read[name].clone())
    };
    for (m, next) in moved.iter().zip(nexts) {
        // A placed item reaches down to where the actor placed there did,
        // or to the floor in a boulder's seat, the rock being half buried.
        // A falling or hovering one moves its body instead.
        let goods = match m.lies() {
            true if seats::places(m.holder) => Some(None),
            true => Some(Some(load(m.holder)?)),
            false => None,
        };
        let placed = if m.built() {
            let dark = match effects.as_ref().filter(|_| m.in_water()) {
                Some(effects) => !water::shines(effects, tables, m.item)?,
                None => false,
            };
            let pickup = StandIn {
                name: &m.actor,
                template: load(m.template)?,
                item: items.pack(romfs, m.item)?,
                glint: dark.then(|| water::glint(&mut load)).transpose()?,
                price: None,
                stand: goods.map_or(Stand::Body, Stand::Placed),
                display: false,
            };
            pickup
                .build_with_drop_ai(
                    builder,
                    tables,
                    drop_ai.as_ref().filter(|_| m.hovering),
                    next.zip(pot.as_ref())
                        .map(|(next, like)| Then { next, like })
                        .as_ref(),
                )
                .with_context(|| format!("{} becoming {}", m.hash, m.item))?
        } else {
            match goods {
                Some(goods) => {
                    let own = load(&m.actor)?;
                    Placed {
                        rise: placed_rise(tables, goods.as_ref(), &own, &own, None)?,
                        ..Placed::default()
                    }
                }
                None => Placed::default(),
            }
        };
        if !m.chained() {
            fields.push(format!("{}.{}={}", m.hash, m.key(), m.actor));
            fields.extend(placed.fields(m.hash));
        }
    }
    fields.extend(water::light(builder, tables, checks, &moved)?);
    // A holder keeping its own drop needs a fixed drop because its table
    // goes (`tabled`). Ammo's drops were already written as steps above, and
    // a Fairy's as a stand-in.
    for c in kept(checks, drops, lines) {
        fields.push(format!("{}.{}={}", c.hash, key(DROP, placed(c)), c.item));
    }
    // A boulder's item lies in its seat, so the boulder drops nothing,
    // and a tree drops its item alone, never a resource beside it.
    let emptied: BTreeSet<u64> = (checks.iter())
        .filter(|c| seats::drops(c) || super::TREES.holds(c))
        .map(|c| c.hash)
        .collect();
    fields.extend(emptied.into_iter().map(seats::no_drop));
    Ok(fields)
}

/// The holders in `checks` keeping their own drop as a fixed one
/// ([`Kind::fixes_drop`]), but for a Fairy, which [`moved`] has.
fn kept<'a>(
    checks: &'a [ItemCheck],
    drops: &'a HashMap<u64, Dropped>,
    lines: crate::progressive::Lines,
) -> impl Iterator<Item = &'a ItemCheck> {
    (checks.iter())
        .filter(|c| kind_of(c).is_some_and(Kind::fixes_drop))
        .filter(move |c| {
            let item = checks::item_at(drops, c.hash, &c.item);
            *item == c.item
                && ammo::need(item, lines).is_none()
                && pickup_for(item, true).as_deref() == Some(item.get())
        })
}

/// What each holder in `checks` that drops as it's lifted drops as it
/// breaks, by holder: the tables of its marked copy (`marks::lifted`).
pub fn lifter_drops(
    checks: &[ItemCheck],
    drops: &HashMap<u64, Dropped>,
    lines: crate::progressive::Lines,
    links: &Links,
) -> marks::Dealt {
    let moved = moved(checks, drops, lines, links);
    let moved = (moved.iter()).map(|m| (m.key(), m.holder, m.actor.clone()));
    let kept =
        kept(checks, drops, lines).map(|c| (key(DROP, placed(c)), placed(c), c.item.to_string()));
    let mut out = marks::Dealt::new();
    for (_, holder, actor) in moved.chain(kept).filter(|(k, ..)| *k == marks::TABLE) {
        out.entry(holder.to_string()).or_default().insert(actor);
    }
    out
}

/// The holders in `checks` whose drop table the seed takes away, so each
/// drops exactly what it was dealt: every one whose kind brings an
/// own drop, but one that drops as it's lifted, whose table names its
/// drop ([`crate::holders::pickups::lifted`]).
pub fn tabled(checks: &[ItemCheck]) -> HashSet<u64> {
    (checks.iter())
        .filter(|c| kind_of(c).is_some_and(Kind::owns_drop))
        .filter(|c| !marks::lifts(placed(c)))
        .map(|c| c.hash)
        .collect()
}

/// The holders in `checks` whose placement's own drop the seed takes away:
/// each one that drops as it's lifted, since that drop falls then, and its
/// table names what it was dealt.
pub fn lifters(checks: &[ItemCheck]) -> Vec<u64> {
    (checks.iter())
        .filter(|c| marks::lifts(placed(c)))
        .map(|c| c.hash)
        .collect()
}

#[cfg(test)]
mod tests {
    use oot_api::Check;
    use ounce_formats::{Byml, BymlMap};
    use ounce_romfs::pack_path;
    use roead::sarc::Sarc;

    use super::super::drops::LANDS;
    use super::super::{
        ANIMAL, BUTTERFLIES, FIELD_GRASS, FIRE_ARROWS, FREESTANDING, GRASS, LOOSE, POTS, ROCKS,
        RUTOS_LETTER, SILVER, SKULLTULAS,
    };
    use super::*;
    use crate::actors::{
        COUNT_CHECK, FALLS, MODEL, NO_RESPAWN, PARENT, PHYSICS, POUCH, RESPAWN, TABLE, actor_path,
        component,
    };
    use crate::checks::GYAML;
    use crate::game::dev_dump;
    use crate::known::{Name, field, item};
    use crate::settings::NewGame;
    use crate::standins::touch::UNASKED_TAKE;

    /// The fields that swap an actor or a drop, not the rises that seat it.
    fn swaps(fields: &[String]) -> usize {
        fields.iter().filter(|f| !f.contains(".Translate.")).count()
    }

    /// Whatever its kind, a holder dealt the very item it brings to the pool
    /// drops it. A Gold Skulltula leaves its token by itself.
    #[test]
    fn a_holder_dealt_its_own_item_drops_it() {
        let Some(romfs) = dev_dump() else { return };
        let mut checks = crate::pickups::every(&romfs).unwrap();
        checks.retain(|c| {
            let kind = kind_of(c).unwrap();
            kind.field == DROP && *kind != SKULLTULAS
        });
        let dir = scratch::dir("zootr-own-drop");
        let fields = write(
            &romfs,
            &mut ModBuilder::new(&romfs, &dir).unwrap(),
            &mut Tables::load(&romfs).unwrap(),
            &checks,
            &HashMap::new(),
            &Items::new(&NewGame::rings(), &[]),
            Links::apart(),
        )
        .unwrap();
        let written: BTreeSet<&str> = (fields.iter())
            .filter_map(|f| Some(f.split_once('=')?.0))
            .collect();
        let nothing: BTreeSet<&str> = (checks.iter())
            .filter(|c| !written.contains(&*format!("{}.{}", c.hash, key(DROP, placed(c)))))
            .map(placed)
            .collect();
        assert!(nothing.is_empty(), "drop nothing: {nothing:?}");
    }

    #[test]
    fn skulltula_rewards_use_the_tokens_hovering_body() {
        let Some(romfs) = dev_dump() else { return };
        let checks = SKULLTULAS.checks(&romfs).unwrap();
        let hash = Check::KFGSKnowItAllHouse.hash();
        let dir = scratch::dir("zootr-hover");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        let drops = HashMap::from([(hash, Dropped::from(item::OBJ_HEART))]);
        let fields = write(
            &romfs,
            &mut builder,
            &mut tables,
            &checks,
            &drops,
            &Items::new(&NewGame::rings(), &[]),
            Links::apart(),
        )
        .unwrap();
        builder.finish().unwrap();
        let prefix = format!("{hash}.{DROP}=");
        let reward = fields.iter().find_map(|f| f.strip_prefix(&prefix)).unwrap();
        assert_ne!(reward, item::OBJ_HEART.get(), "the stock heart falls");
        let heap = |name: &str| {
            crate::actors::row(&tables.actor, name).unwrap()[field::INSTANCE_HEAP_SIZE.get()]
                .as_int::<u32>()
                .unwrap()
        };
        assert!(
            heap(reward) >= heap(item::OBJ_TOKEN_GOLD) + heap(item::OBJ_HEART),
            "the game needs room to load both the token body and the heart",
        );
        let rel = ounce_romfs::pack_file(reward);
        let pack =
            ActorPack::from_bytes(reward, crate::game::read_built(&romfs, &dir, &rel)).unwrap();
        let params = pack.param().unwrap();
        let physics = component(&params, PHYSICS).unwrap();
        // The token's hovering body, lifted so the heart's lowest point
        // meets the token's: a copy under the reward's own name.
        let tokens = ActorPack::load(&romfs, item::OBJ_TOKEN_GOLD).unwrap();
        let token_physics = component(&tokens.param().unwrap(), PHYSICS).unwrap();
        assert!(
            physics == token_physics || physics.contains(reward),
            "{physics}"
        );
        // It runs a drop's graph, so it goes as a drop does once taken.
        let drop = ActorPack::load(&romfs, super::super::drops::DROPPED).unwrap();
        let drop = drop.param().unwrap();
        for key in [field::AI_INFO_REF, field::DEATH_REF] {
            assert_eq!(component(&params, key), component(&drop, key));
            assert_ne!(
                component(&params, key),
                component(&tokens.param().unwrap(), key)
            );
        }
        let heart = ActorPack::load(&romfs, item::OBJ_HEART).unwrap();
        let heart_params = heart.param().unwrap();
        assert_eq!(
            component(&params, field::E_LINK_REF),
            component(&heart_params, field::E_LINK_REF)
        );
        let effect_user = |name: &str| {
            crate::actors::row(&tables.actor, name)
                .unwrap()
                .get(field::E_LINK_USER_NAME.get())
                .cloned()
        };
        assert_eq!(effect_user(reward), effect_user(item::OBJ_HEART));
        let pouch = pack
            .resolve(&pack_path(&component(&params, POUCH).unwrap()))
            .unwrap()
            .unwrap();
        assert_eq!(
            pouch[field::POUCH_ACTOR.get()],
            crate::actors::pouch_actor(item::OBJ_HEART)
        );
    }

    #[test]
    fn a_pot_keeping_its_tables_drop_drops_it_and_loses_the_table() {
        let Some(romfs) = dev_dump() else { return };
        let checks = POTS.checks(&romfs).unwrap();
        let item = |hash: u64| checks.iter().find(|c| c.hash == hash).unwrap().item;
        // Zora's River's pot on the Deku Stick table, and Water Temple pots
        // on the range weapon table and on one picking what Link lacks.
        let (river, range, supply) = (
            Check::ZRStormsGrottoChildPot1.hash(),
            Check::WaterTemple2FMapRoomPot1.hash(),
            Check::WaterTemple3FTektiteHallPot2.hash(),
        );
        assert_eq!(item(river), item::OBJ_DEKU_STICK.get());
        assert_eq!(item(range), item::OBJ_ARROW_BUNDLE_SMALL.get());
        assert_eq!(item(supply), item::OBJ_HEART.get());
        let dir = scratch::dir("zootr-own");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        let none = HashMap::new();
        let fields = write(
            &romfs,
            &mut builder,
            &mut tables,
            &checks,
            &none,
            &Items::new(&NewGame::rings(), &[]),
            Links::apart(),
        );
        let fields = fields.unwrap();
        let stick = format!("{river}.{DROP}={}", item::OBJ_DEKU_STICK.get());
        assert!(fields.contains(&stick));
        assert!(
            [river, range, supply]
                .iter()
                .all(|h| tabled(&checks).contains(h))
        );
    }

    #[test]
    fn a_butterfly_drops_a_fairy_that_stays_or_what_it_was_dealt() {
        let Some(romfs) = dev_dump() else { return };
        let checks = BUTTERFLIES.checks(&romfs).unwrap();
        assert!(checks.iter().all(|c| c.item == item::OBJ_FAIRY.get()));
        let (kept, dealt) = (checks[0].hash, checks[1].hash);
        let drops = HashMap::from([(dealt, Dropped::from(item::HOOKSHOT))]);
        let dir = scratch::dir("zootr-butterfly");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        let fields = write(
            &romfs,
            &mut builder,
            &mut tables,
            &checks,
            &drops,
            &Items::new(&NewGame::rings(), &[]),
            Links::apart(),
        )
        .unwrap();
        // Its table's fairy heals and is gone, so even one keeping its
        // Fairy drops a stand-in for the pool's.
        let fairy = format!("{kept}.{DROP}={NEW}");
        assert!(fields.iter().any(|f| f.starts_with(&fairy)), "{fields:?}");
        let swapped = |h: u64| {
            fields
                .iter()
                .any(|f| f.starts_with(&format!("{h}.{DROP}=")))
        };
        assert!(swapped(dealt));
        assert!(!tabled(&checks).contains(&kept));
    }

    #[test]
    fn a_shrub_dropping_bugs_brings_a_heart_and_drops_it() {
        let Some(romfs) = dev_dump() else { return };
        let mut checks = GRASS.checks(&romfs).unwrap();
        checks.extend(FIELD_GRASS.checks(&romfs).unwrap());
        // A Hyrule Field shrub whose placement drops bugs.
        let shrub = Check::HFStormsGrottoEntranceAdultGrass3.hash();
        let check = checks.iter().find(|c| c.hash == shrub).unwrap();
        assert_eq!(check.item, item::OBJ_HEART.get());
        assert!(checks.iter().all(|c| !c.item.starts_with(ANIMAL)));
        let dir = scratch::dir("zootr-bugs");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        let none = HashMap::new();
        let fields = write(
            &romfs,
            &mut builder,
            &mut tables,
            &checks,
            &none,
            &Items::new(&NewGame::rings(), &[]),
            Links::apart(),
        );
        let heart = format!("{shrub}.{DROP}={}", item::OBJ_HEART.get());
        assert!(fields.unwrap().contains(&heart));
    }

    #[test]
    fn the_lake_pickups_swap_their_actor_only_when_moved() {
        let Some(romfs) = dev_dump() else { return };
        let mut checks = FIRE_ARROWS.checks(&romfs).unwrap();
        checks.extend(RUTOS_LETTER.checks(&romfs).unwrap());
        let [arrows, letter] = [&checks[0], &checks[1]].map(|c| c.hash);
        assert_eq!(checks.len(), 2);
        assert_eq!(
            (arrows, letter),
            (Check::LHSun.hash(), Check::LHUnderwaterItem.hash())
        );
        let dir = scratch::dir("zootr-lake");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        let moved =
            |drops: &HashMap<u64, Dropped>, builder: &mut ModBuilder, tables: &mut Tables| {
                write(
                    &romfs,
                    builder,
                    tables,
                    &checks,
                    drops,
                    &Items::new(&NewGame::rings(), &[]),
                    Links::apart(),
                )
                .unwrap()
            };
        assert!(moved(&HashMap::new(), &mut builder, &mut tables).is_empty());
        let same = HashMap::from([
            (arrows, Dropped::from(item::ARROW_FIRE)),
            (letter, Dropped::from(item::BOTTLE_LETTER)),
        ]);
        assert!(moved(&same, &mut builder, &mut tables).is_empty());
        let drops = HashMap::from([
            (arrows, Dropped::from(item::HOOKSHOT)),
            (letter, Dropped::from(item::OBJ_SHIELD_HYLIAN)),
        ]);
        let fields = moved(&drops, &mut builder, &mut tables);
        assert_eq!(swaps(&fields), 2, "{fields:?}");
        let arrows_at = format!("{arrows}.{GYAML}={NEW}");
        assert!(
            fields.iter().any(|f| f.starts_with(&arrows_at)),
            "{fields:?}"
        );
        // The letter lies under water, where the shield's own pickup shows
        // nothing.
        let letter_at = format!("{letter}.{GYAML}={NEW}");
        assert!(fields.iter().any(|f| f.starts_with(&letter_at)));
        builder.finish().unwrap();
    }

    /// A silver rupee spot left its own item still lies as a stand-in.
    #[test]
    fn a_silver_spot_holding_its_own_copy_still_gets_a_stand_in() {
        let Some(romfs) = dev_dump() else { return };
        let checks = SILVER.checks(&romfs).unwrap();
        let spot = &checks[0];
        let drops = HashMap::new();
        let moved = moved(
            &checks,
            &drops,
            crate::progressive::Lines::default(),
            Links::apart(),
        );
        let m = moved
            .iter()
            .find(|m| m.of == spot.hash)
            .expect("the spot moves");
        assert_eq!(*m.item, spot.item);
        assert!(m.built(), "{} isn't a stand-in", m.actor);
    }

    /// A rock dealt the Bomb Bag drops each step but the top as it
    /// expires, the next step of its own. A freestanding item's steps are
    /// placements of their own, so none drops a next one.
    #[test]
    fn a_breakables_step_drops_its_next_step_and_a_lying_one_none() {
        let Some(romfs) = dev_dump() else { return };
        let mut checks = ROCKS.checks(&romfs).unwrap();
        let lying = FREESTANDING.checks(&romfs).unwrap();
        checks.extend(lying.into_iter().take(1));
        let (rock, lies) = (checks[0].hash, checks.last().unwrap().hash);
        let bag = || Dropped::from(item::BOMB_BAG_SMALL);
        let drops = HashMap::from([(rock, bag()), (lies, bag())]);
        let moved = moved(
            &checks,
            &drops,
            crate::progressive::Lines::widest(true),
            Links::apart(),
        );
        let of = |hash| moved.iter().filter(move |m| m.of == hash);
        let next = |m| next_step(&moved, m);
        let rock: Vec<_> = of(rock).collect();
        assert!(rock.len() >= 3, "a step for each bag at least");
        for pair in rock.windows(2) {
            assert_eq!(next(pair[0]), Some(pair[1].actor.as_str()));
        }
        assert_eq!(next(rock[rock.len() - 1]), None, "the top drops nothing");
        assert!(of(lies).count() > 1 && of(lies).all(|m| next(m).is_none()));
    }

    #[test]
    fn a_loose_spot_swaps_its_actor_under_its_own_hash() {
        let Some(romfs) = dev_dump() else { return };
        let checks = LOOSE.checks(&romfs).unwrap();
        let of = |holder: &Name| {
            let mut dry = checks.iter().filter(|c| !water::covers(c.hash));
            dry.find(|c| c.holder == holder.get()).unwrap().hash
        };
        let (green, blue) = (of(item::OBJ_RUPEE_GREEN), of(item::OBJ_RUPEE_BLUE));
        let drops = HashMap::from([
            (green, Dropped::from(item::HOOKSHOT)),
            (blue, Dropped::from(item::OBJ_RUPEE_GREEN)),
        ]);
        let dir = scratch::dir("zootr-loose");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        let fields = write(
            &romfs,
            &mut builder,
            &mut tables,
            &checks,
            &drops,
            &Items::new(&NewGame::rings(), &[]),
            Links::apart(),
        )
        .unwrap();
        let prefix = format!("{green}.{GYAML}=");
        let standin = fields.iter().find_map(|f| f.strip_prefix(&prefix));
        let standin = standin.filter(|a| a.starts_with(NEW)).expect("a stand-in");
        assert!(fields.contains(&format!("{blue}.{GYAML}={}", item::OBJ_RUPEE_GREEN)));
        builder.finish().unwrap();
        // The Hookshot lies quiet: no Fire Arrow flames or crackle from
        // the template it's built on.
        let rel = ounce_romfs::pack_file(standin);
        let pack =
            ActorPack::from_bytes(standin, crate::game::read_built(&romfs, &dir, &rel)).unwrap();
        let params = pack.param().unwrap();
        let row = crate::actors::row(&tables.actor, standin).unwrap();
        for (link, user) in [
            (field::E_LINK_REF, field::E_LINK_USER_NAME),
            (field::S_LINK_REF, field::S_LINK_USER_NAME),
        ] {
            assert_eq!(component(&params, link), None, "{}", link.get());
            assert_eq!(row.get(user.get()), None, "{}", user.get());
        }
    }

    /// A boulder reaches down into the ground, the red ones over a metre:
    /// the item in its seat lies on the floor at its origin instead, as a
    /// loose pickup does, not sunk to the rock's lowest point.
    #[test]
    fn a_boulders_item_lies_on_the_floor_not_in_its_rock() {
        let Some(romfs) = dev_dump() else { return };
        let checks = seats::RED_BOULDERS.checks(&romfs).unwrap();
        let boulder = checks[0].hash;
        let blue = item::OBJ_RUPEE_BLUE;
        let drops = HashMap::from([(boulder, Dropped::from(blue))]);
        let dir = scratch::dir("zootr-seat-rise");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        let new_game = NewGame::rings();
        let fields = write(
            &romfs,
            &mut builder,
            &mut tables,
            &checks,
            &drops,
            &Items::new(&new_game, &[]),
            Links::apart(),
        )
        .unwrap();
        let lines = crate::progressive::Lines::of(&new_game);
        let seat = (moved(&checks, &drops, lines, Links::apart()).into_iter())
            .find(|m| m.of == boulder)
            .unwrap()
            .hash;
        let prefix = format!("{seat}.{}.1+=", crate::checks::TRANSLATE);
        let rise: f32 = (fields.iter().find_map(|f| f.strip_prefix(&prefix)))
            .unwrap_or_else(|| panic!("no {prefix} in {fields:?}"))
            .parse()
            .unwrap();
        let own = ActorPack::load(&romfs, blue).unwrap();
        let shown = crate::heights::shown(&own, &own, crate::heights::Role::Rest, None).unwrap();
        let lo = (shown.hull(&tables.actor, &own.name).unwrap()).lo(&crate::heights::UPRIGHT);
        assert!((rise + lo).abs() < 1e-4, "rises {rise}, lowest point {lo}");
    }

    #[test]
    fn a_changed_holder_gets_a_pickup_of_its_own() {
        let Some(romfs) = dev_dump() else { return };
        let mut checks = FREESTANDING.checks(&romfs).unwrap();
        let mut hashes: Vec<u64> = checks.iter().map(|c| c.hash).collect();
        hashes.sort();
        hashes.dedup();
        let (first, second) = (hashes[0], hashes[1]);
        let pots = POTS.checks(&romfs).unwrap();
        let (pot, centred) = (pots[0].hash, pots[1].hash);
        checks.extend([pots[0].clone(), pots[1].clone()]);
        let drops = HashMap::from([
            (first, Dropped::from(item::HOOKSHOT)),
            (second, Dropped::from(item::OBJ_SHIELD_HYLIAN)),
            (pot, Dropped::from(item::BOOMERANG)),
            (centred, Dropped::from(item::HOOKSHOT)),
        ]);
        let dir = scratch::dir("zootr-free");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        let fields = write(
            &romfs,
            &mut builder,
            &mut tables,
            &checks,
            &drops,
            &Items::new(&NewGame::rings(), &[]),
            Links::apart(),
        )
        .unwrap();
        tables.write(&mut builder).unwrap();
        builder.finish().unwrap();
        assert_eq!(swaps(&fields), 4, "{fields:?}");
        let set = |hash: u64, field: &str| -> String {
            let prefix = format!("{hash}.{field}=");
            let f = fields.iter().find(|f| f.starts_with(&prefix));
            f.unwrap_or_else(|| panic!("no {prefix}"))
                .replacen(&prefix, "", 1)
        };
        let name = set(first, GYAML);
        assert!(name.starts_with(NEW), "{name}");
        assert_eq!(set(second, GYAML), item::OBJ_SHIELD_HYLIAN);
        assert!(set(pot, POTS.field).starts_with(NEW));

        let built = |name: &str| {
            let rel = ounce_romfs::pack_file(name);
            let data = crate::game::read_built(&romfs, &dir, &rel);
            Sarc::new(data).unwrap()
        };
        let param = |sarc: &Sarc, path: &str| -> BymlMap {
            let file = pack_path(path);
            let data = sarc.get_data(&file).unwrap_or_else(|| panic!("no {file}"));
            Byml::from_binary(data).unwrap().as_map().unwrap().clone()
        };
        let sarc = built(&name);
        let actor = param(&sarc, &actor_path(&name));
        let refs = |key: &str| component(&actor, key).unwrap();
        assert!(refs(MODEL).contains(item::HOOKSHOT.get()));
        assert_eq!(refs(RESPAWN), NO_RESPAWN);
        let table = param(&sarc, &refs(TABLE));
        let parent = table[PARENT].as_string().unwrap().to_string();
        assert!(parent.contains(item::HOOKSHOT.get()), "{parent}");
        param(&sarc, &parent);
        let pouch = param(&sarc, &refs(POUCH));
        assert_eq!(pouch.get(COUNT_CHECK.get()), Some(&Byml::Bool(false)));
        // Every take plays its get, so the event graph marks it (`taken`).
        let many = field::PLAY_GET_EVENT_MANY_TIMES.get();
        assert_eq!(pouch.get(many), Some(&Byml::Bool(true)));
        // A touch does, one Link already has too.
        for key in UNASKED_TAKE {
            assert_eq!(pouch.get(key.get()), Some(&Byml::Bool(true)), "{key}");
        }

        // The pots' drops: built on a pickup that lands, keeping how
        // it falls and bounces over the boomerang's table.
        let dropped = set(pot, POTS.field);
        let sarc = built(&dropped);
        assert!(
            sarc.files()
                .any(|f| f.name.is_some_and(|n| n.starts_with(LANDS)))
        );
        let actor = param(&sarc, &actor_path(&dropped));
        let table = param(&sarc, &component(&actor, TABLE).unwrap());
        for part in FALLS {
            assert!(component(&table, part).is_some(), "no {part}");
        }
        // Each drop's body reaches down till its lowest point meets its model's
        // lowest point in the pose it plays at rest (the posed hulls under
        // the bind fix, `fc054113`): a centred Hookshot's further than a
        // boomerang's.
        let shape = |name: &str, kind: &str| -> (String, BymlMap) {
            let sarc = built(name);
            let physics = component(&param(&sarc, &actor_path(name)), PHYSICS).unwrap();
            let set = param(&sarc, &physics)[&**field::CONTROLLER_SET_PATH]
                .as_string()
                .unwrap()
                .clone();
            let shapes = param(&sarc, &set)[&**field::SHAPE_NAME_PATH_ARY]
                .as_array()
                .unwrap()
                .to_vec();
            let shape = shapes
                .iter()
                .map(|s| s.as_map().unwrap())
                .find(|s| s["Name"].as_string().unwrap().starts_with(kind));
            let shape = param(
                &sarc,
                shape.unwrap()[field::FILE_PATH.get()].as_string().unwrap(),
            );
            (physics, shape)
        };
        // Its top stays where the template's is: a drop starts at its
        // holder's origin, and a body that starts in the ground falls
        // through it (played 2026-12-29).
        let body = |name: &str| -> (String, [f32; 2]) {
            let (physics, shape) = shape(name, "Body");
            let bar = shape["Capsule"].as_array().unwrap()[0].as_map().unwrap();
            let y = |end: &str| bar[end].as_map().unwrap()["Y"].as_float().unwrap();
            let radius = bar["Radius"].as_float().unwrap();
            (physics, [y("CenterB") - radius, y("CenterA")])
        };
        for (name, base) in [
            (&dropped, -0.012_817_308),
            (&set(centred, POTS.field), -0.251),
        ] {
            let (physics, [bottom, top]) = body(name);
            assert!(physics.contains(name.as_str()), "{physics}");
            assert!((bottom - base).abs() < 1e-4, "{name}: {bottom}");
            assert_eq!(top, 0.3, "{name}");
        }
        // What a hook hits starts there too, on one lying around as well: a
        // hook went through the lower half of a centred model.
        for name in [&name, &set(centred, POTS.field)] {
            let bounds = &shape(name, "Tgt").1[field::AUTO_CALC.get()];
            let least = bounds.as_map().unwrap()["Min"].as_map().unwrap()["Y"].clone();
            let least = least.as_float().unwrap();
            assert!((least + 0.251).abs() < 1e-3, "{name}: {least}");
        }
    }
}
