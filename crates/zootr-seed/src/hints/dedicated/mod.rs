//! The hints the game says itself: each takes over one of its own lines
//! and names this seed's answer. See
//! `docs/superpowers/specs/2026-12-03-dedicated-hints-design.md`.

use std::collections::BTreeSet;

use super::{Hint, Place};
use crate::dungeon::Dungeon;
use crate::foreign::{Foreign, Owner};
use crate::generate::Spot;
use crate::keys::{KeyModes, boss_copy, ring};
use crate::known::{FlowName, ItemName, Name, actor};
use crate::progressive::Lines;
use crate::settings::{BossKeys, Setting, Words};

/// The diary whose page describes the gravekeeper's keepsake.
const DIARY: &FlowName = actor::DIARY_HYLIA_DAMPE_ADULT.flow();

/// What one line answers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Names {
    /// Where this seed's copy of the item waits.
    Where(&'static ItemName),
    /// What this seed put at a gift's check, named by the giver the gifts
    /// table hands it over as.
    What(&'static str),
    /// Where the dungeon's boss key waits, when it's dealt on its own.
    BossKey(Dungeon),
    /// Where the dungeon's key ring waits, when its boss key is on it.
    BossKeyRing(Dungeon),
}

impl Names {
    /// The item whose place it asks for.
    pub fn item(self) -> Option<ItemName> {
        match self {
            Self::Where(item) => Some(*item),
            Self::What(_) => None,
            Self::BossKey(d) => Some(boss_copy(d)),
            Self::BossKeyRing(d) => Some(ring(d)),
        }
    }

    /// Whether a seed whose keys come as `keys` says has an answer for it.
    fn asked(self, keys: &KeyModes) -> bool {
        match self {
            Self::Where(_) | Self::What(_) => true,
            Self::BossKey(d) => keys.boss(d).is_some_and(BossKeys::copies),
            Self::BossKeyRing(d) => keys.boss_on_ring(d),
        }
    }
}

/// How the message file names a line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum At {
    /// The label as written, which is how an actor names its own talk.
    Label(&'static str),
    /// A label whose own text stays, whole and in every language: our pages
    /// come after it.
    After(&'static str),
    /// The label's own part. A cutscene names each of its lines for the
    /// cutscene, so its file's name goes in front.
    Scene(&'static str),
    /// A cutscene's timed subtitle, named as [`At::Scene`]. It shows for its
    /// voice's length and never turns a page, so only its first page is
    /// ever seen: its frame is one page.
    Subtitle(&'static str),
}

/// One line a hint takes over: what it answers and how we say it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    pub at: At,
    pub names: Names,
    /// The giver whose own check this line sits at. A hint whose answer is
    /// already at that check says nothing: the game's line is the true one.
    pub home: Option<&'static str>,
    /// Our English wording, `{item}` and `{where}` filled in. `{where}` is
    /// the place with its own preposition, as [`whereabouts`] says it. A
    /// blank line starts a page, so a hint never splits across two. A
    /// subtitle has one page only.
    pub frame: &'static str,
}

/// One hint the game says itself: its setting and the message file and
/// lines it takes over.
#[derive(Debug, PartialEq)]
pub struct Spec {
    /// Its setting.
    pub id: Setting,
    /// The message file it takes its lines from, named by its flow or by
    /// the actor or cutscene that speaks them.
    pub file: &'static Name,
    /// The lines it takes over. Lines at one label share it, a page each,
    /// in this order.
    pub lines: &'static [Line],
}

/// A [`Spec`] with this seed's answer: the item it names, and where it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Dedicated {
    pub spec: &'static Spec,
    pub line: &'static Line,
    pub item: ItemName,
    /// The item's name in every language, where the game has none: another
    /// player's item, as its game names it, or a climbed line's label.
    pub named: Option<String>,
    pub place: Place,
    /// The spot holding it, when it's in this seed.
    pub hash: Option<u64>,
}

/// Each dedicated hint whose setting is on, answered by `spots`. An
/// Archipelago seed answers the lines naming where an item waits from
/// `given` instead, which may name another world. `foreign` names the
/// copies a gift may hold, and `progressive` the lines named by their
/// label. `keys` says how each dungeon's boss key comes. A hint whose answer
/// isn't in this seed says nothing.
pub fn dedicated(
    spots: &[Spot],
    on: &Words,
    given: Option<&[Hint]>,
    foreign: &[Foreign],
    progressive: Lines,
    keys: &KeyModes,
) -> Vec<Dedicated> {
    let answer = |spec, line| answer(spots, given, foreign, progressive, keys, (spec, line));
    SPECS
        .iter()
        .filter(|s| on.has(s.id))
        .flat_map(|s| s.lines.iter().filter_map(move |l| answer(s, l)))
        .collect()
}

/// Whether `held` answers a line naming `item`: the item, or any level of
/// its line where progressive items climb it. Such a line is dealt as its
/// first level, so the Fairy Ocarina is what a seed places for the Ocarina of
/// Time, read as `Progressive Ocarina`. Elsewhere each level is an item of its
/// own.
fn answers(item: &ItemName, held: &ItemName, progressive: Lines) -> bool {
    let levels = progressive.climbs(item).unwrap_or_default();
    held == item || levels.iter().any(|(level, _)| *level == held)
}

/// The answer one `spec` line has, as a [`Dedicated`].
fn answer(
    spots: &[Spot],
    given: Option<&[Hint]>,
    foreign: &[Foreign],
    progressive: Lines,
    keys: &KeyModes,
    (spec, line): (&'static Spec, &'static Line),
) -> Option<Dedicated> {
    let at = |s: &Spot| {
        (
            ItemName::of(&s.item),
            Place::Area(s.area.clone()),
            Some(s.hash),
        )
    };
    // A copy the opening gives is in Link's hands, not waiting anywhere. One
    // Link can reach is the better answer.
    let waiting = |item: &ItemName| {
        (spots.iter())
            .filter(|s| !s.given && answers(item, &ItemName::of(&s.item), progressive))
            .min_by_key(|s| s.impossible)
    };
    if !line.names.asked(keys) {
        return None;
    }
    let (item, place, hash) = match (line.names, given) {
        (Names::What(giver), _) => at((spots.iter()).find(|s| s.holder == giver)?),
        (names, Some(given)) => {
            let item = names.item()?;
            let answer = |h: &&Hint| {
                h.item
                    .is_some_and(|held| answers(&item, &held, progressive))
            };
            let hint = given.iter().find(answer)?;
            (hint.item?, hint.place.clone(), hint.hash)
        }
        (names, None) => at(waiting(&names.item()?)?),
    };
    let holder = |hash| {
        (spots.iter())
            .find(|s| s.hash == hash)
            .map(|s| s.holder.as_str())
    };
    if line
        .home
        .is_some_and(|home| hash.and_then(holder) == Some(home))
    {
        return None;
    }
    let (item, named) = shown(foreign, item);
    // A line's level gives whichever one Link lacks, so it goes by the
    // line, a name the game has no word for.
    let named = named.or_else(|| progressive.label(&item).map(str::to_owned));
    Some(Dedicated {
        spec,
        line,
        item,
        named,
        place,
        hash,
    })
}

/// How a hint names `item`: a trap as the item it passes for, another
/// player's item as its game names it.
fn shown(foreign: &[Foreign], item: ItemName) -> (ItemName, Option<String>) {
    match (foreign.iter()).find(|f| f.actor == item) {
        Some(f) if matches!(f.owner, Owner::Trap { .. }) => (f.shows, None),
        Some(f) => (item, Some(f.name(ItemName::to_string))),
        None => (item, None),
    }
}

/// The checks a dedicated hint already placed an item at, which no stone
/// names again. Another copy is still news. A hint naming what a check
/// holds says no place, so it leaves its check for the stones.
pub fn named(hints: &[Dedicated]) -> BTreeSet<u64> {
    (hints.iter())
        .filter(|h| !matches!(h.line.names, Names::What(_)))
        .filter_map(|h| h.hash)
        .collect()
}

/// Whether one of `hints` is `id`'s: on, with an answer in this seed.
pub fn says(hints: &[Dedicated], id: Setting) -> bool {
    hints.iter().any(|h| h.spec.id == id)
}
mod specs;
mod spoken;
pub use specs::SPECS;
pub(crate) use spoken::{article, phrase, spoken, whereabouts};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hints::Kind;

    impl Dedicated {
        /// The area it names, which a seed of our own always does.
        pub(in super::super) fn area(&self) -> &str {
            let area = self.place.area();
            area.unwrap_or_else(|| panic!("{} names {:?}", self.spec.id, self.place))
        }
    }

    /// Every key where the game has it.
    fn plain() -> KeyModes {
        KeyModes::fixed(DungeonKeys::Vanilla)
    }

    /// [`super::dedicated`] for a seed of our own, with no copies.
    pub(super) fn dedicated(spots: &[Spot], on: &Words) -> Vec<Dedicated> {
        super::dedicated(spots, on, None, &[], Lines::default(), &plain())
    }
    use crate::gifts;
    use crate::known::{area, item};
    use crate::settings::DungeonKeys;

    /// A seed with the Hookshot in Kokiri Forest, and its diary hint.
    pub(super) fn diary() -> (Vec<Spot>, Vec<Dedicated>) {
        let spots = vec![Spot {
            hash: 7,
            area: area::KOKIRI_FOREST.to_string(),
            item: item::HOOKSHOT.to_string(),
            ..Default::default()
        }];
        let on = Words::of([Setting::DampesDiary]);
        (spots.clone(), dedicated(&spots, &on))
    }

    #[test]
    fn a_where_hint_skips_a_copy_the_opening_gives() {
        let (mut spots, _) = diary();
        let on = Words::of([Setting::DampesDiary]);
        spots[0].given = true;
        assert!(dedicated(&spots, &on).is_empty(), "Link holds the only one");
        spots.push(Spot {
            hash: 8,
            area: area::FIRE_TEMPLE.to_string(),
            ..spots[0].clone()
        });
        spots[1].given = false;
        assert_eq!(dedicated(&spots, &on)[0].hash, Some(8));
    }

    #[test]
    fn a_where_hint_names_a_climbed_line_by_its_label() {
        needs_names!();
        let (spots, _) = diary();
        let on = Words::of([Setting::DampesDiary]);
        let climbing = super::dedicated(&spots, &on, None, &[], Lines::climbing(), &plain());
        let named = climbing[0].named.as_deref();
        assert_eq!(named, Some("Progressive Hookshot"));
        // Without progressive items, the Hookshot is the Hookshot.
        assert_eq!(dedicated(&spots, &on)[0].named, None);
    }

    /// A temple's boss key and Ganon's Castle's, and a ring of each.
    pub(super) fn boss_keys() -> Vec<Spot> {
        use Dungeon::{FireTemple, GanonsCastle};
        let held = [
            (1, boss_copy(FireTemple)),
            (2, ring(FireTemple)),
            (3, boss_copy(GanonsCastle)),
            (4, ring(GanonsCastle)),
        ];
        let spot = |(hash, item): (u64, ItemName)| Spot {
            hash,
            area: area::KOKIRI_FOREST.to_string(),
            item: item.to_string(),
            ..Default::default()
        };
        held.map(spot).into()
    }

    #[test]
    fn a_boss_door_names_its_key_or_the_ring_that_s_on() {
        let on = Words::of([Setting::BossDoorHints]);
        let named = |keys: KeyModes| -> Vec<_> {
            super::dedicated(&boss_keys(), &on, None, &[], Lines::default(), &keys)
                .iter()
                .map(|h| h.hash.unwrap())
                .collect()
        };
        let modes = |keys, bosses| KeyModes::fixed(keys).with_bosses(bosses);
        let ringed = |bosses| KeyModes::ringed().with_bosses(bosses);
        // Ganon's Castle's goes with the small keys, and on no ring.
        assert_eq!(named(modes(DungeonKeys::Vanilla, BossKeys::Anywhere)), [1]);
        assert_eq!(
            named(modes(DungeonKeys::Anywhere, BossKeys::Anywhere)),
            [1, 3]
        );
        // Kept in their dungeons, they're still somewhere to name.
        assert_eq!(
            named(modes(DungeonKeys::OwnDungeon, BossKeys::OwnDungeon)),
            [1, 3]
        );
        // A ring with no boss key on it is no answer.
        assert_eq!(named(ringed(BossKeys::Anywhere)), [1, 3]);
        let rings = || ringed(BossKeys::Rings);
        assert_eq!(named(rings()), [2, 3]);
        // A goal gives the castle's, so it waits nowhere.
        assert_eq!(named(rings().with_ganon_goal(true)), [2]);
        // In its own chest, or in Link's hands.
        assert!(named(modes(DungeonKeys::Vanilla, BossKeys::Vanilla)).is_empty());
        assert!(named(modes(DungeonKeys::Start, BossKeys::Start)).is_empty());
    }

    /// The token counts, each reward holding its own item.
    pub(super) fn tokens() -> Vec<Spot> {
        let held = [
            ("10", item::WALLET_MEDIUM),
            ("20", item::AGONY_STONE),
            ("30", item::WALLET_LARGE),
            ("40", item::BOMBCHU_BUNDLE_LARGE),
            ("50", item::HAMMER),
            ("100", item::BOOMERANG),
        ];
        held.iter()
            .enumerate()
            .map(|(n, (count, item))| Spot {
                hash: n as u64,
                area: area::KAKARIKO_VILLAGE.to_string(),
                holder: format!("House of Skulltula: {count}"),
                item: item.get().to_string(),
                ..Default::default()
            })
            .collect()
    }

    /// The five medallions, each in its own area.
    pub(super) fn altar_held() -> Vec<Spot> {
        // Each one placed somewhere other than its own dungeon, so a hint
        // that followed the game instead of the seed would show.
        let held = [
            (item::STONE_FOREST, area::DODONGO_CAVERN),
            (item::STONE_FIRE, area::GRAVEYARD),
            (item::STONE_WATER, area::KOKIRI_FOREST),
            (item::MEDAL_FOREST, area::WATER_TEMPLE),
            (item::MEDAL_FIRE, area::SPIRIT_TEMPLE),
            (item::MEDAL_WATER, area::SHADOW_TEMPLE),
            (item::MEDAL_SHADOW, area::FIRE_TEMPLE),
            (item::MEDAL_SPIRIT, area::FOREST_TEMPLE),
            (item::MEDAL_LIGHT, area::ICE_CAVERN),
        ];
        held.iter()
            .enumerate()
            .map(|(n, (item, area))| Spot {
                hash: 100 + n as u64,
                area: area.get().to_string(),
                item: item.get().to_string(),
                ..Default::default()
            })
            .collect()
    }

    /// Every token hint's setting id.
    pub(super) fn token_settings() -> Words {
        Words::of([
            Setting::TenTokenHint,
            Setting::TwentyTokenHint,
            Setting::ThirtyTokenHint,
            Setting::FortyTokenHint,
            Setting::FiftyTokenHint,
            Setting::HundredTokenHint,
        ])
    }

    #[test]
    fn the_diary_hint_follows_the_hookshot_and_its_own_setting() {
        needs_names!();
        let (spots, answered) = diary();
        assert_eq!(answered.len(), 1);
        assert_eq!(answered[0].item, item::HOOKSHOT.get());
        assert_eq!(
            answered[0].place,
            Place::Area(area::KOKIRI_FOREST.to_string())
        );
        assert_eq!(answered[0].hash, Some(7));
        assert_eq!(named(&answered), BTreeSet::from([7]));
        // Off, it says nothing.
        assert!(dedicated(&spots, &Words::default()).is_empty());
        // And with the Hookshot out of the pool, its setting says nothing.
        let none = Spot {
            item: item::HAMMER.to_string(),
            ..spots[0].clone()
        };
        let on = Words::of([Setting::DampesDiary]);
        assert!(dedicated(&[none], &on).is_empty());
    }

    #[test]
    fn each_token_hint_names_its_own_reward() {
        let spots = tokens();
        let answered = dedicated(&spots, &token_settings());
        assert_eq!(answered.len(), 6);
        for spec in (SPECS.iter()).filter(|s| token_settings().has(s.id)) {
            let hint = answered.iter().find(|h| h.spec.id == spec.id).unwrap();
            let giver = match spec.lines[0].names {
                Names::What(giver) => giver,
                _ => panic!("{} names no giver", spec.id),
            };
            let want = (spots.iter()).find(|s| s.holder == giver).unwrap();
            assert_eq!(hint.item, want.item, "{}", spec.id);
            assert_eq!(hint.hash, Some(want.hash), "{}", spec.id);
        }
        // Off, none of them speak.
        assert!(dedicated(&spots, &Words::default()).is_empty());
        // A reward out of this seed's shuffle leaves its hint silent.
        let one = dedicated(&spots[..2], &token_settings());
        assert_eq!(one.len(), 2);
    }

    /// A hint naming what a check holds says no place, so it names nothing
    /// the stones would repeat.
    #[test]
    fn a_token_hint_leaves_its_item_to_the_stones() {
        let answered = dedicated(&tokens(), &token_settings());
        assert!(named(&answered).is_empty());
    }

    /// The Deku Theater's two rewards, each holding its own item.
    pub(super) fn theater() -> Vec<Spot> {
        let held = [
            ("Deku Theater: Skull Mask", item::HOOKSHOT),
            ("Deku Theater: Mask of Truth", item::HAMMER),
        ];
        (held.iter().zip(500..))
            .map(|((holder, item), hash)| Spot {
                hash,
                area: area::LOST_WOOD.to_string(),
                holder: holder.to_string(),
                item: item.get().to_string(),
                ..Default::default()
            })
            .collect()
    }

    #[test]
    fn the_mask_shop_hint_names_each_theater_reward_in_the_seed() {
        let spots = theater();
        let on = Words::of([Setting::MaskShopHint]);
        let items = |spots: &[Spot]| {
            (dedicated(spots, &on).into_iter())
                .map(|h| h.item)
                .collect::<Vec<_>>()
        };
        assert_eq!(items(&spots), [item::HOOKSHOT.get(), item::HAMMER.get()]);
        // With one reward out of the shuffle, the sign names the other.
        assert_eq!(items(&spots[1..]), [item::HAMMER.get()]);
        assert!(items(&[]).is_empty());
        assert!(dedicated(&spots, &Words::default()).is_empty());
    }

    /// A seed with the Sun's Song in the Fire Temple.
    pub(super) fn sun() -> Vec<Spot> {
        vec![Spot {
            hash: 600,
            area: area::FIRE_TEMPLE.to_string(),
            item: item::MELODY_SUN_SONG.to_string(),
            ..Default::default()
        }]
    }

    /// Whatever hour the bird tells, it names where the Sun's Song is, and
    /// no stone names the song again.
    #[test]
    fn the_stone_bird_names_where_this_seeds_suns_song_is_at_every_hour() {
        needs_names!();
        let on = Words::of([Setting::StoneBirdHint]);
        let answered = dedicated(&sun(), &on);
        assert_eq!(answered.len(), 8);
        for hint in &answered {
            assert_eq!(hint.item, item::MELODY_SUN_SONG.get());
            assert_eq!(hint.place, Place::Area(area::FIRE_TEMPLE.to_string()));
            assert_eq!(hint.hash, Some(600));
        }
        assert_eq!(named(&answered), BTreeSet::from([600]));
        // Off, or with the song out of this seed, the bird only tells the
        // hour.
        assert!(dedicated(&sun(), &Words::default()).is_empty());
        assert!(dedicated(&[], &on).is_empty());
    }

    /// The altar's spec.
    pub(super) fn altar() -> &'static Spec {
        SPECS.iter().find(|s| s.id == Setting::AltarHint).unwrap()
    }

    #[test]
    fn the_altar_hint_names_where_each_stone_and_medallion_is() {
        needs_names!();
        let spots = altar_held();
        let on = Words::of([Setting::AltarHint]);
        let answered = dedicated(&spots, &on);
        assert_eq!(answered.len(), altar().lines.len());
        for line in altar().lines {
            let Names::Where(item) = line.names else {
                panic!("{:?} names no item", line.names)
            };
            let hint = (answered.iter()).find(|h| h.item == *item).unwrap();
            let spot = (spots.iter()).find(|s| s.item == item.get()).unwrap();
            assert_eq!(hint.line, line, "{item}");
            assert_eq!(hint.area(), spot.area, "{item}");
        }
        // A Where hint keeps its items' checks off the gossip stones.
        assert_eq!(named(&answered).len(), 9);
        // One Link starts with has no place, so no page.
        let given = |s: &Spot| Spot {
            given: s.item == item::MEDAL_LIGHT.get(),
            ..s.clone()
        };
        let started: Vec<Spot> = spots.iter().map(given).collect();
        let left = dedicated(&started, &on);
        assert_eq!(left.len(), 8);
        assert!(left.iter().all(|h| h.item != *item::MEDAL_LIGHT));
        // Off, the altar says nothing, and neither does it in a seed with
        // none of them in its pool.
        assert!(dedicated(&spots, &Words::default()).is_empty());
        assert!(dedicated(&tokens(), &on).is_empty());
    }

    /// Each giver a token hint names, and each home a line never sits at,
    /// is still a gift the gifts table hands over.
    #[test]
    fn every_hint_s_giver_and_home_is_a_gift_the_table_hands_over() {
        let givers = (gifts::checks())
            .into_iter()
            .map(|c| c.holder)
            .collect::<Vec<_>>();
        for spec in SPECS {
            for line in spec.lines {
                let giver = match line.names {
                    Names::What(giver) => Some(giver),
                    _ => None,
                };
                for name in giver.into_iter().chain(line.home) {
                    assert!(givers.iter().any(|g| g.as_str() == name), "{name}");
                }
            }
        }
    }

    /// The reveal's two items, each placed away from the check its line sits
    /// at.
    pub(super) fn reveal() -> Vec<Spot> {
        vec![
            Spot {
                hash: 200,
                area: area::SPIRIT_TEMPLE.to_string(),
                holder: "Spirit Temple: Armos Knights".to_string(),
                item: item::ARROW_LIGHT.to_string(),
                ..Default::default()
            },
            Spot {
                hash: 201,
                area: area::FOREST_TEMPLE.to_string(),
                holder: "Forest Temple: Well".to_string(),
                item: item::OCARINA_TIME.to_string(),
                ..Default::default()
            },
        ]
    }

    /// Every reveal hint's setting id.
    pub(super) fn reveal_settings() -> Words {
        Words::of([
            Setting::ZeldaLightArrowsHint,
            Setting::GanondorfHint,
            Setting::OcarinaOfTimeHint,
        ])
    }

    /// The spec a setting belongs to.
    pub(super) fn spec(id: Setting) -> &'static Spec {
        SPECS.iter().find(|s| s.id == id).unwrap()
    }

    #[test]
    fn the_reveal_hints_name_where_this_seeds_items_are() {
        let spots = reveal();
        let answered = dedicated(&spots, &reveal_settings());
        assert_eq!(answered.len(), 3);
        for hint in &answered {
            let want = if hint.item == item::ARROW_LIGHT.get() {
                area::SPIRIT_TEMPLE.get()
            } else {
                area::FOREST_TEMPLE.get()
            };
            assert_eq!(hint.area(), want, "{}", hint.spec.id);
        }
        // Zelda and Ganondorf each answer for the same item.
        let arrows = (answered.iter())
            .filter(|h| h.item == item::ARROW_LIGHT.get())
            .count();
        assert_eq!(arrows, 2);
        // Off, none of them speak, and neither does a seed holding neither.
        assert!(dedicated(&spots, &Words::default()).is_empty());
        let none = Spot {
            item: item::HAMMER.to_string(),
            ..spots[0].clone()
        };
        assert!(dedicated(&[none], &reveal_settings()).is_empty());
        // Each one keeps its check off the stones.
        assert_eq!(named(&answered), BTreeSet::from([200, 201]));
    }

    /// With progressive items on, a fill deals an upgrade line as its first
    /// level, so no seed places the Ocarina of Time itself: the hint names
    /// the copy the seed holds. With them off each level is an item of its
    /// own, and the Fairy Ocarina no answer.
    #[test]
    fn the_ocarina_hint_follows_the_line_only_where_items_climb_it() {
        needs_names!();
        let held = |hash, item: &ItemName, area: &crate::known::AreaName| Spot {
            hash,
            area: area.to_string(),
            item: item.to_string(),
            ..Default::default()
        };
        let fairy = held(202, item::OCARINA_FAIRY, area::WATER_TEMPLE);
        let time = held(203, item::OCARINA_TIME, area::FIRE_TEMPLE);
        let on = Words::of([Setting::OcarinaOfTimeHint]);
        let climbing =
            |spots: &[Spot]| super::dedicated(spots, &on, None, &[], Lines::climbing(), &plain());
        let answered = climbing(std::slice::from_ref(&fairy));
        assert_eq!(answered.len(), 1, "the ocarina line's first level answers");
        assert_eq!(answered[0].item, item::OCARINA_FAIRY.get());
        assert_eq!(answered[0].area(), area::WATER_TEMPLE.get());
        assert_eq!(named(&answered), BTreeSet::from([202]));
        let apart = dedicated(&[fairy.clone(), time], &on);
        assert_eq!(apart[0].item, item::OCARINA_TIME);
        assert_eq!(apart[0].area(), area::FIRE_TEMPLE.get());
        assert!(dedicated(&[fairy], &on).is_empty());
    }

    #[test]
    fn a_where_hint_names_a_copy_link_can_reach() {
        needs_names!();
        let (mut spots, _) = diary();
        spots.push(Spot {
            hash: 8,
            area: area::FIRE_TEMPLE.to_string(),
            ..spots[0].clone()
        });
        spots[0].impossible = true;
        let on = Words::of([Setting::DampesDiary]);
        assert_eq!(dedicated(&spots, &on)[0].hash, Some(8));
    }

    /// A hint whose item is already at the check its own line sits at says
    /// nothing: the game's line is the true one there.
    #[test]
    fn a_reveal_hint_at_its_own_check_says_nothing() {
        let spots = vec![
            Spot {
                hash: 300,
                area: area::MARKET.to_string(),
                holder: "Light Arrows".to_string(),
                item: item::ARROW_LIGHT.to_string(),
                ..Default::default()
            },
            Spot {
                hash: 301,
                area: area::HYRULE_FIELD.to_string(),
                holder: "Zelda".to_string(),
                item: item::OCARINA_TIME.to_string(),
                ..Default::default()
            },
        ];
        assert!(dedicated(&spots, &reveal_settings()).is_empty());
        // Away from home, the same seed speaks.
        let away = (spots.into_iter())
            .map(|mut s| {
                s.holder = "Gerudo Fortress: Bridge".to_string();
                s
            })
            .collect::<Vec<_>>();
        assert_eq!(dedicated(&away, &reveal_settings()).len(), 3);
    }

    /// The two swords a hint can name, each away from its own check.
    pub(super) fn swords() -> Vec<Spot> {
        vec![
            Spot {
                hash: 400,
                area: area::LOST_WOOD.to_string(),
                holder: "KF Mido's House Back Left".to_string(),
                item: item::SWORD_KOKIRI.to_string(),
                ..Default::default()
            },
            Spot {
                hash: 401,
                area: area::GANON_CASTLE.to_string(),
                holder: "Ganon's Castle: Chest".to_string(),
                item: item::SWORD_BIGGORON.to_string(),
                ..Default::default()
            },
        ]
    }

    pub(super) fn sword_settings() -> Words {
        Words::of([Setting::MidoHint, Setting::BiggoronHint])
    }

    #[test]
    fn the_mido_hint_names_where_this_seeds_kokiri_sword_is() {
        let spots = swords();
        let answered = dedicated(&spots, &sword_settings());
        let mido: Vec<_> = (answered.iter())
            .filter(|h| h.spec.id == Setting::MidoHint)
            .collect();
        // His first talk's line, and every other's.
        assert_eq!(mido.len(), 2);
        for line in mido {
            assert_eq!(line.item, item::SWORD_KOKIRI.get());
            assert_eq!(line.area(), area::LOST_WOOD.get());
        }
        // Mido's line sits at no check of its own, so it names the sword
        // even where the game left it.
        let home = Spot {
            holder: "KF Kokiri Sword Chest".to_string(),
            area: area::KOKIRI_FOREST.to_string(),
            ..spots[0].clone()
        };
        let still = dedicated(&[home], &Words::of([Setting::MidoHint]));
        assert_eq!(still.len(), 2);
        assert_eq!(still[0].area(), area::KOKIRI_FOREST.get());
        assert!(says(&still, Setting::MidoHint));
        // With the sword nowhere in the seed, he has nothing to add.
        let none = dedicated(&[], &Words::of([Setting::MidoHint]));
        assert!(!says(&none, Setting::MidoHint));
    }

    #[test]
    fn the_biggoron_hint_names_where_this_seeds_sword_is() {
        let spots = swords();
        let answered = dedicated(&spots, &sword_settings());
        let biggoron = (answered.iter())
            .find(|h| h.spec.id == Setting::BiggoronHint)
            .unwrap();
        assert_eq!(biggoron.item, item::SWORD_BIGGORON.get());
        assert_eq!(biggoron.area(), area::GANON_CASTLE.get());
        // His own handover is the sword's check, so there he says nothing.
        let home = Spot {
            holder: "Biggoron".to_string(),
            area: area::DEATH_MOUNTAIN_TRAIL.to_string(),
            ..spots[1].clone()
        };
        let on = Words::of([Setting::BiggoronHint]);
        assert!(dedicated(&[home], &on).is_empty());
    }

    /// An Archipelago seed's answer to the diary: the Hookshot, wherever
    /// AP put it.
    fn given(place: Place, hash: Option<u64>) -> Vec<Hint> {
        vec![Hint {
            kind: Kind::Item,
            place,
            item: Some(*item::HOOKSHOT),
            hash,
        }]
    }

    #[test]
    fn an_archipelago_seed_names_where_its_item_waits_in_any_world() {
        let (spots, _) = diary();
        let on = Words::of([Setting::DampesDiary]);
        let words = Place::Words("Fake Pot 3 (Zelda)".into());
        let theirs = super::dedicated(
            &spots,
            &on,
            Some(&given(words.clone(), None)),
            &[],
            Lines::default(),
            &plain(),
        );
        assert_eq!((theirs[0].place.clone(), theirs[0].hash), (words, None));
        assert!(named(&theirs).is_empty(), "no check of ours");
        // In our own world, it names the area AP put it in, not the seed's
        // own placement.
        let fire = Place::Area(area::FIRE_TEMPLE.to_string());
        let ours = super::dedicated(
            &spots,
            &on,
            Some(&given(fire.clone(), Some(7))),
            &[],
            Lines::default(),
            &plain(),
        );
        assert_eq!((ours[0].place.clone(), ours[0].hash), (fire, Some(7)));
        // Given nothing for it, the line says nothing.
        assert!(
            super::dedicated(&spots, &on, Some(&[]), &[], Lines::default(), &plain()).is_empty()
        );
    }

    #[test]
    fn a_given_answer_at_the_lines_own_check_says_nothing() {
        let spots = swords();
        let on = Words::of([Setting::BiggoronHint]);
        let home = Spot {
            holder: "Biggoron".to_string(),
            ..spots[1].clone()
        };
        let at = |hash| {
            vec![Hint {
                kind: Kind::Item,
                place: Place::Area(home.area.clone()),
                item: Some(*item::SWORD_BIGGORON),
                hash,
            }]
        };
        let given = at(Some(home.hash));
        assert!(
            super::dedicated(
                std::slice::from_ref(&home),
                &on,
                Some(&given),
                &[],
                Lines::default(),
                &plain()
            )
            .is_empty()
        );
        // In another world, it's never his own.
        let away = at(None);
        assert_eq!(
            super::dedicated(&[home], &on, Some(&away), &[], Lines::default(), &plain()).len(),
            1
        );
    }

    #[test]
    fn a_token_reward_names_another_players_item_and_a_traps_disguise() {
        let spots = tokens();
        let mut held = spots.clone();
        held[0].item = "Obj_RandoAp_0".into();
        held[1].item = "Obj_RandoAp_1".into();
        let copy = |actor: &str, owner| Foreign {
            actor: ItemName::of(actor),
            shows: *item::HOOKSHOT,
            model: None,
            owner,
        };
        let foreign = [
            copy(
                "Obj_RandoAp_0",
                Owner::Player {
                    item: "Fake Gem".into(),
                    player: "Zelda".into(),
                    progression: true,
                },
            ),
            copy(
                "Obj_RandoAp_1",
                Owner::Trap {
                    label: "Fake".into(),
                    trick: crate::ice_traps::Trick::PLAIN,
                },
            ),
        ];
        let answered = super::dedicated(
            &held,
            &token_settings(),
            None,
            &foreign,
            Lines::default(),
            &plain(),
        );
        let at = |n: usize| (answered[n].item.get(), answered[n].named.as_deref());
        assert_eq!(at(0), ("Obj_RandoAp_0", Some("Fake Gem for Zelda")));
        assert_eq!(at(1), (item::HOOKSHOT.get(), None));
        assert_eq!(at(2), (spots[2].item.as_str(), None));
    }
}
