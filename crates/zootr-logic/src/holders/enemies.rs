//! The enemies a seed can shuffle: the kinds that take part, where the game
//! places them, and which kind each placement draws. Spec: enemy randomizer
//! (2026-12-02).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, LazyLock};

use anyhow::Result;
use ounce_formats::murmur3;
use ounce_romfs::Romfs;

use crate::actors::ENEMY;
use crate::checks::{GYAML, actors, area_of, bancs, hash_of, room_of, str_field};
use crate::holders::over_water;
use crate::known::{ActorName, AreaName, actor};
use crate::per_dump::PerDump;
use crate::rng::Rng;
use crate::settings::{Enemies, EnemyOdds, NewGame, Setting};

/// Where an enemy lives, which decides the spots it can take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Habitat {
    Ground,
    Air,
    /// On a wall or hanging from a ceiling.
    Wall,
    Water,
}

impl Habitat {
    /// Habitats that trade spots: ground and air mix, wall and water keep
    /// to themselves.
    fn class(self) -> u8 {
        match self {
            Habitat::Ground | Habitat::Air => 0,
            Habitat::Wall => 1,
            Habitat::Water => 2,
        }
    }
}

/// Enemy kinds the player turns on and off together, like the three Iron
/// Knuckles.
pub struct Family {
    /// Its toggle: [`crate::settings`] has its label.
    pub id: Setting,
    pub habitat: Habitat,
    pub kinds: &'static [&'static ActorName],
}

const fn row(id: Setting, habitat: Habitat, kinds: &'static [&'static ActorName]) -> Family {
    Family { id, habitat, kinds }
}

use Habitat::{Air, Ground, Wall, Water};

