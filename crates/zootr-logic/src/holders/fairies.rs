//! The fairies placed in the world, each one check: the loose ones and the
//! spirits a song calls up, taken once, and the fairy fountains', back with
//! every load. How one gives its item, and what it's drawn as, is
//! `fairies`'.

use std::collections::HashMap;

use anyhow::{Context, Result};
use ounce_formats::murmur3;
use ounce_formats::vec3::flat;
use ounce_romfs::Romfs;
use zootr_hook::Spot;

use crate::checks::{
    self, GYAML, ItemCheck, TRANSLATE, actors, area_of, each_banc, hash_of, room_of, str_field,
    vec3,
};
use crate::known::{ActorName, AreaName, ItemName, actor, field, item};
use crate::per_dump::PerDump;
use crate::settings::{Setting, Words};
use crate::shows::NAME;
use crate::world::{Presence, presence_of};

/// What each fairy brings to the pool: the fairy itself.
pub const VANILLA: &ItemName = item::OBJ_FAIRY;
/// The fairies taken once.
pub const KEYED: [&ItemName; 2] = [item::OBJ_FAIRY, item::OBJ_FAIRY_SPIRIT];
/// The fairy fountains' fairies, back with every load.
pub const RESPAWNING: [&ItemName; 1] = [item::OBJ_FAIRY_HIDING_HOLE_FAIRY_FOUNTAIN];

/// How far flat from its stone a stone's spirit hovers: right over it,
/// or 0.1 m off in the adult Market.
const STONE_NEAR: f32 = 0.5;
/// How far a called fairy stands from its spirit toward where Link plays,
/// out of the stone.
const TOWARD_LINK: f32 = 0.6;

/// The Gossip Stones a spirit hovers over.
pub const STONE: &ActorName = actor::OBJ_GOSSIP_STONE_A_01;
/// The song spots a spirit stands on, each called by its own song.
pub const SUN_SPOT: &ActorName = actor::FAIRY_SPIRIT_APPEAR_POINT_SUN_SONG;
pub const STORM_SPOT: &ActorName = actor::FAIRY_SPIRIT_APPEAR_POINT_STORM_SONG;
/// The soft soils whose Song of Storms calls a bean's spirit up.
pub const SOILS: [&ActorName; 2] = [actor::OBJ_SMALL_FARM_A_01, actor::OBJ_SMALL_FARM_A_02];

/// Each kind of fairy, each dealt by a setting of its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Family {
    /// The fairies lying loose in the world ([`item::OBJ_FAIRY`]).
    Loose,
    /// The fairy fountains' ([`RESPAWNING`]), back with every load.
    Fountain,
    /// The spirits a song calls up from a Gossip Stone ([`STONE`]).
    Stone,
    /// The spirits Song of Storms calls up at a planted bean sprout ([`SOILS`]).
    Bean,
    /// The spirits at the Sun's Song and Song of Storms spots ([`SUN_SPOT`],
    /// [`STORM_SPOT`]).
    Spot,
}

/// Every kind, in the order the app shows them.
pub const FAMILIES: [Family; 5] = [
    Family::Loose,
    Family::Fountain,
    Family::Stone,
    Family::Bean,
    Family::Spot,
];

impl Family {
    /// The setting that deals this kind.
    pub fn setting(self) -> Setting {
        match self {
            Self::Loose => Setting::LooseFairies,
            Self::Fountain => Setting::FairyFountainFairies,
            Self::Stone => Setting::GossipStoneFairies,
            Self::Bean => Setting::BeanSproutFairies,
            Self::Spot => Setting::SongSpotFairies,
        }
    }

    /// Whether `on` has this kind's setting on.
    pub fn dealt(self, on: &Words) -> bool {
        on.has(self.setting())
    }
}

/// The kind fairy `f`'s placement belongs to.
pub fn family(f: &Fairy) -> Family {
    if is_respawning(&f.actor) {
        return Family::Fountain;
    }
    match (f.soil, f.caller) {
        (Some(_), _) => Family::Bean,
        (None, Some(c)) if c.actor == STONE => Family::Stone,
        (None, Some(_)) => Family::Spot,
        // A fairy no song calls up stands where it is.
        (None, None) => Family::Loose,
    }
}

