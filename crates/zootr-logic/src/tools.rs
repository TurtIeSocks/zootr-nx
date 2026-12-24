//! The tool table: what each obstacle needs, as a rule sentence in the
//! words of `player/abilities.toml`. The actor pack decides where it says
//! anything, the actor's name where it doesn't.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use anyhow::Result;
use oot_api::Ability;
use ounce_formats::{Byml, BymlMap, Fields, murmur3};
use ounce_romfs::{ActorPack, Romfs};
use zootr_raw::damage::burns;

use crate::checks::{GYAML, str_field};
use crate::files::NEVER;
use crate::items::follow;
use crate::known::{ActorName, Name, actor, field};
use crate::rules::HIT;

/// Only these actors can be obstacles. `Land_` actors are scenery.
pub const PREFIXES: &[&str] = &["Obj_", "FldObj_"];

/// An actor's name in words: its parts and their capitals split apart.
pub fn words(gyaml: &str) -> String {
    let rest = PREFIXES
        .iter()
        .find_map(|p| gyaml.strip_prefix(p))
        .unwrap_or(gyaml);
    let mut out = String::new();
    for part in rest.split('_').filter(|p| !p.is_empty()) {
        let mut prev_lower = false;
        for (i, c) in part.chars().enumerate() {
            if (i == 0 && !out.is_empty()) || (c.is_ascii_uppercase() && prev_lower) {
                out.push(' ');
            }
            out.push(if i == 0 { c.to_ascii_uppercase() } else { c });
            prev_lower = c.is_ascii_lowercase() || c.is_ascii_digit();
        }
    }
    out
}

/// Obstacles named without a prefix: the cracked walls bombs break in
/// Dodongo's Cavern, the Shadow Temple and Ganon's Castle.
const NAMED: &[&str] = &["WallCrack"];

/// A grotto's cover: scenery, but it stands over the hole.
const COVER: &str = "HidingHoleCover";
/// The cover the Song of Storms clears, by the base its pack holds: the
/// game's own spelling.
const STORM: &str = "DisappearSrom";

/// Whether an actor is an object, which only can be an obstacle.
pub fn is_object(gyaml: &str) -> bool {
    PREFIXES.iter().any(|p| gyaml.starts_with(p)) || NAMED.contains(&gyaml) || gyaml.contains(COVER)
}

/// A block or crate Link pushes or pulls, by its name.
const BLOCK: &str = "MovableBox";

/// Whether an actor is a block Link moves aside, which leaves the floor
/// it stood on free.
pub fn is_block(gyaml: &str) -> bool {
    gyaml.contains(BLOCK)
        && is_object(gyaml)
        && gyaml != actor::OBJ_MOVABLE_BOX_BASE_POS_ANCHOR.get()
}

/// The sensor a fake wall's pack holds where Link passes through it.
const PASS_THROUGH: &str = "PassThroughArea";

/// What breaks a cracked wall, floor or rock.
const CRACKED: &str = "explosives or hammer";

/// Obstacle actors by name fragment, first match wins, with the tool each
/// needs when its pack says nothing. Those tools are guesses. `None` marks
/// actors that look like obstacles but aren't.
static OBSTACLES: LazyLock<Vec<(&str, Option<&str>)>> = LazyLock::new(|| {
    vec![
        // Debris left by broken rocks: a model and nothing else.
        ("Fragment", None),
        // These collide only with bombs or the hookshot.
        ("HitOnlyBomb", None),
        ("Hookshot", None),
        ("HitBomb", Some(Ability::Explosives.word())),
        ("CrawlHole", Some("child")),
        ("HookShotTarget", Some(Ability::Hookshot.word())),
        (field::BOMB_FLOWER, Some(Ability::GoronBracelet.word())),
        ("BrokenRock", Some(CRACKED)),
        ("BrokenRubble", Some(CRACKED)),
        ("CrackWall", Some(CRACKED)),
        ("CrackFloor", Some(CRACKED)),
        ("WallCrack", Some(CRACKED)),
        ("LiftRock", Some(Ability::GoldGauntlets.word())),
        // The silver block: its grab type is its own, and both references
        // gate where it stands (Gerudo Training Ground's heavy block room,
        // the Spirit Temple's adult side) on the silver gauntlets.
        (
            actor::OBJ_MOVABLE_BOX_A_04.get(),
            Some(Ability::SilverGauntlets.word()),
        ),
        // Every other block or crate Link pushes or pulls aside, which
        // stands in the way until he does: the grip. The anchor a block
        // puzzle measures from is none.
        (actor::OBJ_MOVABLE_BOX_BASE_POS_ANCHOR.get(), None),
        (BLOCK, Some(Ability::Push.word())),
        // A gravestone Link pulls back to open the hole under it: the
        // Power Bracelet's grip, like a block (`push`). A 02 is Dampe's,
        // A 03 Lake Hylia's over its grotto (its pack is A 01's grave).
        (actor::OBJ_TOMBSTONE_A_01.get(), Some(Ability::Push.word())),
        (actor::OBJ_TOMBSTONE_A_02.get(), Some(Ability::Push.word())),
        (actor::OBJ_TOMBSTONE_A_03.get(), Some(Ability::Push.word())),
        ("EyeSwitch", Some("slingshot or bow or boomerang")),
        (field::GLASS_TRUTH, Some(Ability::Lens.word())),
        (field::SONG_OF_TIME_BLOCK, Some(Ability::SongOfTime.word())),
        ("ScarecrowMarker", Some(Ability::ScarecrowsSong.word())),
        (field::RED_ICE, Some(Ability::BlueFire.word())),
        ("Hammer", Some(Ability::Hammer.word())),
        (field::SOLAR_SWITCH, Some(Ability::Light.word())),
        ("RupeeToken", Some(Ability::SilverRupees.word())),
        (field::SPIDER_WEB, Some("explosives or fire")),
        ("DiggingHoleSoil", Some(Ability::Digging.word())),
        // A grotto's air wall stands for neither cover; the cover's pack
        // says which it is.
        (actor::FLD_OBJ_AIR_WALL_HIDING_HOLE_COVER.get(), None),
        (COVER, Some(Ability::Explosives.word())),
        // Leaves floating on water, not bean rides: they sit below and far
        // from every bean patch, and in maps that have none. The ride grows
        // from the patch's soil, so a check above a patch asks
        // for that soil's `bean:` word in its own rule.
        ("MagicBean", None),
    ]
});

