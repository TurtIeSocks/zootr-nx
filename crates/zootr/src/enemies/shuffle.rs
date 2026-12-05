//! Shuffled enemies: each enemy placement of a kind in [`FAMILIES`] draws
//! a kind of its habitat from the seed, and the seed's maps carry it as the
//! placement's `Gyaml`. Its Hash, links and params stay, so a gate that
//! reads the placement's death still fires (spike, `enemy-spawn-hook.md`).
//! Spec: enemy randomizer (2026-12-02).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, LazyLock};

use anyhow::{Context, Result};
use ounce_formats::{Byml, Romfs, murmur3};

use crate::checks::{
    DYNAMIC, GYAML, TRANSLATE, actors, actors_mut, banc_files, hash_of, load_bancs, str_field,
};
use crate::known::{self, Name, actor, field};
use crate::per_dump::PerDump;
use crate::rng::Rng;
use crate::settings::{Enemies, EnemyOdds, NewGame};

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
    /// Its toggle's id, less [`TOGGLE`].
    pub id: &'static str,
    pub label: &'static str,
    pub habitat: Habitat,
    pub kinds: &'static [&'static Name],
}

impl Family {
    /// Its toggle's id.
    pub fn toggle(&self) -> String {
        format!("{TOGGLE}{}", self.id)
    }
}

/// How each family's toggle id starts.
const TOGGLE: &str = "enemy-";

