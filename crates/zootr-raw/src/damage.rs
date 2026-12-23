//! An actor's damage table as its pack lists it: its Life, what each type
//! of damage does to it, and what else ends it. What a hit takes off it is
//! for the reader to work out.

use std::collections::HashMap;

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlMap, Fields};
use ounce_romfs::ActorPack;

use crate::key::{Field, Key};
use crate::params::{follow, show};

/// The life an actor's params name.
const LIFE: Key = Key(0x05f2_244b_d174_61b0);
/// How it's lifted, and the grade that takes.
const LIFTABLE: Key = Key(0x3524_d82e_1c0a_af19);
const LIFT_GRADE: Key = Key(0x440e_156e_d845_2843);
/// What an exception adds to a hit's power, and what it multiplies by.
const ADD: Key = Key(0x0d3c_6d7d_fb5a_7bf2);
const RATE: Key = Key(0xd5ac_b61c_b2c3_d257);
/// What an actor is made of: each part's material, and whether burning
/// ends it.
const CHEMICAL: Key = Key(0x37dd_4260_b6c8_8746);
const MATERIAL: Key = Key(0x9225_89ae_ee34_dfec);
const DIES_BURNED: Key = Key(0x8931_24ea_5172_9f6f);
/// Whether a material burns.
const BURNS: Key = Key(0x55e3_8456_e201_b848);

/// The file in `pack` under `folder`, its own when the folder holds a
/// base file too.
pub fn file(pack: &ActorPack, name: &str, folder: &str) -> Option<String> {
    let under = format!("{folder}/");
    let hits: Vec<String> = (pack.files().into_iter())
        .filter(|f| f.contains(&under))
        .collect();
    let own = format!("/{name}.");
    let mine = hits.iter().find(|f| f.contains(&own));
    mine.or(hits.first()).cloned()
}

/// One condition list of an exception: a hit matches when its type is
/// any listed, it carries every listed attribute and element, and its
/// owner is any listed affiliation. An empty list passes.
#[derive(Default, Clone, Debug)]
pub struct Condition {
    pub types: Vec<u32>,
    pub attributes: Vec<u32>,
    pub elements: Vec<u32>,
    pub affiliations: Vec<u32>,
}

/// An entry of `ExternalDamageExceptionDefines`. It matches a hit when
/// any of its conditions does.
#[derive(Clone, Debug)]
pub struct Exception {
    pub rule: u32,
    pub add: i64,
    pub rate: f32,
    pub text: String,
    pub conditions: Vec<Condition>,
}

/// An actor's damage table: its Life (`None` without one, so no hit
/// kills it), each damage type's rate, and its exceptions.
#[derive(Default, Clone, Debug)]
pub struct Table {
    pub life: Option<i64>,
    pub rates: HashMap<u32, f32>,
    pub exceptions: Vec<Exception>,
    /// A hammer's shockwave: its damage and whether it kills outright,
    /// when the table turns it on.
    pub shockwave: Option<(i64, bool)>,
    /// What a Weak impact on its body deals, when the table turns impulse
    /// damage on (`ImpulseDamageParameters`).
    pub impulse: Option<i64>,
    /// Whether its actor burns to death ([`burns`]).
    pub burns: bool,
    /// The `LiftGrade` it's lifted at, by its hash: `None` when it isn't.
    pub lift: Option<u32>,
    /// Its damage parameters' file, which kinds sharing the table share.
    pub file: String,
}

pub fn hash(v: &Byml) -> Option<u32> {
    match v {
        Byml::U32(n) => Some(*n),
        Byml::I32(n) => Some(*n as u32),
        _ => None,
    }
}

/// `v`'s hashes, empty without any.
pub fn hashes(v: Option<&Byml>) -> Vec<u32> {
    (v.and_then(|v| v.as_array().ok()).into_iter().flatten())
        .filter_map(hash)
        .collect()
}

fn int(v: Option<&Byml>) -> Option<i64> {
    v.and_then(|v| v.as_int::<i64>().ok())
}