/// Every kind the draw takes part with, as what's replaced and what's
/// drawn. Any other enemy stays as the game has it: one that is or holds
/// a check, a boss or part of one, one that isn't a placed fighter (a Hall
/// of Fallen Foes statue, a fake, a trick door), one tied to a parent or
/// to a story event, one seen only through the Lens of Truth, and one that
/// never stays beaten (spec, "The kind table"). Every kind here can be
/// beaten, so any of them may stand where a gate reads a death.
///
/// Played on a slot, three more stay out, each standing still in a foreign
/// spot: the Lizalfos miniboss, which fights in a pair leaping between its
/// room's platforms; the Wallmaster, whose drop names its dungeon's return
/// to the entrance; and the Flare Dancer, even with the landing spot every
/// one of its own links.
pub const FAMILIES: [Family; 36] = [
    row(
        Setting::EnemyStalfos,
        Ground,
        &[actor::ENEMY_STALFOS, actor::ENEMY_STALFOS_WEAK],
    ),
    row(Setting::EnemyRedead, Ground, &[actor::ENEMY_RE_DEAD]),
    row(Setting::EnemyGibdo, Ground, &[actor::ENEMY_GIBDO]),
    row(
        Setting::EnemyWolfos,
        Ground,
        &[actor::ENEMY_WOLFOS, actor::ENEMY_WOLFOS_WHITE],
    ),
    row(
        Setting::EnemyMoblin,
        Ground,
        &[actor::ENEMY_MOBLIN, actor::ENEMY_MOBLIN_CLUB],
    ),
    row(Setting::EnemyDodongo, Ground, &[actor::ENEMY_DODONGO]),
    row(
        Setting::EnemyBabyDodongo,
        Ground,
        &[actor::ENEMY_BABY_DODONGO],
    ),
    row(Setting::EnemyDinolfos, Ground, &[actor::ENEMY_DINOLFOS]),
    row(Setting::EnemyLizalfos, Ground, &[actor::ENEMY_LIZALFOS]),
    row(
        Setting::EnemyIronKnuckle,
        Ground,
        &[
            actor::ENEMY_IRON_KNUCKLE_SILVER,
            actor::ENEMY_IRON_KNUCKLE_WHITE,
            actor::ENEMY_IRON_KNUCKLE_BLACK,
        ],
    ),
    row(
        Setting::EnemyDarkLink,
        Ground,
        &[actor::ENEMY_MIDDLE_BOSS_DARK_LINK],
    ),
    row(Setting::EnemyLikeLike, Ground, &[actor::ENEMY_LIKE_LIKE]),
    row(
        Setting::EnemyFloormaster,
        Ground,
        &[actor::ENEMY_FLOORMASTER],
    ),
    row(Setting::EnemyArmos, Ground, &[actor::ENEMY_AMOS]),
    row(Setting::EnemyAnubis, Ground, &[actor::ENEMY_ANUBIS]),
    row(Setting::EnemyBeamos, Ground, &[actor::ENEMY_BEAMOS]),
    row(
        Setting::EnemyFreezard,
        Ground,
        &[actor::ENEMY_FREEZARD, actor::ENEMY_FREEZARD_FIXED],
    ),
    row(Setting::EnemyLeever, Ground, &[actor::ENEMY_LEEVER_FIXED]),
    row(
        Setting::EnemyTektite,
        Ground,
        &[actor::ENEMY_TEKTITE_RED, actor::ENEMY_TEKTITE_BLUE],
    ),
    row(
        Setting::EnemyDekuBaba,
        Ground,
        &[actor::ENEMY_DEKUBABA, actor::ENEMY_DEKUBABA_WITHERED],
    ),
    row(Setting::EnemyTorchSlug, Ground, &[actor::ENEMY_TORCH_SLUG]),
    row(
        Setting::EnemyTailpasaran,
        Ground,
        &[actor::ENEMY_TAILPASARAN],
    ),
    row(Setting::EnemySpike, Ground, &[actor::ENEMY_SPIKE]),
    row(
        Setting::EnemyKeese,
        Air,
        &[
            actor::ENEMY_KEESE,
            actor::ENEMY_KEESE_FIRE,
            actor::ENEMY_KEESE_ICE,
        ],
    ),
    row(Setting::EnemyGuay, Air, &[actor::ENEMY_GUAY_FIXED]),
    row(
        Setting::EnemyBubble,
        Air,
        &[
            actor::ENEMY_BUBBLE_RED,
            actor::ENEMY_BUBBLE_BLUE,
            actor::ENEMY_BUBBLE_GREEN,
            actor::ENEMY_BUBBLE_WHITE,
        ],
    ),
    row(Setting::EnemyShabom, Air, &[actor::ENEMY_SHABOM]),
    row(Setting::EnemyPeahat, Air, &[actor::ENEMY_PEAHAT]),
    row(
        Setting::EnemyPoe,
        Air,
        &[actor::ENEMY_POE, actor::ENEMY_POE_HYRULE],
    ),
    row(Setting::EnemyBiri, Air, &[actor::ENEMY_BIRI]),
    row(Setting::EnemyBari, Air, &[actor::ENEMY_BARI]),
    row(Setting::EnemySkulltula, Wall, &[actor::ENEMY_SKULLTULA]),
    row(
        Setting::EnemySkullwalltula,
        Wall,
        &[actor::ENEMY_SKULLWALLTULA],
    ),
    row(Setting::EnemyOctorok, Water, &[actor::ENEMY_OCTOROK]),
    row(
        Setting::EnemyStinger,
        Water,
        &[actor::ENEMY_STINGER_UNDER_WATER],
    ),
    row(Setting::EnemyShellBlade, Water, &[actor::ENEMY_SHELL_BLADE]),
];

/// The family whose toggle is `id`.
pub fn family(id: Setting) -> Option<&'static Family> {
    FAMILIES.iter().find(|f| f.id == id)
}

/// The family kind `gyaml` belongs to.
fn family_of(gyaml: &str) -> Option<&'static Family> {
    FAMILIES
        .iter()
        .find(|f| f.kinds.iter().any(|k| ***k == *gyaml))
}

/// Where the kind `gyaml` lives, if it takes part in the draw.
pub fn habitat(gyaml: &str) -> Option<Habitat> {
    family_of(gyaml).map(|f| f.habitat)
}

/// Whether placements of kind `gyaml` take part in the draw.
pub fn shuffles(gyaml: &str) -> bool {
    family_of(gyaml).is_some()
}

