//! `probe hurts --by-link`: each of Link's attacks against one damage
//! table, worked out the way `main` does (see [`crate::damage::damage`]).

use anyhow::{Context, Result};
use ounce_formats::{ActorPack, BymlMap, Romfs, murmur3};

use super::arsenal::file;
use crate::damage::{Hit, Table, damage, hash, hashes, joined, named};
use crate::known::{Name, actor, item};

/// Where an attack's file is: Link's own (both ages' packs), or a pack.
#[derive(Clone, Copy)]
enum From {
    Link,
    Pack(&'static Name),
}

/// One of Link's attacks: what he holds, the move, where its attack file
/// is, the move's attack type there (a name, or `#hash` where `main`
/// names none), and the gear whose `BaseAttack` is its power. Without
/// gear the power is the attack file's own `BaseAttackPower`.
struct Move {
    item: &'static str,
    kind: &'static str,
    from: From,
    attack: &'static str,
    gear: Option<&'static Name>,
}

const fn link(
    item: &'static str,
    kind: &'static str,
    attack: &'static str,
    gear: &'static Name,
) -> Move {
    Move {
        item,
        kind,
        from: From::Link,
        attack,
        gear: Some(gear),
    }
}

const fn shot(
    item: &'static str,
    kind: &'static str,
    pack: &'static Name,
    attack: &'static str,
    gear: Option<&'static Name>,
) -> Move {
    Move {
        item,
        kind,
        from: From::Pack(pack),
        attack,
        gear,
    }
}

/// A one-handed sword's moves in Link's attack file: a first slash, a
/// jump attack, a spin and a fully charged spin.
const SMALL: [(&str, &str); 4] = [
    ("slash", "#ed4cceee"),
    ("jump", "#b5a2dc0e"),
    ("spin", "#a8f4245c"),
    ("full spin", "#3867fad7"),
];
/// A two-handed sword's, the same four.
const LARGE: [(&str, &str); 4] = [
    ("slash", "#ef32df59"),
    ("jump", "#febf15f0"),
    ("spin", "#0c5ac497"),
    ("full spin", "#cccd6cbe"),
];

fn swords() -> Vec<Move> {
    let one: [(&str, &Name); 2] = [
        ("Kokiri Sword", actor::WEAPON_SWORD_KOKIRI),
        ("Master Sword", actor::WEAPON_SWORD_MASTER),
    ];
    let two: [(&str, &Name); 3] = [
        ("Giant's Knife", actor::WEAPON_SWORD_GIANT),
        ("Biggoron's Sword", actor::WEAPON_SWORD_BIGGORON),
        ("Broken Knife", actor::WEAPON_SWORD_BROKEN_GIANT),
    ];
    let with = |moves: [(&'static str, &'static str); 4], (s, g): (&'static str, &'static Name)| {
        moves.map(|(kind, attack)| link(s, kind, attack, g))
    };
    (one.into_iter().flat_map(|s| with(SMALL, s)))
        .chain(two.into_iter().flat_map(|s| with(LARGE, s)))
        .collect()
}

/// Everything else Link hits with. The Deku Stick swings in the sub-weapon
/// slot as a `SmallWeapon`, its lit rows the ones with the element `Fire`.
fn others() -> Vec<Move> {
    let stick = actor::WEAPON_DEKU_STICK;
    let hammer = actor::WEAPON_HAMMER;
    let arrow = actor::NORMAL_ARROW;
    let bow = Some(actor::WEAPON_RANGE_BOW);
    vec![
        link("Deku Stick", "swing", "#2a74bfad", stick),
        link("Deku Stick", "jump", "#f73a1970", stick),
        link("Deku Stick", "lit swing", "#4f9d320a", stick),
        link("Deku Stick", "lit jump", "#66e3b739", stick),
        link("Megaton Hammer", "swing", "HammerAttack", hammer),
        link("Megaton Hammer", "jump", "#56923dbf", hammer),
        link("Megaton Hammer", "edge", "#29bec49d", hammer),
        shot(
            "Megaton Hammer",
            "shockwave",
            actor::PLAYER_SHOCK_WAVE,
            "Default",
            None,
        ),
        link("Bottle", "swing", "Bottle", actor::WEAPON_BOTTLE),
        Move {
            item: "(none)",
            kind: "roll",
            from: From::Link,
            attack: "ChargeAttack",
            gear: None,
        },
        shot("Bomb", "blast", item::BOMB, "None", None),
        shot("Bombchu", "blast", item::BOMBCHU, "None", None),
        shot("Boomerang", "throw", item::BOOMERANG, "Default", None),
        shot("Deku Nut", "flash", item::DEKU_NUT, "Default", None),
        shot(
            "Slingshot",
            "seed",
            actor::SHOOTABLE_DEKU_SEED,
            "Default",
            Some(actor::WEAPON_RANGE_SLING_SHOT),
        ),
        shot("Bow", "arrow", arrow, "Default", bow),
        shot("Bow", "fire arrow", arrow, "FireArrow", bow),
        shot("Bow", "ice arrow", arrow, "IceArrow", bow),
        shot("Bow", "light arrow", arrow, "LightArrow", bow),
        shot(
            "Hookshot",
            "tip",
            actor::SHOOTABLE_HOOK,
            "Default",
            Some(actor::WEAPON_RANGE_HOOKSHOT),
        ),
        shot(
            "Longshot",
            "tip",
            actor::SHOOTABLE_HOOK_LONG,
            "Default",
            Some(actor::WEAPON_RANGE_LONGSHOT),
        ),
    ]
}

/// `attack`'s hash: `#` and hex, or a name hashed.
fn attack_hash(attack: &str) -> u32 {
    match attack.strip_prefix('#') {
        Some(hex) => u32::from_str_radix(hex, 16).unwrap_or(0),
        None => murmur3(attack.as_bytes()),
    }
}

/// The folders holding a piece of gear's numbers.
const GEAR_FOLDERS: [&str; 3] = ["WeaponParam/", "BowParam/", "HookshotParam/"];

/// Gear's `BaseAttack` and its weapon sub-types, which carry over to its
/// hits as attributes: the stick's `Blunt`.
fn gear(romfs: &Romfs, name: &Name) -> Result<(Option<i64>, Vec<u32>)> {
    let pack = ActorPack::load(romfs, name).with_context(|| name.to_string())?;
    let mut files: Vec<String> = (pack.files().into_iter())
        .filter(|f| GEAR_FOLDERS.iter().any(|g| f.contains(g)))
        .collect();
    // Its own file first: a Longshot's pack holds the Hookshot's too.
    let own = format!("/{}.", &**name);
    files.sort_by_key(|f| !f.contains(&own));
    for f in files {
        let Some(map) = pack.resolve(&f)? else {
            continue;
        };
        if let Some(power) = map.get("BaseAttack").and_then(|p| p.as_int::<i64>().ok()) {
            return Ok((Some(power), hashes(map.get("SubType"))));
        }
    }
    Ok((None, vec![]))
}

/// The entry of `attack` in `pack`'s attack file, and the file's
/// `BaseAttackPower`.
fn entry(pack: &ActorPack, name: &str, attack: u32) -> Result<Option<(BymlMap, i64)>> {
    let Some(path) = file(pack, name, "AttackParam") else {
        return Ok(None);
    };
    let map = pack.resolve(&path)?.unwrap_or_default();
    let base = (map.get("BaseAttackPower"))
        .and_then(|p| p.as_int::<i64>().ok())
        .unwrap_or(0);
    let all = map.get("AttackParams").and_then(|a| a.as_array().ok());
    let hit = (all.into_iter().flatten())
        .filter_map(|e| e.as_map().ok())
        .find(|e| e.get("AttackType").and_then(hash) == Some(attack));
    Ok(hit.map(|e| (e.clone(), base)))
}

/// `m`'s hit as `pack` (named `name`) lists it, `None` if it doesn't.
fn hit(romfs: &Romfs, m: &Move, pack: &ActorPack, name: &str) -> Result<Option<Hit>> {
    let Some((e, base)) = entry(pack, name, attack_hash(m.attack))? else {
        return Ok(None);
    };
    let (power, sub) = match m.gear {
        Some(g) => gear(romfs, g)?,
        None => (Some(base), vec![]),
    };
    let mut attributes = hashes(e.get("DamageAttributres"));
    attributes.extend(sub);
    Ok(Some(Hit {
        ty: e.get("DamageType").and_then(hash).unwrap_or(0),
        attributes,
        elements: hashes(e.get("DamageElements")),
        power,
        multiplier: (e.get("DamageMultiplier"))
            .and_then(|m| m.as_float().ok())
            .unwrap_or(1.0),
    }))
}

/// Whether `dealt` breaks something of `life`: `yes`, the hits it takes
/// if they add up, or `no`.
fn verdict(life: Option<i64>, dealt: Option<i64>) -> String {
    match (life, dealt) {
        (None, _) => "never (no Life)".into(),
        (_, None) => "? (no power)".into(),
        (_, Some(d)) if d <= 0 => "no".into(),
        (Some(l), Some(d)) if d >= l => "yes".into(),
        (Some(l), Some(d)) => format!("{} hits", (l + d - 1) / d),
    }
}

/// One row: the move, the age it was read for, what it carries, its
/// damage and whether it breaks `t`.
fn row(m: &Move, age: &str, hit: &Hit, t: &Table) -> String {
    let dealt = damage(t, hit);
    let power = hit.power.map_or("?".into(), |p| p.to_string());
    let shown = dealt.map_or("?".into(), |d| d.to_string());
    format!(
        "    {:16} {:11} {:5} {:15} {:9} {:5} x{:<4} {:4} {:16} {}",
        m.item,
        m.kind,
        age,
        named(hit.ty),
        joined(&hit.elements),
        power,
        hit.multiplier,
        shown,
        verdict(t.life, dealt),
        joined(&hit.attributes),
    )
}

/// Each of Link's attacks against `t`. Link's own moves are read from both
/// ages' packs and shown once when they agree.
pub(super) fn print(romfs: &Romfs, t: &Table) -> Result<()> {
    let (child, adult) = (actor::PLAYER_CHILD, actor::PLAYER_ADULT);
    let child_pack = ActorPack::load(romfs, child).with_context(|| child.to_string())?;
    let adult_pack = ActorPack::load(romfs, adult).with_context(|| adult.to_string())?;
    println!(
        "  Link's attacks: damage = floor((power + add) x rate x multiplier [x exception rate])"
    );
    println!(
        "    {:16} {:11} {:5} {:15} {:9} {:5} {:5} {:4} {:16} attributes",
        "item", "move", "age", "type", "elements", "power", "mult", "dmg", "breaks"
    );
    for m in swords().iter().chain(&others()) {
        match m.from {
            From::Link => {
                let c = hit(romfs, m, &child_pack, child)?;
                let a = hit(romfs, m, &adult_pack, adult)?;
                let both = |h: &Option<Hit>| h.as_ref().map(|h| row(m, "both", h, t));
                if both(&c).is_some() && both(&c) == both(&a) {
                    println!("{}", both(&c).unwrap_or_default());
                    continue;
                }
                let rows = [(c, "child"), (a, "adult")];
                for (h, age) in rows.iter().filter_map(|(h, age)| Some((h.as_ref()?, age))) {
                    println!("{}", row(m, age, h, t));
                }
            }
            From::Pack(p) => {
                let pack = ActorPack::load(romfs, p).with_context(|| p.to_string())?;
                match hit(romfs, m, &pack, p)? {
                    Some(h) => println!("{}", row(m, "-", &h, t)),
                    None => println!("    {:16} {:11} not in its attack file", m.item, m.kind),
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attacks_read_as_hash_or_name() {
        assert_eq!(attack_hash("#ed4cceee"), 0xed4c_ceee);
        assert_eq!(attack_hash("Bomb"), 3_237_216_321);
    }

    #[test]
    fn verdicts_count_hits_that_add_up() {
        assert_eq!(verdict(Some(1), Some(1)), "yes");
        assert_eq!(verdict(Some(5), Some(2)), "3 hits");
        assert_eq!(verdict(Some(5), Some(0)), "no");
        assert_eq!(verdict(None, Some(9)), "never (no Life)");
        assert_eq!(verdict(Some(1), None), "? (no power)");
    }
}