/// The fairies of the kinds `on` deals.
pub fn dealt<'a>(fairies: &'a [Fairy], on: &Words) -> impl Iterator<Item = &'a Fairy> {
    fairies.iter().filter(|f| family(f).dealt(on))
}

/// Whether `on` deals any kind of fairy.
pub fn any_dealt(on: &Words) -> bool {
    FAMILIES.into_iter().any(|f| f.dealt(on))
}

/// The first loose fairy's placement: the key a fountain fairy's copy
/// borrows (`fairies::keyed`), which stands whatever's dealt.
pub fn loose_key(fairies: &[Fairy]) -> Option<u64> {
    (fairies.iter())
        .find(|f| *item::OBJ_FAIRY == *f.actor)
        .map(|f| f.hash)
}

/// One fairy's placement.
#[derive(Clone, Debug, PartialEq)]
pub struct Fairy {
    pub actor: String,
    /// The Banc file it's placed in.
    pub file: String,
    /// Its placement's hash.
    pub hash: u64,
    /// The check it counts as, whose Bools it sets (`links`).
    pub check: u64,
    pub pos: [f32; 3],
    pub presence: Option<Presence>,
    pub room: Option<u32>,
    /// What a song calls a spirit up at: the Gossip Stone it hovers over,
    /// 1.2 m up, or the song spot it stands on. It's reached there.
    pub caller: Option<Caller>,
    /// The soft soil a bean spirit hovers over: Song of Storms at its
    /// sprout calls it up.
    pub soil: Option<u64>,
    /// Where Link stands to play at a stone's spirit's stone.
    pub player: Option<[f32; 3]>,
}

/// A placement a song calls a spirit up at, and its actor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Caller {
    pub hash: u64,
    pub actor: &'static ActorName,
}

impl Fairy {
    /// The Bool set once it gives its item.
    pub fn got(&self) -> String {
        got(self.check)
    }

    /// The Bool the hook sets as Link touches it, before its event gives.
    pub fn touched(&self) -> String {
        touched(self.check)
    }

    /// The flag the hook ticks as Link takes the placement drawn as
    /// `drawn`: `Got`, when it keeps its Fairy, as its heal is the give.
    /// Its name is the actor drawn, and its placement finds it among
    /// fairies alike.
    ///
    /// A copy's take sets its own key (a copy keyed like its holder,
    /// `Display::copies`), and the known poll sets `Touched` by it: the
    /// take runs no event, and with the first pickup texts off no window.
    pub fn spot(&self, drawn: &str, kept: bool) -> Spot {
        let flag = murmur3(
            match kept {
                true => self.got(),
                false => self.touched(),
            }
            .as_bytes(),
        );
        Spot {
            known: if kept { 0 } else { flag },
            ..super::placed_spot(flag, drawn, &self.file, self.pos, self.hash)
        }
    }

    /// The Bool its song sets until it gives (`fairies::call`).
    pub fn called(&self) -> String {
        format!("Rando_Fairy_Called_{}", self.hash)
    }

    /// Where a spirit stands once called: out of its stone, toward where
    /// Link plays, at its height, or where it is.
    pub fn called_at(&self) -> [f32; 3] {
        let Some(to) = self.player else {
            return self.pos;
        };
        let toward = |i: usize| self.pos[i] + (to[i] - self.pos[i]) * TOWARD_LINK;
        [toward(0), self.pos[1], toward(2)]
    }

    /// Whether it comes back with every load.
    pub fn respawns(&self) -> bool {
        is_respawning(&self.actor)
    }

    /// Whether a song calls it up.
    pub fn is_called(&self) -> bool {
        self.caller.is_some() || self.soil.is_some()
    }
}

fn got(hash: u64) -> String {
    format!("Rando_Fairy_Got_{hash}")
}

fn touched(hash: u64) -> String {
    format!("Rando_Fairy_Touched_{hash}")
}

