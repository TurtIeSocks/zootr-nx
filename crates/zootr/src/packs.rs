//! Pack Sizes: how much one of a randomizer's ammo packs gives. The pool
//! holds one pack for each kind of ammo, whose count is its pouch row's,
//! and every other form a check holds is dealt as it ([`given`]). At
//! Vanilla each check brings what the game put there.

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, Romfs};

use crate::copies::{POUCH_TEXT, TEXT_PARTS};
use crate::flows::{self, Rewrites, param, params_mut, params_of, string};
use crate::known::{Name, actor, field, flow, item};
use crate::rsdb;
use crate::settings::Sizes;
use crate::standins::Tables;
use crate::text::{Copies, CopyLine, Count, Says};

/// One kind of ammo.
pub struct Ammo {
    /// The one form a seed deals. Nothing outside the checks gives it but
    /// the bomb scrub ([`scrubs`]), so its count and words are the seed's.
    pub pack: &'static Name,
    /// The other forms a check can hold.
    forms: &'static [&'static Name],
    /// What the pack gives in the game.
    vanilla: i32,
    /// What it gives at Sparse, Normal and Plentiful.
    scale: [i32; 3],
    /// Whose lines name the pack.
    text: &'static Name,
    /// Whose lines name one of the ammo.
    one: &'static Name,
    /// Lines naming two to four of it and five or more, each with its count.
    /// Polish and Russian decline the two apart.
    few: (&'static Name, i32),
    many: (&'static Name, i32),
    /// Whether the pack's caption counts it.
    counts: bool,
}

/// How many kinds of ammo come in packs.
pub const KINDS: usize = 6;

/// Every kind, in the order the settings list them.
pub const AMMO: [Ammo; KINDS] = [
    Ammo {
        pack: item::BOMB_BUNDLE_SMALL,
        forms: &[actor::OBJ_BOMB],
        vanilla: 5,
        scale: [1, 3, 5],
        text: item::BOMB_BUNDLE_SMALL,
        one: item::BOMB,
        // The game never names two to four bombs ([`FEW_BOMBS`]).
        few: (item::BOMB_BUNDLE_SMALL, 5),
        many: (item::BOMB_BUNDLE_SMALL, 5),
        counts: true,
    },
    Ammo {
        pack: item::BOMBCHU_BUNDLE_SMALL,
        forms: &[item::BOMBCHU_BUNDLE_MEDIUM, item::BOMBCHU_BUNDLE_LARGE],
        vanilla: 5,
        scale: [1, 3, 5],
        text: item::BOMBCHU_BUNDLE_SMALL,
        one: item::BOMBCHU,
        few: (actor::SHOP_BOMBCHU_BUNDLE_04, 3),
        many: (item::BOMBCHU_BUNDLE_SMALL, 5),
        counts: true,
    },
    // A chest's three and five share their words with the loose ones enemies
    // drop, which keep the game's count. Nothing drops the ten.
    Ammo {
        pack: actor::T_BOX_ARROW_BUNDLE_LARGE,
        forms: &[
            actor::T_BOX_ARROW_BUNDLE_SMALL,
            actor::T_BOX_ARROW_BUNDLE_MEDIUM,
            actor::OBJ_ARROW_BUNDLE_SMALL,
            actor::OBJ_ARROW_BUNDLE_MEDIUM,
            actor::OBJ_ARROW_BUNDLE_LARGE,
        ],
        vanilla: 10,
        scale: [3, 6, 9],
        text: actor::OBJ_ARROW_BUNDLE_LARGE,
        one: item::ARROW_NORMAL,
        few: (actor::OBJ_ARROW_BUNDLE_SMALL, 3),
        many: (actor::OBJ_ARROW_BUNDLE_LARGE, 10),
        counts: false,
    },
    Ammo {
        pack: actor::T_BOX_DEKU_SEED_BUNDLE,
        forms: &[actor::OBJ_DEKU_SEED],
        vanilla: 5,
        scale: [3, 6, 9],
        text: actor::T_BOX_DEKU_SEED_BUNDLE,
        one: item::DEKU_SEED,
        few: (actor::OBJ_DEKU_SEED, 3),
        many: (actor::T_BOX_DEKU_SEED_BUNDLE, 5),
        counts: false,
    },
    Ammo {
        pack: actor::T_BOX_DEKU_NUT_BUNDLE,
        forms: &[actor::OBJ_DEKU_NUT],
        vanilla: 3,
        scale: [1, 2, 3],
        text: actor::T_BOX_DEKU_NUT_BUNDLE,
        one: item::DEKU_NUT,
        few: (actor::T_BOX_DEKU_NUT_BUNDLE, 3),
        many: (actor::SHOP_DEKU_NUT_BUNDLE_01, 5),
        counts: false,
    },
    Ammo {
        pack: item::DEKU_STICK_BUNDLE_SMALL,
        forms: &[actor::OBJ_DEKU_STICK],
        vanilla: 3,
        scale: [1, 2, 3],
        text: item::DEKU_STICK_BUNDLE_SMALL,
        one: item::DEKU_STICK,
        few: (item::DEKU_STICK_BUNDLE_SMALL, 3),
        many: (actor::SHOP_DEKU_STICK_BUNDLE_MEDIUM, 5),
        counts: true,
    },
];

/// Two to four bombs, where a language declines them apart from five: its
/// code, and the word for five and for these.
const FEW_BOMBS: &[(&str, &str, &str)] = &[("pl", "bomb", "bomby"), ("ru", "бомб", "бомбы")];

/// Whether `n` takes the form two to four do, in the languages that have one.
fn is_few(n: i32) -> bool {
    matches!(n % 10, 2..=4) && !matches!(n % 100, 12..=14)
}

impl Ammo {
    /// What the pack gives at Normal, where Custom starts.
    pub fn normal(&self) -> i32 {
        self.scale[1]
    }

    /// How the lines of [`Self::few`] or [`Self::many`] are recounted to
    /// `n`, and whose they are.
    fn recount(&self, n: i32) -> (&'static Name, Count) {
        let (source, from) = if is_few(n) { self.few } else { self.many };
        let lacks = is_few(n) && !is_few(from);
        let declined = if lacks { FEW_BOMBS } else { &[] };
        let count = Count {
            from,
            to: n,
            declined,
        };
        (source, count)
    }

    /// The pack's `part` of [`TEXT_PARTS`] with `n` in it.
    fn line(&self, part: usize, n: i32) -> Option<CopyLine> {
        let label = |name: &Name| format!("{name}{}", TEXT_PARTS[part]);
        // A caption counts in words of its own, which one's leaves out.
        let (source, says) = match part == 2 || n == 1 {
            true if part == 2 && !self.counts => return None,
            true => (self.one, Says::Over),
            false => {
                let (source, count) = self.recount(n);
                (source, Says::Counted(count))
            }
        };
        Some(CopyLine {
            label: label(self.text),
            sources: vec![label(source)],
            says,
        })
    }
}

/// How much a seed's packs give.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Packs {
    pub sizes: Sizes,
    /// What each of [`AMMO`] gives at Custom.
    pub custom: [i32; KINDS],
}

