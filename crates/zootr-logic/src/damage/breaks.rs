//! What breaks each breakable, from the damage model: the attacks whose
//! hits break its damage table, and the lift grade it is lifted at, as one
//! ability word for each distinct outcome (`player/abilities.derived.toml`).

use std::collections::BTreeMap;
use std::fmt::Write as _;

use anyhow::{Result, ensure};
use oot_api::Ability;
use ounce_romfs::Romfs;

use super::attacks::{Landed, attacks, land};
use super::{Table, table};
use crate::breakables::{BUSHES, CRATES, FIELD_GRASS, GRASS, POTS, ROCKS, TALL_GRASS};
use crate::known::{ActorName, actor};
use crate::lang::{Expr, parse};
use crate::rules::files;
use crate::rules::{ALWAYS, quote};

/// The derived ability words, by their path under the data root.
pub const FILE: &str = "player/abilities.derived.toml";

/// What no attack meets.
pub const NEVER: &str = "never";

/// A blade's reach, in m: a word's far variant holds the attacks that
/// reach past it.
pub const BLADE: f32 = 2.0;

/// The hand ability words an outcome folds into, when every part of one
/// breaks it: they name groups of items, not what they get past. In
/// order: a word folds before the words made of it (`shoot` before
/// `projectile`).
const FOLDS: [Ability; 11] = [
    Ability::AdultSword,
    Ability::Melee,
    Ability::Blast,
    Ability::Explosives,
    Ability::Fire,
    Ability::Smash,
    Ability::Shoot,
    Ability::Projectile,
    Ability::Fetch,
    Ability::Dive,
    Ability::Shield,
];

/// Name words that mark a variant of a kind, not its family.
const VARIANTS: [&str; 3] = ["Respawn", "Dream", "DropFixed"];

/// The attacks a breakable takes only with Pro's Explosives Break Breakables
/// on: each one's word becomes [`Ability::Blast`], which reads the setting.
/// A cracked wall, a boulder and an enemy still take `explosives` itself
/// (`damage::kills`, and the places' own rules).
const BLASTS: [Ability; 2] = [Ability::Bombs, Ability::Bombchus];

/// The kinds modeled: the holders that break to give a drop, and the
/// Goron City large pot. Kakariko's beehives wait: the model burns them,
/// which play doesn't say (`HIVES` keeps its hand word). Din's Fire breaks
/// small rocks, as the model says (played, 2026-12-05), and leaves bushes
/// standing, which it doesn't (`damage::UNBURNT`).
pub fn holders() -> impl Iterator<Item = &'static ActorName> {
    let kinds = [POTS, CRATES, ROCKS, GRASS, TALL_GRASS, FIELD_GRASS, BUSHES].into_iter();
    let large = std::iter::once(actor::OBJ_GORON_CITY_LARGE_POT_A_01);
    kinds.flat_map(|k| k.iter().copied()).chain(large)
}

/// `gyaml` without its variant words: a pot's `_A_05_Respawn` goes.
pub fn family(gyaml: &str) -> &str {
    let mut rest = gyaml;
    while let Some((head, last)) = rest.rsplit_once('_') {
        let variant = last.len() == 1
            || last.chars().all(|c| c.is_ascii_digit())
            || VARIANTS.iter().any(|v| v.eq_ignore_ascii_case(last));
        if !variant {
            break;
        }
        rest = head;
    }
    rest
}

/// Whether kind `gyaml` is modeled: of a [`holders`] family.
pub fn modeled(gyaml: &str) -> bool {
    holders().any(|h| family(h) == family(gyaml))
}

/// The last word of `gyaml`'s family, lowercase: grass's is `grass`.
fn last_word(gyaml: &str) -> String {
    let words = crate::tools::words(family(gyaml));
    words.rsplit(' ').next().unwrap_or_default().to_lowercase()
}

