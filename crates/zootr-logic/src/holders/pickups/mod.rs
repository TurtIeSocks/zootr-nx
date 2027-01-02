//! Placed actors that hold an item as a check without a chest: freestanding
//! heart pieces, Gold Skulltulas, whose kill drops their token, the
//! pots, crates, rocks, grass, bushes, trees, hives and flying pots that drop
//! something when broken, the boulders whose item lies where they stood
//! ([`seats`]), the Gerudo thieves' keys, and the rupees, hearts and other
//! pickups lying loose. What each kind is, where the game places it and what
//! it holds: `pickups` puts a seed's item there.

use std::collections::HashMap;
use std::sync::Arc;

use anyhow::{Context, Result};
use oot_api::{Ability, Holds};
use ounce_formats::Byml;
use ounce_romfs::Romfs;

use super::dream;
use crate::breakables;
use crate::checks::{
    self, DROP_ACTOR, Filler, GYAML, ItemCheck, Watched, actors, banc_files, each_banc, hash_of,
    room_of, str_field,
};
use crate::known::{ActorName, AreaName, ItemName, actor, field as fields, item};
use crate::per_dump::PerDump;
use crate::settings::{NewGame, Setting};
use crate::shows::NAME;
use crate::world::presence_of;

mod drops;
pub mod foes;
pub mod scrub_drops;
pub mod seats;
pub mod trees;
pub mod variants;

use drops::own_drop;
pub use foes::{MINI_BOSSES, SMALL, TOUGH};
pub use seats::{BOULDERS, GOLD_ROCKS, RED_BOULDERS, SILVER_ROCKS, WALLS};
pub use trees::{RUPEE_TREE, TREES};

/// One kind of placed holder.
#[derive(Debug, PartialEq)]
pub struct Kind {
    /// The placed actors.
    pub actors: &'static [&'static ActorName],
    /// What each brings to the pool, or none for what `field` holds.
    pub item: Option<&'static ItemName>,
    /// Its row, when `item` is our choice rather than the game's.
    pub filler: Option<Filler>,
    /// The placement field that names what's there.
    pub field: &'static str,
    /// The ability getting at one needs, beyond reaching it.
    pub needs: Option<&'static str>,
    /// Only the placements named so, which each hold their own actor.
    pub named: Option<Named>,
}

/// The placements of a kind with a `Name` beginning `prefix`, shown as
/// `holder`.
#[derive(Debug, PartialEq)]
pub struct Named {
    pub prefix: &'static str,
    pub holder: &'static str,
}

/// The 14 heart pieces lying in the world. A piece's `Gyaml` is the pickup.
/// The Gerudo Valley one is its own actor.
pub const FREESTANDING: Kind = Kind {
    actors: &[
        item::OBJ_HEART_PIECE.actor(),
        item::OBJ_GERUDO_VALLEY_HEART_PIECE.actor(),
    ],
    item: Some(item::OBJ_HEART_PIECE),
    filler: None,
    field: GYAML,
    needs: None,
    named: None,
};

/// The 100 Gold Skulltulas. A kill drops the placement's `Drop__DropActor`
/// in place of the token, so the pool holds a token for each and the House
/// of Skulltula's count still adds up. One no room measures needs what
/// takes it past a blade's reach.
pub const SKULLTULAS: Kind = Kind {
    actors: &[actor::ENEMY_SKULLTULA_GOLD],
    item: Some(item::TOKEN_GOLD),
    filler: None,
    field: DROP,
    needs: Some(Ability::KillGoldSkulltulaFar.word()),
    named: None,
};

/// The 8 boss heart containers, placed in each dungeon's boss room.
/// Each boss room's rule under `areas/` puts it past its boss door.
pub const BOSS_HEARTS: Kind = Kind {
    actors: &[item::OBJ_HEART_CONTAINER.actor()],
    item: Some(item::OBJ_HEART_CONTAINER),
    filler: None,
    field: GYAML,
    needs: None,
    named: None,
};

/// Every pot, each with its [`own_drop`]. The `_Respawn` ones come back
/// with their area, and the `_Dream` ones are the Dream World's
/// ([`super::dream`]). Its copies of the pots before Ganondorf stay out:
/// they stand where the pots do, for the Boss Rush alone (the maintainer's
/// call, EIE spec). Each is lifted to break it.
pub const POTS: Kind = Kind {
    actors: breakables::POTS,
    item: None,
    filler: None,
    field: DROP,
    // What breaks it is its kind row's (`logic::added::kind`).
    needs: None,
    named: None,
};