const fn row(
    id: &'static str,
    label: &'static str,
    habitat: Habitat,
    kinds: &'static [&'static Name],
) -> Family {
    Family {
        id,
        label,
        habitat,
        kinds,
    }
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
/// Played on a slot, two more stay out: the Lizalfos miniboss, which
/// fights in a pair leaping between its room's platforms and stood still
/// alone, and the Wallmaster, whose drop names its dungeon's return to the
/// entrance and never came abroad.
pub const FAMILIES: [Family; 37] = [
    row(
        "stalfos",
        "Stalfos",
        Ground,
        &[actor::ENEMY_STALFOS, actor::ENEMY_STALFOS_WEAK],
    ),
    row("redead", "ReDead", Ground, &[actor::ENEMY_RE_DEAD]),
    row("gibdo", "Gibdo", Ground, &[actor::ENEMY_GIBDO]),
    row(
        "wolfos",
        "Wolfos",
        Ground,
        &[actor::ENEMY_WOLFOS, actor::ENEMY_WOLFOS_WHITE],
    ),
    row(
        "moblin",
        "Moblin",
        Ground,
        &[actor::ENEMY_MOBLIN, actor::ENEMY_MOBLIN_CLUB],
    ),
    row("dodongo", "Dodongo", Ground, &[actor::ENEMY_DODONGO]),
    row(
        "baby-dodongo",
        "Baby Dodongo",
        Ground,
        &[actor::ENEMY_BABY_DODONGO],
    ),
    row("dinolfos", "Dinolfos", Ground, &[actor::ENEMY_DINOLFOS]),
    row("lizalfos", "Lizalfos", Ground, &[actor::ENEMY_LIZALFOS]),
    row(
        "iron-knuckle",
        "Iron Knuckle",
        Ground,
        &[
            actor::ENEMY_IRON_KNUCKLE_SILVER,
            actor::ENEMY_IRON_KNUCKLE_WHITE,
            actor::ENEMY_IRON_KNUCKLE_BLACK,
        ],
    ),
    row(
        "dark-link",
        "Dark Link",
        Ground,
        &[actor::ENEMY_MIDDLE_BOSS_DARK_LINK],
    ),
    row(
        "flare-dancer",
        "Flare Dancer",
        Ground,
        &[actor::ENEMY_MIDDLE_BOSS_FLARE_DANCER],
    ),
    row("like-like", "Like Like", Ground, &[actor::ENEMY_LIKE_LIKE]),
    row(
        "floormaster",
        "Floormaster",
        Ground,
        &[actor::ENEMY_FLOORMASTER],
    ),
    row("armos", "Armos", Ground, &[actor::ENEMY_AMOS]),
    row("anubis", "Anubis", Ground, &[actor::ENEMY_ANUBIS]),
    row("beamos", "Beamos", Ground, &[actor::ENEMY_BEAMOS]),
    row(
        "freezard",
        "Freezard",
        Ground,
        &[actor::ENEMY_FREEZARD, actor::ENEMY_FREEZARD_FIXED],
    ),
    row("leever", "Leever", Ground, &[actor::ENEMY_LEEVER_FIXED]),
    row(
        "tektite",
        "Tektite",
        Ground,
        &[actor::ENEMY_TEKTITE_RED, actor::ENEMY_TEKTITE_BLUE],
    ),
    row(
        "deku-baba",
        "Deku Baba",
        Ground,
        &[actor::ENEMY_DEKUBABA, actor::ENEMY_DEKUBABA_WITHERED],
    ),
    row(
        "torch-slug",
        "Torch Slug",
        Ground,
        &[actor::ENEMY_TORCH_SLUG],
    ),
    row(
        "tailpasaran",
        "Tailpasaran",
        Ground,
        &[actor::ENEMY_TAILPASARAN],
    ),
    row("spike", "Spike", Ground, &[actor::ENEMY_SPIKE]),
    row(
        "keese",
        "Keese",
        Air,
        &[
            actor::ENEMY_KEESE,
            actor::ENEMY_KEESE_FIRE,
            actor::ENEMY_KEESE_ICE,
        ],
    ),
    row("guay", "Guay", Air, &[actor::ENEMY_GUAY_FIXED]),
    row(
        "bubble",
        "Bubble",
        Air,
        &[
            actor::ENEMY_BUBBLE_RED,
            actor::ENEMY_BUBBLE_BLUE,
            actor::ENEMY_BUBBLE_GREEN,
            actor::ENEMY_BUBBLE_WHITE,
        ],
    ),
    row("shabom", "Shabom", Air, &[actor::ENEMY_SHABOM]),
    row("peahat", "Peahat", Air, &[actor::ENEMY_PEAHAT]),
    row(
        "poe",
        "Poe",
        Air,
        &[actor::ENEMY_POE, actor::ENEMY_POE_HYRULE],
    ),
    row("biri", "Biri", Air, &[actor::ENEMY_BIRI]),
    row("bari", "Bari", Air, &[actor::ENEMY_BARI]),
    row("skulltula", "Skulltula", Wall, &[actor::ENEMY_SKULLTULA]),
    row(
        "skullwalltula",
        "Skullwalltula",
        Wall,
        &[actor::ENEMY_SKULLWALLTULA],
    ),
    row("octorok", "Octorok", Water, &[actor::ENEMY_OCTOROK]),
    row(
        "stinger",
        "Stinger",
        Water,
        &[actor::ENEMY_STINGER_UNDER_WATER],
    ),
    row(
        "shell-blade",
        "Shell Blade",
        Water,
        &[actor::ENEMY_SHELL_BLADE],
    ),
];

/// The family whose toggle is `id`.
pub fn family(id: &str) -> Option<&'static Family> {
    let id = id.strip_prefix(TOGGLE)?;
    FAMILIES.iter().find(|f| f.id == id)
}

/// The family kind `gyaml` belongs to.
fn family_of(gyaml: &str) -> Option<&'static Family> {
    FAMILIES
        .iter()
        .find(|f| f.kinds.iter().any(|k| ***k == *gyaml))
}

/// Whether placements of kind `gyaml` take part in the draw.
pub fn shuffles(gyaml: &str) -> bool {
    family_of(gyaml).is_some()
}

