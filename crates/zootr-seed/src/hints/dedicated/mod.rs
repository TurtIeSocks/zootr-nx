//! The hints the game says itself: each takes over one of its own lines
//! and names this seed's answer. See
//! `docs/superpowers/specs/2026-12-03-dedicated-hints-design.md`.

use std::collections::BTreeSet;

use super::{Hint, Place};
use crate::foreign::{Foreign, Owner};
use crate::generate::Spot;
use crate::known::{FlowName, ItemName, Name, actor};
use crate::progressive::Lines;
use crate::settings::{Setting, Words};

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
}

/// How the message file names a line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum At {
    /// The label as written, which is how an actor names its own talk.
    Label(&'static str),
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
/// label. A hint whose answer isn't in this seed says nothing.
pub fn dedicated(
    spots: &[Spot],
    on: &Words,
    given: Option<&[Hint]>,
    foreign: &[Foreign],
    progressive: Lines,
) -> Vec<Dedicated> {
    let answer = |spec, line| answer(spots, given, foreign, progressive, spec, line);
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
    spec: &'static Spec,
    line: &'static Line,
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
    let waiting = |item| {
        (spots.iter())
            .filter(|s| !s.given && answers(item, &ItemName::of(&s.item), progressive))
            .min_by_key(|s| s.impossible)
    };
    let (item, place, hash) = match (line.names, given) {
        (Names::Where(item), Some(given)) => {
            let answer = |h: &&Hint| h.item.is_some_and(|held| answers(item, &held, progressive));
            let hint = given.iter().find(answer)?;
            (hint.item?, hint.place.clone(), hint.hash)
        }
        (Names::Where(item), None) => at(waiting(item)?),
        (Names::What(giver), _) => at((spots.iter()).find(|s| s.holder == giver)?),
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

/// The items a dedicated hint already named where it is, which no stone
/// names again. A hint naming what a check holds says no place, so it
/// leaves its item for the stones.
pub fn named(hints: &[Dedicated]) -> BTreeSet<&ItemName> {
    hints
        .iter()
        .filter(|h| matches!(h.line.names, Names::Where(_)))
        .map(|h| &h.item)
        .collect()
}
mod specs;
mod spoken;
pub use specs::SPECS;
pub(crate) use spoken::{article, spoken, whereabouts};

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

    /// [`super::dedicated`] for a seed of our own, with no copies.
    pub(super) fn dedicated(spots: &[Spot], on: &Words) -> Vec<Dedicated> {
        super::dedicated(spots, on, None, &[], Lines::default())
    }
    use crate::gifts;
    use crate::known::{item, map};

    /// A seed with the Hookshot in Kokiri Forest, and its diary hint.
    pub(super) fn diary() -> (Vec<Spot>, Vec<Dedicated>) {
        let spots = vec![Spot {
            hash: 7,
            area: map::KOKIRI_FOREST.to_string(),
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
            area: map::FIRE_TEMPLE.to_string(),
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
        let climbing = super::dedicated(&spots, &on, None, &[], Lines::climbing());
        let named = climbing[0].named.as_deref();
        assert_eq!(named, Some("Progressive Hookshot"));
        // Without progressive items, the Hookshot is the Hookshot.
        assert_eq!(dedicated(&spots, &on)[0].named, None);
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
                area: map::KAKARIKO_VILLAGE.to_string(),
                holder: format!("House of Skulltula: {count}"),
                item: item.get().to_string(),
                ..Default::default()
            })
            .collect()
    }

    /// The five medallions, each in its own area.
    pub(super) fn medals() -> Vec<Spot> {
        // Each one placed somewhere other than its own sage's temple, so a
        // hint that followed the legend instead of the seed would show.
        let held = [
            (item::MEDAL_FOREST, map::WATER_TEMPLE),
            (item::MEDAL_FIRE, map::SPIRIT_TEMPLE),
            (item::MEDAL_WATER, map::SHADOW_TEMPLE),
            (item::MEDAL_SHADOW, map::FIRE_TEMPLE),
            (item::MEDAL_SPIRIT, map::FOREST_TEMPLE),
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
            Place::Area(map::KOKIRI_FOREST.to_string())
        );
        assert_eq!(answered[0].hash, Some(7));
        assert_eq!(named(&answered), BTreeSet::from([item::HOOKSHOT]));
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
                area: map::LOST_WOOD.to_string(),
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
            area: map::FIRE_TEMPLE.to_string(),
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
            assert_eq!(hint.place, Place::Area(map::FIRE_TEMPLE.to_string()));
            assert_eq!(hint.hash, Some(600));
        }
        let song = BTreeSet::from([item::MELODY_SUN_SONG]);
        assert_eq!(named(&answered), song);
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
    fn the_altar_hint_names_where_each_medallion_is() {
        needs_names!();
        let spots = medals();
        let on = Words::of([Setting::AltarHint]);
        let answered = dedicated(&spots, &on);
        assert_eq!(answered.len(), altar().lines.len());
        for line in altar().lines {
            let hint = (answered.iter()).find(|h| h.line.at == line.at).unwrap();
            let item = match line.names {
                Names::Where(item) => item,
                _ => panic!("{:?} names no item", line.at),
            };
            let spot = (spots.iter()).find(|s| s.item == item.get()).unwrap();
            assert_eq!(hint.item, item.get(), "{:?}", line.at);
            assert_eq!(hint.area(), spot.area, "{:?}", line.at);
        }
        // The forest medallion sits in the Water Temple here, so the hint
        // followed this seed and not the legend's own home.
        let forest = (answered.iter())
            .find(|h| h.item == item::MEDAL_FOREST.get())
            .unwrap();
        assert_eq!(forest.area(), map::WATER_TEMPLE.get());
        // A Where hint keeps its medallions off the stones.
        assert_eq!(named(&answered).len(), 5);
        // Off, the legend says nothing, and neither does a seed with no
        // medallions in its pool.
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
                    Names::Where(_) => None,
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
                area: map::SPIRIT_TEMPLE.to_string(),
                holder: "Spirit Temple: Armos Knights".to_string(),
                item: item::ARROW_LIGHT.to_string(),
                ..Default::default()
            },
            Spot {
                hash: 201,
                area: map::FOREST_TEMPLE.to_string(),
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
                map::SPIRIT_TEMPLE.get()
            } else {
                map::FOREST_TEMPLE.get()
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
        // Each one keeps its item off the stones.
        assert_eq!(
            named(&answered),
            BTreeSet::from([item::ARROW_LIGHT, item::OCARINA_TIME])
        );
    }

    /// With progressive items on, a fill deals an upgrade line as its first
    /// level, so no seed places the Ocarina of Time itself: the hint names
    /// the copy the seed holds. With them off each level is an item of its
    /// own, and the Fairy Ocarina no answer.
    #[test]
    fn the_ocarina_hint_follows_the_line_only_where_items_climb_it() {
        needs_names!();
        let held = |hash, item: &ItemName, area: &crate::known::MapName| Spot {
            hash,
            area: area.to_string(),
            item: item.to_string(),
            ..Default::default()
        };
        let fairy = held(202, item::OCARINA_FAIRY, map::WATER_TEMPLE);
        let time = held(203, item::OCARINA_TIME, map::FIRE_TEMPLE);
        let on = Words::of([Setting::OcarinaOfTimeHint]);
        let climbing = |spots: &[Spot]| super::dedicated(spots, &on, None, &[], Lines::climbing());
        let answered = climbing(std::slice::from_ref(&fairy));
        assert_eq!(answered.len(), 1, "the ocarina line's first level answers");
        assert_eq!(answered[0].item, item::OCARINA_FAIRY.get());
        assert_eq!(answered[0].area(), map::WATER_TEMPLE.get());
        assert_eq!(named(&answered), BTreeSet::from([item::OCARINA_FAIRY]));
        let apart = dedicated(&[fairy.clone(), time], &on);
        assert_eq!(apart[0].item, item::OCARINA_TIME);
        assert_eq!(apart[0].area(), map::FIRE_TEMPLE.get());
        assert!(dedicated(&[fairy], &on).is_empty());
    }

    #[test]
    fn a_where_hint_names_a_copy_link_can_reach() {
        needs_names!();
        let (mut spots, _) = diary();
        spots.push(Spot {
            hash: 8,
            area: map::FIRE_TEMPLE.to_string(),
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
                area: map::MARKET.to_string(),
                holder: "Light Arrows".to_string(),
                item: item::ARROW_LIGHT.to_string(),
                ..Default::default()
            },
            Spot {
                hash: 301,
                area: map::HYRULE_FIELD.to_string(),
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
                area: map::LOST_WOOD.to_string(),
                holder: "KF Mido's House Back Left".to_string(),
                item: item::SWORD_KOKIRI.to_string(),
                ..Default::default()
            },
            Spot {
                hash: 401,
                area: map::GANON_CASTLE.to_string(),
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
        assert_eq!(answered.len(), 2);
        let mido = (answered.iter())
            .find(|h| h.spec.id == Setting::MidoHint)
            .unwrap();
        assert_eq!(mido.item, item::SWORD_KOKIRI.get());
        assert_eq!(mido.area(), map::LOST_WOOD.get());
        // Mido's line sits at no check of its own, so it names the sword
        // even where the game left it.
        let home = Spot {
            holder: "KF Kokiri Sword Chest".to_string(),
            area: map::KOKIRI_FOREST.to_string(),
            ..spots[0].clone()
        };
        let still = dedicated(&[home], &Words::of([Setting::MidoHint]));
        assert_eq!(still.len(), 1);
        assert_eq!(still[0].area(), map::KOKIRI_FOREST.get());
    }

    #[test]
    fn the_biggoron_hint_names_where_this_seeds_sword_is() {
        let spots = swords();
        let answered = dedicated(&spots, &sword_settings());
        let biggoron = (answered.iter())
            .find(|h| h.spec.id == Setting::BiggoronHint)
            .unwrap();
        assert_eq!(biggoron.item, item::SWORD_BIGGORON.get());
        assert_eq!(biggoron.area(), map::GANON_CASTLE.get());
        // His own handover is the sword's check, so there he says nothing.
        let home = Spot {
            holder: "Biggoron".to_string(),
            area: map::DEATH_MOUNTAIN_TRAIL.to_string(),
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
        );
        assert_eq!((theirs[0].place.clone(), theirs[0].hash), (words, None));
        assert_eq!(named(&theirs), BTreeSet::from([item::HOOKSHOT]));
        // In our own world, it names the area AP put it in, not the seed's
        // own placement.
        let fire = Place::Area(map::FIRE_TEMPLE.to_string());
        let ours = super::dedicated(
            &spots,
            &on,
            Some(&given(fire.clone(), Some(7))),
            &[],
            Lines::default(),
        );
        assert_eq!((ours[0].place.clone(), ours[0].hash), (fire, Some(7)));
        // Given nothing for it, the line says nothing.
        assert!(super::dedicated(&spots, &on, Some(&[]), &[], Lines::default()).is_empty());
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
                Lines::default()
            )
            .is_empty()
        );
        // In another world, it's never his own.
        let away = at(None);
        assert_eq!(
            super::dedicated(&[home], &on, Some(&away), &[], Lines::default()).len(),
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
        let answered = super::dedicated(&held, &token_settings(), None, &foreign, Lines::default());
        let at = |n: usize| (answered[n].item.get(), answered[n].named.as_deref());
        assert_eq!(at(0), ("Obj_RandoAp_0", Some("Fake Gem for Zelda")));
        assert_eq!(at(1), (item::HOOKSHOT.get(), None));
        assert_eq!(at(2), (spots[2].item.as_str(), None));
    }
}