/// Wooden crates, which break to a rolling Link. The small ones he lifts
/// ([`actor::OBJ_BROKEN_BOX_A_03`], 4 in the Fire Temple and 2 in
/// Jabu-Jabu's Belly) stay out: they have no Life, so nothing breaks them
/// and nothing they hold could be got (the maintainer's call, EIE row 17).
pub const CRATES: Kind = Kind {
    actors: breakables::CRATES,
    item: None,
    filler: None,
    field: DROP,
    needs: None,
    named: None,
};

/// Small rocks Link lifts and throws, both of the light grade. The boulders
/// are [`BOULDERS`] and [`RED_BOULDERS`], the heavy rocks
/// [`SILVER_ROCKS`] and [`GOLD_ROCKS`].
pub const ROCKS: Kind = Kind {
    actors: breakables::ROCKS,
    item: None,
    filler: None,
    field: DROP,
    needs: None,
    named: None,
};

/// Grass shrubs Link cuts or lifts, like those outside Saria's house: the
/// plain tuft, and its copy that grows back after a cut. The tall ones are
/// [`TALL_GRASS`], and Hyrule Field's own [`FIELD_GRASS`].
pub const GRASS: Kind = Kind {
    actors: breakables::GRASS,
    item: None,
    filler: None,
    field: DROP,
    needs: None,
    named: None,
};

/// The tall grass shrubs: a bigger model of the same plant, behind Kokiri
/// Forest's shop, at Zora's River and on Lake Hylia's island. They cut and
/// lift as the plain ones do.
pub const TALL_GRASS: Kind = Kind {
    actors: breakables::TALL_GRASS,
    item: None,
    filler: None,
    field: DROP,
    needs: None,
    named: None,
};

/// The grass the game places in Hyrule Field, of its Kokiri plants, at the
/// Storms grotto's entrance there. Its own table drops nothing, so each keeps the
/// heart its placement names.
pub const FIELD_GRASS: Kind = Kind {
    actors: breakables::FIELD_GRASS,
    item: None,
    filler: None,
    field: DROP,
    needs: None,
    named: None,
};

/// Bushes Link cuts: Kokiri Forest's ferns and leafy plants, a few in the
/// fields and dungeons near it. They drop nothing in vanilla, and their
/// packs have no drop param, so the seed gives them one while the setting
/// is on (`bushes`). Each brings a Green Rupee to the pool, as a
/// silver rock does. While the setting is on, a cut bush stays cut until its
/// area's countdown, as grass does: the seed gives each one a key.
pub const BUSHES: Kind = Kind {
    actors: breakables::BUSHES,
    item: Some(item::OBJ_RUPEE_GREEN),
    filler: Some(Filler::Plants),
    field: DROP,
    needs: None,
    named: None,
};

/// Flying pots, enemies that break against Link and drop as pots do. The
/// pots setting deals them.
pub const FLYING_POTS: Kind = Kind {
    actors: &[
        actor::ENEMY_FLYING_POT_ICE_CAVERN,
        actor::ENEMY_FLYING_POT_SHADOW_TEMPLE,
        actor::ENEMY_FLYING_POT_SPIRIT_TEMPLE,
    ],
    item: None,
    filler: None,
    field: DROP,
    needs: None,
    named: None,
};

/// Kakariko's beehives, which something has to knock down.
pub const HIVES: Kind = Kind {
    actors: &[actor::OBJ_KOKIRI_BEEHIVE_A_01],
    item: None,
    filler: None,
    field: DROP,
    needs: Some(Ability::KnockDown.word()),
    named: None,
};

/// The butterflies that turn into a fairy when Link holds a Deku Stick
/// still near one (fairies spec, step 0). Each placement is the one that
/// turns, leading a swarm of plain butterflies it spawns itself. Its own
/// drop table swaps it for the fairy, so the placement's drop actor swaps
/// it for the item instead. Each brings a Fairy to the pool, as a pot
/// dropping one does. It comes back on every map load, so its twin stands
/// once its drop is picked up.
pub const BUTTERFLIES: Kind = Kind {
    actors: &[actor::ANIMAL_BUTTERFLY_TO_FAIRY],
    item: Some(item::OBJ_FAIRY),
    filler: None,
    field: DROP,
    needs: Some(Ability::Sticks.word()),
    named: None,
};