/// `actor`, when a song at it calls a spirit up.
pub fn caller(actor: &str) -> Option<&'static ActorName> {
    [STONE, SUN_SPOT, STORM_SPOT]
        .into_iter()
        .find(|a| **a == *actor)
}

/// Whether `actor` is a soft soil a bean's spirit hovers over.
pub fn is_soil(actor: &str) -> bool {
    SOILS.iter().any(|s| **s == *actor)
}

/// Whether `actor` is a fairy fountain's.
fn is_respawning(actor: &str) -> bool {
    RESPAWNING.iter().any(|n| **n == *actor)
}

/// Whether `holder` is a fairy's.
pub fn is_holder(holder: &str) -> bool {
    KEYED.iter().chain(&RESPAWNING).any(|n| **n == *holder)
}

/// Whether `check` is a fairy's.
pub fn is_fairy(check: &ItemCheck) -> bool {
    is_holder(&check.holder)
}

/// Every fairy placed in the story's maps, in file order. Kept per dump:
/// finding them reads every map.
pub fn find(romfs: &Romfs) -> Result<Vec<Fairy>> {
    static KEPT: PerDump<Vec<Fairy>> = PerDump::new();
    KEPT.get(romfs, || read(romfs))
}

fn read(romfs: &Romfs) -> Result<Vec<Fairy>> {
    let files = crate::holders::pickups::story_files(romfs)?;
    let per_file = each_banc(romfs, &files, |file, doc| {
        let mut out = Vec::new();
        let (mut callers, mut soils, mut players) = (Vec::new(), Vec::new(), Vec::new());
        for a in actors(&doc.root)? {
            let pos = vec3(a, TRANSLATE).unwrap_or_default();
            let found = |actor: Option<_>| {
                Some((
                    Caller {
                        hash: hash_of(a)?,
                        actor: actor?,
                    },
                    pos,
                ))
            };
            match str_field(a, GYAML) {
                Some(g) if caller(g).is_some() => callers.extend(found(caller(g))),
                Some(g) if is_soil(g) => soils.extend(hash_of(a).map(|h| (h, pos))),
                Some(g)
                    if *actor::DESTINATION_ANCHOR == *g
                        && str_field(a, NAME).is_some_and(|n| *field::PLAYER_POS == *n) =>
                {
                    players.extend(presence_of(a).map(|p| (p.flag, pos)));
                }
                Some(g) if is_holder(g) => {
                    let hash = hash_of(a).context("a fairy without a hash")?;
                    out.push(Fairy {
                        actor: g.to_owned(),
                        file: file.to_owned(),
                        hash,
                        check: hash,
                        pos,
                        presence: presence_of(a),
                        room: room_of(a),
                        caller: None,
                        soil: None,
                        player: None,
                    });
                }
                _ => {}
            }
        }
        for f in out
            .iter_mut()
            .filter(|f| *item::OBJ_FAIRY_SPIRIT == *f.actor)
        {
            let over = |s: &[f32; 3]| flat(*s, f.pos) < STONE_NEAR;
            f.caller = callers.iter().find(|(_, s)| over(s)).map(|(c, _)| *c);
            f.soil = soils.iter().find(|(_, s)| over(s)).map(|(h, _)| *h);
            // The stone's anchors share its gate with the spirit.
            let gate = f.presence.as_ref().map(|p| &p.flag);
            let stone = f.caller.is_some_and(|c| c.actor == STONE);
            f.player = (players.iter())
                .find(|(flag, _)| stone && Some(flag) == gate)
                .map(|(_, at)| *at);
        }
        Ok(out)
    })?;
    Ok(per_file.into_iter().flatten().collect())
}

/// One check per fairy.
pub fn checks<'a>(fairies: impl IntoIterator<Item = &'a Fairy>) -> Vec<ItemCheck> {
    fairies
        .into_iter()
        .map(|f| {
            let mut check = checks::event_check(
                f.file.clone(),
                &AreaName::of(area_of(&f.file)),
                f.hash,
                f.actor.clone(),
                VANILLA,
            );
            check.presence = f.presence.clone();
            check.room = f.room;
            check
        })
        .collect()
}