/// The game's own.
impl Default for Packs {
    fn default() -> Self {
        Self {
            sizes: Sizes::Vanilla,
            custom: AMMO.map(|a| a.normal()),
        }
    }
}

impl Packs {
    /// Each kind whose pack gives another count than the game's, and that
    /// count.
    pub fn changed(&self) -> impl Iterator<Item = (&'static Ammo, i32)> {
        let counts = self.counts();
        (AMMO.iter().zip(counts)).filter(|(a, n)| a.vanilla != *n)
    }

    fn counts(&self) -> [i32; KINDS] {
        let at = match self.sizes {
            Sizes::Vanilla => return AMMO.map(|a| a.vanilla),
            Sizes::Custom => return self.custom,
            Sizes::Sparse => 0,
            Sizes::Normal => 1,
            Sizes::Plentiful => 2,
        };
        AMMO.map(|a| a.scale[at])
    }
}

/// The pack a pool at `sizes` deals for `item`, or `None` where it deals
/// `item` as it is. Magic comes in jars, small until Plentiful. Custom
/// numbers no jar, so each stays as the game has it.
pub fn given(sizes: Sizes, item: &str) -> Option<&'static Name> {
    let large = [actor::OBJ_MAGIC_JAR_LARGE, actor::TBOX_MAGIC_JAR_LARGE];
    match sizes {
        Sizes::Vanilla => return None,
        Sizes::Sparse | Sizes::Normal if large.iter().any(|j| **j == *item) => {
            return Some(actor::OBJ_MAGIC_JAR_SMALL);
        }
        Sizes::Plentiful if *actor::OBJ_MAGIC_JAR_SMALL == *item => {
            return Some(actor::OBJ_MAGIC_JAR_LARGE);
        }
        _ => {}
    }
    let of = AMMO.iter().find(|a| a.forms.iter().any(|f| **f == *item));
    of.map(|a| a.pack)
}