/// Whether the kind whose name hashes to `hash` takes part in the draw.
pub fn shuffles_hash(hash: u32) -> bool {
    static HASHES: LazyLock<HashSet<u32>> = LazyLock::new(|| {
        (FAMILIES.iter().flat_map(|f| f.kinds.iter()))
            .map(murmur3)
            .collect()
    });
    HASHES.contains(&hash)
}

/// What a seed draws: each changed placement's new kind, by Hash.
pub type EnemyMap = BTreeMap<u64, String>;

/// An enemy placement that takes part in the draw.
pub struct Placed {
    /// Its kind, as the game places it.
    pub kind: String,
    /// The area it's placed in.
    pub area: AreaName,
    /// Its dungeon room (`DefaultDungeonRoomIndex`), in a dungeon.
    pub room: Option<u32>,
}

/// What the draw and logic read of the dump, read once.
pub struct Dump {
    /// Every placement of a kind in [`FAMILIES`], by Hash. A placement both
    /// age maps hold is one entry.
    pub placed: BTreeMap<u64, Placed>,
    /// The kind of every enemy the draw leaves alone, by Hash: logic asks
    /// to defeat those too.
    pub fixed: HashMap<u64, String>,
    /// Each chest whose gate reads the deaths of some of them, with those.
    pub chests: HashMap<u64, Vec<u64>>,
}

impl Dump {
    pub fn of(romfs: &Romfs) -> Result<Arc<Self>> {
        static KEPT: PerDump<Arc<Dump>> = PerDump::new();
        KEPT.get(romfs, || Self::read(romfs).map(Arc::new))
    }

    fn read(romfs: &Romfs) -> Result<Self> {
        let mut placed = BTreeMap::new();
        let mut fixed = HashMap::new();
        for (rel, doc) in bancs(romfs)? {
            let area = AreaName::of(area_of(&rel));
            for a in actors(&doc?.root)? {
                let (Some(hash), Some(kind)) = (hash_of(a), str_field(a, GYAML)) else {
                    continue;
                };
                if !shuffles(kind) {
                    if kind.starts_with(ENEMY) {
                        fixed.insert(hash, kind.to_owned());
                    }
                    continue;
                }
                let room = room_of(a);
                let at = Placed {
                    kind: kind.to_owned(),
                    area,
                    room,
                };
                placed.entry(hash).or_insert(at);
            }
        }
        let mut chests: HashMap<u64, Vec<u64>> = HashMap::new();
        for g in crate::gates::trace(romfs)?.iter() {
            let foes = (g.expr.foes().into_iter()).filter(|h| placed.contains_key(h));
            chests.entry(g.hash).or_default().extend(foes);
        }
        chests.retain(|_, foes| !foes.is_empty());
        Ok(Self {
            placed,
            fixed,
            chests,
        })
    }

    /// The kind the game places at `hash`, if it's an enemy.
    pub fn kind(&self, hash: u64) -> Option<&str> {
        let placed = self.placed.get(&hash).map(|p| &p.kind);
        placed.or_else(|| self.fixed.get(&hash)).map(String::as_str)
    }
}

/// The settings the draw reads.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draw {
    pub enemies: Enemies,
    pub odds: EnemyOdds,
    /// The families left on, by id.
    pub kinds: Vec<Setting>,
    /// Whether the enemies over water hold checks, and so keep their kinds
    /// ([`over_water`]).
    pub water_checks: bool,
    pub seed: u64,
}

impl Draw {
    pub fn of(new_game: &NewGame) -> Self {
        Self {
            enemies: new_game.enemies,
            odds: new_game.enemy_odds,
            kinds: new_game.enemy_kinds(),
            water_checks: new_game.on.has(Setting::EnemyDropsSmall),
            seed: new_game.seed,
        }
    }