/// The ability word a small-key door's lock stands for, where its door
/// has no name of its own (`lock:` and its id, derive's): the Gerudo
/// Fortress's cells.
pub const SMALL_KEY: Ability = Ability::SmallKey;

/// What a door's chain lock opens on, by the AI its pack holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lock {
    /// A small-key door: its AI (`DoorChainLock`) spends one of its
    /// dungeon's small keys and sets the door's own open flag.
    Small,
    /// A boss door: its AI (`BossDoorChainLock`) reads its dungeon's boss
    /// key and spends nothing. It's no obstacle and writes no word:
    /// `keys::boss_door_need` asks the boss key (and the small keys) on
    /// the way into each dungeon's boss room, the map this door opens on.
    Boss,
    /// Neither: the Treasure Chest Game's doors, which the game's own key
    /// from each room's chest opens (`actors/obstacles.toml`).
    Other,
}

/// Every chain lock actor the game places, and what it opens on. Each
/// pack's AI says which: `AI/BossDoorChainLock` in the boss doors' packs,
/// the small-key graph (`DoorChainLock`) in the others'.
pub const LOCKS: [(&ActorName, Lock); 6] = [
    (actor::OBJ_DOOR_CHAIN_LOCK_A_01, Lock::Small),
    (actor::OBJ_DOOR_CHAIN_LOCK_A_04, Lock::Small),
    (actor::OBJ_SPIRIT_TEMPLE_DOOR_CHAIN_LOCK_A_01, Lock::Small),
    (actor::OBJ_DOOR_CHAIN_LOCK_A_02, Lock::Boss),
    // The Fire Temple's boss door, which plays a cutscene as it opens.
    (actor::DEMO_OBJ_DOOR_CHAIN_LOCK_A_01, Lock::Boss),
    (actor::OBJ_HRL_CITY_SHOP_DOOR_CHAIN_LOCK_A_01, Lock::Other),
];

/// What the chain lock `gyaml` opens on, `None` if it's no chain lock.
pub fn lock(gyaml: &str) -> Option<Lock> {
    LOCKS
        .iter()
        .find(|(n, _)| n.get() == gyaml)
        .map(|(_, l)| *l)
}

/// Damage types an obstacle may need, in the order rules list them, and
/// the ability that deals each.
const DAMAGE: &[(&str, Ability)] = &[
    ("Bomb", Ability::Explosives),
    ("Hammer", Ability::Hammer),
    ("SlingshotBullet", Ability::Slingshot),
    ("Arrow", Ability::Bow),
    ("Boomerang", Ability::Boomerang),
    ("Hookshot", Ability::Hookshot),
    ("Fire", Ability::Fire),
];
/// Damage types anyone deals, by rolling or swinging.
const FREE: &[&str] = &["Body", "SmallWeapon", "LargeWeapon", "ThrustWeapon"];
/// Full damage. Actors that take everything take it at 1, so lower rates
/// don't say what an obstacle needs.
const FULL: f32 = 100.0;

/// The eye switch AI reads this blackboard key, and fires on these damage
/// types, plus `Hookshot` while the key is true.
const HIT_HOOKSHOT: &Name = field::IS_HIT_HOOK_SHOT;
const EYE_SWITCH_HITS: &[&str] = &["SlingshotBullet", "Arrow", "Boomerang"];

/// The damage types an eye switch fires on, with `Hookshot` if it takes it.
fn eye_hits(hookshot: bool) -> Vec<&'static str> {
    let mut hits = EYE_SWITCH_HITS.to_vec();
    hits.extend(hookshot.then_some("Hookshot"));
    hits
}

/// What an actor pack says about getting past its actor, each answer
/// with the data behind it.
#[derive(Clone)]
enum Said {
    Nothing,
    /// Anyone gets past.
    Free(String),
    Rule(String, String),
    /// Whether the hookshot hits it, unless the placement says otherwise.
    EyeSwitch {
        hookshot: bool,
    },
}

/// What gets past an obstacle, and why.
pub struct Explained {
    /// `None` when anyone gets past.
    pub needs: Option<String>,
    pub why: String,
    /// The rule comes from the actor's name, not its pack.
    pub guess: bool,
}