/// The four keys the Gerudo thieves carry, as the placements the carpenter
/// flow moves to each thief once it's beaten. `logic` has them for an adult
/// alone, as its data has no child's map of the Fortress.
pub const FORTRESS_KEYS: Kind = Kind {
    actors: &[
        item::OBJ_DUNGEON_SMALL_KEY_GERUDO_FORTRESS_01.actor(),
        item::OBJ_DUNGEON_SMALL_KEY_GERUDO_FORTRESS_02.actor(),
        item::OBJ_DUNGEON_SMALL_KEY_GERUDO_FORTRESS_03.actor(),
        item::OBJ_DUNGEON_SMALL_KEY_GERUDO_FORTRESS_04.actor(),
    ],
    item: None,
    filler: None,
    field: GYAML,
    needs: Some("adult"),
    named: Some(Named {
        prefix: "SmallKeyForEvent_",
        holder: THIEF,
    }),
};

/// The two small keys lying in the open, Bottom of the Well's and the
/// Shadow Temple's, checks whenever keys move as the key chests are.
pub const LOOSE_KEYS: Kind = Kind {
    actors: &[item::OBJ_DUNGEON_SMALL_KEY.actor()],
    item: Some(item::DUNGEON_SMALL_KEY),
    filler: None,
    field: GYAML,
    needs: None,
    named: None,
};

/// The Fire Arrows at Lake Hylia, a pickup a logic module spawns after the
/// sun is shot. `areas/hyrule-field/checks.toml` puts them past the bow and
/// Morpha.
pub const FIRE_ARROWS: Kind = Kind {
    actors: &[item::OBJ_ARROW_FIRE.actor()],
    item: Some(item::ARROW_FIRE),
    filler: None,
    field: GYAML,
    needs: None,
    named: None,
};

/// Ruto's letter at the bottom of Lake Hylia, spawned by a logic module until
/// the challenge for the Water stone is set. `areas/hyrule-field/checks.toml`
/// puts it past the Silver Scale.
pub const RUTOS_LETTER: Kind = Kind {
    actors: &[item::OBJ_BOTTLE_LETTER.actor()],
    item: Some(item::BOTTLE_LETTER),
    filler: None,
    field: GYAML,
    needs: None,
    named: None,
};

/// Rupees, Recovery Hearts and the other pickups lying in the open, each
/// its own pickup, taken once as the game has it (`NoRespawn`): the three
/// hearts under the Deku Tree's water, and the Deku Nut, Seed and Stick on
/// child Lake Hylia's bed, which `areas/hyrule-field/checks.toml` puts past the
/// Silver Scale. The loose items setting deals them. A Deku Tree scrub's
/// heart and rupee aren't among them ([`scrub_drops`]).
pub const LOOSE: Kind = Kind {
    actors: &[
        item::OBJ_RUPEE_GREEN.actor(),
        item::OBJ_RUPEE_BLUE.actor(),
        item::OBJ_RUPEE_RED.actor(),
        item::OBJ_RUPEE_PURPLE.actor(),
        item::OBJ_HEART.actor(),
        item::OBJ_HEART_IN_WATER.actor(),
        item::OBJ_DEKU_NUT.actor(),
        item::OBJ_DEKU_SEED.actor(),
        item::OBJ_DEKU_STICK.actor(),
    ],
    item: None,
    filler: None,
    field: GYAML,
    needs: None,
    named: None,
};

/// The silver rupees a puzzle's counter links, each check a copy at its
/// rupee's spot (`super::silver`), holding its puzzle's rupee copy. The
/// silver rupees setting deals them.
pub const SILVER: Kind = Kind {
    actors: &[actor::OBJ_RUPEE_TOKEN_SILVER],
    item: None,
    filler: None,
    field: GYAML,
    needs: None,
    named: None,
};

/// The holders Link breaks for what they drop.
const BREAKABLE: [&Kind; 7] = [
    &POTS,
    &CRATES,
    &ROCKS,
    &GRASS,
    &TALL_GRASS,
    &FIELD_GRASS,
    &BUSHES,
];

