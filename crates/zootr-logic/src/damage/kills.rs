//! What kills each enemy, from the damage model: the attacks whose hits
//! deal it damage after its exceptions, however many hits it takes (the
//! enemies spec's first decision), as a `kill-` word for each damage
//! table (`player/abilities.derived.toml`).

use std::collections::BTreeMap;
use std::fmt::Write as _;

use anyhow::{Result, ensure};
use oot_api::Ability;
use ounce_romfs::Romfs;

use super::attacks::{Landed, attacks, land};
use super::breaks::{BLADE, Breaker, NEVER, Outcome, Words, add, dedup, family, variants};
use super::{Table, table};
use crate::known::actor;
use crate::rules::ALWAYS;

/// The attacks that bring a gold skulltula's token back: past a blade's
/// reach its token stays where it hung, so only they take it there (the
/// enemies spec's second decision).
const FETCH: [Ability; 3] = [Ability::Boomerang, Ability::Hookshot, Ability::Longshot];

/// Whether `word` is one of [`FETCH`].
pub fn fetches(word: &str) -> bool {
    FETCH.iter().any(|f| f.word() == word)
}

/// Whether `gyaml` is of the gold skulltula's family.
fn gold(gyaml: &str) -> bool {
    family(gyaml) == family(actor::ENEMY_SKULLTULA_GOLD.get())
}

/// Reaches play found past the model's, by words of a kind's name: the
/// word whose kills reach further, and how far, in m. The Megaton
/// Hammer's shockwave, slammed at the foot of the Deku Tree lobby's ivy,
/// killed all three Skullwalltulas on it where they hung, the highest
/// 8.1 m over Link's floor. From (8.1, 108.3, 1.9) it killed them 6.5,
/// 9.6 and 10.0 m away in a straight line, and 10 m is its most (played
/// by the maintainer, 2026-12-11, #1421).
/// The model sees neither: the shockwave's attack has power 0, its shape
/// is a 4 m cylinder 1 m each way, and their table turns its own
/// shockwave damage off (`HammerShockwaveDamageParameters`).
const PLAYED_REACH: &[(&str, Ability, f32)] = &[("Skullwalltula", Ability::Hammer, 10.0)];

/// How far `word`'s attacks kill `gyaml` by play, where play found
/// further than the model (one of [`PLAYED_REACH`]).
fn played_reach(gyaml: &str, word: &str) -> Option<f32> {
    (PLAYED_REACH.iter())
        .find(|(kind, w, _)| w.word() == word && of(gyaml, &[kind]))
        .map(|(.., reach)| *reach)
}

/// What kills an enemy with table `t`, by `landed` (each of Link's
/// attacks): each attack one of whose hits deals it damage. An enemy
/// isn't lifted, and its Life never rules an attack out. A gold
/// skulltula's token is taken past a blade's reach by [`FETCH`] alone. A
/// reach play found further holds over the model's ([`PLAYED_REACH`]).
fn killers(t: &Table, landed: &[Landed], gyaml: &str) -> Outcome {
    let counted = landed.iter().filter(|l| l.attack.word != NEVER);
    let modeled = |l: &Landed| match gold(gyaml) && !fetches(&l.attack.word) {
        true => l.attack.reach.min(BLADE),
        false => l.attack.reach,
    };
    let reach = |l: &Landed| match played_reach(gyaml, &l.attack.word) {
        Some(played) => played.max(modeled(l)),
        None => modeled(l),
    };
    let breakers = (counted.filter(|l| l.breaks(t)))
        .map(|l| Breaker {
            word: l.attack.word.clone(),
            reach: reach(l),
            what: l.attack.item.clone(),
            burns: l.attack.burns && t.burns,
        })
        .collect();
    Outcome {
        gyaml: gyaml.to_owned(),
        life: t.life,
        breakers,
    }
}

/// Why: its table's life, and what kills it.
pub fn why(o: &Outcome) -> String {
    let Some(life) = o.life else {
        return "damage table: no Life, so no attack kills it".into();
    };
    let mut why = format!("damage table: Life {life}");
    let what: Vec<&str> = o.breakers.iter().map(|b| b.what.as_str()).collect();
    match what.is_empty() {
        true => why += "; no attack hurts it",
        false => write!(why, "; killed by {}", dedup(&what).join(", ")).unwrap(),
    }
    why
}

