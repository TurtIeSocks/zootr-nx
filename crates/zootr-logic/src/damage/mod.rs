//! The damage model: an actor's damage table and what a hit takes off its
//! Life, worked out the way `main` does (`docs/research/breakables.md`,
//! "How damage resolves"). `probe hurts` prints it, and derive reads what
//! breaks a kind from it.

use anyhow::{Context, Result, ensure};
use ounce_formats::murmur3;
use ounce_romfs::{ActorPack, Romfs};
pub use zootr_raw::damage::{Condition, Exception, Hit, Table, file, hash, hashes};

pub mod attacks;
pub mod breaks;
pub mod kills;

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
pub fn named(hash: u32) -> String {
    let hit = NAMES.iter().find(|n| murmur3(n) == hash);
    hit.map_or_else(|| format!("#{hash:08x}"), |n| (*n).to_owned())
}

/// What an exception's `Rule` does to a hit, read from `main`'s damage
/// code (the rule's enum value, in order). `main` keeps no names for them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rule {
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

pub fn rule(hash: u32) -> Option<Rule> {
    RULES.iter().find(|r| r.0 == hash).map(|r| r.1)
}

impl Rule {
    pub fn says(self) -> &'static str {
        match self {
            Rule::OnlyMatched => "only matched hits hurt",
            Rule::NoDamage => "no damage",
            Rule::Rate => "damage x rate",
            Rule::Add => "power + add",
        }
    }
}

/// `all` as names joined with `|`, `-` for none.
pub fn joined(all: &[u32]) -> String {
    if all.is_empty() {
        return "-".into();
    }
    all.iter().map(|h| named(*h)).collect::<Vec<_>>().join("|")
}

/// Kinds whose material says fire kills them, which play says it doesn't:
/// the bushes stood through Din's Fire cast beside them, while a grass
/// tuft burnt away from the same cast (2026-12-18).
const UNBURNT: &[&crate::known::ActorName] = crate::breakables::BUSHES;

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
        && any(&c.affiliations, murmur3(PLAYER))
}

fn known(ex: &Exception) -> Result<()> {
    ensure!(
        rule(ex.rule).is_some(),
        "no damage rule is {:#010x}",
        ex.rule
    );
    Ok(())
}

/// `actor`'s damage table, `None` without one. It burns to death unless
/// play says it doesn't ([`UNBURNT`]). An exception whose rule isn't one of
/// ours is an error: it may well be what stops the hit.
pub fn table(romfs: &Romfs, actor: &str) -> Result<Option<Table>> {
    let pack = ActorPack::load(romfs, actor).with_context(|| actor.to_owned())?;
    let unburnt = UNBURNT.iter().any(|u| **u == *actor);
    let table = zootr_raw::damage::table(&pack, actor)?;
    for ex in table.iter().flat_map(|t| &t.exceptions) {
        known(ex).with_context(|| actor.to_owned())?;
    }
    Ok(table.map(|t| Table {
        burns: t.burns && !unburnt,
        ..t
    }))
}

/// What `hit` takes off `t`'s Life, as `main` works it out: the power
/// plus any exception's add, times the type's rate, the hit's multiplier
/// and any exception's rate, rounded down. An exception can zero it. A
/// type the table doesn't list counts 1. `None` when the power isn't known.
/// A hammer's shockwave takes the table's own shockwave damage when it
/// has one (read from the data, not traced in `main`).
pub fn damage(t: &Table, hit: &Hit) -> Option<i64> {
    if let Some((dealt, kills)) = t.shockwave.filter(|_| hit.ty == murmur3(SHOCKWAVE)) {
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
    fn an_exception_with_a_rule_that_isnt_ours_is_an_error() {
        let mut t = grass();
        assert!(t.exceptions.iter().all(|ex| known(ex).is_ok()));
        t.exceptions[0].rule = 0;
        assert!(known(&t.exceptions[0]).is_err());
    }

    #[test]
    fn attributes_read_by_name() {
        // The grass's stick exception and a roll's attribute.
        assert_eq!(named(0xcf03_19af), "Blunt");
        assert_eq!(named(0x91af_1a28), "PlayerRolling");
        assert_eq!(named(0x6799_7323), "ComboStart");
    }

    fn h(name: &str) -> u32 {
        murmur3(name)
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
            ..Default::default()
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
            ..Default::default()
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