/// Whether one of `kinds` places `holder`.
fn any_holds(kinds: &[&Kind], holder: &str) -> bool {
    kinds.iter().any(|k| k.places(holder))
}

/// Whether the sweep takes what `holder` holds by walking up to it: a
/// pickup lying in the open, which A takes, or a holder that's [`struck`].
pub fn within_reach(holder: &str) -> bool {
    any_holds(
        &[&FREESTANDING, &BOSS_HEARTS, &LOOSE_KEYS, &LOOSE, &SILVER],
        holder,
    ) || struck(holder)
}

/// Whether `holder` is broken for what it drops: a pot, crate, rock,
/// shrub or bush.
pub fn broken(holder: &str) -> bool {
    any_holds(&BREAKABLE, holder)
}

/// Whether what `holder` holds falls out of it at a blow: it's [`broken`],
/// or a tree, which stands on.
pub fn struck(holder: &str) -> bool {
    broken(holder) || TREES.places(holder)
}

/// Whether `holder` is an enemy beaten for what it drops: a Gold
/// Skulltula, a flying pot, or one of the enemy drops.
pub fn beaten(holder: &str) -> bool {
    any_holds(
        &[&SKULLTULAS, &FLYING_POTS, &SMALL, &TOUGH, &MINI_BOSSES],
        holder,
    )
}

const KINDS: [&Kind; 28] = [
    &FREESTANDING,
    &SKULLTULAS,
    &BOSS_HEARTS,
    &POTS,
    &CRATES,
    &ROCKS,
    &GRASS,
    &TALL_GRASS,
    &FIELD_GRASS,
    &BUSHES,
    &TREES,
    &FLYING_POTS,
    &HIVES,
    &BUTTERFLIES,
    &SMALL,
    &TOUGH,
    &MINI_BOSSES,
    &FORTRESS_KEYS,
    &LOOSE_KEYS,
    &FIRE_ARROWS,
    &RUTOS_LETTER,
    &LOOSE,
    &BOULDERS,
    &RED_BOULDERS,
    &SILVER_ROCKS,
    &GOLD_ROCKS,
    &WALLS,
    &SILVER,
];

/// What a thief's key check is held by, in the spoiler.
pub const THIEF: &str = "Gerudo Thief";

pub const DROP: &str = "Dynamic.Drop__DropActor";
/// A drop that's a creature (bugs from some shrubs and a rock), not an
/// item Link gets. Its holder counts as having no fixed drop, as Ship's
/// grass brings a rupee rather than its bugs.
pub const ANIMAL: &str = "Animal_";
/// The remix's Dream World, outside the story a seed plays.
pub const REMIX: &str = "Banc/DreamWorld/";

/// The Banc files of the story a seed plays: all but the remix's.
pub fn story_files(romfs: &Romfs) -> Result<Vec<String>> {
    let mut files = banc_files(romfs)?;
    files.retain(|f| !f.starts_with(REMIX));
    Ok(files)
}

impl Kind {
    /// Whether `actor` is one of the placed actors.
    pub fn places(&self, actor: &str) -> bool {
        self.actors.iter().any(|a| **a == *actor)
    }

    /// Whether a placement with no fixed drop brings its [`own_drop`].
    pub fn owns_drop(&self) -> bool {
        self.item.is_none() && self.field == DROP
    }

    /// Whether a placement keeping its pool item drops it through a fixed
    /// drop, its table not dropping it: one bringing its [`own_drop`],
    /// whose table goes (`pickups::tabled`), a bush or a tree, whose item is
    /// our choice ([`Self::filler`]), or a butterfly, whose table drops a
    /// fairy that heals and is gone rather than the Fairy a pot drops.
    pub fn fixes_drop(&self) -> bool {
        let ours = self.filler.is_some() && self.field == DROP;
        self.owns_drop() || ours || *self == BUTTERFLIES
    }

    /// One check per placement, as chests are.
    pub fn checks(&self, romfs: &Romfs) -> Result<Vec<ItemCheck>> {
        let i = (KINDS.iter().position(|k| *k == self)).context("a kind outside KINDS")?;
        Ok(by_kind(romfs)?[i].clone())
    }