    /// The seed's draw: empty unless enemies shuffle.
    pub fn draw(&self, dump: &Dump) -> EnemyMap {
        let mut out = EnemyMap::new();
        if self.enemies != Enemies::Shuffled {
            return out;
        }
        let mut counts: HashMap<&str, u64> = HashMap::new();
        for p in dump.placed.values() {
            *counts.entry(&p.kind).or_default() += 1;
        }
        let on: Vec<&Family> = (FAMILIES.iter())
            .filter(|f| self.kinds.contains(&f.id))
            .collect();
        // Its own stream, so the draw doesn't move with the item settings.
        let mut rng = Rng::new(self.seed ^ SALT);
        for (hash, p) in &dump.placed {
            let class = family_of(&p.kind).expect("a placed kind").habitat.class();
            let fits: Vec<&Family> = (on.iter().copied())
                .filter(|f| f.habitat.class() == class)
                .collect();
            let drawn = match self.odds {
                EnemyOdds::Weighted => {
                    let weighed = (fits.iter().flat_map(|f| f.kinds.iter()))
                        .map(|k| (k.get(), counts.get(k.get()).copied().unwrap_or(0)));
                    pick(&mut rng, weighed.collect())
                }
                EnemyOdds::Uniform => {
                    let families = fits.iter().map(|f| (*f, 1)).collect();
                    pick(&mut rng, families).and_then(|f| {
                        let kinds = f.kinds.iter().map(|k| (k.get(), 1)).collect();
                        pick(&mut rng, kinds)
                    })
                }
            };
            // The roll is made either way, so no other spot's draw moves.
            if self.water_checks && over_water::holds(*hash) {
                continue;
            }
            // A spot no kind left on fits keeps its own.
            if let Some(kind) = drawn.filter(|k| *k != p.kind) {
                out.insert(*hash, kind.to_owned());
            }
        }
        out
    }
}

/// `new_game`'s draw, from the dump's placements.
pub fn draw(romfs: &Romfs, new_game: &NewGame) -> Result<EnemyMap> {
    Ok(Draw::of(new_game).draw(&*Dump::of(romfs)?))
}

/// Mixed into the seed for the draw's stream.
const SALT: u64 = 0x0065_6e65_6d69_6573;

/// One of `items`, each as likely as its weight, or none when they weigh
/// nothing.
fn pick<T: Copy>(rng: &mut Rng, items: Vec<(T, u64)>) -> Option<T> {
    let total: u64 = items.iter().map(|(_, w)| w).sum();
    if total == 0 {
        return None;
    }
    let mut at = rng.below(total);
    for (item, w) in items {
        if at < w {
            return Some(item);
        }
        at -= w;
    }
    unreachable!("the roll is below the total")
}

/// What logic's `defeat` reads: the kind standing at each placement once
/// the seed has drawn, and what each chest's gate waits on.
pub struct Defeats {
    dump: Arc<Dump>,
    drawn: EnemyMap,
}

impl Defeats {
    pub fn new(dump: Arc<Dump>, draw: &Draw) -> Self {
        let drawn = draw.draw(&dump);
        Self { dump, drawn }
    }

    /// The kind at placement `hash` on this seed, if it's an enemy.
    pub fn kind(&self, hash: u64) -> Option<&str> {
        let drawn = self.drawn.get(&hash).map(String::as_str);
        drawn.or_else(|| self.dump.kind(hash))
    }

    /// Whether placement `hash` holds the kind the game puts there, if it's
    /// an enemy.
    pub fn own(&self, hash: u64) -> Option<bool> {
        let own = self.dump.kind(hash)?;
        Some(self.kind(hash) == Some(own))
    }

    /// The placements chest `hash`'s gate waits on to die.
    pub fn chest(&self, hash: u64) -> Option<&[u64]> {
        self.dump.chests.get(&hash).map(Vec::as_slice)
    }
}

#[cfg(test)]
mod tests {
    use crate::holders::pickups::foes;
    use oot_api::Ability;
    use std::collections::BTreeSet;

    use super::*;
    use crate::foes::soul_of;
    use crate::known::{MapName, map};
    use crate::rules::kinds::Sets;
    use crate::rules::rooms::Entry;
    use crate::rules::{Book, Ctx, Expr, NEVER, Need, flag_named};
    use crate::settings::ENEMY_KINDS;
    use crate::world::{Era, eras_of};

    fn every_family() -> Vec<Setting> {
        FAMILIES.iter().map(|f| f.id).collect()
    }

