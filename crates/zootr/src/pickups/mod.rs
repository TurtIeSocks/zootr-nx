//! Placed actors that hold an item as a check without a chest: freestanding
//! heart pieces, Gold Skulltulas, whose kill drops their token, the
//! pots, crates, rocks, grass, bushes, trees, hives and flying pots that drop something
//! when broken, the boulders whose item lies where they stood
//! ([`seats`]), the Gerudo thieves' keys, and the rupees, hearts and other
//! pickups lying loose. One
//! that holds something else gets a pickup for it, a stand-in built on a
//! pickup that gives a major item when no `Obj_*` form exists.

use oot_api::{Ability, Holds};
use std::collections::HashMap;
use std::sync::Arc;

use anyhow::{Context, Result};
use ounce_formats::Byml;
use ounce_romfs::Romfs;

use crate::checks::Filler;
use crate::checks::{
    DROP_ACTOR, GYAML, ItemCheck, Watched, actors, banc_files, each_banc, hash_of, room_of,
    str_field,
};
use crate::gifts;
use crate::known::{Name, actor, field as fields, item};
use crate::per_dump::PerDump;
use crate::settings::{NewGame, Setting};
use crate::world::presence_of;

mod drops;
mod first_bag;
pub mod groups;
mod moves;
pub mod nodes;
pub mod seats;
pub(crate) mod shared;
mod stale;
pub mod steps;
pub mod taken;
pub mod trees;
pub(crate) mod variants;
pub mod webs;

use drops::own_drop;
pub use drops::pickup_for;

/// Every actor a pickup stand-in is built on: placed, dropped, hovering.
pub const TEMPLATES: [&Name; 3] = [drops::TEMPLATE, drops::DROPPED, actor::OBJ_TOKEN_GOLD];
pub use moves::{lifter_drops, moved, stand_ins, tabled, write};
pub use seats::{BOULDERS, RED_BOULDERS, SILVER_ROCKS};
pub use trees::{RUPEE_TREE, TREES};

/// One kind of placed holder.
#[derive(PartialEq)]
pub struct Kind {
    /// The placed actors.
    pub actors: &'static [&'static Name],
    /// What each brings to the pool, or none for what `field` holds.
    pub item: Option<&'static Name>,
    /// Its row, when `item` is our choice rather than the game's.
    filler: Option<Filler>,
    /// The placement field that names what's there.
    field: &'static str,
    /// The ability getting at one needs, beyond reaching it.
    pub needs: Option<&'static str>,
    /// Only the placements named so, which each hold their own actor.
    named: Option<Named>,
}

/// The placements of a kind with a `Name` beginning `prefix`, shown as
/// `holder`.
#[derive(PartialEq)]
struct Named {
    prefix: &'static str,
    holder: &'static str,
}

/// The 14 heart pieces lying in the world. A piece's `Gyaml` is the pickup.
/// The Gerudo Valley one is its own actor.
pub const FREESTANDING: Kind = Kind {
    actors: &[actor::OBJ_HEART_PIECE, actor::OBJ_GERUDO_VALLEY_HEART_PIECE],
    item: Some(actor::OBJ_HEART_PIECE),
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
    actors: &[actor::OBJ_HEART_CONTAINER],
    item: Some(actor::OBJ_HEART_CONTAINER),
    filler: None,
    field: GYAML,
    needs: None,
    named: None,
};

/// Every pot, each with its [`own_drop`]. The `_Respawn` ones come back
/// with their area. The remix's files stay out ([`REMIX`]), and so do the
/// `_Dream` copies of the pots before Ganondorf: only the boss rush, which
/// reuses that room, places them (the maintainer's call, EIE spec). Each
/// is lifted to break it.
pub const POTS: Kind = Kind {
    actors: &[
        actor::OBJ_POT_A_01,
        actor::OBJ_POT_A_02,
        actor::OBJ_POT_A_03,
        actor::OBJ_POT_A_04,
        actor::OBJ_POT_A_05,
        actor::OBJ_POT_A_06,
        actor::OBJ_POT_A_07,
        actor::OBJ_POT_A_08,
        actor::OBJ_POT_A_02_RESPAWN,
        actor::OBJ_POT_A_05_RESPAWN,
        actor::OBJ_POT_A_07_RESPAWN,
        actor::OBJ_POT_A_08_RESPAWN,
    ],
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
    actors: &[actor::OBJ_BROKEN_BOX_A_01],
    item: None,
    filler: None,
    field: DROP,
    needs: None,
    named: None,
};

