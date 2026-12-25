//! Link's attacks (`player/attacks.toml`): each move, the hit it lands as
//! its attack file lists it, and whether that breaks a damage table.

use std::sync::LazyLock;

use anyhow::{Context, Result, ensure};
use ounce_formats::murmur3;
use ounce_romfs::{ActorPack, Romfs};
use schemars::JsonSchema;
use serde::Deserialize;
use zootr_raw::attacks::{entry, gear, hit_of};

use super::{Hit, Table, damage};
use crate::known::{ActorName, Name, actor};

/// The attacks file, by its path under the data root.
pub const FILE: &str = "player/attacks.toml";

/// What [`FILE`] holds.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Attacks {
    pub attack: Vec<Attack>,
    pub lift: Vec<Lift>,
}

/// One of Link's attacks.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Attack {
    /// What he holds, for people: `Kokiri Sword`.
    pub item: String,
    /// The move, for people: `slash`.
    #[serde(rename = "move")]
    pub kind: String,
    /// Whose attack file: `link` for his own, or an actor's name hash
    /// (`0x…`, as `known::Name` writes it).
    pub pack: String,
    /// The entry's `AttackType`: a name, or `#` and its hash.
    pub attack: String,
    /// The actor whose `BaseAttack` is the hit's power, by its name hash.
    pub gear: Option<String>,
    /// The rule that grants the move, in ability words.
    pub word: String,
    /// How far from the floor Link stands on it hits, in m.
    pub reach: f32,
    /// Its fire burns away what burns to death, whatever its damage.
    #[serde(default)]
    pub burns: bool,
    /// A second hit: the body's impact at this intensity.
    pub impact: Option<Impact>,
}

/// An impact's intensity, as `ImpulseDamageParameters` grades it.
#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq, Eq)]
pub enum Impact {
    Weak,
}

/// Every `LiftGrade` there is.
const GRADES: [&str; 4] = ["None", "Low", "Middle", "High"];

/// What Link lifts, by the `LiftGrade` it asks.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Lift {
    /// The grade's name: `None`, `Low`, `Middle`, `High`.
    pub grade: String,
    /// The rule that lifts it.
    pub word: String,
    /// How far from the floor he takes hold, in m.
    pub reach: f32,
}

/// Where an attack's file is: Link's own (both ages' packs), or a pack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttackFile {
    Link,
    Pack(Name),
}

/// A name hash as the table writes it: `0x` and hex.
fn name(text: &str) -> Result<Name> {
    let hex = text.strip_prefix("0x").context("a name hash starts 0x")?;
    Ok(Name(
        u64::from_str_radix(hex, 16).context("a name hash is hex")?,
    ))
}

impl Attack {
    /// Where its file is, as `pack` writes it.
    pub fn file(&self) -> Result<AttackFile> {
        match self.pack.as_str() {
            "link" => Ok(AttackFile::Link),
            other => Ok(AttackFile::Pack(name(other)?)),
        }
    }

    pub fn gear(&self) -> Result<Option<Name>> {
        self.gear.as_deref().map(name).transpose()
    }
}

impl Lift {
    /// The grade's hash, as a `LiftableParam` holds it.
    pub fn hash(&self) -> u32 {
        murmur3(&self.grade)
    }
}

impl Attacks {
    fn parse(text: &str) -> Result<Self> {
        let attacks: Self = toml::from_str(text)?;
        for a in &attacks.attack {
            let at = || format!("{} {}", a.item, a.kind);
            a.file().with_context(at)?;
            a.gear().with_context(at)?;
            attack_hash(&a.attack).with_context(at)?;
            ensure!(a.reach >= 0.0, "{}: a reach is never negative", at());
        }
        for l in &attacks.lift {
            ensure!(GRADES.contains(&&*l.grade), "no lift grade {}", l.grade);
        }
        Ok(attacks)
    }

    /// The lift row for grade hash `grade`.
    pub fn lift(&self, grade: u32) -> Option<&Lift> {
        self.lift.iter().find(|l| l.hash() == grade)
    }
}

/// The attacks table built in.
pub fn attacks() -> &'static Attacks {
    static TABLE: LazyLock<Attacks> = LazyLock::new(|| {
        Attacks::parse(crate::rules::data::built_in(FILE))
            .unwrap_or_else(|e| panic!("{FILE}: {e:#}"))
    });
    &TABLE
}