    fn shuffled(odds: EnemyOdds, seed: u64) -> Draw {
        Draw {
            enemies: Enemies::Shuffled,
            odds,
            kinds: every_family(),
            water_checks: false,
            seed,
        }
    }

    /// Whatever the draw stands where an enemy holds a check has a marked
    /// copy, an item for the pool and a group of its own.
    #[test]
    fn every_kind_drawn_can_hold_a_check() {
        for kind in FAMILIES.iter().flat_map(|f| f.kinds) {
            assert!(foes::is_foe(kind.get()), "{kind}");
        }
    }

    #[test]
    fn every_enemy_kind_setting_has_its_family() {
        assert_eq!(every_family(), ENEMY_KINDS.map(|(id, _)| id));
    }

    fn class(kind: &str) -> u8 {
        family_of(kind).expect("a pool kind").habitat.class()
    }

    #[test]
    fn every_pool_kind_has_a_defeat_row() {
        needs_names!();
        let book = Book::built_in().unwrap();
        for kind in FAMILIES.iter().flat_map(|f| f.kinds) {
            let hash = murmur3(kind);
            let row = (book.kinds.iter().find(|r| r.hash == hash))
                .unwrap_or_else(|| panic!("{} has no kinds row", kind.get()));
            assert_eq!(row.sets, Sets::Defeat, "{}", kind.get());
        }
    }