    /// The check `actor`, placed in Banc file `file`, is, if it's one of
    /// this kind.
    fn check_of(&self, actor: &Byml, file: &str) -> Result<Option<ItemCheck>> {
        let gyaml = str_field(actor, GYAML).unwrap_or_default();
        if !self.places(gyaml) {
            return Ok(None);
        }
        let dynamic = actor.as_map()?.get(crate::checks::DYNAMIC);
        let held =
            (dynamic.and_then(|d| str_field(d, DROP_ACTOR))).filter(|d| !d.starts_with(ANIMAL));
        let table = dynamic.and_then(|d| str_field(d, fields::DROP_DROP_TABLE));
        if *self == TREES && !trees::dealt(hash_of(actor).unwrap_or_default(), table) {
            return Ok(None);
        }
        // The walls the castle's fall at the end of the game features stay
        // as its escape scene plays them.
        if *self == WALLS && seats::in_escape(file) {
            return Ok(None);
        }
        // A tree already dropping an item of its own keeps it.
        let fixed = held.filter(|_| *self == TREES);
        // An enemy's own is its pack's, whatever its placement names.
        let own =
            (self.owns_drop()).then(|| foes::drop_of(gyaml).or_else(|| own_drop(table, file)));
        let filler = self
            .filler
            .filter(|_| fixed.is_none())
            .or_else(|| (held.is_none() && own == Some(None)).then_some(Filler::Drops));
        let own = own.map(|o| o.unwrap_or(drops::FILLER).get());
        let (holder, item) = match &self.named {
            Some(Named { prefix, holder }) => {
                if !str_field(actor, NAME).is_some_and(|n| n.starts_with(prefix)) {
                    return Ok(None);
                }
                (*holder, gyaml)
            }
            None => {
                // A placement that is its own pickup holds itself.
                let itself = (self.field == GYAML).then_some(gyaml);
                let Some(item) = (fixed.or(self.item.map(|i| i.get())))
                    .or(held)
                    .or(own)
                    .or(itself)
                else {
                    return Ok(None);
                };
                (gyaml, item)
            }
        };
        let hash = hash_of(actor).context("actor without Hash")?;
        let area = AreaName::of(checks::area_of(file));
        let mut check =
            checks::event_check(file.into(), &area, hash, holder.into(), &ItemName::of(item));
        // A named holder is there once its event has put it there,
        // which the seed doesn't have to wait for.
        check.presence = presence_of(actor).filter(|_| self.named.is_none());
        check.room = room_of(actor);
        check.filler = filler;
        Ok(Some(check))
    }

    pub fn holds(&self, check: &ItemCheck) -> bool {
        let named = self.named.as_ref().map(|n| n.holder);
        self.places(&check.holder) || named == Some(check.holder.as_str())
    }
}

/// The checks of each of [`KINDS`], in its order. Kept per dump: a seed
/// asks for them several times over, and reading every Banc file is slow.
fn by_kind(romfs: &Romfs) -> Result<Arc<Vec<Vec<ItemCheck>>>> {
    static KEPT: PerDump<Arc<Vec<Vec<ItemCheck>>>> = PerDump::new();
    KEPT.get(romfs, || read_kinds(romfs).map(Arc::new))
}

/// [`by_kind`], reading each Banc file once for every kind.
fn read_kinds(romfs: &Romfs) -> Result<Vec<Vec<ItemCheck>>> {
    let files = banc_files(romfs)?;
    let per_file = each_banc(romfs, &files, |file, doc| {
        let mut out = vec![Vec::new(); KINDS.len()];
        let list = actors(&doc.root)?;
        let linked = super::silver::linked(list)?;
        let scrubs = scrub_drops::flags(list);
        for actor in list.iter().filter(|a| !scrub_drops::dropped(a, &scrubs)) {
            let counted =
                (KINDS.iter().zip(&mut out)).filter(|(kind, _)| dream::counts(kind, file));
            for (kind, checks) in counted {
                let check = kind.check_of(actor, file)?;
                checks.extend(match *kind == &SILVER {
                    true => check.and_then(|c| super::silver::spot_check(c, &linked)),
                    false => check,
                });
            }
        }
        Ok(out)
    })?;
    let mut out = vec![Vec::new(); KINDS.len()];
    for found in per_file {
        (out.iter_mut().zip(found)).for_each(|(checks, found)| checks.extend(found));
    }
    Ok(out)
}