#[derive(Clone)]
pub struct Tools<'a> {
    romfs: &'a Romfs,
    packs: HashMap<String, Said>,
    /// The actors being read now.
    reading: HashSet<String>,
    /// How often an actor being read was met again.
    met: usize,
}

impl<'a> Tools<'a> {
    pub fn romfs(&self) -> &'a Romfs {
        self.romfs
    }

    pub fn new(romfs: &'a Romfs) -> Self {
        Self {
            romfs,
            packs: HashMap::new(),
            reading: HashSet::new(),
            met: 0,
        }
    }

    /// The rule a placed actor needs to get past, `None` if it's no obstacle.
    pub fn of(&mut self, placement: &Byml) -> Result<Option<String>> {
        let gyaml = str_field(placement, GYAML).unwrap_or_default();
        let found = self.resolve(gyaml, dynamic_bool(placement, HIT_HOOKSHOT))?;
        Ok(found.and_then(|f| f.needs))
    }

    /// The rule an actor needs as its pack says, before any placement's
    /// own params, `None` if it's no obstacle.
    pub fn of_actor(&mut self, gyaml: &str) -> Result<Option<String>> {
        Ok(self.explain(gyaml)?.and_then(|f| f.needs))
    }

    /// What an actor's pack says about it, before any placement's params.
    /// `None` when it's no obstacle at all.
    pub fn explain(&mut self, gyaml: &str) -> Result<Option<Explained>> {
        self.resolve(gyaml, None)
    }

    /// [`Self::explain`], where `hookshot` is the placement's say on
    /// whether an eye switch takes it.
    fn resolve(&mut self, gyaml: &str, hookshot: Option<bool>) -> Result<Option<Explained>> {
        let Some(guess) = guess(gyaml) else {
            return Ok(None);
        };
        let (needs, why, guess) = match self.said(gyaml)? {
            Said::Nothing => (
                Some(guess.to_owned()),
                "its name; its pack says nothing".into(),
                true,
            ),
            Said::Free(why) => (None, why, false),
            Said::Rule(rule, why) => (Some(rule), why, false),
            Said::EyeSwitch { hookshot: default } => {
                let hits = eye_hits(hookshot.unwrap_or(default));
                let why = format!("eye switch: hit by {}", hits.join(", "));
                (any_of(&hits), why, false)
            }
        };
        Ok(Some(Explained { needs, why, guess }))
    }

    /// Whether an obstacle's tool comes from its name, not its pack.
    pub fn guessed(&mut self, gyaml: &str) -> Result<bool> {
        Ok(guess(gyaml).is_some() && matches!(self.said(gyaml)?, Said::Nothing))
    }

    /// What the actor's pack says, or else what the first actor it holds
    /// says: a bomb flower holds its fruit.
    fn said(&mut self, gyaml: &str) -> Result<Said> {
        if let Some(said) = self.packs.get(gyaml) {
            return Ok(said.clone());
        }
        // Saying nothing for now ends a cycle of actors holding each other.
        if !self.reading.insert(gyaml.to_owned()) {
            self.met += 1;
            return Ok(Said::Nothing);
        }
        let met = self.met;
        let said = self.read_pack(gyaml);
        self.reading.remove(gyaml);
        // Inside a cycle only the actor it began at has heard them all.
        // An error isn't cached, so the next ask meets it again.
        if let Ok(said) = &said
            && (met == self.met || self.reading.is_empty())
        {
            self.packs.insert(gyaml.to_owned(), said.clone());
        }
        said
    }

    /// [`Self::said`], uncached.
    fn read_pack(&mut self, gyaml: &str) -> Result<Said> {
        let pack = ActorPack::load(self.romfs, gyaml)?;
        // A Glass Truth with a pass-through area is a fake wall or a
        // hidden hole. Link passes it unseen, but logic asks for the Lens
        // to find it, as both references do with their tricks off.
        if gyaml.contains(field::GLASS_TRUTH.get())
            && pack.files().iter().any(|f| f.contains(PASS_THROUGH))
        {
            let why = "a pass-through area: unseen without the Lens";
            return Ok(Said::Rule(Ability::Lens.to_string(), why.into()));
        }
        if pack
            .files()
            .iter()
            .any(|f| f.contains(COVER) && f.contains(STORM))
        {
            let why = "a grotto cover on the storm cover's base";
            return Ok(Said::Rule(Ability::SongOfStorms.to_string(), why.into()));
        }
        // A Song of Time block plays its sign's event: the sign that links
        // it says whether it stands or appears, and the song flips it.
        let block = field::SONG_OF_TIME_BLOCK.get();
        let replace = field::REPLACE_EVENT_PARAM.get();
        if gyaml.contains(block)
            && (pack.files().iter()).any(|f| f.contains(replace) && f.contains(block))
        {
            let why = "a Song of Time block, its pack the blocks' song event";
            return Ok(Said::Rule(Ability::SongOfTime.to_string(), why.into()));
        }
        let Some(param) = pack.actor_param()? else {
            return Ok(Said::Nothing);
        };
        let mut said = read(&pack, &param)?;
        if matches!(said, Said::Nothing) {
            for actor in held(&pack, &param)? {
                said = self.said(&actor)?;
                if !matches!(said, Said::Nothing) {
                    break;
                }
            }
        }
        Ok(said)
    }
}