/// `attack`'s hash: `#` and hex, or a name hashed.
pub fn attack_hash(attack: &str) -> Result<u32> {
    match attack.strip_prefix('#') {
        Some(hex) => u32::from_str_radix(hex, 16).with_context(|| format!("{attack} isn't hex")),
        None => Ok(murmur3(attack)),
    }
}

/// `a`'s hit as `pack` (named `name`) lists it, `None` if it doesn't.
pub fn hit(romfs: &Romfs, a: &Attack, pack: &ActorPack, name: &str) -> Result<Option<Hit>> {
    let Some((e, base)) = entry(pack, name, attack_hash(&a.attack)?)? else {
        return Ok(None);
    };
    let (power, sub) = match a.gear()? {
        Some(g) => gear(&ActorPack::load(romfs, &g).with_context(|| g.to_string())?)?,
        None => (Some(base), vec![]),
    };
    Ok(Some(hit_of(&e, power, sub)))
}

/// The damage type of an impact.
const IMPULSE: &str = "Impulse";

/// The impact `a` adds against `t`: an `Impulse` hit of the table's own
/// damage for its intensity, 0 where the table turns impulse damage off.
pub fn impact(a: &Attack, t: &Table) -> Option<Hit> {
    let Impact::Weak = a.impact?;
    Some(Hit {
        ty: murmur3(IMPULSE),
        attributes: vec![],
        elements: vec![],
        power: Some(t.impulse.unwrap_or(0)),
        multiplier: 1.0,
    })
}

/// An attack and the hits it lands, by the age whose pack lists each
/// (`None` for a pack both share).
pub struct Landed<'a> {
    pub attack: &'a Attack,
    pub hits: Vec<(Option<&'static str>, Hit)>,
}

impl Landed<'_> {
    /// Whether it breaks `t`: some hit of it does, or its impact.
    pub fn breaks(&self, t: &Table) -> bool {
        let burns = self.attack.burns;
        let impact = impact(self.attack, t);
        (self.hits.iter().map(|(_, h)| h).chain(&impact)).any(|h| breaks(t, h, burns).yes())
    }
}

/// Each of `attacks`' hits, from the data. Link's own moves are read
/// from both ages' packs, each pack loaded once.
pub fn land<'a>(romfs: &Romfs, attacks: &'a [Attack]) -> Result<Vec<Landed<'a>>> {
    let ages = [
        ("child", actor::PLAYER_CHILD),
        ("adult", actor::PLAYER_ADULT),
    ];
    let link: Vec<(&str, &ActorName, ActorPack)> = (ages.into_iter())
        .map(|(age, n)| {
            Ok((
                age,
                n,
                ActorPack::load(romfs, n).with_context(|| n.to_string())?,
            ))
        })
        .collect::<Result<_>>()?;
    let mut out = vec![];
    for a in attacks {
        let mut hits = vec![];
        match a.file()? {
            AttackFile::Link => {
                for (age, n, pack) in &link {
                    hits.extend(hit(romfs, a, pack, n)?.map(|h| (Some(*age), h)));
                }
            }
            AttackFile::Pack(p) => {
                let pack = ActorPack::load(romfs, &p).with_context(|| p.to_string())?;
                hits.extend(hit(romfs, a, &pack, &p)?.map(|h| (None, h)));
            }
        }
        ensure!(
            !hits.is_empty(),
            "{} {}: {} isn't in its attack file",
            a.item,
            a.kind,
            a.attack
        );
        out.push(Landed { attack: a, hits });
    }
    Ok(out)
}

/// Whether a hit breaks a table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Breaks {
    /// No Life: nothing breaks it.
    Never,
    /// Its power isn't known.
    Unknown,
    No,
    /// In this many hits in a row.
    In(i64),
    /// Its fire burns it away.
    Burns,
}

impl Breaks {
    /// Whether it breaks at all.
    pub fn yes(self) -> bool {
        matches!(self, Breaks::In(_) | Breaks::Burns)
    }
}