/// The checks of every kind, whatever the settings deal.
pub fn every(romfs: &Romfs) -> Result<Vec<ItemCheck>> {
    Ok(by_kind(romfs)?.iter().flatten().cloned().collect())
}

/// The checks of every kind `new_game` turns on.
pub fn dealt(romfs: &Romfs, new_game: &NewGame) -> Result<Vec<ItemCheck>> {
    let npc_gifts = new_game.on.has(Setting::NpcGifts);
    let on = [
        (new_game.on.has(Setting::Freestanding), &FREESTANDING),
        (new_game.on.has(Setting::LooseItems), &LOOSE),
        (new_game.on.has(Setting::GoldSkulltulas), &SKULLTULAS),
        (new_game.on.has(Setting::BossHearts), &BOSS_HEARTS),
        (new_game.on.has(Setting::Pots), &POTS),
        (new_game.on.has(Setting::Pots), &FLYING_POTS),
        (new_game.on.has(Setting::Crates), &CRATES),
        (new_game.on.has(Setting::Rocks), &ROCKS),
        (new_game.on.has(Setting::Rocks), &BOULDERS),
        (new_game.on.has(Setting::Rocks), &RED_BOULDERS),
        (new_game.on.has(Setting::Rocks), &SILVER_ROCKS),
        (new_game.on.has(Setting::Rocks), &GOLD_ROCKS),
        (new_game.on.has(Setting::SmashableWalls), &WALLS),
        (new_game.on.has(Setting::Grass), &GRASS),
        (new_game.on.has(Setting::TallGrass), &TALL_GRASS),
        (new_game.on.has(Setting::FieldGrass), &FIELD_GRASS),
        (new_game.on.has(Setting::Bushes), &BUSHES),
        (new_game.on.has(Setting::Trees), &TREES),
        (new_game.on.has(Setting::Hives), &HIVES),
        (new_game.on.has(Setting::ButterflyFairies), &BUTTERFLIES),
        (new_game.fortress_keys.moved(), &FORTRESS_KEYS),
        (new_game.silver_rupees.moved(), &SILVER),
        // Always, so logic counts them: with vanilla keys they stay put
        // like the key chests.
        (true, &LOOSE_KEYS),
        (npc_gifts, &FIRE_ARROWS),
        // With King Zora moved, the letter is dealt as a bottle, so its
        // spot always deals, or it would hand over a letter nobody reads.
        (
            npc_gifts || new_game.on.has(Setting::KingZoraMoved),
            &RUTOS_LETTER,
        ),
    ];
    let on = (on.into_iter().filter(|(on, _)| *on).map(|(_, kind)| kind)).chain(foes::on(new_game));
    let mut out = Vec::new();
    for kind in on {
        out.extend(kind.checks(romfs)?);
    }
    out.retain(|c| {
        !seats::OVER_GROTTOS.holds(c.hash)
            && !variants::excluded(c.hash)
            && dream::dealt(c, new_game)
    });
    watch(romfs, &mut out)?;
    Ok(out)
}

/// How a logic module watches each placement one makes appear. Kept per
/// dump: the export marks every seed's checks with it.
fn watchers(romfs: &Romfs) -> Result<Arc<HashMap<u64, Watched>>> {
    static KEPT: PerDump<Arc<HashMap<u64, Watched>>> = PerDump::new();
    KEPT.get(romfs, || {
        let mut watched: HashMap<u64, Watched> = HashMap::new();
        for c in crate::gates::creators(romfs)? {
            let by = if c.quiet {
                Watched::Quiet
            } else {
                Watched::Loud
            };
            let was = watched.entry(c.hash).or_insert(by);
            if by == Watched::Loud {
                *was = by;
            }
        }
        Ok(Arc::new(watched))
    })
}

/// Mark each of `checks` a logic module makes appear or watches, and each
/// enemy its room takes away for good. An enemy's copy always gets a node of
/// its own: its group's other enemies would come twice in a duplicate.
fn watch(romfs: &Romfs, checks: &mut [ItemCheck]) -> Result<()> {
    let watched = watchers(romfs)?;
    let cleared = crate::gates::cleared(romfs)?;
    for c in checks {
        c.watched = watched.get(&c.hash).copied().unwrap_or_default();
        if foes::holds(c) {
            c.cleared = cleared.get(&c.hash).cloned();
            if c.watched == Watched::Quiet {
                c.watched = Watched::Loud;
            }
        }
    }
    Ok(())
}

