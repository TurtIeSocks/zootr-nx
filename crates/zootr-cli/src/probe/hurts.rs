//! `probe hurts`: what each kind of hit does to an enemy, from its damage
//! table, with the damage types named. Which of Link's weapons beat it.

use std::collections::{BTreeSet, HashMap};

use anyhow::{Context, Result};
use ounce_formats::murmur3;
use ounce_formats::{ActorPack, Byml, Romfs};

use super::arsenal::file;
use crate::items::show;
use crate::known::field;

/// The damage types, attributes and elements an attack carries, as `main`
/// names them. Matched to each weapon's own attack file: a bomb's blast is
/// `Bomb`, the slingshot's seed `SlingshotBullet`, a Deku Nut `Body` with
/// the element `DekuNut`, a Light Arrow `Arrow` with the element `Light`.
/// The sword's slashes are `SmallWeapon` and its spin and charged swings
/// `LargeWeapon`. A roll is `Body` with the attribute `PlayerRolling`, a
/// Deku Stick `Blunt`. A few, like `PlayerRolling`, aren't strings in
/// `main` at all: they were found by hashing pairs of its words.
const NAMES: &[&str] = &[
    "SmallWeapon",
    "LargeWeapon",
    "ThrustWeapon",
    "Hammer",
    "Arrow",
    "SlingshotBullet",
    "Boomerang",
    "Hookshot",
    "Bomb",
    "Body",
    "Fire",
    "Ice",
    "Frozen",
    "Water",
    "Light",
    "DekuNut",
    "Beam",
    "Shockwave",
    "Spike",
    "Impulse",
    "Shield",
    "Bottle",
    "Durability",
    "Undefined",
    "None",
    "Default",
    "Player",
    "ChargeAttack",
    "HammerAttack",
    "FireArrow",
    "IceArrow",
    "LightArrow",
    "ComboStart",
    "ComboContinue",
    "ComboFinish",
    "GuardSuccessNoReaction",
    "GuardBreak",
    "Critical",
    "Sharp",
    "Blunt",
    "Eat",
    "Fear",
    "Rush",
    "ForceDismount",
    "WeaponThrow",
    "PlayerRolling",
    "RestraintRideOnPlayer",
    "RestraintRideOnEnemy",
    "ReleaseRestraint",
    "HammerEdge",
    "Torch",
    "MasterSword",
    "ForAdult",
    "Broken",
    "SwordGiant",
    "CanEat",
];

/// A damage type's name, or its hash when `main` names none we know.
pub(super) fn named(hash: u32) -> String {
    let hit = NAMES.iter().find(|n| murmur3(n.as_bytes()) == hash);
    hit.map_or_else(|| format!("#{hash:08x}"), |n| (*n).to_owned())
}

/// What an exception's `Rule` does to a hit, read from `main`'s damage
/// code (the rule's enum value, in order). `main` keeps no names for them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Rule {
    /// Only a hit the exception matches does damage.
    OnlyMatched,
    /// A matched hit does none.
    NoDamage,
    /// A matched hit's damage is multiplied by the exception's rate.
    Rate,
    /// A matched hit's power gains the exception's added damage.
    Add,
}

/// Each rule's hash, by its enum value.
const RULES: [(u32, Rule); 4] = [
    (0x4261_0d20, Rule::OnlyMatched),
    (0x0c2b_0d79, Rule::NoDamage),
    (0xcc30_65ed, Rule::Rate),
    (0xc807_009b, Rule::Add),
];

fn rule(hash: u32) -> Option<Rule> {
    RULES.iter().find(|r| r.0 == hash).map(|r| r.1)
}

impl Rule {
    fn says(self) -> &'static str {
        match self {
            Rule::OnlyMatched => "only matched hits hurt",
            Rule::NoDamage => "no damage",
            Rule::Rate => "damage x rate",
            Rule::Add => "power + add",
        }
    }
}

/// One condition list of an exception: a hit matches when its type is
/// any listed, it carries every listed attribute and element, and its
/// owner is any listed affiliation. An empty list passes.
#[derive(Default, Clone, Debug)]
pub(super) struct Condition {
    pub types: Vec<u32>,
    pub attributes: Vec<u32>,
    pub elements: Vec<u32>,
    pub affiliations: Vec<u32>,
}

/// An entry of `ExternalDamageExceptionDefines`. It matches a hit when
/// any of its conditions does.
#[derive(Clone, Debug)]
pub(super) struct Exception {
    pub rule: u32,
    pub add: i64,
    pub rate: f32,
    pub text: String,
    pub conditions: Vec<Condition>,
}