/// The guessed tool for an obstacle actor, `None` if it's no obstacle.
fn guess(gyaml: &str) -> Option<&'static str> {
    if !is_object(gyaml) {
        return None;
    }
    if let Some(lock) = lock(gyaml) {
        return (lock == Lock::Small).then_some(SMALL_KEY.word());
    }
    OBSTACLES.iter().find(|(frag, _)| gyaml.contains(frag))?.1
}

/// Eye switch, then lift grade, then what breaks it.
fn read(pack: &ActorPack, param: &BymlMap) -> Result<Said> {
    if let Some(hookshot) = blackboard_bool(pack, param, HIT_HOOKSHOT)? {
        return Ok(Said::EyeSwitch { hookshot });
    }
    if let Some(grade) = follow(pack, param, field::LIFTABLE_REF)?
        .and_then(|lift| lift.get(&**field::LIFT_GRADE)?.as_int::<u32>().ok())
    {
        // Who lifts each grade: the attacks table's lift rows.
        return Ok(match crate::damage::attacks::attacks().lift(grade) {
            Some(l) => Said::Rule(l.word.clone(), format!("lift grade {}", l.grade)),
            None => Said::Nothing,
        });
    }
    let mut breakers = full_damage(pack, param)?;
    let burn = burns(pack, param)?;
    if burn {
        breakers.push("Fire");
    }
    let why = || {
        let mut why = format!("full damage from {}", breakers.join(", "));
        if burn {
            why += " (its material burns)";
        }
        why
    };
    if breakers.iter().any(|t| FREE.contains(t)) {
        return Ok(Said::Free(why()));
    }
    Ok(any_of(&breakers).map_or(Said::Nothing, |rule| Said::Rule(rule, why())))
}

fn hash(name: &str) -> u32 {
    murmur3(name)
}

/// The abilities that deal `types`, joined with `or`. `None` if none do.
fn any_of(types: &[&str]) -> Option<String> {
    let tools: Vec<_> = DAMAGE
        .iter()
        .filter(|(t, _)| types.contains(t))
        .map(|d| d.1.word())
        .collect();
    (!tools.is_empty()).then(|| crate::damage::breaks::rule(tools))
}

/// Damage types the actor takes in full, from its damage table.
fn full_damage(pack: &ActorPack, param: &BymlMap) -> Result<Vec<&'static str>> {
    let rates = rates(pack, param)?;
    let known = DAMAGE.iter().map(|d| d.0).chain(FREE.iter().copied());
    Ok(known
        .filter(|t| rates.get(&hash(t)).is_some_and(|r| *r >= FULL))
        .collect())
}

/// Each damage type's rate in the actor's damage table, by its name's
/// hash: empty without one.
fn rates(pack: &ActorPack, param: &BymlMap) -> Result<HashMap<u32, f32>> {
    let Some(life) = follow(pack, param, field::LIFE_REF)? else {
        return Ok(HashMap::new());
    };
    let Some(damage) = life.text(field::DAMAGE_PARAMETERS) else {
        return Ok(HashMap::new());
    };
    let Some(damage) = pack.resolve(damage)? else {
        return Ok(HashMap::new());
    };
    let rates = damage
        .get(&**field::EXTERNAL_DAMAGE_PARAMETERS)
        .and_then(|e| e.look(field::DAMAGE_RATES)?.as_hash_map().ok());
    Ok((rates.into_iter().flatten())
        .filter_map(|(h, r)| Some((*h, r.as_float().ok()?)))
        .collect())
}

/// Every attack Link has, the way an enemy's damage table lists them:
/// the `damage` word's rule (`player/abilities.toml`).
fn attacks() -> Vec<Ability> {
    let dealt = DAMAGE.iter().map(|d| d.1);
    std::iter::once(Ability::Melee).chain(dealt).collect()
}

/// `words` joined with `or`, or [`HIT`] when they're every attack.
pub fn any_attack(words: &[Ability]) -> String {
    let attacks = attacks();
    match attacks.iter().all(|a| words.contains(a)) && words.len() == attacks.len() {
        true => HIT.to_string(),
        false => crate::damage::breaks::rule(words.iter().map(|w| w.word())),
    }
}

/// Swings Link makes with what's in his hand, as an enemy's damage table
/// names them, a sword or a stick: every free hit but his body's.
const SWINGS: &[&str] = FREE.split_at(1).1;

/// What hurts the enemy `gyaml`, joined with `or`, and why: `melee` for
/// a swing, then each ability whose damage type its table doesn't zero.
/// `None` with no damage table. It says what hits, not how the enemy
/// fights (a scrub ducks, a Stalfos guards): a guess until a live test or
/// a confirmed entry settles it.
pub fn hurts(romfs: &Romfs, gyaml: &str) -> Result<Option<(String, String)>> {
    let pack = ActorPack::load(romfs, gyaml)?;
    let Some(param) = pack.actor_param()? else {
        return Ok(None);
    };
    let rates = rates(&pack, &param)?;
    if rates.is_empty() {
        return Ok(None);
    }
    let hits = |t: &str| rates.get(&hash(t)).is_some_and(|r| *r > 0.0);
    let mut tools = vec![];
    let mut types = vec![];
    if let Some(swing) = SWINGS.iter().find(|t| hits(t)) {
        tools.push(Ability::Melee);
        types.push(*swing);
    }
    for (t, tool) in DAMAGE.iter().filter(|(t, _)| hits(t)) {
        tools.push(*tool);
        types.push(t);
    }
    if tools.is_empty() {
        return Ok(Some((
            NEVER.into(),
            "its damage table zeroes every hit".into(),
        )));
    }
    Ok(Some((
        any_attack(&tools),
        format!("hurt by {}", types.join(", ")),
    )))
}