/// Small rocks Link lifts and throws, both of the light grade. The boulders
/// are [`BOULDERS`] and [`RED_BOULDERS`], the heavy rocks
/// [`SILVER_ROCKS`]. The gold rocks wait for their stage (rocks spec).
pub const ROCKS: Kind = Kind {
    actors: &[actor::OBJ_LIFT_ROCK_A_01, actor::OBJ_LIFT_ROCK_A_03],
    item: None,
    filler: None,
    field: DROP,
    needs: None,
    named: None,
};

/// Grass shrubs Link cuts or lifts, like those outside Saria's house.
pub const GRASS: Kind = Kind {
    actors: &[
        actor::OBJ_PLANT_GRASS_A_01,
        actor::OBJ_PLANT_GRASS_A_01_RESPAWN,
        actor::OBJ_PLANT_GRASS_A_03,
        // Hyrule Field's shrubs, whose own table drops nothing.
        actor::LAND_KOKIRI_PLANT_A_02_DROP_FIXED_03,
    ],
    item: None,
    filler: None,
    field: DROP,
    needs: None,
    named: None,
};

/// Bushes Link cuts: Kokiri Forest's ferns and leafy plants, a few in the
/// fields and dungeons near it. They drop nothing in vanilla, and their
/// packs have no drop param, so the seed gives them one while the setting
/// is on ([`crate::bushes`]). Each brings a Green Rupee to the pool, as a
/// silver rock does. While the setting is on, a cut bush stays cut until its
/// area's countdown, as grass does: the seed gives each one a key.
pub const BUSHES: Kind = Kind {
    actors: &[
        actor::LAND_KOKIRI_ZENMAI_A_02,
        actor::LAND_KOKIRI_PLANT_G_01,
    ],
    item: Some(actor::OBJ_RUPEE_GREEN),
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
    item: Some(actor::OBJ_FAIRY),
    filler: None,
    field: DROP,
    needs: Some(Ability::Sticks.word()),
    named: None,
};