/// Whether `hit` breaks `t`: in some finite number of hits, since nothing
/// heals between them, or by burning it when `burns` and the table's
/// actor burns to death.
pub fn breaks(t: &Table, hit: &Hit, burns: bool) -> Breaks {
    let Some(life) = t.life else {
        return Breaks::Never;
    };
    match damage(t, hit) {
        _ if burns && t.burns => Breaks::Burns,
        None => Breaks::Unknown,
        Some(d) if d <= 0 => Breaks::No,
        Some(d) => Breaks::In((life + d - 1) / d),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attacks_read_as_hash_or_name() {
        assert_eq!(attack_hash("#ed4cceee").unwrap(), 0xed4c_ceee);
        assert_eq!(attack_hash("Bomb").unwrap(), 3_237_216_321);
        assert!(attack_hash("#zz").is_err());
    }

    #[test]
    fn the_table_reads_and_names_its_packs_by_hash() {
        let table = attacks();
        assert!(table.attack.len() > 20);
        let roll = (table.attack.iter())
            .find(|a| a.impact.is_some())
            .expect("a move with an impact");
        assert_eq!(
            (roll.word.as_str(), roll.file().unwrap()),
            ("roll", AttackFile::Link)
        );
        let din = table.attack.iter().find(|a| a.word == "dins-fire").unwrap();
        assert!(din.burns);
        assert!(matches!(din.file().unwrap(), AttackFile::Pack(_)));
        assert_eq!(table.lift(murmur3(b"None")).unwrap().word, "lift");
        let row = |pack: &str| {
            format!(
                "lift = []\n[[attack]]\nitem = \"a\"\nmove = \"b\"\npack = \"{pack}\"\n\
                 attack = \"c\"\nword = \"d\"\nreach = 1.0\n"
            )
        };
        assert!(Attacks::parse(&row("link")).is_ok());
        assert!(Attacks::parse(&row("0x12ab")).is_ok());
        assert!(
            Attacks::parse(&row("FakeHill")).is_err(),
            "a pack is link or a hash"
        );
        let mistyped = row("link").replace("\"c\"", "\"#zz\"");
        assert!(
            Attacks::parse(&mistyped).is_err(),
            "an attack's hash is hex"
        );
        let lift = |grade: &str| {
            format!("attack = []\n[[lift]]\ngrade = \"{grade}\"\nword = \"a\"\nreach = 1.0\n")
        };
        assert!(Attacks::parse(&lift("Low")).is_ok());
        assert!(
            Attacks::parse(&lift("Lwo")).is_err(),
            "a grade is the game's"
        );
    }

    #[test]
    fn every_word_is_a_rule_logic_reads() {
        needs_names!();
        let book = crate::rules::Book::built_in().unwrap();
        let ctx = crate::rules::Ctx::for_checks();
        let table = attacks();
        let lifts = table.lift.iter().map(|l| &l.word);
        for word in table.attack.iter().map(|a| &a.word).chain(lifts) {
            let resolved = crate::rules::parse(word).and_then(|mut e| {
                crate::rules::friendly::words(&mut e)?;
                book.need(&e, &ctx)
            });
            resolved.unwrap_or_else(|e| panic!("{word}: {e:#}"));
        }
    }

    fn table(life: Option<i64>) -> Table {
        Table {
            life,
            rates: [(murmur3(b"Arrow"), 1.0)].into(),
            ..Default::default()
        }
    }

    fn arrow(power: Option<i64>) -> Hit {
        Hit {
            ty: murmur3(b"Arrow"),
            attributes: vec![],
            elements: vec![],
            power,
            multiplier: 1.0,
        }
    }

    #[test]
    fn hits_that_add_up_break_it() {
        assert_eq!(
            breaks(&table(Some(1)), &arrow(Some(1)), false),
            Breaks::In(1)
        );
        assert_eq!(
            breaks(&table(Some(5)), &arrow(Some(2)), false),
            Breaks::In(3)
        );
        assert_eq!(breaks(&table(Some(5)), &arrow(Some(0)), false), Breaks::No);
        assert_eq!(breaks(&table(None), &arrow(Some(9)), false), Breaks::Never);
        assert_eq!(
            breaks(&table(Some(1)), &arrow(None), false),
            Breaks::Unknown
        );
    }

    #[test]
    fn fire_burns_away_only_what_burns() {
        let mut t = table(Some(1));
        assert_eq!(breaks(&t, &arrow(Some(0)), true), Breaks::No);
        t.burns = true;
        assert_eq!(breaks(&t, &arrow(Some(0)), true), Breaks::Burns);
        assert_eq!(breaks(&t, &arrow(Some(0)), false), Breaks::No);
    }
}