/// The actors this one holds, by name.
fn held(pack: &ActorPack, param: &BymlMap) -> Result<Vec<String>> {
    let Some(holder) = follow(pack, param, field::ACTOR_HOLDER_REF)? else {
        return Ok(vec![]);
    };
    let settings = holder
        .get(&**field::ACTOR_HOLD_SETTINGS)
        .and_then(|s| s.as_map().ok());
    Ok(settings
        .into_iter()
        .flatten()
        .filter_map(|(_, s)| s.text("Actor"))
        .filter_map(|a| ounce_romfs::actor_of(a))
        .map(str::to_owned)
        .collect())
}

/// The initial value of a bool on the actor's blackboard, if it has one.
fn blackboard_bool(pack: &ActorPack, param: &BymlMap, key: &str) -> Result<Option<bool>> {
    let array = field::BLACKBOARD_PARAM_BOOL_ARRAY;
    let value = blackboard(pack, param, array, field::INIT_VAL, key)?;
    Ok(value.and_then(|v| v.as_bool().ok()))
}

/// The initial value of a string on actor `gyaml`'s blackboard, if it has
/// one.
pub fn blackboard_string(romfs: &Romfs, gyaml: &str, key: &str) -> Result<Option<String>> {
    let pack = ActorPack::load(romfs, gyaml)?;
    let Some(param) = pack.actor_param()? else {
        return Ok(None);
    };
    let array = field::BLACKBOARD_PARAM_STRING_ARRAY;
    let value = blackboard(&pack, &param, array, field::INIT_VAL_CONVERTED, key)?;
    Ok(value.and_then(|v| v.as_string().ok().map(|s| s.to_string())))
}

/// The initial value `init` of `key` in the `array` of the actor's
/// blackboard tables, if it has one. The first table naming it wins: an
/// actor's own table comes before the ones it shares (a big chest's before
/// the small chest's).
fn blackboard(
    pack: &ActorPack,
    param: &BymlMap,
    array: &Name,
    init: &Name,
    key: &str,
) -> Result<Option<Byml>> {
    let Some(info) = follow(pack, param, field::BLACKBOARD_REF)? else {
        return Ok(None);
    };
    let tables = info
        .get(&**field::BLACKBOARD_PARAM_TABLES)
        .and_then(|t| t.as_array().ok());
    for table in tables
        .into_iter()
        .flatten()
        .filter_map(|t| t.as_string().ok())
    {
        let Some(table) = pack.resolve(table)? else {
            continue;
        };
        let entries = table.get(&**array).and_then(|b| b.as_array().ok());
        for entry in entries
            .into_iter()
            .flatten()
            .filter_map(|e| e.as_map().ok())
        {
            if entry.text("BBKey") == Some(key) {
                return Ok(entry.get(&**init).cloned());
            }
        }
    }
    Ok(None)
}

/// A bool the placement sets in its `Dynamic` params.
fn dynamic_bool(placement: &Byml, key: &str) -> Option<bool> {
    placement.look(crate::checks::DYNAMIC)?.flag(key)
}

#[cfg(test)]
mod tests {
    use oot_api::Placement;

    use super::*;

    #[test]
    fn a_name_in_words() {
        assert_eq!(
            words("Obj_FakeTemple_SpiderWeb_A_02"),
            "Fake Temple Spider Web A 02"
        );
        assert_eq!(words("FldObj_fakeRupeeCounter_03"), "Fake Rupee Counter 03");
    }

    use crate::checks::{GYAML, actors, banc_files, hash_of, load_banc};
    use crate::game::dev_dump;
    use crate::known::{actor, map};
    use ounce_romfs::{actor_path, actor_ref, pack_file};

    fn named(gyaml: &str) -> Byml {
        Byml::Map(
            [(GYAML.into(), Byml::String(gyaml.into()))]
                .into_iter()
                .collect(),
        )
    }

    fn placed(romfs: &Romfs, area: &str, hash: u64) -> Byml {
        for rel in banc_files(romfs).unwrap() {
            if !rel.contains(area) {
                continue;
            }
            let doc = load_banc(romfs, &rel).unwrap();
            if let Some(a) = actors(&doc.root)
                .unwrap()
                .iter()
                .find(|a| hash_of(a) == Some(hash))
            {
                return a.clone();
            }
        }
        panic!("no placement {hash} in {area}")
    }

    /// `data` as a zstd frame of one stored block, which needs no encoder.
    fn frame(data: &[u8]) -> Vec<u8> {
        // One segment with a four byte size, then the last block, stored.
        let mut out = vec![0x28, 0xB5, 0x2F, 0xFD, 0xA0];
        let len = u32::try_from(data.len()).unwrap();
        out.extend(len.to_le_bytes());
        out.extend(&((len << 3) | 1).to_le_bytes()[..3]);
        out.extend(data);
        out
    }