/// Every pickup check of every kind a logic module makes appear or watches.
pub fn watched(romfs: &Romfs) -> Result<Vec<ItemCheck>> {
    let mut checks = by_kind(romfs)?.concat();
    watch(romfs, &mut checks)?;
    checks.retain(|c| c.watched != Watched::No);
    Ok(checks)
}

/// The kind of pickup `check` is, if it's one.
pub fn kind_of(check: &ItemCheck) -> Option<&'static Kind> {
    KINDS.into_iter().find(|k| k.holds(check))
}

/// Whether `check` is a pot's or a small rock's, which Link lifts.
pub fn lifted(check: &ItemCheck) -> bool {
    [POTS, ROCKS].iter().any(|k| k.holds(check))
}

/// Whether `check` is a holder its event names and puts in place, as a
/// thief's key.
pub fn is_named(check: &ItemCheck) -> bool {
    kind_of(check).is_some_and(|k| k.named.is_some())
}

/// The actor placed at `check`. A named holder is the spoiler's name for
/// it ([`THIEF`]): its placement is its own item's actor.
pub fn placed(check: &ItemCheck) -> &str {
    match is_named(check) {
        true => &check.item,
        false => &check.holder,
    }
}

/// Whether `check` is a placed holder's, not a chest's. Every one can show
/// a line's level or ammo a step at a time (`pickups::steps`), holding whatever
/// it's dealt. A logic module watching it runs each step's copy too
/// (`pickups::groups`, `pickups::nodes`), and a thief's call names each step's key
/// (`carpenters::keys::give`).
pub fn is_pickup(check: &ItemCheck) -> bool {
    kind_of(check).is_some()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use oot_api::{Check, Placement};
    use ounce_romfs::ActorPack;

    use super::*;
    use crate::game::dev_dump;
    use crate::settings::Words;

    /// Every placement a placed item stands on names a pack: a thief's
    /// key by its own actor, not the spoiler's name for its holder (#585).
    #[test]
    fn every_placed_items_holder_has_a_pack() {
        let Some(romfs) = dev_dump() else { return };
        let kinds = by_kind(&romfs).unwrap();
        let missing: BTreeSet<&str> = (kinds.iter().flatten())
            .filter(|c| kind_of(c).is_some_and(|k| k.field == GYAML))
            .map(placed)
            .filter(|a| ActorPack::load(&romfs, a).is_err())
            .collect();
        assert!(missing.is_empty(), "{missing:?}");
    }

    #[test]
    fn king_zora_moved_deals_the_letter_spot_without_npc_gifts() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let letters = |new_game: &NewGame| {
            let dealt = dealt(&romfs, new_game).unwrap();
            dealt.iter().filter(|c| RUTOS_LETTER.holds(c)).count()
        };
        assert_eq!(letters(&NewGame::default()), 0);
        let moved = NewGame {
            on: Words::of([Setting::KingZoraMoved]),
            ..NewGame::default()
        };
        assert_eq!(letters(&moved), 1);
    }

    #[test]
    fn every_kind_finds_its_holders() {
        let Some(romfs) = dev_dump() else { return };
        for (kind, count) in [
            (&FREESTANDING, 14),
            (&SKULLTULAS, 100),
            (&BOSS_HEARTS, 8),
            (&POTS, 540),
            (&CRATES, 40),
            (&ROCKS, 167),
            (&GRASS, 137),
            (&TALL_GRASS, 8),
            (&FIELD_GRASS, 26),
            (&BUSHES, 160),
            (&TREES, 51),
            (&FLYING_POTS, 23),
            (&HIVES, 21),
            (&BUTTERFLIES, 22),
            (&SMALL, 561),
            (&TOUGH, 243),
            (&MINI_BOSSES, 10),
            (&FORTRESS_KEYS, 4),
            (&LOOSE_KEYS, 2),
            (&FIRE_ARROWS, 1),
            (&RUTOS_LETTER, 1),
            (&LOOSE, 134),
            (&BOULDERS, 40),
            (&RED_BOULDERS, 30),
            (&SILVER_ROCKS, 46),
            (&GOLD_ROCKS, 5),
        ] {
            let checks = kind.checks(&romfs).unwrap();
            let hashes: BTreeSet<u64> = checks.iter().map(|c| c.hash).collect();
            assert_eq!(hashes.len(), count, "{}", kind.actors[0].get());
            assert!(
                checks
                    .iter()
                    .all(|c| kind.holds(c) && dream::counts(kind, &c.file))
            );
            // The Blue Rupee tree keeps its rupee.
            let fixed =
                |c: &ItemCheck| kind.item.is_none_or(|i| c.item == i) || c.hash == RUPEE_TREE;
            assert!(checks.iter().all(fixed));
        }
    }

    #[test]
    fn quiet_and_loud_groups_watch_holders_that_step_alike() {
        let Some(romfs) = dev_dump() else { return };
        // Each kind's checks quiet groups watch, then loud ones, then all.
        let watched = |kind: &Kind| {
            let mut checks = kind.checks(&romfs).unwrap();
            watch(&romfs, &mut checks).unwrap();
            let by = |w| checks.iter().filter(|c| c.watched == w).count();
            assert!(checks.iter().all(is_pickup));
            (by(Watched::Quiet), by(Watched::Loud), checks.len())
        };
        // Each boss's heart, the Fire Arrows and Ruto's letter appear once
        // a boss falls or a flag is set, by groups that set flags too.
        assert_eq!(watched(&BOSS_HEARTS), (0, 8, 8));
        assert_eq!(watched(&FIRE_ARROWS), (0, 1, 1));
        assert_eq!(watched(&RUTOS_LETTER), (0, 1, 1));
        assert_eq!(watched(&FREESTANDING), (0, 0, 26));
        // Each module making a Gold Skulltula also clears its web, frees it
        // from a tree or breaks its crate: a duplicate would bind the web,
        // the tree or the crate twice.
        assert_eq!(watched(&SKULLTULAS), (0, 104, 114));
        // Most watched pots sit in rooms whose groups set flags or play, or
        // stand once another pot breaks. Twelve stand before the Dream
        // World's Ganondorf, whose own module makes them.
        assert_eq!(watched(&POTS), (20, 41, 540));
    }

    /// The Deku Tree's regrowing shrubs (rooms C and H) are watched quiet:
    /// their modules write only their own autogen GameData. Watched loud,
    /// a twin named beside its holder, kept out by its Presence, hung the
    /// map's load (research: Fire Temple crate freeze).
    #[test]
    fn regrowing_grass_is_watched_quiet() {
        let Some(romfs) = dev_dump() else { return };
        let mut checks = GRASS.checks(&romfs).unwrap();
        watch(&romfs, &mut checks).unwrap();
        for hash in [
            Check::DekuTree2FSlingshotRoomGrass2,
            Check::DekuTreeB1PushBlockRoomGrass1,
        ]
        .map(|p| p.hash())
        {
            let check = checks.iter().find(|c| c.hash == hash).unwrap();
            assert_eq!(check.watched, Watched::Quiet, "{hash}");
        }
    }

    /// A Gold Skulltula hidden in a crate, and the crate its death makes,
    /// are watched loud: their module makes the Skulltula once the crate
    /// hiding it breaks, and a step copy's duplicate of the module bound
    /// that crate a second time, so it never came out (the Market guard
    /// house's, dealt a Magic Jar).
    #[test]
    fn crate_hidden_skulltulas_are_watched_loud() {
        let Some(romfs) = dev_dump() else { return };
        // Death Mountain Crater's, Goron City's, Hyrule Field's and the
        // Market guard house's, then the crate each one's death makes.
        let skulltulas = [
            Check::DMCGSCrate,
            Check::GCGSBoulderMaze,
            Check::LHGSLabCrate,
            Check::MarketGSGuardHouse,
        ]
        .map(|p| p.hash());
        let crates = [
            Placement::DMCGSLateCrate,
            Placement::GCGSBoulderMazeLateCrate,
            Placement::LHGSLabLateCrate,
            Placement::MarketGSGuardHouseLateCrate,
        ]
        .map(|p| p.hash());
        let watched = watchers(&romfs).unwrap();
        for hash in skulltulas.into_iter().chain(crates) {
            assert_eq!(watched.get(&hash), Some(&Watched::Loud), "{hash}");
        }
    }
}