/// The four keys the Gerudo thieves carry, as the placements the carpenter
/// flow moves to each thief once it's beaten. `logic` has them at the
/// Fortress, for an adult.
pub const FORTRESS_KEYS: Kind = Kind {
    actors: &[
        actor::OBJ_DUNGEON_SMALL_KEY_GERUDO_FORTRESS_01,
        actor::OBJ_DUNGEON_SMALL_KEY_GERUDO_FORTRESS_02,
        actor::OBJ_DUNGEON_SMALL_KEY_GERUDO_FORTRESS_03,
        actor::OBJ_DUNGEON_SMALL_KEY_GERUDO_FORTRESS_04,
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
    actors: &[actor::OBJ_DUNGEON_SMALL_KEY],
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
    actors: &[actor::OBJ_ARROW_FIRE],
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
    actors: &[actor::OBJ_BOTTLE_LETTER],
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
/// heart and rupee aren't among them ([`crate::scrub_drops`]).
pub const LOOSE: Kind = Kind {
    actors: &[
        actor::OBJ_RUPEE_GREEN,
        actor::OBJ_RUPEE_BLUE,
        actor::OBJ_RUPEE_RED,
        actor::OBJ_RUPEE_PURPLE,
        actor::OBJ_HEART,
        actor::OBJ_HEART_IN_WATER,
        actor::OBJ_DEKU_NUT,
        actor::OBJ_DEKU_SEED,
        actor::OBJ_DEKU_STICK,
    ],
    item: None,
    filler: None,
    field: GYAML,
    needs: None,
    named: None,
};

/// The silver rupees a puzzle's counter links, each check a copy at its
/// rupee's spot (`crate::silver`), holding its puzzle's rupee copy. The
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
const BREAKABLE: [&Kind; 5] = [&POTS, &CRATES, &ROCKS, &GRASS, &BUSHES];

/// Whether one of `kinds` places `holder`.
fn any_holds(kinds: &[&Kind], holder: &str) -> bool {
    kinds.iter().any(|k| k.places(holder))
}

/// Whether the sweep takes what `holder` holds by walking up to it: a
/// pickup lying in the open, which A takes, or one of [`BREAKABLE`].
pub fn within_reach(holder: &str) -> bool {
    any_holds(
        &[&FREESTANDING, &BOSS_HEARTS, &LOOSE_KEYS, &LOOSE, &SILVER],
        holder,
    ) || broken(holder)
}

/// Whether `holder` is broken for what it drops: a pot, crate, rock,
/// shrub or bush.
pub fn broken(holder: &str) -> bool {
    any_holds(&BREAKABLE, holder)
}

const KINDS: [&Kind; 21] = [
    &FREESTANDING,
    &SKULLTULAS,
    &BOSS_HEARTS,
    &POTS,
    &CRATES,
    &ROCKS,
    &GRASS,
    &BUSHES,
    &TREES,
    &FLYING_POTS,
    &HIVES,
    &BUTTERFLIES,
    &FORTRESS_KEYS,
    &LOOSE_KEYS,
    &FIRE_ARROWS,
    &RUTOS_LETTER,
    &LOOSE,
    &BOULDERS,
    &RED_BOULDERS,
    &SILVER_ROCKS,
    &SILVER,
];

/// What a thief's key check is held by, in the spoiler.
pub const THIEF: &str = "Gerudo Thief";

const DROP: &str = "Dynamic.Drop__DropActor";
const NAME: &str = "Name";
/// A drop that's a creature (bugs from some shrubs and a rock), not an
/// item Link gets. Its holder counts as having no fixed drop, as Ship's
/// grass brings a rupee rather than its bugs.
const ANIMAL: &str = "Animal_";
/// The remix's Dream World, outside the story a seed plays.
pub(crate) const REMIX: &str = "Banc/DreamWorld/";

/// Each stand-in's actor is this plus its holder's number.
const NEW: &str = "Obj_Rando_";

impl Kind {
    /// Whether `actor` is one of the placed actors.
    pub(crate) fn places(&self, actor: &str) -> bool {
        self.actors.iter().any(|a| **a == *actor)
    }

    /// Whether a placement with no fixed drop brings its [`own_drop`].
    fn owns_drop(&self) -> bool {
        self.item.is_none() && self.field == DROP
    }

    /// Whether a placement keeping its pool item drops it through a fixed
    /// drop, its table not dropping it: one bringing its [`own_drop`],
    /// whose table goes ([`tabled`]), or a butterfly, whose table drops a
    /// fairy that heals and is gone rather than the Fairy a pot drops.
    fn fixes_drop(&self) -> bool {
        self.owns_drop() || *self == BUTTERFLIES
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
        // A tree already dropping an item of its own keeps it.
        let fixed = held.filter(|_| *self == TREES);
        let own = self.owns_drop().then(|| own_drop(table, file));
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
        let area = crate::checks::area_of(file);
        let mut check = gifts::check(file.into(), area, hash, holder.into(), item);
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
    let files: Vec<_> = (banc_files(romfs)?.into_iter())
        .filter(|f| !f.starts_with(REMIX))
        .collect();
    let per_file = each_banc(romfs, &files, |file, doc| {
        let mut out = vec![Vec::new(); KINDS.len()];
        let list = actors(&doc.root)?;
        let linked = crate::silver::linked(list)?;
        let scrubs = crate::scrub_drops::flags(list);
        for actor in list
            .iter()
            .filter(|a| !crate::scrub_drops::dropped(a, &scrubs))
        {
            for (kind, checks) in KINDS.iter().zip(&mut out) {
                let check = kind.check_of(actor, file)?;
                checks.extend(match *kind == &SILVER {
                    true => check.and_then(|c| crate::silver::spot_check(c, &linked)),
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
        (new_game.on.has(Setting::Grass), &GRASS),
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
    let mut out = Vec::new();
    for (_, kind) in on.into_iter().filter(|(on, _)| *on) {
        out.extend(kind.checks(romfs)?);
    }
    out.retain(|c| !seats::OVER_GROTTOS.holds(c.hash) && !variants::excluded(c.hash));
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

/// Mark each of `checks` a logic module makes appear or watches.
fn watch(romfs: &Romfs, checks: &mut [ItemCheck]) -> Result<()> {
    let watched = watchers(romfs)?;
    for c in checks {
        c.watched = watched.get(&c.hash).copied().unwrap_or_default();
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
/// a line's level or ammo a step at a time ([`steps`]), holding whatever
/// it's dealt. A logic module watching it runs each step's copy too
/// ([`groups`], [`nodes`]), and a thief's call names each step's key
/// (`carpenters::keys::give`).
pub fn is_pickup(check: &ItemCheck) -> bool {
    kind_of(check).is_some()
}

#[cfg(test)]
mod tests {
    use crate::settings::Words;
    use std::collections::BTreeSet;

    use oot_api::{Check, Placement};
    use ounce_romfs::ActorPack;

    use super::drops::{DROPPED, LANDS, PLACED_ONLY, TEMPLATE};
    use super::*;
    use crate::actors::{Tables, model, own_pose};
    use crate::game::dev_dump;
    use crate::heights::{self, Role};
    use crate::known::{actor, item};
    use crate::marks::{MARKED, SHRUBS};
    use crate::notes;
    use crate::standins::{TOKEN_POSE, rest_pose};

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
    fn only_a_dropped_template_and_the_drops_lands() {
        let Some(romfs) = dev_dump() else { return };
        let lands = |actor: &str| {
            let pack = ActorPack::load(&romfs, actor).unwrap();
            pack.files().iter().any(|f| f.starts_with(LANDS))
        };
        assert!(lands(DROPPED) && lands(actor::OBJ_RUPEE_GREEN));
        assert!(!lands(TEMPLATE));
        assert!(PLACED_ONLY.iter().all(|p| !lands(p)));
    }
    #[test]
    fn every_kind_finds_its_holders() {
        let Some(romfs) = dev_dump() else { return };
        for (kind, count) in [
            (&FREESTANDING, 14),
            (&SKULLTULAS, 100),
            (&BOSS_HEARTS, 8),
            (&POTS, 518),
            (&CRATES, 38),
            (&ROCKS, 167),
            (&GRASS, 160),
            (&BUSHES, 160),
            (&TREES, 51),
            (&FLYING_POTS, 23),
            (&HIVES, 21),
            (&BUTTERFLIES, 22),
            (&FORTRESS_KEYS, 4),
            (&LOOSE_KEYS, 2),
            (&FIRE_ARROWS, 1),
            (&RUTOS_LETTER, 1),
            (&LOOSE, 134),
            (&BOULDERS, 40),
            (&RED_BOULDERS, 30),
            (&SILVER_ROCKS, 46),
        ] {
            let checks = kind.checks(&romfs).unwrap();
            let hashes: BTreeSet<u64> = checks.iter().map(|c| c.hash).collect();
            assert_eq!(hashes.len(), count, "{}", kind.actors[0].get());
            assert!(
                checks
                    .iter()
                    .all(|c| kind.holds(c) && !c.file.starts_with(REMIX))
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
        // stand once another pot breaks.
        assert_eq!(watched(&POTS), (20, 29, 518));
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
            Check::DMCNearDMTCrate1,
            Check::GCBoulderMazeCrate,
            Check::LHLabAdultCrate,
            Check::MarketGuardHouseCrate4,
        ]
        .map(|p| p.hash());
        let watched = watchers(&romfs).unwrap();
        for hash in skulltulas.into_iter().chain(crates) {
            assert_eq!(watched.get(&hash), Some(&Watched::Loud), "{hash}");
        }
    }

    /// Each pickup lying loose is a check holding itself, dealt only with
    /// the loose items setting on: 186 rupee and heart placements, the
    /// Deku Tree's three underwater hearts and Lake Hylia's nut, seed and
    /// stick.
    #[test]
    fn a_loose_pickup_holds_itself_and_its_setting_deals_it() {
        let Some(romfs) = dev_dump() else { return };
        let loose = LOOSE.checks(&romfs).unwrap();
        assert_eq!(loose.len(), 192);
        assert!(loose.iter().all(|c| c.item == c.holder));
        let deals = |on: bool| {
            let mut settings = crate::ledger::every_shuffle();
            settings.set(Setting::LooseItems, on);
            let new_game = crate::start_edits::new_game(&settings).unwrap();
            let dealt = dealt(&romfs, &new_game).unwrap();
            dealt.iter().filter(|c| LOOSE.holds(c)).count()
        };
        assert_eq!(deals(false), 0);
        assert_eq!(deals(true), 192);
    }

    /// The heart and rupee under each of the Deku Tree's three scrubs are
    /// its drops, not checks: no kind holds them, and loose items deal
    /// none of them.
    #[test]
    fn a_scrubs_drops_are_no_checks() {
        let Some(romfs) = dev_dump() else { return };
        let drops = crate::scrub_drops::placements(&romfs).unwrap();
        assert_eq!(drops.len(), 6);
        // The 2F scrub's Recovery Heart, near the Slingshot room.
        assert!(drops.contains(&Placement::DekuTree2FScrubHeart.hash()));
        let every = every(&romfs).unwrap();
        assert!(every.iter().all(|c| !drops.contains(&c.hash)));
        let mut settings = crate::ledger::every_shuffle();
        settings.set(Setting::LooseItems, true);
        let new_game = crate::start_edits::new_game(&settings).unwrap();
        let dealt = dealt(&romfs, &new_game).unwrap();
        assert!(dealt.iter().all(|c| !drops.contains(&c.hash)));
    }

    #[test]
    fn every_breakable_the_shuffle_deals_has_a_marked_copy() {
        use crate::pickups::{
            BUSHES, BUTTERFLIES, CRATES, FLYING_POTS, GRASS, HIVES, POTS, ROCKS, TREES,
        };
        let kinds = [
            &POTS,
            &FLYING_POTS,
            &CRATES,
            &ROCKS,
            &GRASS,
            &BUSHES,
            &TREES,
            &HIVES,
            &BUTTERFLIES,
        ];
        for host in kinds.iter().flat_map(|k| k.actors) {
            assert!(
                MARKED.iter().any(|(a, _)| a == host) || SHRUBS.contains(host),
                "{host}"
            );
        }
    }

    #[test]
    fn a_song_off_the_shelf_stands_up_in_its_medallions_pose() {
        let Some(romfs) = dev_dump() else { return };
        let tables = Tables::load(&romfs).unwrap();
        let song = ActorPack::load(&romfs, item::MELODY_WATER_SERENADE).unwrap();
        for template in crate::pickups::TEMPLATES {
            let template = ActorPack::load(&romfs, template).unwrap();
            let pose = rest_pose(&tables.actor, &template, &song).unwrap();
            assert_eq!(pose, notes::pose(), "on {}", template.name);
        }
    }

    /// An ocarina a holder drops tilts in its own pose, as in a chest's
    /// get: its pack names no animations, so it played the template's,
    /// and lay flat on the ground and in its get (#912).
    #[test]
    fn an_ocarina_off_the_shelf_tilts_in_its_own_pose() {
        let Some(romfs) = dev_dump() else { return };
        let tables = Tables::load(&romfs).unwrap();
        for name in [item::OCARINA_FAIRY, item::OCARINA_TIME] {
            let ocarina = ActorPack::load(&romfs, name).unwrap();
            let own = own_pose(&model(&tables.actor, name).unwrap().unwrap());
            for template in crate::pickups::TEMPLATES {
                let template = ActorPack::load(&romfs, template).unwrap();
                let pose = rest_pose(&tables.actor, &template, &ocarina).unwrap();
                assert_eq!(pose, own, "{name} on {}", template.name);
            }
        }
    }

    #[test]
    fn the_kokiri_sword_leans_off_the_shelf_as_the_master_sword_does() {
        let Some(romfs) = dev_dump() else { return };
        let tables = Tables::load(&romfs).unwrap();
        let lean = own_pose(actor::WEAPON_SWORD_BIGGORON);
        let swords = [actor::WEAPON_SWORD_KOKIRI, actor::WEAPON_SWORD_MASTER]
            .map(|s| ActorPack::load(&romfs, s).unwrap());
        for template in crate::pickups::TEMPLATES {
            let template = ActorPack::load(&romfs, template).unwrap();
            // Its height against its length in the token's pose, where it
            // lies along its own Z.
            let aslant = |sword: &ActorPack| {
                let pose = rest_pose(&tables.actor, &template, sword).unwrap();
                assert_eq!(pose, lean, "{} on {}", sword.name, template.name);
                let hull = |pose: &str| {
                    let shown = heights::shown(&template, sword, Role::Rest, Some(pose));
                    shown.unwrap().hull(&tables.actor, &sword.name).unwrap()
                };
                hull(&pose).reach(1) / hull(TOKEN_POSE).reach(2)
            };
            // The bottle's pose stood it on end (1.0), its own rolled it
            // aslant on the ground (#912).
            let [kokiri, master] = swords.each_ref().map(aslant);
            assert!((kokiri - master).abs() < 0.05, "on {}", template.name);
        }
    }
}