/// One way to break a kind: the rule that grants it, how far it reaches
/// and what it is, for people.
#[derive(Clone, Debug)]
pub struct Breaker {
    pub word: String,
    pub reach: f32,
    pub what: String,
    /// It burns the kind away.
    pub burns: bool,
}

/// What breaks one kind.
#[derive(Clone, Debug)]
pub struct Outcome {
    pub gyaml: String,
    pub life: Option<i64>,
    /// The lift first, then each attack that breaks it, in the attacks
    /// table's order.
    pub breakers: Vec<Breaker>,
}

impl Outcome {
    /// The rule of the breakers that reach `d` m, whole.
    pub fn rule(&self, d: f32) -> String {
        let parts = (self.breakers.iter())
            .filter(|b| b.reach >= d)
            .map(|b| b.word.as_str());
        rule(parts)
    }

    /// The rule of the breakers that reach past the shortest reach of any
    /// (a lift's, a roll's): what breaks it up off the floor.
    pub fn high(&self) -> String {
        let reaches = self.breakers.iter().map(|b| b.reach);
        let short = reaches.fold(f32::INFINITY, f32::min);
        let parts = (self.breakers.iter())
            .filter(|b| b.reach > short)
            .map(|b| b.word.as_str());
        rule(parts)
    }

    /// The rule of the breakers that reach past a blade.
    pub fn far(&self) -> String {
        let parts = (self.breakers.iter())
            .filter(|b| b.reach > BLADE)
            .map(|b| b.word.as_str());
        rule(parts)
    }

    /// Why: its table's life, and what breaks it.
    pub fn why(&self) -> String {
        let Some(life) = self.life else {
            return "damage table: no Life, so no attack breaks it; it isn't lifted".into();
        };
        let mut why = format!("damage table: Life {life}");
        let (burn, hit): (Vec<_>, Vec<_>) = self.breakers.iter().partition(|b| b.burns);
        let hit: Vec<&str> = hit.iter().map(|b| b.what.as_str()).collect();
        match hit.is_empty() {
            true => why += "; no attack breaks it",
            false => write!(why, "; broken by {}", dedup(&hit).join(", ")).unwrap(),
        }
        if !burn.is_empty() {
            let burn: Vec<&str> = burn.iter().map(|b| b.what.as_str()).collect();
            write!(why, "; burnt away by {}", dedup(&burn).join(", ")).unwrap();
        }
        why
    }
}

/// `all` with each name once, in the order first met.
pub(super) fn dedup<'a>(all: &[&'a str]) -> Vec<&'a str> {
    let mut out: Vec<&str> = vec![];
    for a in all {
        if !out.contains(a) {
            out.push(a);
        }
    }
    out
}

/// What breaks `gyaml`, by `landed` (each of Link's attacks): `None`
/// without a damage table.
pub fn outcome(romfs: &Romfs, landed: &[Landed], gyaml: &str) -> Result<Option<Outcome>> {
    let Some(t) = table(romfs, gyaml)? else {
        return Ok(None);
    };
    Ok(Some(from_table(&t, landed, gyaml)))
}

fn from_table(t: &Table, landed: &[Landed], gyaml: &str) -> Outcome {
    let mut breakers = vec![];
    let lift = t.lift.and_then(|g| attacks().lift(g));
    if let Some(l) = lift.filter(|_| t.life.is_some()) {
        breakers.push(Breaker {
            word: l.word.clone(),
            reach: l.reach,
            what: format!("lifted at grade {}", l.grade),
            burns: false,
        });
    }
    // Gear logic leaves out breaks nothing.
    let counted = landed.iter().filter(|l| l.attack.word != NEVER);
    for l in counted.filter(|l| l.breaks(t)) {
        let a = l.attack;
        let burns = a.burns && t.burns;
        let blast = BLASTS.iter().any(|b| b.word() == a.word);
        breakers.push(Breaker {
            word: match blast {
                true => Ability::Blast.word().to_owned(),
                false => a.word.clone(),
            },
            reach: a.reach,
            what: match burns {
                true => format!("{} ({})", a.item, a.kind),
                // A move with nothing in hand goes by the move: the roll.
                false if a.item == "(none)" => format!("a {}", a.kind),
                false => a.item.clone(),
            },
            burns,
        });
    }
    Outcome {
        gyaml: gyaml.to_owned(),
        life: t.life,
        breakers,
    }
}