/// The kinds whose way of fighting the model doesn't see, by words of
/// their name, with that way (the enemies spec's fourth decision). Each
/// stays a guess until play pins it or a hand row settles it.
const MECHANICS: &[(&str, &str)] = &[
    ("Big Octo", "ranged only or stunned first"),
    ("Tentacle", "ranged only or stunned first"),
    ("Biri", "ranged only or stunned first"),
    ("Bari", "ranged only or stunned first"),
    ("Gohma Larva", "ranged only or stunned first"),
    ("Scrub", "ranged only or stunned first: a nut sent back"),
    ("Bubble Blue", "ranged only or stunned first"),
    ("Like Like", "ranged only or stunned first"),
    ("Shell Blade", "hurt from behind or below only"),
    ("Spike", "hurt from behind or below only"),
    ("Tailpasaran", "hurt from behind or below only"),
    ("Torch Slug", "hurt from behind or below only"),
    ("Stalfos", "a phase it can't be hurt in: it blocks"),
    ("Iron Knuckle", "a phase it can't be hurt in"),
    ("Dead Hand", "a phase it can't be hurt in"),
    ("Wallmaster", "a phase it can't be hurt in"),
    ("Floormaster", "a phase it can't be hurt in: it splits"),
    ("Leever", "a phase it can't be hurt in: it burrows"),
    ("Peahat", "a phase it can't be hurt in"),
    ("Re Dead", "a phase it can't be hurt in: its stun"),
    ("Freezard", "a phase it can't be hurt in: fire melts it"),
    ("Anubis", "a phase it can't be hurt in"),
];

/// The bosses and the mini-bosses that fight in phases, by words of their
/// name: hand rows in `actors/enemies.toml` say what beats each, from
/// the guides and Ship (the enemies spec's fourth decision), so derive
/// writes them no kill word.
const BOSSES: &[&str] = &[
    "Dungeon Boss",
    "Kotake Koume Battle Manager",
    "Middle Boss Big Octo",
    "Middle Boss Iron Knuckle Nabooru",
    "Middle Boss Poe Meg",
    "Middle Boss Flare Dancer",
];

/// The kinds play settled against the model, by words of their name: a
/// hand row says what kills each, so derive writes them no kill word.
/// Anubis falls to fire alone (played by the maintainer, 2026-12-06),
/// where its table also passes a lit Deku Stick.
const PLAYED: &[&str] = &["Anubis"];

/// Whether `gyaml`'s name holds one of `names`, word for word.
fn of(gyaml: &str, names: &[&str]) -> bool {
    let words = format!(" {} ", crate::tools::words(gyaml));
    names.iter().any(|b| words.contains(&format!(" {b} ")))
}

/// Whether `gyaml` is one of the [`BOSSES`].
pub fn boss(gyaml: &str) -> bool {
    of(gyaml, BOSSES)
}

/// Why a hand row, not derive, says what kills `gyaml`: one of the
/// [`BOSSES`] or the [`PLAYED`] kinds.
pub fn hand(gyaml: &str) -> Option<&'static str> {
    if boss(gyaml) {
        return Some(
            "a boss, or a mini-boss that fights in phases: its hand row in enemies.toml says what beats it",
        );
    }
    of(gyaml, PLAYED).then_some("settled by play: its hand row in enemies.toml says what kills it")
}

/// How `gyaml` fights that the model doesn't see, when it is one of the
/// [`MECHANICS`] kinds.
pub fn mechanic(gyaml: &str) -> Option<&'static str> {
    (MECHANICS.iter())
        .find(|(name, _)| of(gyaml, &[name]))
        .map(|(_, how)| *how)
}

/// `kill-` and `gyaml`'s family's words without `Enemy`, lowercase:
/// a Stalfos's `kill-stalfos`. A gold skulltula's is
/// `kill-gold-skulltula`, as the spec names it.
pub fn name(gyaml: &str) -> String {
    if gold(gyaml) {
        return "kill-gold-skulltula".into();
    }
    let words = crate::tools::words(family(gyaml));
    let words = words.strip_prefix("Enemy ").unwrap_or(&words);
    format!("kill-{}", words.to_lowercase().replace(' ', "-"))
}

/// The kill words for `enemies` with a table.
pub fn words(romfs: &Romfs, enemies: &[&str]) -> Result<Words> {
    let landed = land(romfs, &attacks().attack)?;
    let mut outcomes = vec![];
    for gyaml in enemies {
        if let Some(t) = table(romfs, gyaml)? {
            outcomes.push((t.file.clone(), killers(&t, &landed, gyaml)));
        }
    }
    named(outcomes)
}