/// The actor's life file paths: from its `LifeRef`, else the first of
/// each in its pack.
fn life_files(pack: &ActorPack, actor: &str) -> Result<(Option<String>, Option<String>)> {
    let life = match pack.actor_param()? {
        Some(param) => follow(pack, &param, LIFE)?,
        None => None,
    };
    let path = |key: &str| {
        let own = life.as_ref()?.text(key)?;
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

/// Whether fire destroys the actor: its material burns, and burning kills it.
pub fn burns(pack: &ActorPack, param: &BymlMap) -> Result<bool> {
    let Some(chemical) = follow(pack, param, CHEMICAL)? else {
        return Ok(false);
    };
    let objects = chemical.get("Object").and_then(|o| o.as_array().ok());
    for object in objects.into_iter().flatten() {
        let Ok(object) = object.as_map() else {
            continue;
        };
        let dies = DIES_BURNED.flag(object);
        let Some(material) = MATERIAL.text(object).filter(|_| dies == Some(true)) else {
            continue;
        };
        let material = pack.resolve(material)?;
        if material.and_then(|m| BURNS.flag(&m)) == Some(true) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `actor`'s damage table in its `pack`, `None` without one.
pub fn table(pack: &ActorPack, actor: &str) -> Result<Option<Table>> {
    let (damage, life) = life_files(pack, actor)?;
    let life = match life {
        Some(p) => pack.resolve(&p)?.and_then(|m| int(m.get("MaxLife"))),
        None => None,
    };
    let Some(damage) = damage else {
        return Ok(None);
    };
    let map = pack.resolve(&damage)?.unwrap_or_default();
    let file = damage.clone();
    let ext = map.get("ExternalDamageParameters");
    let ext_field = |k: &str| ext.and_then(|e| e.as_map().ok()).and_then(|m| m.get(k));
    let rates = match ext_field("DamageRates") {
        Some(Byml::HashMap(h)) => (h.iter())
            .map(|(k, v)| {
                let rate = v.as_float();
                let rate = rate.with_context(|| format!("{file}: the rate of {k:#010x}"))?;
                Ok((*k, rate))
            })
            .collect::<Result<_>>()?,
        _ => HashMap::new(),
    };
    let wave = ext_field("HammerShockwaveDamageParameters").and_then(|w| w.as_map().ok());
    let shockwave = wave.filter(|w| w.flag("IsEnable") == Some(true)).map(|w| {
        let kills = w.flag("IsInstaKill") == Some(true);
        (int(w.get("Damage")).unwrap_or(0), kills)
    });
    let impulse = ext_field("ImpulseDamageParameters").and_then(|i| i.as_map().ok());
    let impulse = impulse
        .filter(|i| i.flag("IsImpulseDamageEnabled") == Some(true))
        .map(|i| int(i.get("IntensityWeakDamage")).unwrap_or(0));
    let (burns, lift) = match pack.actor_param()? {
        Some(param) => {
            let lift = follow(pack, &param, LIFTABLE)?;
            let grade = lift.and_then(|l| LIFT_GRADE.find(&l)?.as_int::<u32>().ok());
            (burns(pack, &param)?, grade)
        }
        None => (false, None),
    };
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
                add: int(ADD.find(ex)).unwrap_or(0),
                rate: (RATE.find(ex))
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
        impulse,
        burns,
        lift,
        file,
    }))
}

/// What a hit carries: its type, attributes, elements,
/// power (`None` when no file gives it) and multiplier.
#[derive(Clone, Debug)]
pub struct Hit {
    pub ty: u32,
    pub attributes: Vec<u32>,
    pub elements: Vec<u32>,
    pub power: Option<i64>,
    pub multiplier: f32,
}

#[cfg(test)]
mod tests {
    use ounce_formats::murmur3;

    use super::*;
    use crate::fake::{fields, pack};

    #[test]
    fn a_table_reads_its_life_rates_and_exceptions() {
        let bomb = murmur3("FakeBomb");
        let rates = Byml::HashMap([(bomb, Byml::Float(2.0))].into_iter().collect());
        let only = fields([("DamageTypes", Byml::Array(vec![Byml::U32(bomb)]))]);
        let exception = fields([
            ("Rule", Byml::U32(7)),
            ("Elements", Byml::Array(vec![only])),
        ]);
        let wave = fields([("IsEnable", Byml::Bool(true)), ("Damage", Byml::I32(3))]);
        let weak = fields([("IsImpulseDamageEnabled", Byml::Bool(false))]);
        let external = fields([
            ("DamageRates", rates),
            ("HammerShockwaveDamageParameters", wave),
            ("ImpulseDamageParameters", weak),
            (
                "ExternalDamageExceptionDefines",
                Byml::Array(vec![exception]),
            ),
        ]);
        let pack = pack(
            "FakeRock",
            [
                ("DamageParameters/FakeBase.bgyml", Byml::default()),
                (
                    "DamageParameters/FakeRock.bgyml",
                    fields([("ExternalDamageParameters", external)]),
                ),
                (
                    "LifeParameters/FakeRock.bgyml",
                    fields([("MaxLife", Byml::I32(4))]),
                ),
            ],
        );
        let t = table(&pack, "FakeRock").unwrap().unwrap();
        assert_eq!(t.file, "DamageParameters/FakeRock.bgyml");
        assert_eq!(
            (t.life, t.shockwave, t.impulse),
            (Some(4), Some((3, false)), None)
        );
        assert_eq!(t.rates, HashMap::from([(bomb, 2.0)]));
        let [ex] = &t.exceptions[..] else {
            panic!("{:?}", t.exceptions);
        };
        assert_eq!((ex.rule, ex.add, ex.rate), (7, 0, 1.0));
        assert_eq!(ex.conditions[0].types, [bomb]);
        assert_eq!((t.burns, t.lift), (false, None));
    }

    #[test]
    fn a_rate_that_isnt_a_float_is_an_error() {
        let rates = Byml::HashMap([(1, Byml::Bool(true))].into_iter().collect());
        let external = fields([("DamageRates", rates)]);
        let file = fields([("ExternalDamageParameters", external)]);
        let pack = pack("FakeRock", [("DamageParameters/FakeRock.bgyml", file)]);
        assert!(table(&pack, "FakeRock").is_err());
    }

    #[test]
    fn a_pack_with_no_damage_file_has_no_table() {
        let pack = pack("FakeRock", []);
        assert!(table(&pack, "FakeRock").unwrap().is_none());
    }
}