    fn map<const N: usize>(pairs: [(&str, Byml); N]) -> Byml {
        Byml::Map(pairs.into_iter().map(|(k, v)| (k.into(), v)).collect())
    }

    /// A file of `files` as the game packs them.
    fn sarc(files: impl IntoIterator<Item = (String, Vec<u8>)>) -> Vec<u8> {
        let writer = roead::sarc::SarcWriter::new(roead::Endian::Little);
        frame(&writer.with_files(files).to_binary())
    }

    /// Writes a made-up pack for `name`, which holds the actors `holds`.
    fn holder(root: &std::path::Path, name: &str, holds: &[&str]) {
        let held = holds.iter().enumerate().map(|(i, h)| {
            let actor = map([("Actor", Byml::String(actor_ref(h).into()))]);
            (i.to_string().into(), actor)
        });
        let settings = (field::ACTOR_HOLD_SETTINGS.get(), Byml::Map(held.collect()));
        let at = "Component/Fake.bgyml";
        let components = map([(field::ACTOR_HOLDER_REF.get(), Byml::String(at.into()))]);
        let binary = |doc: Byml| doc.to_binary(roead::Endian::Little);
        let files = [
            (actor_path(name), binary(map([("Components", components)]))),
            (at.to_owned(), binary(map([settings]))),
        ];
        std::fs::write(root.join(pack_file(name)), sarc(files)).unwrap();
    }

    /// An actor met again inside a cycle says nothing only while it is
    /// being read.
    #[test]
    fn actors_holding_each_other_still_say_what_a_third_says() {
        needs_names!();
        let root = scratch::dir("zootr-tools-cycle");
        std::fs::create_dir_all(root.join("Pack/Actor")).unwrap();
        let dicts = ["zs", "bcett.byml", "pack", "bkprb"];
        let dicts = dicts.map(|n| (format!("{n}.zsdic"), b"fake".to_vec()));
        std::fs::write(root.join(ounce_formats::DICT_PACK), sarc(dicts)).unwrap();
        holder(&root, "FakeA", &["FakeB", "FakeC"]);
        holder(&root, "FakeB", &["FakeA"]);
        let cover = (format!("{COVER}/{STORM}.bgyml"), b"fake".to_vec());
        std::fs::write(root.join(pack_file("FakeC")), sarc([cover])).unwrap();
        let romfs = Romfs::open(&*root).unwrap();
        let mut tools = Tools::new(&romfs);
        for actor in ["FakeA", "FakeB"] {
            let said = tools.said(actor).unwrap();
            assert!(matches!(said, Said::Rule(..)), "{actor}");
        }
    }

    /// A grotto's cover is a piece of scenery that stands in the way: the
    /// storm grass the Song of Storms clears, the rock a bomb breaks. The
    /// air wall in the hole is neither.
    #[test]
    fn grotto_covers_need_the_storm_or_a_bomb() {
        // The names resolve from the dump.
        let Some(romfs) = dev_dump() else { return };
        assert_eq!(guess(actor::FLD_OBJ_AIR_WALL_HIDING_HOLE_COVER.get()), None);
        assert!(guess(actor::LAND_KOKIRI_HIDING_HOLE_COVER_A_01.get()).is_some());
        let mut tools = Tools::new(&romfs);
        let storm = tools
            .of_actor(actor::LAND_KOKIRI_HIDING_HOLE_COVER_A_01)
            .unwrap();
        assert_eq!(storm.as_deref(), Some(Ability::SongOfStorms.word()));
        let bomb = tools
            .of_actor(actor::LAND_HRL_FIELD_HIDING_HOLE_COVER_A_01)
            .unwrap();
        assert!(
            bomb.is_some_and(|r| r.contains("explosives") || r.contains("smash")),
            "a bomb rock"
        );
    }

    /// A Song of Time block's song comes from its pack's event, not its
    /// name alone.
    #[test]
    fn a_song_of_time_block_needs_the_song_by_its_pack() {
        let Some(romfs) = dev_dump() else { return };
        let mut tools = Tools::new(&romfs);
        let block = actor::OBJ_SONG_OF_TIME_BLOCK_A_01.get();
        let Explained {
            needs: rule,
            guess: guessed,
            ..
        } = tools.explain(block).unwrap().unwrap();
        assert_eq!(rule.as_deref(), Some(Ability::SongOfTime.word()));
        assert!(!guessed);
    }

    #[test]
    fn crack_walls_need_explosives_or_hammer() {
        let Some(romfs) = dev_dump() else { return };
        let mut tools = Tools::new(&romfs);
        for wall in [
            actor::OBJ_SHADOW_TEMPLE_CRACK_WALL_A_02,
            actor::OBJ_DODONGO_CAVE_CRACK_FLOOR_A_01,
            actor::OBJ_GANON_CASTLE_BROKEN_RUBBLE_A_01,
        ] {
            let rule = tools.of(&named(wall)).unwrap();
            assert_eq!(rule.as_deref(), Some(Ability::Smash.word()), "{wall}");
            assert!(!tools.guessed(wall).unwrap(), "{wall}");
        }
    }

    #[test]
    fn a_wall_crack_is_an_obstacle_without_a_prefix() {
        let Some(romfs) = dev_dump() else { return };
        let mut tools = Tools::new(&romfs);
        let wall: &str = actor::WALL_CRACK;
        assert!(is_object(wall));
        assert_eq!(
            tools.of(&named(wall)).unwrap().as_deref(),
            Some(Ability::Smash.word())
        );
    }