/// The parts of a rule split at its top-level `or`s, outer brackets off.
fn ors(rule: &str) -> Vec<String> {
    match parse(rule) {
        Ok(Expr::Any(parts)) => parts.iter().map(Expr::to_string).collect(),
        _ => vec![rule.to_owned()],
    }
}

/// The hand ability words, each with its rule.
pub fn abilities() -> &'static BTreeMap<String, String> {
    static ALL: std::sync::LazyLock<BTreeMap<String, String>> = std::sync::LazyLock::new(|| {
        let text = crate::rules::data::built_in(files::ABILITIES);
        let all: BTreeMap<String, files::Ability> =
            toml::from_str(text).expect("the ability words read");
        all.into_iter().map(|(w, a)| (w, a.needs)).collect()
    });
    &ALL
}

/// The hand words [`FOLDS`] names, each with its `or` parts.
fn folds(all: &BTreeMap<String, String>) -> Vec<(&'static str, Vec<String>)> {
    (FOLDS.iter())
        .map(|w| (w.word(), ors(all.get(w.word()).map_or("", String::as_str))))
        .collect()
}

/// Whether `rule` names `word`, itself or inside a [`FOLDS`] word that
/// [`rule`] wrote for it (`smash` names `explosives`).
pub fn names(rule: &str, word: &str) -> bool {
    let all = abilities();
    (rule.split([' ', '(', ')'])).any(|w| {
        w == word
            || (FOLDS.iter().any(|f| f.word() == w)
                && all.get(w).is_some_and(|own| names(own, word)))
    })
}

/// `parts` joined with `or` as plainly as they go: `always` when one is,
/// `never` with none, each [`FOLDS`] word whose parts are all there in
/// their place, and a part dropped when another part is one of its own
/// `and`s, a word's read through its rule (`bow` meets `ice-arrows`, which
/// is `magic and bow and item:ice-arrows`).
pub fn rule<'a>(parts: impl IntoIterator<Item = &'a str>) -> String {
    let all = abilities();
    let mut out: Vec<String> = vec![];
    for p in parts.into_iter().filter(|p| *p != NEVER) {
        if p == ALWAYS {
            return ALWAYS.into();
        }
        if !out.iter().any(|o| o == p) {
            out.push(p.to_owned());
        }
    }
    let lone: Vec<String> = out.iter().filter(|o| !o.contains(' ')).cloned().collect();
    out.retain(|o| {
        let own = all.get(o).filter(|_| !o.contains(' ')).unwrap_or(o);
        let Ok(Expr::All(atoms)) = parse(own) else {
            return true;
        };
        !(atoms.iter()).any(|a| matches!(a, Expr::Word(w) if w != o && lone.contains(w)))
    });
    for (word, of) in folds(all) {
        if of.len() < 2 || !of.iter().all(|o| out.contains(o)) {
            continue;
        }
        let at = out.iter().position(|o| of.contains(o)).unwrap();
        out[at] = word.to_owned();
        out.retain(|o| !of.contains(o));
    }
    match out.is_empty() {
        true => NEVER.into(),
        false => out.join(" or "),
    }
}

/// The words derived for `kinds`: each kind's outcome, each distinct
/// outcome's word, and its far variant.
pub struct Words {
    /// Each kind with a table, its outcome and what its row needs: its
    /// word, `always` or `never`.
    pub kinds: BTreeMap<String, (Outcome, String)>,
    /// Each word: its name, its rule and the kinds it is for.
    pub words: Vec<(String, String, Vec<String>)>,
}