/// Whether the kind whose name hashes to `hash` takes part in the draw.
pub fn shuffles_hash(hash: u32) -> bool {
    static HASHES: LazyLock<HashSet<u32>> = LazyLock::new(|| {
        (FAMILIES.iter().flat_map(|f| f.kinds.iter()))
            .map(|k| murmur3(k.as_bytes()))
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
    /// The map folder it's placed in, like `ShadowTemple`.
    pub map: String,
    /// Its dungeon room (`DefaultDungeonRoomIndex`), in a dungeon.
    pub room: Option<u32>,
}

/// What the draw and logic read of the dump, read once.
pub struct Dump {
    /// Every placement of a kind in [`FAMILIES`], by Hash. A placement both
    /// age maps hold is one entry.
    pub placed: BTreeMap<u64, Placed>,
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
        for (rel, doc) in load_bancs(romfs, banc_files(romfs)?) {
            let map = rel.split('/').nth(1).unwrap_or_default().to_owned();
            for a in actors(&doc?.root)? {
                let (Some(hash), Some(kind)) = (hash_of(a), str_field(a, GYAML)) else {
                    continue;
                };
                if !shuffles(kind) {
                    continue;
                }
                let room = (a.as_map().ok()).and_then(|m| {
                    m.get(DYNAMIC)?
                        .as_map()
                        .ok()?
                        .get(ROOM)?
                        .as_int::<u32>()
                        .ok()
                });
                let at = Placed {
                    kind: kind.to_owned(),
                    map: map.clone(),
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
        Ok(Self { placed, chests })
    }
}

/// A placement's dungeon room, in its params.
const ROOM: &str = "DefaultDungeonRoomIndex";

/// The settings the draw reads.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draw {
    pub enemies: Enemies,
    pub odds: EnemyOdds,
    /// The families left on, by id.
    pub kinds: Vec<&'static str>,
    pub seed: u64,
}

impl Draw {
    pub fn of(new_game: &NewGame) -> Self {
        Self {
            enemies: new_game.enemies,
            odds: new_game.enemy_odds,
            kinds: new_game.enemy_kinds.clone(),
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
                        .map(|k| (&***k, counts.get(&***k).copied().unwrap_or(0)));
                    pick(&mut rng, weighed.collect())
                }
                EnemyOdds::Uniform => {
                    let families = fits.iter().map(|f| (*f, 1)).collect();
                    pick(&mut rng, families).and_then(|f| {
                        let kinds = f.kinds.iter().map(|k| (&***k, 1)).collect();
                        pick(&mut rng, kinds)
                    })
                }
            };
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

    /// The kind at placement `hash` on this seed, if it takes part.
    pub fn kind(&self, hash: u64) -> Option<&str> {
        (self.drawn.get(&hash))
            .or_else(|| Some(&self.dump.placed.get(&hash)?.kind))
            .map(String::as_str)
    }

    /// The placements chest `hash`'s gate waits on to die.
    pub fn chest(&self, hash: u64) -> Option<&[u64]> {
        self.dump.chests.get(&hash).map(Vec::as_slice)
    }
}

/// Give each placement in `root` the kind `drawn` holds for it. Returns
/// the hashes changed.
pub fn place(root: &mut Byml, drawn: &EnemyMap) -> Result<Vec<u64>> {
    let mut changed = Vec::new();
    if drawn.is_empty() {
        return Ok(changed);
    }
    let mut anchors = Vec::new();
    for a in actors_mut(root)? {
        let Some((hash, kind)) = hash_of(a).and_then(|h| Some((h, drawn.get(&h)?))) else {
            continue;
        };
        a.as_mut_map()?
            .insert(GYAML.into(), Byml::String(kind.as_str().into()));
        if **actor::ENEMY_MIDDLE_BOSS_FLARE_DANCER == *kind {
            anchors.push(anchor(a, hash)?);
        }
        changed.push(hash);
    }
    if let Some(list) = root.as_mut_map()?.get_mut("Actors") {
        list.as_mut_array()?.extend(anchors);
    }
    Ok(changed)
}

/// The spot a Flare Dancer drawn at `dancer` (placement `hash`) lands on
/// as it starts its fight, linked from it: it stands dormant without one.
/// Every Flare Dancer the game places links one.
fn anchor(dancer: &mut Byml, hash: u64) -> Result<Byml> {
    let at = known::hash(&format!("enemies/anchor/{hash}"));
    let name = |n: &Name| Byml::String(n.to_string().into());
    let map = dancer.as_mut_map()?;
    let link = Byml::from_iter([
        ("Dst", Byml::U64(at)),
        ("Gyaml", name(field::REFERENCE)),
        ("Name", name(field::REFERENCE)),
        ("Src", Byml::U64(hash)),
    ]);
    match map.get_mut("Links") {
        Some(links) => links.as_mut_array()?.push(link),
        None => {
            map.insert("Links".into(), Byml::from(vec![link]));
        }
    }
    let translate = (map.get(TRANSLATE).cloned()).context("an enemy placed nowhere")?;
    Ok(Byml::from_iter([
        (GYAML, name(field::DESTINATION_ANCHOR)),
        ("Hash", Byml::U64(at)),
        ("Name", name(field::FIRST_JUMP_TARGET_POS)),
        (
            "Phive",
            Byml::from_iter([("Placement", Byml::from_iter([("ID", Byml::U64(at))]))]),
        ),
        (TRANSLATE, translate),
    ]))
}

/// The spoiler's section: each swap by area and room, with its Hash.
pub fn spoiler(dump: &Dump, drawn: &EnemyMap) -> Result<String> {
    if drawn.is_empty() {
        return Ok(String::new());
    }
    let book = crate::rules::Book::load()?;
    let named = |kind: &str| {
        let words = crate::tools::words(kind);
        words.strip_prefix("Enemy ").unwrap_or(&words).to_owned()
    };
    let mut lines: Vec<(String, String)> = (drawn.iter())
        .filter_map(|(hash, kind)| {
            let p = dump.placed.get(hash)?;
            let area = crate::tools::words(&p.map);
            let folder = crate::rules::rooms::folder(&p.map);
            let room = (p.room).and_then(|r| {
                let room =
                    (book.rooms.iter()).find(|room| room.folder == folder && room.file.room == r);
                room.map(|room| room.file.name.clone())
            });
            let place = match room {
                Some(room) => format!("{area}, {room}"),
                None => area,
            };
            let swap = format!("{} → {} ({hash})", named(&p.kind), named(kind));
            Some((place, swap))
        })
        .collect();
    lines.sort();
    let body: String = lines
        .into_iter()
        .map(|(place, swap)| format!("  {place}: {swap}\n"))
        .collect();
    Ok(format!("\nEnemies\n{body}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::kinds::Sets;
    use crate::rules::{Book, Ctx, Expr, Need, flag_hash};

    fn every_family() -> Vec<&'static str> {
        FAMILIES.iter().map(|f| f.id).collect()
    }

    fn shuffled(odds: EnemyOdds, seed: u64) -> Draw {
        Draw {
            enemies: Enemies::Shuffled,
            odds,
            kinds: every_family(),
            seed,
        }
    }

    fn class(kind: &str) -> u8 {
        family_of(kind).expect("a pool kind").habitat.class()
    }

    #[test]
    fn every_pool_kind_has_a_defeat_row() {
        needs_names!();
        let book = Book::load().unwrap();
        for kind in FAMILIES.iter().flat_map(|f| f.kinds) {
            let hash = murmur3(kind.as_bytes());
            let row = (book.kinds.iter().find(|r| r.hash == hash))
                .unwrap_or_else(|| panic!("{} has no kinds row", &***kind));
            assert_eq!(row.sets, Sets::Defeat, "{}", &***kind);
        }
    }

    #[test]
    fn the_draw_repeats_and_keeps_each_habitat() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dump = Dump::of(&romfs).unwrap();
        for kind in FAMILIES.iter().flat_map(|f| f.kinds) {
            let placed = dump.placed.values().any(|p| p.kind == ***kind);
            assert!(placed, "the game places no {}", &***kind);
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

    #[test]
    fn placing_changes_only_the_kind() {
        needs_names!();
        let at = |hash: u64, kind: &str| {
            Byml::from_iter([
                ("Hash", Byml::from(hash)),
                (GYAML, kind.into()),
                ("Dynamic", Byml::from_iter([(ROOM, Byml::from(4u32))])),
            ])
        };
        let gibdo = &**actor::ENEMY_GIBDO;
        let mut root = Byml::from_iter([("Actors", Byml::from(vec![at(1, gibdo), at(2, gibdo)]))]);
        let knuckle = String::from(&**actor::ENEMY_IRON_KNUCKLE_SILVER);
        let drawn = EnemyMap::from([(2, knuckle.clone())]);
        assert_eq!(place(&mut root, &drawn).unwrap(), [2]);
        let mut want =
            Byml::from_iter([("Actors", Byml::from(vec![at(1, gibdo), at(2, &knuckle)]))]);
        assert_eq!(root, want);
        assert!(place(&mut want, &EnemyMap::new()).unwrap().is_empty());
    }

    #[test]
    fn a_drawn_flare_dancer_links_a_spot_to_land_on() {
        needs_names!();
        let spot = Byml::from(vec![
            Byml::from(1.0f32),
            Byml::from(2.0f32),
            Byml::from(3.0f32),
        ]);
        let tektite = Byml::from_iter([
            ("Hash", Byml::U64(5)),
            (GYAML, (&**actor::ENEMY_GIBDO).into()),
            (TRANSLATE, spot.clone()),
        ]);
        let mut root = Byml::from_iter([("Actors", Byml::from(vec![tektite]))]);
        let dancer = String::from(&**actor::ENEMY_MIDDLE_BOSS_FLARE_DANCER);
        assert_eq!(
            place(&mut root, &EnemyMap::from([(5, dancer)])).unwrap(),
            [5]
        );
        let list = actors(&root).unwrap();
        let [placed, anchor] = list else {
            panic!("{} actors", list.len())
        };
        assert_eq!(str_field(anchor, GYAML), Some(&**field::DESTINATION_ANCHOR));
        assert_eq!(
            str_field(anchor, "Name"),
            Some(&**field::FIRST_JUMP_TARGET_POS)
        );
        assert_eq!(anchor.as_map().unwrap()[TRANSLATE], spot);
        let links = placed.as_map().unwrap()["Links"].as_array().unwrap();
        let dst = links[0].as_map().unwrap()["Dst"].as_int::<u64>().unwrap();
        assert_eq!(Some(dst), hash_of(anchor));
    }

    /// Whether `expr` asks to beat its enemies: `defeat`, or a room flag
    /// whose own rule does.
    fn asks(expr: &Expr, flags: &HashMap<u32, bool>) -> bool {
        match expr {
            Expr::Word(w) if w.starts_with("defeat:") => true,
            Expr::Word(w) => (w.strip_prefix("flag:"))
                .and_then(flag_hash)
                .is_some_and(|h| flags.get(&h) == Some(&true)),
            Expr::All(es) | Expr::Any(es) => es.iter().any(|e| asks(e, flags)),
        }
    }

    #[test]
    fn every_check_a_drawn_enemy_gates_asks_to_defeat_it() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dump = Dump::of(&romfs).unwrap();
        let book = Book::load().unwrap();
        let live = book.rooms.iter().filter(|r| r.live);
        let flags: HashMap<u32, bool> = (live.clone().flat_map(|r| &r.file.flag))
            .map(|f| (f.hash, !f.defeats.is_empty()))
            .collect();
        let rooms: HashMap<u64, &Expr> = (live.flat_map(|r| &r.file.check))
            .map(|c| (c.hash, &c.expr))
            .collect();
        let mut missing: Vec<String> = (dump.chests.keys())
            .filter_map(|h| {
                let rule = rooms.get(h).copied();
                let (name, rule) = match rule {
                    Some(rule) => (h.to_string(), rule),
                    None => book.check(*h).map(|c| (c.name.clone(), &c.needs))?,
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

    #[test]
    fn defeat_asks_for_what_beats_the_kind_drawn() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = Book::load().unwrap();
        let flag = (book.rooms.iter().flat_map(|r| &r.file.flag))
            .find(|f| f.defeats.len() >= 2)
            .expect("a room flag two enemies set");
        let word = Expr::Word(format!("defeat:#{:08x}", flag.hash));
        let dump = Dump::of(&romfs).unwrap();
        let resolve = |drawn: EnemyMap| {
            let defeats = Defeats {
                dump: dump.clone(),
                drawn,
            };
            let ctx = Ctx {
                defeats: Some(Arc::new(defeats)),
                ..Ctx::for_checks()
            };
            book.need(&word, &ctx).unwrap()
        };
        let need_of = |kind: &str| {
            let hash = murmur3(kind.as_bytes());
            let row = book.kinds.iter().find(|k| k.hash == hash).unwrap();
            book.need(&row.expr, &Ctx::for_checks()).unwrap()
        };
        let vanilla = (flag.defeats.iter()).map(|h| need_of(&dump.placed[h].kind));
        assert_eq!(resolve(EnemyMap::new()), Need::All(vanilla.collect()));
        let knuckle = String::from(&**actor::ENEMY_IRON_KNUCKLE_SILVER);
        let drawn = (flag.defeats.iter()).map(|h| (*h, knuckle.clone()));
        let all_knuckles = vec![need_of(&knuckle); flag.defeats.len()];
        assert_eq!(resolve(drawn.collect()), Need::All(all_knuckles));
        // Unread, as tools and the load check have it, it's always met.
        assert_eq!(book.need(&word, &Ctx::for_checks()).unwrap(), Need::Always);
    }
}