/// An actor's damage table: its Life (`None` without one, so no hit
/// kills it), each damage type's rate, and its exceptions.
#[derive(Default, Clone, Debug)]
pub(super) struct Table {
    pub life: Option<i64>,
    pub rates: HashMap<u32, f32>,
    pub exceptions: Vec<Exception>,
    /// A hammer's shockwave: its damage and whether it kills outright,
    /// when the table turns it on.
    pub shockwave: Option<(i64, bool)>,
}

pub(super) fn hash(v: &Byml) -> Option<u32> {
    match v {
        Byml::U32(n) => Some(*n),
        Byml::I32(n) => Some(*n as u32),
        _ => None,
    }
}

/// `v`'s hashes, empty without any.
pub(super) fn hashes(v: Option<&Byml>) -> Vec<u32> {
    (v.and_then(|v| v.as_array().ok()).into_iter().flatten())
        .filter_map(hash)
        .collect()
}

/// `all` as names joined with `|`, `-` for none.
pub(super) fn joined(all: &[u32]) -> String {
    if all.is_empty() {
        return "-".into();
    }
    all.iter().map(|h| named(*h)).collect::<Vec<_>>().join("|")
}

fn int(v: Option<&Byml>) -> Option<i64> {
    v.and_then(|v| v.as_int::<i64>().ok())
}

/// The actor's life file paths: from its `LifeRef`, else the first of
/// each in its pack.
fn life_files(pack: &ActorPack, actor: &str) -> Result<(Option<String>, Option<String>)> {
    let life = match pack.actor_param()? {
        Some(param) => crate::items::follow(pack, &param, field::LIFE_REF)?,
        None => None,
    };
    let path = |key: &str| {
        let own = life.as_ref()?.get(key)?.as_string().ok()?;
        Some(own.to_string())
    };
    match life {
        Some(_) => Ok((path("DamageParameters"), path("LifeParameters"))),
        None => Ok((
            file(pack, actor, "DamageParameters"),
            file(pack, actor, "LifeParameters"),
        )),
    }
}

/// `actor`'s damage table, `None` without one.
pub(super) fn table(romfs: &Romfs, actor: &str) -> Result<Option<Table>> {
    let pack = ActorPack::load(romfs, actor).with_context(|| actor.to_owned())?;
    let (damage, life) = life_files(&pack, actor)?;
    let life = match life {
        Some(p) => pack.resolve(&p)?.and_then(|m| int(m.get("MaxLife"))),
        None => None,
    };
    let Some(damage) = damage else {
        return Ok(None);
    };
    let map = pack.resolve(&damage)?.unwrap_or_default();
    let ext = map.get("ExternalDamageParameters");
    let ext_field = |k: &str| ext.and_then(|e| e.as_map().ok()).and_then(|m| m.get(k));
    let rates = match ext_field("DamageRates") {
        Some(Byml::HashMap(h)) => (h.iter())
            .map(|(k, v)| (*k, v.as_float().unwrap_or(f32::NAN)))
            .collect(),
        _ => HashMap::new(),
    };
    let wave = ext_field("HammerShockwaveDamageParameters").and_then(|w| w.as_map().ok());
    let shockwave = wave
        .filter(|w| w.get("IsEnable").and_then(|e| e.as_bool().ok()) == Some(true))
        .map(|w| {
            let kills = w.get("IsInstaKill").and_then(|e| e.as_bool().ok());
            (int(w.get("Damage")).unwrap_or(0), kills == Some(true))
        });
    let exceptions = ext_field("ExternalDamageExceptionDefines").and_then(|v| v.as_array().ok());
    let exceptions = (exceptions.into_iter().flatten())
        .filter_map(|e| e.as_map().ok())
        .map(|ex| {
            let conditions = ex.get("Elements").and_then(|v| v.as_array().ok());
            let conditions = (conditions.into_iter().flatten())
                .filter_map(|e| e.as_map().ok())
                .map(|el| Condition {
                    types: hashes(el.get("DamageTypes")),
                    attributes: hashes(el.get("DamageAttributes")),
                    elements: hashes(el.get("DamageElements")),
                    affiliations: hashes(el.get("Affiliations")),
                })
                .collect();
            Exception {
                rule: ex.get("Rule").and_then(hash).unwrap_or(0),
                add: int(ex.get(&**field::RULE_ADD_DAMAGE_AMOUNT)).unwrap_or(0),
                rate: (ex.get(&**field::RULE_DAMAGE_RATE))
                    .and_then(|r| r.as_float().ok())
                    .unwrap_or(1.0),
                text: ex.get("FeatureExplaination").map(show).unwrap_or_default(),
                conditions,
            }
        })
        .collect();
    Ok(Some(Table {
        life,
        rates,
        exceptions,
        shockwave,
    }))
}