    /// The word for beating a kind the draw may move is its row's alone: a
    /// rule asks to `defeat` the enemy by its placement, so it reads
    /// whichever kind the seed put there.
    #[test]
    fn no_rule_names_a_kind_the_draw_may_move() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let kinds: Vec<u32> = (FAMILIES.iter().flat_map(|f| f.kinds))
            .map(murmur3)
            .collect();
        let rows = book.kinds.iter().filter(|r| kinds.contains(&r.hash));
        let beats = |w: &&str| w.starts_with("kill-") || w.starts_with("beat-");
        let words: BTreeSet<&str> = rows.flat_map(|r| r.expr.words().filter(beats)).collect();
        assert!(!words.is_empty());
        let mut found: Vec<String> = Vec::new();
        let mut look = |at: String, e: &Expr| {
            let named = e.words().find(|w| words.contains(w));
            if let Some(word) = named.filter(|_| !e.words().any(|w| w == NEVER)) {
                found.push(format!("{at}: {word}"));
            }
        };
        for room in &book.rooms {
            let at = |key: String| format!("{} {key}", room.leaf);
            let file = &room.file;
            (file.link.iter()).for_each(|l| look(at(l.key()), &l.expr));
            (file.check.iter()).for_each(|c| look(at(c.key()), &c.expr));
            (file.flag.iter()).for_each(|f| look(at(f.key()), &f.expr));
            (file.rupee.iter()).for_each(|r| look(at(r.key()), &r.expr));
        }
        assert!(found.is_empty(), "these name a kind: {found:#?}");
    }

    #[test]
    fn the_draw_repeats_and_keeps_each_habitat() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dump = Dump::of(&romfs).unwrap();
        for kind in FAMILIES.iter().flat_map(|f| f.kinds) {
            let placed = dump.placed.values().any(|p| p.kind == ***kind);
            assert!(placed, "the game places no {}", kind.get());
        }
        for odds in [EnemyOdds::Weighted, EnemyOdds::Uniform] {
            let draw = shuffled(odds, 7);
            let drawn = draw.draw(&dump);
            assert_eq!(drawn, draw.draw(&dump), "{odds:?}");
            assert_ne!(drawn, shuffled(odds, 8).draw(&dump), "{odds:?}");
            assert!(drawn.len() > dump.placed.len() / 2, "{odds:?}");
            for (hash, kind) in &drawn {
                assert_eq!(class(kind), class(&dump.placed[hash].kind), "{hash}");
            }
        }
        let off = Draw {
            enemies: Enemies::Vanilla,
            ..shuffled(EnemyOdds::Weighted, 7)
        };
        assert!(off.draw(&dump).is_empty());
    }

    /// With Small on, the enemies over water keep their kinds, and nothing
    /// else's draw moves.
    #[test]
    fn a_check_over_water_keeps_its_enemy() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dump = Dump::of(&romfs).unwrap();
        for odds in [EnemyOdds::Weighted, EnemyOdds::Uniform] {
            let mut free = shuffled(odds, 7).draw(&dump);
            let kept = Draw {
                water_checks: true,
                ..shuffled(odds, 7)
            };
            assert!(free.keys().any(|h| over_water::holds(*h)), "{odds:?}");
            free.retain(|h, _| !over_water::holds(*h));
            assert_eq!(kept.draw(&dump), free, "{odds:?}");
        }
    }

    #[test]
    fn a_habitat_with_every_kind_off_keeps_its_own() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dump = Dump::of(&romfs).unwrap();
        let ground = (FAMILIES.iter())
            .filter(|f| f.habitat == Habitat::Ground)
            .map(|f| f.id);
        let draw = Draw {
            kinds: ground.collect(),
            ..shuffled(EnemyOdds::Uniform, 7)
        };
        let drawn = draw.draw(&dump);
        assert!(!drawn.is_empty());
        assert!(drawn.iter().all(|(h, k)| {
            Some(family_of(k).unwrap().habitat) == Some(Habitat::Ground)
                && class(&dump.placed[h].kind) == Habitat::Ground.class()
        }));
    }

    #[test]
    fn weighted_odds_keep_each_kind_near_its_own_count() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dump = Dump::of(&romfs).unwrap();
        let drawn = shuffled(EnemyOdds::Weighted, 7).draw(&dump);
        let mut vanilla: HashMap<&str, u64> = HashMap::new();
        let mut after: HashMap<&str, u64> = HashMap::new();
        for (hash, p) in &dump.placed {
            *vanilla.entry(&p.kind).or_default() += 1;
            let now = drawn.get(hash).unwrap_or(&p.kind);
            *after.entry(now).or_default() += 1;
        }
        for (kind, was) in vanilla.into_iter().filter(|(_, n)| *n >= 40) {
            let now = after.get(kind).copied().unwrap_or(0);
            assert!(now * 2 > was && now < was * 2, "{kind}: {was} became {now}");
        }
    }

    /// Whether `expr` asks to beat its enemies: `defeat`, or a room flag
    /// whose own rule does.
    fn asks(expr: &Expr, flags: &HashMap<u32, bool>) -> bool {
        let set = |w: &str| flag_named(w).is_some_and(|h| flags.get(&h) == Some(&true));
        expr.words().any(|w| w.starts_with("defeat:") || set(w))
    }

    #[test]
    fn every_check_a_drawn_enemy_gates_asks_to_defeat_it() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dump = Dump::of(&romfs).unwrap();
        let book = Book::built_in().unwrap();
        let live = book.rooms.iter().filter(|r| r.live);
        let flags: HashMap<u32, bool> = (live.clone().flat_map(|r| &r.file.flag))
            .map(|f| (f.hash, !f.defeats.is_empty()))
            .collect();
        let rooms: HashMap<u64, &Expr> = (live.flat_map(|r| &r.file.check))
            .map(|c| (c.hash, &c.expr))
            .collect();
        assert!(!dump.chests.is_empty());
        let mut missing: Vec<String> = (dump.chests.keys())
            .filter_map(|h| {
                let (name, rule) = match rooms.get(h) {
                    Some(&rule) => (h.to_string(), rule),
                    None => match book.check(*h) {
                        Some(c) => (c.name.clone(), &c.needs),
                        None => return Some(format!("{h}: no rule")),
                    },
                };
                (!asks(rule, &flags)).then_some(name)
            })
            .collect();
        missing.sort();
        assert!(
            missing.is_empty(),
            "these don't ask to defeat their gate's enemies: {missing:#?}"
        );
    }

    /// What `word` needs where the seed drew `drawn`.
    fn resolved(book: &Book, word: &str, dump: &Arc<Dump>, drawn: EnemyMap) -> Result<Need> {
        let dump = dump.clone();
        let ctx = Ctx {
            defeats: Some(Arc::new(Defeats { dump, drawn })),
            ..Ctx::for_checks()
        };
        book.need(&Expr::Word(word.to_owned()), &ctx)
    }

    /// What beats each of `kinds`, by its row, and the soul that wakes it,
    /// all asked once.
    fn beating<'a>(book: &Book, kinds: impl IntoIterator<Item = &'a str>) -> Need {
        let mut rules: Vec<Expr> = Vec::new();
        for kind in kinds {
            let hash = murmur3(kind);
            let row = book.kinds.iter().find(|k| k.hash == hash).unwrap();
            let soul = soul_of(kind).map(|s| Expr::Word(s.word.word().to_owned()));
            let asked = [Some(row.expr.clone()), soul].into_iter().flatten();
            for rule in asked {
                if !rules.contains(&rule) {
                    rules.push(rule);
                }
            }
        }
        book.need(&Expr::All(rules), &Ctx::for_checks()).unwrap()
    }

    const KNUCKLE: &ActorName = actor::ENEMY_IRON_KNUCKLE_SILVER;

    #[test]
    fn defeat_asks_for_what_beats_the_kind_drawn() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = Book::built_in().unwrap();
        let dump = Dump::of(&romfs).unwrap();
        let kinds = |foes: &[u64]| -> BTreeSet<String> {
            (foes.iter())
                .map(|f| dump.kind(*f).unwrap().to_owned())
                .collect()
        };
        let rooms = (book.rooms.iter()).filter(|r| eras_of(&r.node) == Era::BOTH);
        let flag = (rooms.flat_map(|r| &r.file.flag))
            .find(|f| kinds(&f.defeats).len() == 2)
            .expect("a room flag two kinds set");
        let word = format!("defeat:#{:08x}", flag.hash);
        let resolve = |drawn| resolved(book, &word, &dump, drawn).unwrap();
        let own = flag.defeats.iter().map(|f| dump.kind(*f).unwrap());
        assert_eq!(resolve(EnemyMap::new()), beating(book, own));
        let drawn = (flag.defeats.iter()).map(|h| (*h, KNUCKLE.to_string()));
        assert_eq!(resolve(drawn.collect()), beating(book, [KNUCKLE.get()]));
        // Unread, as tools and the load check have it, it's always met.
        let word = Expr::Word(word);
        assert_eq!(book.need(&word, &Ctx::for_checks()).unwrap(), Need::Always);
    }

    /// An enemy in the way, by its placement: the kind drawn there, or its
    /// own where it stays as the game has it.
    #[test]
    fn defeat_names_an_enemy_by_its_placement() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = Book::built_in().unwrap();
        let dump = Dump::of(&romfs).unwrap();
        let ask = |hash: u64, drawn| resolved(book, &format!("defeat:{hash}"), &dump, drawn);
        let one = |kind: &ActorName| beating(book, [kind.get()]);
        let (&skulltula, _) = (dump.placed.iter())
            .find(|(_, p)| p.kind == ***actor::ENEMY_SKULLTULA)
            .unwrap();
        let vanilla = ask(skulltula, EnemyMap::new()).unwrap();
        assert_eq!(vanilla, one(actor::ENEMY_SKULLTULA));
        let drawn = EnemyMap::from([(skulltula, KNUCKLE.to_string())]);
        assert_eq!(ask(skulltula, drawn).unwrap(), one(KNUCKLE));
        let (&hand, _) = (dump.fixed.iter())
            .find(|(_, k)| **k == ***actor::ENEMY_DEAD_HAND)
            .unwrap();
        let hand = ask(hand, EnemyMap::new()).unwrap();
        assert_eq!(hand, one(actor::ENEMY_DEAD_HAND));
        assert!(ask(1, EnemyMap::new()).is_err(), "no enemy is placed there");
    }

    /// A way that works on one kind alone closes once another is drawn.
    #[test]
    fn own_is_met_while_the_game_s_kind_stands_there() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = Book::built_in().unwrap();
        let dump = Dump::of(&romfs).unwrap();
        let ask = |hash: u64, drawn| resolved(book, &format!("own:{hash}"), &dump, drawn);
        let (&skulltula, _) = (dump.placed.iter())
            .find(|(_, p)| p.kind == ***actor::ENEMY_SKULLTULA)
            .unwrap();
        // Its soul, since a statue does nothing.
        let soul = book.resolve(Ability::SoulSkulltula, &Ctx::for_checks());
        assert_eq!(ask(skulltula, EnemyMap::new()).unwrap(), soul.unwrap());
        let drawn = EnemyMap::from([(skulltula, KNUCKLE.to_string())]);
        assert_eq!(ask(skulltula, drawn).unwrap(), Need::Never);
        assert!(ask(1, EnemyMap::new()).is_err(), "no enemy is placed there");
    }

    /// An area's two maps set one flag from their own enemies: each age
    /// asks to beat the ones it meets.
    #[test]
    fn each_age_defeats_its_own_map_s_enemies() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = Book::built_in().unwrap();
        let dump = Dump::of(&romfs).unwrap();
        let set = |map: &MapName| {
            let room = book.rooms.iter().find(|r| r.node == ***map).unwrap();
            room.file.flag.iter().filter(|f| !f.defeats.is_empty())
        };
        let child = (set(map::GRAVEYARD_CHILD))
            .find(|f| set(map::GRAVEYARD_ADULT).any(|a| a.hash == f.hash))
            .expect("a flag both maps' enemies set");
        let drawn = (child.defeats.iter()).map(|h| (*h, KNUCKLE.to_string()));
        let word = format!("defeat:#{:08x}", child.hash);
        let need = resolved(book, &word, &dump, drawn.collect()).unwrap();
        for (era, kind) in [(Era::Child, KNUCKLE), (Era::Adult, actor::ENEMY_KEESE)] {
            assert_eq!(need.in_era(era), beating(book, [kind.get()]).in_era(era));
        }
    }

    /// The Dream World's Wolfos wait for one beaten: any room flag a Wolfos
    /// sets where this seed drew it, and never once none is drawn.
    #[test]
    fn beaten_asks_for_a_flag_the_kind_drawn_sets() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = Book::built_in().unwrap();
        let dump = Dump::of(&romfs).unwrap();
        let beaten = |enemy: &str, drawn: EnemyMap| {
            let defeats = Defeats {
                dump: dump.clone(),
                drawn,
            };
            let ctx = Ctx {
                defeats: Some(Arc::new(defeats)),
                ..Ctx::for_checks()
            };
            book.need(&Expr::Word(format!("beaten:{enemy}")), &ctx)
        };
        let resolve = |drawn| beaten("wolfos", drawn).unwrap();
        let live = book.rooms.iter().filter(|r| r.live);
        let flags: Vec<_> = live.flat_map(|r| &r.file.flag).collect();
        let wolfos = actor::ENEMY_WOLFOS.get();
        let set = |foe: &dyn Fn(&u64) -> bool| {
            let set = flags.iter().filter(|f| f.defeats.iter().any(foe));
            let set: std::collections::BTreeSet<_> = set.map(|f| f.hash).collect();
            Need::Any(
                set.into_iter()
                    .map(|h| Need::Flag(format!("#{h:08x}")))
                    .collect(),
            )
        };
        let vanilla = set(&|foe| dump.kind(*foe) == Some(wolfos));
        assert_ne!(vanilla, Need::Any(Vec::new()), "no room flag asks a Wolfos");
        assert_eq!(resolve(EnemyMap::new()), vanilla);

        // Every enemy a flag asks drawn as another kind, then one as a Wolfos.
        let foes = || flags.iter().flat_map(|f| f.defeats.iter().copied());
        let knuckle = String::from(actor::ENEMY_IRON_KNUCKLE_SILVER.get());
        let mut drawn: EnemyMap = foes().map(|h| (h, knuckle.clone())).collect();
        assert_eq!(resolve(drawn.clone()), Need::Never);
        let one = foes().next().unwrap();
        drawn.insert(one, wolfos.into());
        assert_eq!(resolve(drawn), set(&|foe| *foe == one));

        assert!(beaten("fakefoe", EnemyMap::new()).is_err());
        // Unread, as tools and the load check have it, it's always met.
        let word = Expr::Word("beaten:wolfos".into());
        assert_eq!(book.need(&word, &Ctx::for_checks()).unwrap(), Need::Always);
    }
}