/// Whether `item` is ammo, as a pack or in any form a check holds.
pub fn is_ammo(item: &str) -> bool {
    let forms = |a: &Ammo| *a.pack == *item || a.forms.iter().any(|f| **f == *item);
    AMMO.iter().any(forms)
}

/// Gives each pack's pouch row the seed's count. Before anything reads the
/// rows: a shelf's sign shows the count, and a copy takes the row.
pub fn write(tables: &mut Tables, packs: &Packs) -> Result<()> {
    let counts: Vec<_> = packs.changed().collect();
    let edited = tables.edit_pouch(|row| {
        let id = row.get(rsdb::ROW_ID).and_then(|v| v.as_string().ok());
        let found = id.and_then(|id| counts.iter().find(|(a, _)| *a.pack == **id));
        if let Some((_, n)) = found {
            row.insert(field::BUNDLE_ACTOR_NUM.get().into(), Byml::I32(*n));
        }
        found.is_some()
    })?;
    ensure!(
        edited == counts.len(),
        "{edited} pack rows of {}",
        counts.len()
    );
    Ok(())
}

/// The packs' lines, in the seed's counts.
pub fn captions(packs: &Packs) -> Copies<'static> {
    let lines = (packs.changed())
        .flat_map(|(a, n)| (0..TEXT_PARTS.len()).filter_map(move |part| a.line(part, n)));
    Copies {
        file: POUCH_TEXT,
        new: lines.collect(),
    }
}

/// The flows that sell the bomb scrub's five.
const SCRUBS: [&Name; 3] = [
    flow::ENEMY_SCRUB_BUSINESS_COMMON,
    flow::ENEMY_SCRUB_BUSINESS_DREAM,
    flow::ENEMY_SCRUB_BUSINESS_SEED,
];

/// Has the bomb scrubs sell the shop's five bombs, where they sold the
/// pool's pack: a scrub says "five" whatever a pack gives.
pub fn scrubs(romfs: &Romfs, rewrites: &mut Rewrites, packs: &Packs) -> Result<()> {
    const SOLD: &str = "Actor";
    let pack = item::BOMB_BUNDLE_SMALL.get();
    if !packs.changed().any(|(a, _)| *a.pack == *pack) {
        return Ok(());
    }
    for name in SCRUBS {
        flows::edit(romfs, rewrites, name, |flow| {
            let sales: Vec<_> = (flow.events.iter_mut())
                .filter(|e| params_of(&e.kind).and_then(|p| param(p, SOLD)) == Some(pack))
                .collect();
            ensure!(!sales.is_empty(), "no scrub sells {pack}");
            for sale in sales {
                let five = string(actor::SHOP_BOMB_BUNDLE_01.get());
                flows::set(params_mut(&mut sale.kind), SOLD, five)?;
            }
            Ok(())
        })?;
    }
    Ok(())
}

/// The game's English name for one of each kind, from its item text.
pub(crate) fn singles(text: impl Fn(&str) -> Option<String>) -> Vec<(&'static Name, String)> {
    let one = |a: &Ammo| Some((a.pack, text(&format!("{}{}", a.one, TEXT_PARTS[0]))?));
    AMMO.iter().filter_map(one).collect()
}