/// `actor`'s Life and how each damage type multiplies a hit, lowest first,
/// then its exceptions (a Light Arrow kills a Stalfos outright).
fn hurts(romfs: &Romfs, actor: &str, by_link: bool) -> Result<()> {
    let Some(t) = table(romfs, actor)? else {
        println!("{actor}: no damage table");
        return Ok(());
    };
    let mut rates: Vec<(String, f32)> = t.rates.iter().map(|(k, v)| (named(*k), *v)).collect();
    rates.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
    let life = t.life.map_or_else(|| "none".into(), |l| l.to_string());
    println!("{actor}: Life {life}");
    let shown: Vec<String> = rates.iter().map(|(n, r)| format!("{n} {r}")).collect();
    println!("  rates: {}", shown.join(", "));
    for ex in &t.exceptions {
        let says = rule(ex.rule).map_or("unknown rule", Rule::says);
        for c in &ex.conditions {
            println!(
                "  except types {} attributes {} elements {}: rule #{:08x} ({says}), add {}, rate {} ({})",
                joined(&c.types),
                joined(&c.attributes),
                joined(&c.elements),
                ex.rule,
                ex.add,
                ex.rate,
                ex.text,
            );
        }
    }
    if let Some((damage, kills)) = t.shockwave {
        let kills = if kills { ", kills outright" } else { "" };
        println!("  hammer shockwave: damage {damage}{kills}");
    }
    if by_link {
        super::strikes::print(romfs, &t)?;
    }
    Ok(())
}

/// What a hit carries, for [`damage`]: its type, attributes, elements,
/// power (`None` when no file gives it) and multiplier.
#[derive(Clone, Debug)]
pub(super) struct Hit {
    pub ty: u32,
    pub attributes: Vec<u32>,
    pub elements: Vec<u32>,
    pub power: Option<i64>,
    pub multiplier: f32,
}

/// The damage type of a hammer's shockwave.
const SHOCKWAVE: &str = "Shockwave";

/// Link's affiliation, which an exception's `Affiliations` may list.
const PLAYER: &str = "Player";

fn matches(c: &Condition, hit: &Hit) -> bool {
    let any = |list: &[u32], h: u32| list.is_empty() || list.contains(&h);
    let all = |list: &[u32], have: &[u32]| list.iter().all(|x| have.contains(x));
    any(&c.types, hit.ty)
        && all(&c.attributes, &hit.attributes)
        && all(&c.elements, &hit.elements)
        && any(&c.affiliations, murmur3(PLAYER.as_bytes()))
}

/// What `hit` takes off `t`'s Life, as `main` works it out: the power
/// plus any exception's add, times the type's rate, the hit's multiplier
/// and any exception's rate, rounded down. An exception can zero it. A
/// type the table doesn't list counts 1. `None` when the power isn't known.
/// A hammer's shockwave takes the table's own shockwave damage when it
/// has one (read from the data, not traced in `main`).
pub(super) fn damage(t: &Table, hit: &Hit) -> Option<i64> {
    if let Some((dealt, kills)) = t
        .shockwave
        .filter(|_| hit.ty == murmur3(SHOCKWAVE.as_bytes()))
    {
        return Some(if kills {
            t.life.unwrap_or(dealt).max(dealt)
        } else {
            dealt
        });
    }
    let (mut zero, mut rate, mut add) = (false, 1.0_f32, 0_i64);
    for ex in &t.exceptions {
        let matched = ex.conditions.iter().any(|c| matches(c, hit));
        match rule(ex.rule) {
            Some(Rule::OnlyMatched) => zero |= !matched,
            Some(Rule::NoDamage) => zero |= matched,
            Some(Rule::Rate) if matched => rate = ex.rate,
            Some(Rule::Add) if matched => add = ex.add,
            _ => {}
        }
    }
    if zero {
        return Some(0);
    }
    let type_rate = t.rates.get(&hit.ty).copied().unwrap_or(1.0);
    let raw = (hit.power? + add) as f32 * type_rate * hit.multiplier * rate;
    Some(raw.floor() as i64)
}

/// An enemy's name starts with this.
const ENEMY: &str = "Enemy_";