    #[test]
    fn an_enemy_is_hurt_by_what_its_table_doesnt_zero() {
        let Some(romfs) = dev_dump() else { return };
        let (rule, why) = hurts(&romfs, actor::ENEMY_SKULLTULA).unwrap().unwrap();
        assert_eq!(rule, "melee or smash or shoot or fire");
        assert!(
            !why.contains("Boomerang") && !why.contains("Hookshot"),
            "{why}"
        );
        let (gold, _) = hurts(&romfs, actor::ENEMY_SKULLTULA_GOLD).unwrap().unwrap();
        assert_eq!(gold, HIT.word(), "every attack reads as the word");
    }

    #[test]
    fn rocks_need_the_strength_their_grade_says() {
        let Some(romfs) = dev_dump() else { return };
        let mut tools = Tools::new(&romfs);
        for (rock, rule) in [
            (actor::OBJ_LIFT_ROCK_A_01, Some(Ability::Lift.word())),
            (
                actor::OBJ_LIFT_ROCK_B_01,
                Some(Ability::SilverGauntlets.word()),
            ),
            (
                actor::OBJ_LIFT_ROCK_C_01,
                Some(Ability::GoldGauntlets.word()),
            ),
            (
                actor::OBJ_BOMB_FLOWER_A_03,
                Some(Ability::GoronBracelet.word()),
            ),
        ] {
            assert_eq!(tools.of(&named(rock)).unwrap().as_deref(), rule, "{rock}");
            assert!(!tools.guessed(rock).unwrap(), "{rock}");
        }
    }

    /// A Glass Truth with a pass-through area is a fake wall: its pack, not
    /// its name, says it takes the Lens.
    #[test]
    fn a_fake_wall_glass_truth_takes_the_lens_from_its_pack() {
        let Some(romfs) = dev_dump() else { return };
        let mut tools = Tools::new(&romfs);
        for wall in [
            actor::OBJ_WELL_GLASS_TRUTH_A_01,
            actor::OBJ_SHADOW_TEMPLE_GLASS_TRUTH_A_02,
        ] {
            assert_eq!(
                tools.of(&named(wall)).unwrap().as_deref(),
                Some(Ability::Lens.word()),
                "{wall}"
            );
            assert!(!tools.guessed(wall).unwrap(), "{wall}");
        }
    }

    /// The silver block needs the silver gauntlets; the Forest Temple's
    /// own A 04, a push block, the grip.
    #[test]
    fn the_silver_block_needs_the_silver_gauntlets() {
        let Some(romfs) = dev_dump() else { return };
        let mut tools = Tools::new(&romfs);
        let block = tools.of(&named(actor::OBJ_MOVABLE_BOX_A_04)).unwrap();
        assert_eq!(block.as_deref(), Some(Ability::SilverGauntlets.word()));
        let forest = tools
            .of(&named(actor::OBJ_FOREST_TEMPLE_MOVABLE_BOX_A_04))
            .unwrap();
        assert_eq!(forest.as_deref(), Some(Ability::Push.word()));
    }

    /// A block or crate Link pushes or pulls aside stands in the way until
    /// he does: Lon Lon Ranch's milk crates hide the crawlspace to the
    /// heart piece. The anchor a block's puzzle measures from is no block.
    #[test]
    fn a_push_block_needs_the_grip() {
        let Some(romfs) = dev_dump() else { return };
        let mut tools = Tools::new(&romfs);
        for block in [
            actor::OBJ_LON_LON_RANCH_MOVABLE_BOX_A_01,
            actor::OBJ_MOVABLE_BOX_A_01,
            actor::OBJ_MOVABLE_BOX_A_05,
            actor::OBJ_FIRE_TEMPLE_MOVABLE_BOX_A_02,
        ] {
            let rule = tools.of(&named(block)).unwrap();
            assert_eq!(rule.as_deref(), Some(Ability::Push.word()), "{block}");
        }
        let anchor = actor::OBJ_MOVABLE_BOX_BASE_POS_ANCHOR;
        assert_eq!(tools.of(&named(anchor)).unwrap(), None);
        assert!(is_block(actor::OBJ_LON_LON_RANCH_MOVABLE_BOX_A_01.get()));
        assert!(is_block(actor::OBJ_MOVABLE_BOX_A_04.get()));
        assert!(!is_block(anchor.get()));
        assert!(!is_block(actor::OBJ_TOMBSTONE_A_01.get()));
    }

    /// A gravestone covers its grave's hole until Link pulls it, which takes
    /// the Power Bracelet's grip. A 03 is Lake Hylia's, over its grotto.
    #[test]
    fn a_gravestone_needs_the_grip_to_pull() {
        let Some(romfs) = dev_dump() else { return };
        let mut tools = Tools::new(&romfs);
        let stones = [
            actor::OBJ_TOMBSTONE_A_01,
            actor::OBJ_TOMBSTONE_A_02,
            actor::OBJ_TOMBSTONE_A_03,
        ];
        for stone in stones {
            let grave = tools.of(&named(stone)).unwrap();
            assert_eq!(grave.as_deref(), Some(Ability::Push.word()), "{stone}");
        }
    }