impl Words {
    /// What `gyaml` needs from `d` m off the floor: its word, the word or
    /// variant with the rule of what reaches, or that rule. `None` for a
    /// kind not derived.
    pub fn at(&self, gyaml: &str, d: f32) -> Option<String> {
        let (outcome, need) = self.kinds.get(gyaml)?;
        let here = outcome.rule(d);
        let named = |rule: &str| (self.words.iter()).find(|(_, r, _)| r == rule);
        Some(match named(&here) {
            _ if here == outcome.rule(0.0) => need.clone(),
            Some((name, ..)) => name.clone(),
            None => here,
        })
    }
}

/// The words for each of `kinds` with a table, from the data.
pub fn words(romfs: &Romfs, kinds: &[&str]) -> Result<Words> {
    let landed = land(romfs, &attacks().attack)?;
    let mut outcomes = vec![];
    for gyaml in kinds {
        if let Some(o) = outcome(romfs, &landed, gyaml)? {
            outcomes.push(o);
        }
    }
    named(outcomes)
}

/// The words to write for an outcome, each with its name's suffix: the
/// bare one, `-high` and `-far`, where neither `always` nor `never`.
pub(super) fn variants<'a>(
    rule: &'a str,
    high: &'a str,
    far: &'a str,
) -> Vec<(&'static str, &'a str)> {
    let plain = |r: &str| r == ALWAYS || r == NEVER;
    let mut written = vec![];
    if !plain(rule) {
        written.push(("", rule));
    }
    if high != rule && high != far && !plain(high) {
        written.push(("-high", high));
    }
    if far != rule && !plain(far) {
        written.push(("-far", far));
    }
    written
}

/// Puts `written` under `name` onto `words`, unless one of them already
/// has a word of that name: whether it did.
pub(super) fn add(
    words: &mut Vec<(String, String, Vec<String>)>,
    name: &str,
    written: &[(&str, &str)],
    kinds: &[String],
) -> bool {
    let taken = ["", "-high", "-far"].map(|suffix| format!("{name}{suffix}"));
    if words.iter().any(|(n, ..)| taken.contains(n)) {
        return false;
    }
    for (suffix, rule) in written {
        let word = format!("{name}{suffix}");
        words.push((word, rule.to_string(), kinds.to_vec()));
    }
    true
}

/// Each outcome under its word: named `break-` and the last word of the
/// family with the most kinds sharing it. Its variants, each written only
/// where it differs from the word and is neither `always` nor `never`:
/// `-high`, what reaches past its shortest reach (a lift's, a roll's), and
/// `-far`, what reaches past a blade. An outcome that is `always` has its
/// variants alone, and one that is `never` none.
fn named(outcomes: Vec<Outcome>) -> Result<Words> {
    let mut groups: BTreeMap<(String, String, String), Vec<&Outcome>> = BTreeMap::new();
    for o in &outcomes {
        groups
            .entry((o.rule(0.0), o.high(), o.far()))
            .or_default()
            .push(o);
    }
    let plain = |r: &str| r == ALWAYS || r == NEVER;
    let mut words: Vec<(String, String, Vec<String>)> = vec![];
    let mut names: BTreeMap<String, String> = BTreeMap::new();
    for ((rule, high, far), all) in &groups {
        let written = variants(rule, high, far);
        if written.is_empty() {
            continue;
        }
        let mut count: BTreeMap<String, usize> = BTreeMap::new();
        for o in all {
            *count.entry(last_word(&o.gyaml)).or_default() += 1;
        }
        let most = count.values().max().copied().unwrap_or(0);
        let family = count.into_iter().find(|(_, n)| *n == most).unwrap().0;
        let name = format!("break-{family}");
        let kinds: Vec<String> = all.iter().map(|o| o.gyaml.clone()).collect();
        ensure!(
            add(&mut words, &name, &written, &kinds),
            "two outcomes are named {name}: a family breaks two ways"
        );
        if !plain(rule) {
            names.insert(rule.clone(), name);
        }
    }
    let kinds = (outcomes.into_iter())
        .map(|o| {
            let rule = o.rule(0.0);
            let need = names.get(&rule).cloned().unwrap_or(rule);
            (o.gyaml.clone(), (o, need))
        })
        .collect();
    Ok(Words { kinds, words })
}