/// A pack's English name with `n` in it: its own `name`, recounted, or
/// `one`'s.
pub(crate) fn named(ammo: &Ammo, n: i32, name: &str, one: Option<&str>) -> Result<String> {
    if n == 1 {
        return Ok(one
            .with_context(|| format!("no name for one of {name}"))?
            .to_owned());
    }
    let count = Count {
        from: ammo.vanilla,
        to: n,
        declined: &[],
    };
    count.english(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{NewGame, PACK_SIZES, PACKS, choice_id};
    use crate::shuffle::{Fixed, deal};
    use crate::{ammo, checks, names};
    use ounce_formats::{Msbt, Part};
    use roead::sarc::Sarc;

    fn packs(sizes: Sizes) -> Packs {
        Packs {
            sizes,
            ..Packs::default()
        }
    }

    /// Every pack giving `n`.
    fn all(n: i32) -> Packs {
        Packs {
            sizes: Sizes::Custom,
            custom: [n; KINDS],
        }
    }

    #[test]
    fn each_ammo_a_check_can_hold_is_one_pack_unless_the_sizes_are_vanilla() {
        needs_names!();
        let forms = || ammo::NEEDS.iter().map(|(a, _)| *a);
        for sizes in [Sizes::Sparse, Sizes::Normal, Sizes::Plentiful] {
            let mut dealt: Vec<_> = forms().map(|a| given(sizes, a).unwrap_or(a)).collect();
            dealt.sort();
            dealt.dedup();
            // A pack for each kind, and jars of one size: a chest's large one
            // is a form of its own.
            let jars = if sizes == Sizes::Plentiful { 2 } else { 1 };
            assert_eq!(dealt.len(), KINDS + jars, "{sizes:?}: {dealt:?}");
            assert!(AMMO.iter().all(|a| dealt.contains(&a.pack)));
        }
        assert!(forms().all(|a| given(Sizes::Vanilla, a).is_none()));
        let jar = |sizes| given(sizes, actor::TBOX_MAGIC_JAR_LARGE.get());
        assert_eq!(jar(Sizes::Normal), Some(actor::OBJ_MAGIC_JAR_SMALL));
        assert_eq!(jar(Sizes::Plentiful), None);
        assert_eq!(jar(Sizes::Custom), None);
    }

    #[test]
    fn the_games_packs_change_nothing() {
        assert_eq!(packs(Sizes::Vanilla).changed().count(), 0);
        // Plentiful bombs, Bombchus, nuts and sticks are the game's own.
        assert_eq!(packs(Sizes::Plentiful).changed().count(), 2);
        assert_eq!(packs(Sizes::Normal).changed().count(), KINDS);
    }

    /// A seed deals packs alone, a pinned loose bomb as one too, and a check
    /// left out of the shuffle keeps what the game has there.
    #[test]
    fn a_pool_holds_packs_and_a_kept_check_its_own() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let new_game = |sizes: Sizes| {
            let mut settings = crate::ledger::every_shuffle();
            settings.insert(PACK_SIZES.into(), choice_id(sizes).into());
            NewGame::from_settings(&settings, &[]).unwrap()
        };
        let normal = new_game(Sizes::Normal);
        let dealt = checks::dealt(&romfs, &normal).unwrap();
        let loose = |item: &str| given(Sizes::Normal, item).is_some();
        let own = dealt.iter().find(|c| loose(&c.item)).unwrap().hash;
        let pin = Fixed::from([(own, actor::OBJ_BOMB.to_string())]);
        let packed = deal(&dealt, &pin, &normal).unwrap();
        assert_eq!(packed.placed[0].item, item::BOMB_BUNDLE_SMALL.get());
        assert!(!packed.items.iter().any(|i| loose(i)));
        let none = Fixed::new();
        let vanilla = deal(&dealt, &none, &new_game(Sizes::Vanilla)).unwrap();
        assert!(vanilla.items.iter().any(|i| loose(i)));
        let left = [own].into();
        let kept = crate::shuffle::deal_keeping(&dealt, &none, &normal, &left).unwrap();
        let held = kept.placed.iter().find(|p| p.check.hash == own).unwrap();
        assert_eq!(held.item, held.check.item);
    }

    #[test]
    fn a_packs_row_gives_the_seeds_count() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let counts = |tables: &mut Tables| {
            let mut counts = [0; KINDS];
            let edit = tables.edit_pouch(|row| {
                let id = row.get(rsdb::ROW_ID).unwrap().as_string().unwrap();
                if let Some(at) = AMMO.iter().position(|a| *a.pack == **id) {
                    let n = row.get(field::BUNDLE_ACTOR_NUM.get()).unwrap();
                    counts[at] = n.as_i32().unwrap();
                }
                false
            });
            edit.unwrap();
            counts
        };
        let mut tables = Tables::load(&romfs).unwrap();
        assert_eq!(counts(&mut tables), AMMO.map(|a| a.vanilla));
        write(&mut tables, &packs(Sizes::Normal)).unwrap();
        assert_eq!(counts(&mut tables), [3, 3, 6, 6, 2, 2]);
    }

    /// The words of `label` in the archive `data`.
    fn says(data: &[u8], label: &str) -> String {
        let sarc = Sarc::new(data).unwrap();
        let file = sarc.get_data(&format!("{POUCH_TEXT}.msbt")).unwrap();
        let parts = Msbt::parse(file).unwrap().get(label).unwrap().unwrap();
        let words = |p: Part| match p {
            Part::Text(t) => t,
            Part::Tag(t) => String::from_utf8_lossy(&t).into_owned(),
        };
        parts.into_iter().map(words).collect()
    }

    /// Every count Custom offers, in every language.
    #[test]
    fn every_language_names_every_count() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for rel in crate::text::archives(&romfs).unwrap() {
            let data = romfs.read(&rel).unwrap();
            for n in 1..=20 {
                let lines = captions(&all(n));
                let data = crate::text::copied(&data, &rel, &lines)
                    .unwrap_or_else(|e| panic!("{rel} at {n}: {e:#}"));
                let english = crate::text::is_english(&rel);
                for a in AMMO.iter().filter(|_| n > 9 || n > 1 && !english) {
                    // At the count it already has, a line keeps its own words,
                    // which Russian spells.
                    let recounted = a.recount(n).1.from != n;
                    for part in TEXT_PARTS[..2].iter().filter(|_| recounted) {
                        let said = says(&data, &format!("{}{part}", a.text));
                        assert!(said.contains(&n.to_string()), "{rel} at {n}: {said}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_packs_words_match_its_count() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let said = |code: &str, n: i32, name: &Name, part: usize| {
            let rels = crate::text::archives(&romfs).unwrap();
            let rel = rels.iter().find(|r| r.contains(&format!("{code}.Product")));
            let rel = rel.unwrap();
            let data = romfs.read(rel).unwrap();
            let data = crate::text::copied(&data, rel, &captions(&all(n))).unwrap();
            says(&data, &format!("{name}{}", TEXT_PARTS[part]))
        };
        let bombs = item::BOMB_BUNDLE_SMALL;
        assert_eq!(said("USen", 3, bombs, 0), "Three Bombs");
        assert_eq!(said("USen", 1, bombs, 0), "Bomb");
        assert_eq!(said("USen", 1, bombs, 1), "You got a bomb!");
        assert!(!said("USen", 3, bombs, 2).contains("five"));
        assert_eq!(
            said("USen", 6, actor::OBJ_ARROW_BUNDLE_LARGE, 0),
            "Six Arrows"
        );
        assert_eq!(said("EUpl", 3, bombs, 0), "3 bomby");
        assert_eq!(said("EUpl", 6, bombs, 0), "6 bomb");
        assert_eq!(said("EUru", 3, bombs, 0), "3 бомбы");
        assert_eq!(
            said("EUru", 2, actor::T_BOX_DEKU_NUT_BUNDLE, 0),
            "2 ореха деку"
        );
        // The loose arrows enemies drop keep their words.
        assert_eq!(
            said("USen", 6, actor::OBJ_ARROW_BUNDLE_SMALL, 0),
            "Three Arrows"
        );
    }

    #[test]
    fn a_pack_is_named_by_its_count_outside_the_game() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let name = |packs: &Packs, of: &Name| {
            let names = names::Names::load(&romfs, AMMO.iter().map(|a| a.pack.get())).unwrap();
            names.packs(packs).unwrap().item(of)
        };
        let bombs = item::BOMB_BUNDLE_SMALL;
        assert_eq!(name(&packs(Sizes::Vanilla), bombs), "Five Bombs");
        assert_eq!(name(&packs(Sizes::Normal), bombs), "Three Bombs");
        assert_eq!(name(&packs(Sizes::Sparse), bombs), "Bomb");
        let arrows = actor::T_BOX_ARROW_BUNDLE_LARGE;
        assert_eq!(name(&packs(Sizes::Plentiful), arrows), "Nine Arrows");
    }

    #[test]
    fn a_bomb_scrub_sells_the_shops_five() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut rewrites = Rewrites::new();
        scrubs(&romfs, &mut rewrites, &packs(Sizes::Plentiful)).unwrap();
        assert!(rewrites.is_empty(), "the pool's five are still five");
        scrubs(&romfs, &mut rewrites, &packs(Sizes::Normal)).unwrap();
        // No flow sells the pool's pack now, whatever its name.
        for name in flows::names(&romfs).unwrap() {
            // A timeline, which sells nothing, isn't read as a flow.
            let Ok(flow) = flows::current(&romfs, &rewrites, &name) else {
                continue;
            };
            let sells = |e| params_of(e).and_then(|p| param(p, "Actor"));
            let sold = flow.events.iter().filter_map(|e| sells(&e.kind));
            let packs = sold.filter(|s| AMMO.iter().any(|a| *a.pack == **s)).count();
            assert_eq!(packs, 0, "{name} sells a pack");
        }
    }

    #[test]
    fn custom_reads_a_number_for_each_kind() {
        let mut settings = crate::ledger::every_shuffle();
        settings.insert(PACK_SIZES.into(), choice_id(Sizes::Custom).into());
        settings.insert(PACKS[2].into(), 12.into());
        let packs = NewGame::from_settings(&settings, &[]).unwrap().packs;
        assert_eq!(packs.counts(), [3, 3, 12, 6, 2, 2]);
        let plain = NewGame::from_settings(&Default::default(), &[]).unwrap();
        assert_eq!(plain.packs, Packs::default());
    }
}