    #[test]
    fn eye_switches_take_the_hookshot_where_the_placement_allows() {
        let Some(romfs) = dev_dump() else { return };
        let mut tools = Tools::new(&romfs);
        let no_hookshot = placed(
            &romfs,
            map::FOREST_TEMPLE,
            Placement::ForestTempleRedPoeEyeSwitch.hash(),
        );
        let default = placed(
            &romfs,
            map::FOREST_TEMPLE,
            Placement::ForestTempleBasementEyeSwitch.hash(),
        );
        assert_eq!(
            tools.of(&no_hookshot).unwrap().as_deref(),
            Some("shoot or boomerang")
        );
        assert_eq!(
            tools.of(&default).unwrap().as_deref(),
            Some(Ability::Projectile.word())
        );
    }

    #[test]
    fn webs_burn_or_blow_up() {
        let Some(romfs) = dev_dump() else { return };
        let mut tools = Tools::new(&romfs);
        let web = actor::OBJ_INSIDE_THE_DEKU_TREE_SPIDER_WEB_A_02;
        let rule = tools.of(&named(web)).unwrap();
        assert_eq!(rule.as_deref(), Some("explosives or fire"));
        assert!(!tools.guessed(web).unwrap());
    }

    #[test]
    fn air_walls_and_scenery_are_not_obstacles() {
        let Some(romfs) = dev_dump() else { return };
        let mut tools = Tools::new(&romfs);
        for actor in [
            actor::FLD_OBJ_AIR_WALL_HIT_ONLY_BOMB,
            actor::FLD_OBJ_AIR_WALL_HOOKSHOT,
            actor::OBJ_COMMON_FRAGMENT_BROKEN_ROCK_A_00,
            actor::LAND_DEKU_SPIDER_WEB_PROP_A_05,
            actor::OBJ_PLANT_MAGIC_BEAN_LEAF_A_02,
        ] {
            assert_eq!(tools.of(&named(actor)).unwrap(), None, "{actor}");
        }
    }

    #[test]
    fn unread_obstacles_keep_their_guess() {
        let Some(romfs) = dev_dump() else { return };
        let mut tools = Tools::new(&romfs);
        let ice = actor::OBJ_RED_ICE_A_01;
        assert_eq!(
            tools.of(&named(ice)).unwrap().as_deref(),
            Some(Ability::BlueFire.word())
        );
        assert!(tools.guessed(ice).unwrap());
    }

    #[test]
    fn every_attack_folds_into_the_damage_word() {
        let attacks = attacks();
        assert_eq!(any_attack(&attacks), HIT.word());
        let mut shuffled = attacks.clone();
        shuffled.reverse();
        assert_eq!(any_attack(&shuffled), HIT.word());
        assert_eq!(any_attack(&attacks[..7]), "melee or smash or projectile");
        assert_eq!(
            any_attack(&[Ability::Explosives, Ability::Hammer]),
            Ability::Smash.word()
        );
        // The book names dungeons, which only the dump resolves.
        if crate::game::dev_dump().is_none() {
            return;
        }
        let book = crate::rules::Book::load().unwrap();
        let ctx = crate::rules::Ctx::unrolled(&Default::default());
        let every: Vec<&str> = attacks.iter().map(|a| a.word()).collect();
        for era in [crate::world::Era::Child, crate::world::Era::Adult] {
            assert_eq!(
                book.resolve(HIT, &ctx).unwrap().in_era(era),
                book.resolve(every.join(" or "), &ctx).unwrap().in_era(era),
                "abilities.toml's damage is every attack"
            );
        }
    }

    /// Every chain lock the game places has a row, and each pack's AI
    /// agrees with it: a boss door's holds the boss graph, the Treasure
    /// Chest Game's a graph of its own, a small-key door's neither (the
    /// shared small-key graph lives outside the pack).
    #[test]
    fn every_chain_lock_is_classed_by_its_pack() {
        let Some(romfs) = dev_dump() else { return };
        let mut placed = std::collections::BTreeSet::new();
        for rel in banc_files(&romfs).unwrap() {
            let doc = load_banc(&romfs, &rel).unwrap();
            for a in actors(&doc.root).unwrap() {
                let gyaml = str_field(a, GYAML).unwrap_or_default();
                if gyaml.contains("DoorChainLock") {
                    placed.insert(gyaml.to_owned());
                }
            }
        }
        for gyaml in &placed {
            assert!(lock(gyaml).is_some(), "{gyaml} has no row");
        }
        for (name, kind) in LOCKS {
            let gyaml = name.get();
            assert!(placed.contains(gyaml), "{gyaml} isn't placed");
            let pack = ActorPack::load(&romfs, gyaml).unwrap();
            let holds = |ai: &str| pack.files().iter().any(|f| f.starts_with(ai));
            let own = format!("AI/{gyaml}.root");
            assert_eq!(
                holds("AI/BossDoorChainLock.root"),
                kind == Lock::Boss,
                "{gyaml}"
            );
            assert_eq!(holds(&own), kind == Lock::Other, "{gyaml}");
        }
        assert_eq!(
            guess(actor::OBJ_DOOR_CHAIN_LOCK_A_04.get()),
            Some(SMALL_KEY.word())
        );
        assert_eq!(guess(actor::OBJ_DOOR_CHAIN_LOCK_A_02.get()), None);
    }
}