/// Each table's word, named after the first of its kinds by name, and its
/// variants as a breakable's: `-high` past its shortest reach, `-far`
/// past a blade, each written only where it differs from the word and is
/// neither `always` nor `never`.
fn named(outcomes: Vec<(String, Outcome)>) -> Result<Words> {
    let mut by_file: BTreeMap<&str, Vec<&Outcome>> = BTreeMap::new();
    for (file, o) in &outcomes {
        by_file.entry(file).or_default().push(o);
    }
    let plain = |r: &str| r == ALWAYS || r == NEVER;
    let mut words: Vec<(String, String, Vec<String>)> = vec![];
    let mut needs: BTreeMap<String, String> = BTreeMap::new();
    for all in by_file.values() {
        let first = all.iter().map(|o| o.gyaml.as_str()).min().unwrap();
        let ways = |o: &Outcome| (o.rule(0.0), o.high(), o.far());
        ensure!(
            all.iter().all(|o| ways(o) == ways(all[0])),
            "{first} shares a table with a kind that dies another way"
        );
        let (rule, high, far) = ways(all[0]);
        let kinds: Vec<String> = all.iter().map(|o| o.gyaml.clone()).collect();
        let need = match plain(&rule) {
            true => rule.clone(),
            false => name(first),
        };
        let written = variants(&rule, &high, &far);
        let name = name(first);
        ensure!(
            written.is_empty() || add(&mut words, &name, &written, &kinds),
            "two tables are named {name}"
        );
        for k in &kinds {
            needs.insert(k.clone(), need.clone());
        }
    }
    let kinds = (outcomes.into_iter())
        .map(|(_, o)| {
            let need = needs[&o.gyaml].clone();
            (o.gyaml.clone(), (o, need))
        })
        .collect();
    Ok(Words { kinds, words })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn killer(word: Ability, reach: f32) -> Breaker {
        Breaker {
            word: word.to_string(),
            reach,
            what: word.to_string(),
            burns: false,
        }
    }

    fn enemy(gyaml: &str, breakers: Vec<Breaker>) -> Outcome {
        Outcome {
            gyaml: gyaml.into(),
            life: Some(4),
            breakers,
        }
    }

    fn h(name: &str) -> u32 {
        ounce_formats::murmur3(name)
    }

    fn attack(word: Ability, ty: &str) -> crate::damage::attacks::Attack {
        let row = format!(
            "item = \"{word}\"\nmove = \"m\"\npack = \"link\"\nattack = \"{ty}\"\n\
             word = \"{word}\"\nreach = 2.0\n"
        );
        toml::from_str(&row).unwrap()
    }

    fn hit(ty: &str, power: i64) -> crate::damage::Hit {
        crate::damage::Hit {
            ty: h(ty),
            attributes: vec![],
            elements: vec![h("Fire")],
            power: Some(power),
            multiplier: 1.0,
        }
    }

    /// What kills a fake enemy of Life `life` rating `rates`, among a
    /// sword's slash, an arrow and a fire arrow.
    fn kills(
        life: i64,
        rates: &[(&str, f32)],
        exceptions: Vec<crate::damage::Exception>,
    ) -> String {
        let (sword, arrow) = (
            attack(Ability::Melee, "SmallWeapon"),
            attack(Ability::Bow, "Arrow"),
        );
        let landed = [
            Landed {
                attack: &sword,
                hits: vec![(None, hit("SmallWeapon", 1))],
            },
            Landed {
                attack: &arrow,
                hits: vec![(None, hit("Arrow", 1))],
            },
        ];
        let t = Table {
            life: Some(life),
            rates: rates.iter().map(|(n, r)| (h(n), *r)).collect(),
            exceptions,
            ..Default::default()
        };
        killers(&t, &landed, "Enemy_Fake").rule(0.0)
    }

    /// The hammer kills a Skullwalltula from past a blade's reach, as
    /// play found, and no other kind.
    #[test]
    fn a_played_reach_holds_over_the_models() {
        needs_names!();
        let (hammer, bow) = (
            attack(Ability::Hammer, "Hammer"),
            attack(Ability::Bow, "Arrow"),
        );
        let landed = [
            Landed {
                attack: &hammer,
                hits: vec![(None, hit("Hammer", 1))],
            },
            Landed {
                attack: &bow,
                hits: vec![(None, hit("Arrow", 1))],
            },
        ];
        let t = Table {
            life: Some(1),
            rates: [(h("Hammer"), 1.0), (h("Arrow"), 1.0)].into(),
            ..Default::default()
        };
        let far = |gyaml: &str| killers(&t, &landed, gyaml).far();
        assert_eq!(
            far(actor::ENEMY_SKULLWALLTULA.get()),
            Ability::Hammer.word()
        );
        assert_eq!(far("Enemy_Fake"), "never");
    }

    #[test]
    fn a_type_the_table_is_immune_to_drops_out() {
        let rates = [("SmallWeapon", 1.0), ("Arrow", 0.0)];
        assert_eq!(kills(4, &rates, vec![]), Ability::Melee.word());
    }

    #[test]
    fn an_exception_dealing_no_damage_drops_its_hits() {
        let fire = crate::damage::Exception {
            rule: 0x0c2b_0d79,
            add: 0,
            rate: 1.0,
            text: String::new(),
            conditions: vec![crate::damage::Condition {
                types: vec![h("Arrow")],
                ..Default::default()
            }],
        };
        let rates = [("SmallWeapon", 1.0), ("Arrow", 1.0)];
        assert_eq!(kills(4, &rates, vec![fire]), Ability::Melee.word());
    }

    #[test]
    fn life_never_rules_an_attack_out() {
        let rates = [("SmallWeapon", 1.0), ("Arrow", 1.0)];
        assert_eq!(kills(10_000, &rates, vec![]), "melee or bow");
    }

    #[test]
    fn a_kind_that_fights_some_way_the_model_misses_says_how() {
        assert_eq!(
            mechanic("Enemy_FakeStalfos_Weak"),
            Some("a phase it can't be hurt in: it blocks")
        );
        assert_eq!(
            mechanic("Enemy_FakeShell_Blade"),
            Some("hurt from behind or below only")
        );
        // A ReDead's name splits as two words.
        assert_eq!(
            mechanic("Enemy_Re_Dead_FakeRespawn"),
            Some("a phase it can't be hurt in: its stun")
        );
        // `Bari` is a word of its own, not part of Barinade.
        assert_eq!(mechanic("Enemy_FakeBoss_Barinade"), None);
    }

    #[test]
    fn a_boss_or_a_phased_mini_boss_is_left_to_its_hand_row() {
        assert!(boss("Enemy_Dungeon_Boss_FakeGohma"));
        assert!(boss("Enemy_Middle_Boss_Poe_Meg_FakeDictionary"));
        // A plain mini-boss derives.
        assert!(!boss("Enemy_Middle_Boss_FakeLizalfos"));
        assert!(hand("Enemy_Anubis_FakeDictionary").is_some());
        assert!(hand("Enemy_FakeLizalfos").is_none());
    }

    #[test]
    fn an_enemys_word_is_its_family_without_enemy() {
        assert_eq!(name("Enemy_FakeStalfos_A_01"), "kill-fake-stalfos");
    }

    /// Two tables of one family with only a far word each would give two
    /// words one name.
    #[test]
    fn two_tables_never_share_a_variants_name() {
        let kit = || {
            let near = Breaker {
                word: ALWAYS.into(),
                ..killer(Ability::Melee, 1.0)
            };
            vec![near, killer(Ability::Bow, 17.0)]
        };
        let two = vec![
            ("a.bgyml".into(), enemy("Enemy_FakeKeese_A", kit())),
            ("b.bgyml".into(), enemy("Enemy_FakeKeese_B", kit())),
        ];
        assert!(named(two).is_err());
    }

    #[test]
    fn kinds_sharing_a_table_share_the_first_ones_word() {
        let kit = || vec![killer(Ability::Melee, 2.0), killer(Ability::Bow, 17.0)];
        let words = named(vec![
            ("b.bgyml".into(), enemy("Enemy_FakeKeese_B", kit())),
            ("b.bgyml".into(), enemy("Enemy_FakeKeese_A", kit())),
            ("c.bgyml".into(), enemy("Enemy_FakeWolf", vec![])),
        ])
        .unwrap();
        let names: Vec<(&str, &str)> = (words.words.iter())
            .map(|(n, r, _)| (n.as_str(), r.as_str()))
            .collect();
        let near = ("kill-fake-keese", "melee or bow");
        assert_eq!(names, [near, ("kill-fake-keese-far", "bow")]);
        assert_eq!(words.kinds["Enemy_FakeKeese_B"].1, "kill-fake-keese");
        assert_eq!(words.kinds["Enemy_FakeWolf"].1, NEVER);
        assert_eq!(
            words.at("Enemy_FakeKeese_A", 5.0).unwrap(),
            "kill-fake-keese-far"
        );
    }

    #[test]
    fn one_table_that_kills_two_ways_is_refused() {
        let of = |gyaml, word| ("b.bgyml".into(), enemy(gyaml, vec![killer(word, 2.0)]));
        let two = vec![
            of("Enemy_FakeKeese_A", Ability::Melee),
            of("Enemy_FakeKeese_B", Ability::Bow),
        ];
        assert!(named(two).is_err());
    }
}