/// The Gossip Stone each stone's spirit hovers over, by the spirit's hash.
pub fn stones(romfs: &Romfs) -> Result<HashMap<u64, u64>> {
    Ok((find(romfs)?.iter())
        .filter_map(|f| Some((f.hash, f.caller?)))
        .filter(|(_, c)| c.actor == STONE)
        .map(|(h, c)| (h, c.hash))
        .collect())
}

/// The Bools the fairies add: two a check, and a called spirit's `Called`.
pub fn flags(fairies: &[Fairy]) -> Vec<String> {
    (fairies.iter())
        .flat_map(|f| {
            let own = (f.check == f.hash).then(|| [f.touched(), f.got()]);
            let called = f.is_called().then(|| f.called());
            own.into_iter().flatten().chain(called)
        })
        .collect()
}

/// The Bool set once the fairy at check `hash`, held by `holder`, gives
/// its item.
pub fn flag_at(holder: &str, hash: u64) -> Option<String> {
    is_holder(holder).then(|| got(hash))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::settings::At;

    /// Each kind has its own switch: 30 loose, 56 of the fairy fountains,
    /// 81 at a Gossip Stone, 20 at a bean sprout, 12 at a song spot.
    #[test]
    fn each_kind_of_fairy_is_one_of_the_five() {
        let Some(romfs) = dev_dump() else { return };
        let fairies = find(&romfs).unwrap();
        let of = |want: Family| (fairies.iter()).filter(|f| family(f) == want).count();
        assert_eq!(FAMILIES.map(of), [30, 56, 81, 20, 12]);
        assert_eq!(fairies.len(), 199);
    }

    /// One switch deals its kind alone, and none deals nothing.
    #[test]
    fn one_switch_deals_only_its_kind_of_fairy() {
        let Some(romfs) = dev_dump() else { return };
        let fairies = find(&romfs).unwrap();
        for want in FAMILIES {
            let on = Words::of([At::On(want.setting())]);
            let dealt: Vec<_> = dealt(&fairies, &on).collect();
            assert_eq!(
                dealt.len(),
                (fairies.iter()).filter(|f| family(f) == want).count(),
                "{want:?}"
            );
            assert!(dealt.iter().all(|f| family(f) == want), "{want:?}");
        }
        let none = Words::of::<At>([]);
        assert_eq!(dealt(&fairies, &none).count(), 0);
        assert!(!any_dealt(&none));
        assert!(any_dealt(&Words::of([At::On(Setting::SongSpotFairies)])));
    }

    #[test]
    fn the_story_places_199_fairies_143_of_them_keyed() {
        let Some(romfs) = dev_dump() else { return };
        let fairies = find(&romfs).unwrap();
        assert_eq!(fairies.len(), 199);
        let respawning = fairies.iter().filter(|f| f.respawns()).count();
        assert_eq!(respawning, 56);
        let checks = checks(&fairies);
        assert!(checks.iter().all(|c| c.item == *VANILLA && is_fairy(c)));
    }

    /// Every stone spirit's stone has where Link stands to play, and a
    /// called fairy stands clear of the stone.
    #[test]
    fn each_stone_spirit_is_called_out_of_its_stone() {
        let Some(romfs) = dev_dump() else { return };
        let fairies = find(&romfs).unwrap();
        for f in fairies
            .iter()
            .filter(|f| f.caller.is_some_and(|c| c.actor == STONE))
        {
            assert!(f.player.is_some(), "{} {}", f.file, f.hash);
            let out = flat(f.pos, f.called_at());
            assert!((0.8..2.5).contains(&out), "{} {}: {out}", f.file, f.hash);
        }
    }

    /// The step 0 count: 81 spirits come out of a Gossip Stone, each right
    /// over its own.
    #[test]
    fn each_of_the_81_stone_spirits_hovers_over_its_stone() {
        let Some(romfs) = dev_dump() else { return };
        let stones = stones(&romfs).unwrap();
        assert_eq!(stones.len(), 81);
        let distinct: std::collections::HashSet<_> = stones.values().collect();
        assert_eq!(distinct.len(), 81);
    }
}