/// The derived words file's text.
pub fn text(words: &Words) -> String {
    let mut out = String::from(
        "# Generated by `zootr logic derive --kinds`. Don't edit: the damage\n\
         # model's outcome for each breakable and enemy (`zootr_logic::damage`),\n\
         # from `attacks.toml`. A name here can't be in `abilities.toml` too.\n",
    );
    entries(words, &mut out);
    out
}

/// Each of `words`' words, after a comment naming its kinds, onto `out`.
pub fn entries(words: &Words, out: &mut String) {
    for (name, rule, kinds) in &words.words {
        let kinds: Vec<String> = kinds.iter().map(|k| crate::tools::words(k)).collect();
        let reach = match name.rsplit('-').next() {
            Some("far") => format!(", past a blade's reach ({BLADE} m)"),
            Some("high") => ", past its shortest reach".into(),
            _ => String::new(),
        };
        write!(
            out,
            "\n# {}{reach}.\n{name} = {}\n",
            kinds.join(", "),
            quote(rule)
        )
        .unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::damage::attacks::{Breaks, breaks, impact};

    #[test]
    fn families_drop_their_variant_words() {
        assert_eq!(family("Obj_FakePot_A_05_Respawn"), "Obj_FakePot");
        assert_eq!(family("Obj_FakeShrub_A_02_dropFixed_03"), "Obj_FakeShrub");
        assert_eq!(family("Obj_FakeBox"), "Obj_FakeBox");
        assert_eq!(last_word("Obj_FakeTall_Grass_A_03"), "grass");
        assert!(modeled(actor::OBJ_POT_A_05_RESPAWN));
        assert!(modeled(actor::LAND_KOKIRI_PLANT_A_02_DROP_FIXED_03));
        assert!(!modeled("Obj_FakeWall_A_01"));
    }

    #[test]
    fn a_rule_says_it_as_plainly_as_it_goes() {
        assert_eq!(rule(["lift", "always", "bow"]), ALWAYS);
        assert_eq!(rule(["never"]), NEVER);
        assert_eq!(rule(std::iter::empty()), NEVER);
        let swords = ["master-sword", "biggorons-sword", "kokiri-sword"];
        assert_eq!(rule(swords), "adult-sword or kokiri-sword");
        let arrows = ["bow", "ice-arrows", "bombs", "bombchus"];
        assert_eq!(rule(arrows), "bow or explosives");
        let fire = ["bow", "fire-arrows", "dins-fire"];
        assert_eq!(rule(fire), "bow or dins-fire", "the Bow covers its arrows");
        assert_eq!(rule(["bombs", "bombs"]), "bombs");
    }

    #[test]
    fn rules_split_at_their_top_level_ors() {
        let parts = ors("master-sword or (adult and item:biggorons-sword)");
        assert_eq!(parts, ["master-sword", "adult and item:biggorons-sword"]);
        let grouped = "(fake-a or fake-b) and (fake-c or fake-d)";
        assert_eq!(ors(grouped), [grouped]);
    }

    #[test]
    fn a_part_covers_only_the_ands_it_is_one_of() {
        let either = "fake-a and fake-b or fake-c";
        assert_eq!(rule(["fake-a", either]), format!("fake-a or {either}"));
        assert_eq!(rule(["fake-a", "fake-a and fake-b"]), "fake-a");
    }

    /// A breakable's blast is the word that reads Pro's setting, not the
    /// bomb's or the Bombchu's own: the game breaks it either way.
    #[test]
    fn a_breakable_names_its_blast_by_the_setting() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let landed = land(&romfs, &attacks().attack).unwrap();
        let gyaml = actor::OBJ_PLANT_GRASS_A_01.get();
        let o = outcome(&romfs, &landed, gyaml).unwrap().unwrap();
        let words: Vec<&str> = o.breakers.iter().map(|b| b.word.as_str()).collect();
        assert!(words.contains(&Ability::Blast.word()), "{words:?}");
        for bomb in [Ability::Bombs, Ability::Bombchus] {
            assert!(!words.contains(&bomb.word()), "{bomb}: {words:?}");
        }
        assert!(words.contains(&Ability::Hammer.word()), "{words:?}");
    }

    /// What a blast is made of, so a rule that names it still reads as
    /// asking for explosives.
    #[test]
    fn a_blast_names_explosives() {
        assert!(names("lift or blast or hammer", Ability::Explosives.word()));
        assert!(!names("lift or hammer", Ability::Explosives.word()));
    }

    fn breaker(word: Ability, reach: f32) -> Breaker {
        Breaker {
            word: word.to_string(),
            reach,
            what: word.to_string(),
            burns: false,
        }
    }

    /// What a roll breaks names the roll in its near word, which the
    /// day rolling is shuffled asks for it (hand-owned places spec, A2).
    #[test]
    fn what_a_roll_breaks_names_it() {
        let pot = Outcome {
            gyaml: "Obj_FakePot_A_01".into(),
            life: Some(1),
            breakers: vec![
                breaker(Ability::Roll, 0.5),
                breaker(Ability::Lift, 1.0),
                breaker(Ability::Bow, 17.0),
            ],
        };
        let words = named(vec![pot]).unwrap();
        let names: Vec<(&str, &str)> = (words.words.iter())
            .map(|(n, r, _)| (n.as_str(), r.as_str()))
            .collect();
        assert_eq!(
            names,
            [
                ("break-pot", "roll or lift or bow"),
                ("break-pot-high", "lift or bow"),
                ("break-pot-far", "bow")
            ]
        );
        assert_eq!(words.at("Obj_FakePot_A_01", 0.2).unwrap(), "break-pot");
        assert_eq!(words.at("Obj_FakePot_A_01", 0.8).unwrap(), "break-pot-high");
        assert_eq!(words.at("Obj_FakePot_A_01", 1.5).unwrap(), "break-pot-far");
    }

    #[test]
    fn a_word_far_off_keeps_what_reaches() {
        let grass = |gyaml: &str| Outcome {
            gyaml: gyaml.into(),
            life: Some(1),
            breakers: vec![
                breaker(Ability::Lift, 1.0),
                breaker(Ability::Hammer, 2.0),
                breaker(Ability::Bow, 17.0),
            ],
        };
        let words = named(vec![
            grass("Obj_FakeGrass_A_01"),
            grass("Obj_FakeGrass_A_02"),
        ])
        .unwrap();
        let names: Vec<(&str, &str)> = (words.words.iter())
            .map(|(n, r, _)| (n.as_str(), r.as_str()))
            .collect();
        let near = ("break-grass", "lift or hammer or bow");
        let high = ("break-grass-high", "hammer or bow");
        assert_eq!(names, [near, high, ("break-grass-far", "bow")]);
        assert_eq!(words.at("Obj_FakeGrass_A_01", 0.5).unwrap(), "break-grass");
        assert_eq!(
            words.at("Obj_FakeGrass_A_01", 1.5).unwrap(),
            "break-grass-high"
        );
        assert_eq!(
            words.at("Obj_FakeGrass_A_01", 5.0).unwrap(),
            "break-grass-far"
        );
        assert_eq!(words.at("Obj_FakeGrass_A_01", 20.0).unwrap(), NEVER);
        assert!(words.at("Obj_FakeGrass_B_01", 0.0).is_none());
    }

    /// The model against play, 2026-12-05 (`docs/research/breakables.md`,
    /// the spec's "Pinned play").
    mod play {
        use super::*;
        use crate::damage::attacks::Landed;

        fn dump() -> Option<Romfs> {
            crate::game::dev_dump()
        }

        /// `item`'s `kind` against `gyaml`: how each of its hits breaks it,
        /// its impact last.
        fn tried(romfs: &Romfs, gyaml: &ActorName, item: &str, kind: &str) -> Vec<Breaks> {
            let t = table(romfs, gyaml).unwrap().unwrap();
            let a = (attacks().attack.iter())
                .find(|a| a.item == item && a.kind == kind)
                .unwrap();
            let landed: Vec<Landed> = land(romfs, std::slice::from_ref(a)).unwrap();
            let hits = landed[0].hits.iter().map(|(_, h)| h.clone());
            (hits.chain(impact(a, &t)))
                .map(|h| breaks(&t, &h, a.burns))
                .collect()
        }

        fn grass() -> &'static ActorName {
            actor::OBJ_PLANT_GRASS_A_01
        }

        #[test]
        fn a_deku_stick_doesnt_cut_grass() {
            let Some(romfs) = dump() else { return };
            let all = tried(&romfs, grass(), "Deku Stick", "swing");
            assert!(all.iter().all(|b| *b == Breaks::No), "{all:?}");
        }

        #[test]
        fn a_roll_breaks_a_crate() {
            let Some(romfs) = dump() else { return };
            let all = tried(&romfs, actor::OBJ_BROKEN_BOX_A_01, "(none)", "roll");
            assert!(all.contains(&Breaks::In(1)), "{all:?}");
        }

        #[test]
        fn a_kokiri_sword_breaks_a_crate_on_the_fifth_slash() {
            let Some(romfs) = dump() else { return };
            let all = tried(&romfs, actor::OBJ_BROKEN_BOX_A_01, "Kokiri Sword", "slash");
            assert!(all.iter().all(|b| *b == Breaks::In(5)), "{all:?}");
        }

        #[test]
        fn a_jump_attack_breaks_a_crate_on_the_third() {
            let Some(romfs) = dump() else { return };
            let all = tried(&romfs, actor::OBJ_BROKEN_BOX_A_01, "Kokiri Sword", "jump");
            assert!(all.iter().all(|b| *b == Breaks::In(3)), "{all:?}");
        }

        /// Played (2026-12-05): Din's Fire breaks a small rock.
        #[test]
        fn dins_fire_breaks_a_small_rock() {
            let Some(romfs) = dump() else { return };
            let all = tried(&romfs, actor::OBJ_LIFT_ROCK_A_01, "Din's Fire", "field");
            assert!(all.iter().any(|b| *b != Breaks::No), "{all:?}");
        }

        #[test]
        fn dins_fire_burns_grass_away() {
            let Some(romfs) = dump() else { return };
            let all = tried(&romfs, grass(), "Din's Fire", "field");
            assert_eq!(all, [Breaks::Burns]);
        }

        /// Played (2026-12-18): Din's Fire leaves a bush standing.
        #[test]
        fn dins_fire_leaves_a_bush() {
            let Some(romfs) = dump() else { return };
            for bush in BUSHES {
                let all = tried(&romfs, bush, "Din's Fire", "field");
                assert!(all.iter().all(|b| !b.yes()), "{bush}: {all:?}");
            }
        }

        #[test]
        fn a_roll_breaks_a_pot() {
            let Some(romfs) = dump() else { return };
            let all = tried(&romfs, actor::OBJ_POT_A_01, "(none)", "roll");
            assert!(all.iter().any(|b| b.yes()), "{all:?}");
        }

        /// Play hasn't settled whether a roll through grass cuts it (A
        /// beside it lifts it), so the model's no stands.
        #[test]
        fn a_roll_doesnt_cut_grass() {
            let Some(romfs) = dump() else { return };
            let all = tried(&romfs, grass(), "(none)", "roll");
            assert!(all.iter().all(|b| !b.yes()), "{all:?}");
        }
    }
}