/// `actors`, then every enemy placed in `map`'s files, each once. With
/// `by_link`, each of Link's attacks against each.
pub(super) fn print(
    romfs: &Romfs,
    actors: &[String],
    map: Option<String>,
    by_link: bool,
) -> Result<()> {
    let mut all: BTreeSet<String> = actors.iter().cloned().collect();
    if let Some(file) = map {
        let filter = super::filter::Filter {
            gyaml: Some(ENEMY.into()),
            file: Some(file),
            ..Default::default()
        };
        let hits = super::filter::hits(romfs, &filter)?
            .into_iter()
            .map(|h| h.gyaml);
        all.extend(hits.filter(|g| g.starts_with(ENEMY)));
    }
    all.iter().try_for_each(|a| hurts(romfs, a, by_link))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damage_types_read_by_name() {
        // The hashes the Stalfos table and the weapons' attack files hold.
        assert_eq!(named(3_237_216_321), "Bomb");
        assert_eq!(named(1_499_870_550), "Arrow");
        assert_eq!(named(2_054_188_199), "SlingshotBullet");
        assert_eq!(named(3_010_012_571), "Hookshot");
        assert_eq!(named(3_346_875_365), "Light");
        assert_eq!(named(7), "#00000007");
    }

    #[test]
    fn attributes_read_by_name() {
        // The grass's stick exception and a roll's attribute.
        assert_eq!(named(0xcf03_19af), "Blunt");
        assert_eq!(named(0x91af_1a28), "PlayerRolling");
        assert_eq!(named(0x6799_7323), "ComboStart");
    }

    fn h(name: &str) -> u32 {
        murmur3(name.as_bytes())
    }

    /// A table like a tuft of grass's: Life 1, slingshot seeds zeroed, a
    /// blunt hit and fire doing nothing.
    fn grass() -> Table {
        let no = |c: Condition| Exception {
            rule: 0x0c2b_0d79,
            add: 0,
            rate: 0.5,
            text: String::new(),
            conditions: vec![c],
        };
        Table {
            life: Some(1),
            rates: [("SmallWeapon", 1.0), ("SlingshotBullet", 0.0)]
                .map(|(n, r)| (h(n), r))
                .into(),
            exceptions: vec![
                no(Condition {
                    attributes: vec![h("Blunt")],
                    ..Default::default()
                }),
                no(Condition {
                    elements: vec![h("Fire")],
                    ..Default::default()
                }),
            ],
            shockwave: None,
        }
    }

    fn hit(ty: &str, attributes: &[&str], elements: &[&str], power: i64) -> Hit {
        Hit {
            ty: h(ty),
            attributes: attributes.iter().map(|a| h(a)).collect(),
            elements: elements.iter().map(|e| h(e)).collect(),
            power: Some(power),
            multiplier: 1.0,
        }
    }

    #[test]
    fn a_matched_no_damage_rule_zeroes_the_hit() {
        let t = grass();
        assert_eq!(
            damage(&t, &hit("SmallWeapon", &["ComboStart"], &[], 1)),
            Some(1)
        );
        let stick = hit("SmallWeapon", &["ComboStart", "Blunt"], &[], 2);
        assert_eq!(damage(&t, &stick), Some(0));
        assert_eq!(damage(&t, &hit("SmallWeapon", &[], &["Fire"], 2)), Some(0));
        assert_eq!(damage(&t, &hit("SlingshotBullet", &[], &[], 1)), Some(0));
    }

    #[test]
    fn an_add_rule_adds_to_power_before_the_rates() {
        // A crate's: a roll's power gains 10000, the rate 0.5 unused.
        let t = Table {
            life: Some(5),
            rates: [(h("Body"), 1.0)].into(),
            exceptions: vec![Exception {
                rule: 0xc807_009b,
                add: 10_000,
                rate: 0.5,
                text: String::new(),
                conditions: vec![Condition {
                    attributes: vec![h("PlayerRolling")],
                    ..Default::default()
                }],
            }],
            shockwave: None,
        };
        let roll = hit("Body", &["PlayerRolling"], &[], 0);
        assert_eq!(damage(&t, &roll), Some(10_000));
        assert_eq!(damage(&t, &hit("Body", &[], &[], 0)), Some(0));
    }

    #[test]
    fn a_shockwave_the_table_turns_on_kills_outright() {
        let mut t = Table {
            life: Some(1),
            rates: [(h("Shockwave"), 1.0)].into(),
            ..Default::default()
        };
        let wave = hit("Shockwave", &[], &["Hammer"], 0);
        assert_eq!(damage(&t, &wave), Some(0));
        t.shockwave = Some((1, true));
        assert_eq!(damage(&t, &wave), Some(1));
    }

    #[test]
    fn a_rate_rule_scales_and_rounds_down() {
        let t = Table {
            rates: [(h("Arrow"), 1.0)].into(),
            exceptions: vec![Exception {
                rule: 0xcc30_65ed,
                add: 0,
                rate: 0.5,
                text: String::new(),
                conditions: vec![Condition::default()],
            }],
            ..Default::default()
        };
        assert_eq!(damage(&t, &hit("Arrow", &[], &[], 3)), Some(1));
        let unknown = Hit {
            power: None,
            ..hit("Arrow", &[], &[], 0)
        };
        assert_eq!(damage(&t, &unknown), None);
    }
}
