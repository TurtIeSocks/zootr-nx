//! A seed from Archipelago: the `.apznx` the `znx` world writes, read into
//! what a normal seed is made of. What writes one, and the room it's
//! played in, is `ap`.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use ounce_romfs::Romfs;
use serde::{Deserialize, Serialize};

use crate::foreign::{self, Foreign, Owner};
use crate::hints::{Hint, Kind, Place};
use crate::ice_traps;
use crate::known::ItemName;
use crate::settings::{IceTraps, Settings};
use crate::shuffle::Fixed;

pub mod deal;
pub mod ids;
pub mod options;

use deal::{Dealt, base, named_by_id};
use ids::Ids;

/// The game's name in Archipelago.
pub const GAME: &str = "Ocarina of Time (znx)";

/// The AP contract's version: what a game in progress needs to carry on
/// across an update (`compat`). A seed or room carries it, and this app
/// continues any whose version matches. Bump it whenever the contract
/// changes, then `zootr ap compat --write`.
pub const AP_COMPAT: u32 = 12;

/// The Int an AP seed adds, counting the received items the client has
/// given Link. It's kept in the save, so the count and the items Link holds
/// always roll back together.
pub const RECEIVED: &str = "Rando_ApReceived";

/// Slot 1 of a two-slot znx multiworld from AP's `Generate.py`: what the
/// contract's kept copy is checked against, and what the tests open.
pub const SAMPLE: &[u8] = include_bytes!("testdata/two_slots.apznx");

/// Refuses a room this app can't carry on, by its slot data: see
/// [`compatible`].
pub fn check_room(slot_data: &serde_json::Value) -> Result<()> {
    let version = slot_data["world_version"].as_str().unwrap_or("unknown");
    let compat = slot_data["compat"]
        .as_u64()
        .map(u32::try_from)
        .transpose()?;
    compatible("the room", compat, version)
}

/// Refuses `what` (a seed or a room) unless this app can carry it on: the
/// same AP contract ([`AP_COMPAT`]), or for one from before the contract
/// had a version, the very version that made it. No commas, since the
/// page splits a refusal on them.
fn compatible(what: &str, compat: Option<u32>, version: &str) -> Result<()> {
    let app = env!("CARGO_PKG_VERSION");
    match compat {
        Some(compat) => ensure!(
            compat == AP_COMPAT,
            "{what} needs AP compat {compat} and zootr-nx {app} has compat {AP_COMPAT}: finish it on a version with compat {compat}"
        ),
        None => ensure!(
            version == app,
            "{what} was made with zootr-nx {version} and this is {app}: finish it on {version}"
        ),
    }
    Ok(())
}

/// AP's class for a trap.
const TRAP: &str = "trap";
/// AP's class for an item a game needs to finish.
const PROGRESSION: &str = "progression";

/// Another slot's check as a stone names it: `<location> (<player>)`,
/// without control characters. A long one runs onto the stone's next page.
fn their_place(location: &str, player: &str) -> String {
    let (location, player) = (foreign::printable(location), foreign::printable(player));
    format!("{location} ({player})")
}

/// A `.apznx`, as kept with a seed so it reinstalls without the file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ApSeed {
    /// The version of the world that wrote it, the app's that reads it.
    pub world_version: String,
    /// The AP contract it was made under ([`AP_COMPAT`]). Seeds from
    /// before it have none, and only their own version carries them on.
    #[serde(default)]
    pub compat: Option<u32>,
    /// The exposed options' values, by setting id.
    pub settings: Settings,
    /// For every roll that isn't a placement.
    pub seed: u64,
    pub slot: String,
    pub player: u32,
    /// The room's server, from a file the room page served. Blank from
    /// the host's `.zip`, and in seeds kept from before it.
    #[serde(default)]
    pub server: String,
    /// The start inventory, as our AP item ids.
    #[serde(default)]
    pub start: Vec<u64>,
    /// The slot's DeathLink option. Seeds from before it read as off.
    #[serde(default)]
    pub death_link: bool,
    /// Every slot's name, by number, to name who sends Link an item.
    /// Seeds from before it name no one.
    #[serde(default)]
    pub players: BTreeMap<u32, String>,
    /// By check hash.
    pub placements: BTreeMap<u64, Placed>,
    /// The stones' hints, in order, with the hints option on. Seeds from
    /// before them have none.
    #[serde(default)]
    pub hints: Vec<ApHint>,
    /// Where each item a dedicated hint asks for waits, with its hint on.
    /// Seeds from before them have none.
    #[serde(default)]
    pub dedicated: Vec<ApHint>,
    /// What the world rolled beside the placements. Seeds from before it
    /// roll nothing, and the AP contract refuses them.
    #[serde(default)]
    pub rolls: Rolls,
}

/// What the world rolls for a seed beside its placements, which the
/// install takes instead of rolling.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rolls {
    /// Each priced check's price (a shop slot, a scrub, a merchant), by
    /// hash.
    #[serde(default)]
    pub prices: BTreeMap<u64, i32>,
    /// Where each shuffled door leads, as `EXIT=TARGET` pins: every one
    /// the seed's settings shuffle.
    #[serde(default)]
    pub doors: Vec<String>,
    /// Each age's start, when the seed shuffles them.
    #[serde(default)]
    pub spawns: Option<crate::entrances::SpawnPins>,
}

/// One hint: where one of this slot's items is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ApHint {
    /// At one of this slot's checks, by hash.
    Own { item: u64, own: u64 },
    /// At another slot's location, by its AP names.
    Theirs {
        item: u64,
        player: String,
        location: String,
    },
}

/// What AP put at one check.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Placed {
    /// One of ours, by AP item id.
    Own(u64),
    Foreign(ForeignItem),
}

/// Another player's item.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ForeignItem {
    pub player: u32,
    pub player_name: String,
    pub game: String,
    pub item: String,
    /// AP's class: progression, useful, filler or trap.
    pub class: String,
    /// Our AP item id, when the game is ours.
    #[serde(default)]
    pub id: Option<u64>,
}

/// An [`ApSeed`] as the generator takes it.
pub struct Resolved {
    pub fixed: Fixed,
    pub foreign: Vec<Foreign>,
    /// The start inventory, by actor.
    pub give: Vec<String>,
    pub hints: Vec<Hint>,
    /// The dedicated hints' answers, as [`ApSeed::dedicated`].
    pub dedicated: Vec<Hint>,
}

#[derive(Debug, Deserialize)]
struct Manifest {
    game: String,
    world_version: String,
    #[serde(default)]
    compat: Option<u32>,
    /// The room's, stamped in by the room page's download.
    #[serde(default)]
    server: String,
}

/// `name`'s JSON in `files`.
fn json<T: serde::de::DeserializeOwned>(
    files: &std::collections::HashMap<String, Vec<u8>>,
    name: &str,
) -> Result<T> {
    let data = files
        .get(name)
        .with_context(|| format!("the seed has no {name}"))?;
    serde_json::from_slice(data).with_context(|| format!("reading {name}"))
}

impl ApSeed {
    /// The `.apznx` at `path`. Refuses one this app can't carry on.
    pub fn read(path: &Path) -> Result<Self> {
        let data = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
        let seed = Self::from_zip(&data).with_context(|| format!("reading {}", path.display()))?;
        seed.check_compat()?;
        Ok(seed)
    }

    /// Refuses a seed made under another AP contract, whose checks, items
    /// or save may differ from this app's (see [`compatible`]). Every path
    /// that installs or connects one checks: a stored seed (a history
    /// reinstall, a share code) never passed [`read`].
    ///
    /// [`read`]: Self::read
    pub fn check_compat(&self) -> Result<()> {
        compatible("the seed", self.compat, &self.world_version)
    }

    pub fn from_zip(data: &[u8]) -> Result<Self> {
        let files = crate::zip::files(data)?;
        let manifest: Manifest = json(&files, "archipelago.json")?;
        Self::check_manifest(&manifest)?;
        #[derive(Deserialize)]
        struct SeedFile {
            settings: Settings,
            seed: u64,
            slot: String,
            player: u32,
            #[serde(default)]
            start: Vec<u64>,
            #[serde(default)]
            death_link: bool,
            #[serde(default)]
            players: BTreeMap<u32, String>,
            #[serde(default)]
            hints: Vec<ApHint>,
            #[serde(default)]
            dedicated: Vec<ApHint>,
            #[serde(default)]
            rolls: Rolls,
        }
        let seed: SeedFile = json(&files, "seed.json")?;
        Ok(Self {
            world_version: manifest.world_version,
            compat: manifest.compat,
            settings: seed.settings,
            seed: seed.seed,
            slot: seed.slot,
            player: seed.player,
            server: manifest.server,
            start: seed.start,
            death_link: seed.death_link,
            players: seed.players,
            placements: json(&files, "placements.json")?,
            hints: seed.hints,
            dedicated: seed.dedicated,
            rolls: seed.rolls,
        })
    }

    fn check_manifest(manifest: &Manifest) -> Result<()> {
        ensure!(
            manifest.game == GAME,
            "a seed for {}, not {GAME}",
            manifest.game
        );
        Ok(())
    }

    /// The seed's settings: the export's, with the file's options over them.
    /// A file that names no Frogs is from a world before it, and one that
    /// says `true` for a choice is from when that was a toggle. Each preset
    /// that follows a choice goes by it, in a file from before it.
    pub fn full_settings(&self) -> Settings {
        let mut options = self.settings.clone();
        crate::settings::old_toggles(&mut options);
        crate::settings::frogs_with_gifts(&mut options);
        let mut settings = base();
        settings.lay(options);
        options::follow(&mut settings);
        settings
    }

    /// The pins, copies and start inventory, checked against the deal: AP
    /// must have placed every check the deal shuffles, and no other.
    pub fn resolve(&self, romfs: &Romfs) -> Result<Resolved> {
        self.check_compat()?;
        let dealt = Dealt::new(romfs, &self.full_settings())?;
        let placed: BTreeSet<u64> = self.placements.keys().copied().collect();
        let missing: Vec<_> = dealt.free.difference(&placed).collect();
        let extra: Vec<_> = placed.difference(&dealt.free).collect();
        ensure!(
            missing.is_empty() && extra.is_empty(),
            "the seed doesn't match this version's checks: none placed at {missing:?}, unknown {extra:?}"
        );
        let ids = Ids::load()?;
        let actors = dealt.any_by_id(&ids)?;
        let actor = |id| by_id(&actors, id);
        // Another slot's settings can deal items this slot's never do.
        let ours = named_by_id(&ids);
        let theirs = |id| by_id(&ours, id);

        let mut fixed = Fixed::new();
        type Copy = (String, Option<String>, String, String, bool);
        let mut copies: BTreeMap<Copy, String> = BTreeMap::new();
        for (&hash, placed) in &self.placements {
            let item = match placed {
                Placed::Own(id) => actor(*id)?,
                Placed::Foreign(f) => {
                    // Another slot's trap shows as any game's trap does.
                    let (shows, model) = match (f.game == GAME, f.id) {
                        (true, Some(id)) if f.class != TRAP => (theirs(id)?, None),
                        _ => (
                            foreign::STAND_IN.get().to_owned(),
                            Some(foreign::class_model(&f.class)),
                        ),
                    };
                    let progression = f.class == PROGRESSION;
                    let key = (
                        shows,
                        model,
                        f.item.clone(),
                        f.player_name.clone(),
                        progression,
                    );
                    let next = foreign::actor(copies.len() + 1);
                    copies.entry(key).or_insert(next).clone()
                }
            };
            fixed.insert(hash, item);
        }
        let mut foreign: Vec<Foreign> = copies
            .into_iter()
            .map(
                |((shows, model, item, player, progression), actor)| Foreign {
                    actor,
                    shows,
                    model,
                    owner: Owner::Player {
                        item,
                        player,
                        progression,
                    },
                },
            )
            .collect();
        if dealt.new_game.ice_traps != IceTraps::Off {
            foreign.push(ice_traps::received(romfs)?);
        }
        let give = self
            .start
            .iter()
            .map(|&id| actor(id))
            .collect::<Result<_>>()?;
        let area = |hash| match dealt.checks.iter().find(|c| c.hash == hash) {
            Some(c) => Ok(Place::Area(c.area.clone())),
            None => bail!("a hint names check {hash}, which this version doesn't have"),
        };
        let hint = |h: &ApHint| -> Result<Hint> {
            let (item, place, hash) = match h {
                ApHint::Own { item, own } => (item, area(*own)?, Some(*own)),
                ApHint::Theirs {
                    item,
                    player,
                    location,
                } => (item, Place::Words(their_place(location, player)), None),
            };
            Ok(Hint {
                kind: Kind::Item,
                place,
                item: actor(*item)?,
                hash,
            })
        };
        let hints = |given: &[ApHint]| given.iter().map(hint).collect::<Result<_>>();
        Ok(Resolved {
            fixed,
            foreign,
            give,
            hints: hints(&self.hints)?,
            dedicated: hints(&self.dedicated)?,
        })
    }
}

/// The actor `table` gives AP id `id`.
fn by_id(table: &HashMap<u64, ItemName>, id: u64) -> Result<String> {
    match table.get(&id) {
        Some(a) => Ok(a.to_string()),
        None => bail!("no item has AP id {id}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::english::same;
    use crate::game::dev_dump;
    use crate::generate::{Extras, generate};
    use crate::progress::Run;
    use crate::settings::{
        At, BossEntrances, DungeonEntrances, FortressKeys, Frogs, OpenForest, Setting,
    };

    /// [`SAMPLE`], as if an older version's world wrote it under this
    /// AP contract.
    fn two_slots() -> ApSeed {
        let mut seed = ApSeed::from_zip(SAMPLE).unwrap();
        seed.compat = Some(AP_COMPAT);
        seed
    }

    /// [`SAMPLE`] as the room page serves it: its server stamped into
    /// `archipelago.json`, which it stores uncompressed.
    const TWO_SLOTS_ROOM: &[u8] = include_bytes!("testdata/two_slots_room.apznx");

    #[test]
    fn a_seed_from_the_room_page_names_its_server() {
        let room = ApSeed::from_zip(TWO_SLOTS_ROOM).unwrap();
        assert_eq!(room.server, "archipelago.gg:38281");
        assert_eq!(room.placements, two_slots().placements);
        // The host's .zip leaves it blank.
        assert_eq!(two_slots().server, "");
    }

    #[test]
    fn a_seed_from_ap_reads_its_settings_placements_and_players() {
        let seed = two_slots();
        assert_eq!((seed.slot.as_str(), seed.player), ("Link", 1));
        assert_eq!(seed.settings.get(Setting::OpenForest), Some(&true.into()));
        // Written before the DeathLink option: it reads as off.
        assert!(!seed.death_link);
        let foreign: Vec<_> = (seed.placements.values())
            .filter_map(|p| match p {
                Placed::Foreign(f) => Some(f),
                Placed::Own(_) => None,
            })
            .collect();
        assert!(!foreign.is_empty());
        assert!(
            foreign
                .iter()
                .all(|f| f.player_name == "Zelda" && f.id.is_some())
        );
        assert!(
            seed.placements
                .values()
                .any(|p| matches!(p, Placed::Own(_)))
        );
    }

    /// Archipelago's Open Forest opens the forest for both ages, in a
    /// world from when it was a toggle too. Any other pick leaves adult
    /// Mido where he is.
    #[test]
    fn an_archipelago_open_forest_opens_it_for_both_ages() {
        needs_names!();

        let game = |pick: serde_json::Value| {
            let seed = ApSeed {
                settings: Settings::from([(Setting::OpenForest, pick)]),
                ..two_slots()
            };
            let settings = seed.full_settings();
            crate::start_edits::new_game(&settings).unwrap()
        };
        let adult = format!(
            "{}=false",
            crate::known::flag::KOKIRI_FOREST_NPC_KOKIRI_MIDO_ADULT_BLOCKER
        );
        for pick in [true.into(), OpenForest::Open.into()] {
            let open = game(pick);
            assert!(open.on.has(OpenForest::Open) && open.on.has(Setting::OpenForestAdult));
            assert!(open.defaults.contains(&adult));
        }
        for pick in [
            false.into(),
            OpenForest::Closed.into(),
            OpenForest::ExitOnly.into(),
        ] {
            let shut = game(pick);
            assert!(!shut.on.has(OpenForest::Open) && !shut.on.has(Setting::OpenForestAdult));
            assert!(!shut.defaults.contains(&adult));
        }
    }

    /// NPC Gifts dealt the frogs' heart pieces in a world before Frogs. One
    /// that names Frogs keeps what it says.
    #[test]
    fn a_seed_from_before_frogs_keeps_their_heart_pieces_with_npc_gifts() {
        let frogs = |options: &[(Setting, serde_json::Value)]| {
            let seed = ApSeed {
                settings: options.iter().cloned().collect(),
                ..two_slots()
            };
            seed.full_settings().get(Setting::Frogs).cloned()
        };
        let gifts = (Setting::NpcGifts, true.into());
        assert_eq!(
            frogs(std::slice::from_ref(&gifts)),
            Some(Frogs::HeartPieces.into())
        );
        assert_eq!(
            frogs(&[gifts, (Setting::Frogs, Frogs::Off.into())]),
            Some(Frogs::Off.into())
        );
    }

    #[test]
    fn a_seed_of_another_game_is_refused() {
        let manifest = Manifest {
            game: "Ocarina of Time".into(),
            world_version: env!("CARGO_PKG_VERSION").into(),
            compat: Some(AP_COMPAT),
            server: String::new(),
        };
        let refused = ApSeed::check_manifest(&manifest).unwrap_err().to_string();
        assert!(refused.contains("not Ocarina of Time (znx)"), "{refused}");
    }

    #[test]
    fn a_seed_under_this_contract_opens_on_any_version() {
        let seed = two_slots();
        assert_ne!(seed.world_version, env!("CARGO_PKG_VERSION"));
        assert!(seed.check_compat().is_ok());
    }

    #[test]
    fn a_seed_under_another_contract_is_refused_however_it_installs() {
        let seed = ApSeed {
            compat: Some(AP_COMPAT + 1),
            ..two_slots()
        };
        let needs = format!("needs AP compat {}", AP_COMPAT + 1);
        let refused = seed.check_compat().unwrap_err().to_string();
        assert!(refused.contains(&needs), "{refused}");
        // A history reinstall or a share code builds from the stored seed.
        let Some(romfs) = dev_dump() else { return };
        let refused = seed.resolve(&romfs).err().unwrap().to_string();
        assert!(refused.contains(&needs), "{refused}");
    }

    #[test]
    fn a_seed_from_before_the_contract_opens_only_on_its_own_version() {
        let old = ApSeed::from_zip(SAMPLE).unwrap();
        assert_eq!(old.compat, None);
        let refused = old.check_compat().unwrap_err().to_string();
        assert!(refused.contains("made with zootr-nx 0.4.0"), "{refused}");
        let ours = ApSeed {
            world_version: env!("CARGO_PKG_VERSION").into(),
            ..old
        };
        assert!(ours.check_compat().is_ok());
    }

    #[test]
    fn a_room_carries_on_by_its_contract_or_else_its_version() {
        let ours = env!("CARGO_PKG_VERSION");
        let room = |version: &str, compat: Option<u32>| serde_json::json!({ "world_version": version, "compat": compat, "settings": {} });
        assert!(check_room(&room("0.4.0", Some(AP_COMPAT))).is_ok());
        assert!(check_room(&room(ours, None)).is_ok());
        let refusals = [
            room(ours, Some(AP_COMPAT + 1)),
            room("0.4.0", None),
            serde_json::json!({}),
        ];
        for room in refusals {
            let refused = check_room(&room).unwrap_err().to_string();
            assert!(
                !refused.contains(", "),
                "the page splits a refusal on commas: {refused}"
            );
        }
    }

    #[test]
    fn a_seed_resolves_to_a_pin_for_every_free_check_and_a_copy_per_item_and_player() {
        let Some(romfs) = dev_dump() else { return };
        let seed = two_slots();
        let resolved = seed.resolve(&romfs).unwrap();
        assert!(resolved.fixed.keys().eq(seed.placements.keys()));
        let copies: BTreeSet<_> = (resolved.fixed.values())
            .filter(|i| foreign::is_foreign(i))
            .collect();
        assert_eq!(copies.len(), resolved.foreign.len());
        assert!(
            resolved
                .foreign
                .iter()
                .all(|f| matches!(&f.owner, Owner::Player { player, .. } if player == "Zelda"))
        );
        // Zelda's items are ours, so each copy shows the item itself.
        assert!(
            resolved
                .foreign
                .iter()
                .all(|f| f.shows != foreign::STAND_IN.get())
        );
        assert!(resolved.foreign.iter().all(|f| f.model.is_none()));
    }

    #[test]
    fn our_item_from_another_slot_shows_itself_though_this_slot_lacks_it() {
        let Some(romfs) = dev_dump() else { return };
        let mut seed = two_slots();
        // The fixture deals no medallions: only another slot's settings could.
        let medal = crate::known::item::MEDAL_LIGHT.get();
        let id = Ids::load().unwrap().item_id(medal).unwrap();
        *seed.placements.values_mut().next().unwrap() = Placed::Foreign(ForeignItem {
            player: 2,
            player_name: "Zelda".into(),
            game: GAME.into(),
            item: "Light Medallion".into(),
            class: "progression".into(),
            id: Some(id),
        });
        let resolved = seed.resolve(&romfs).unwrap();
        assert!(resolved.foreign.iter().any(|f| f.shows == medal));
    }

    #[test]
    fn another_slot_s_place_drops_control_characters() {
        assert_eq!(
            their_place(" Fake Pot\u{e} 3", "Zel\u{e}da"),
            "Fake Pot 3 (Zelda)"
        );
    }

    #[test]
    fn hints_name_link_s_own_checks_by_area_and_another_slot_s_by_name() {
        // The stones' hints and the dedicated hints' answers alike.
        let Some(romfs) = dev_dump() else { return };
        let mut seed = two_slots();
        // Written before hints, the fixture has none.
        let before = seed.resolve(&romfs).unwrap();
        assert!(before.hints.is_empty() && before.dedicated.is_empty());
        let own = |(&hash, p): (&u64, &Placed)| match p {
            Placed::Own(id) => Some((hash, *id)),
            Placed::Foreign(_) => None,
        };
        let (own, item) = seed.placements.iter().find_map(own).unwrap();
        let location = "Fake Pot 3".to_string();
        let player = "Zelda".to_string();
        seed.hints = vec![
            ApHint::Own { item, own },
            ApHint::Theirs {
                item,
                player,
                location,
            },
        ];
        seed.dedicated = seed.hints.clone();
        let resolved = seed.resolve(&romfs).unwrap();
        let dealt = Dealt::new(&romfs, &seed.full_settings()).unwrap();
        let area = dealt
            .checks
            .iter()
            .find(|c| c.hash == own)
            .unwrap()
            .area
            .clone();
        let item = resolved.fixed[&own].clone();
        let words = Place::Words("Fake Pot 3 (Zelda)".into());
        let want = [(Place::Area(area), Some(own)), (words, None)].map(|(place, hash)| Hint {
            kind: Kind::Item,
            place,
            item: item.clone(),
            hash,
        });
        assert_eq!(resolved.hints, want);
        assert_eq!(resolved.dedicated, want);
    }

    #[test]
    fn another_game_s_items_show_their_class_s_model() {
        let Some(romfs) = dev_dump() else { return };
        let mut seed = two_slots();
        let classes = ["progression", "useful", "filler", "trap"];
        for (placed, class) in seed.placements.values_mut().zip(classes) {
            *placed = Placed::Foreign(ForeignItem {
                player: 3,
                player_name: "Saria".into(),
                game: "FakeGame".into(),
                item: format!("Fake {class}"),
                class: class.into(),
                id: None,
            });
        }
        let resolved = seed.resolve(&romfs).unwrap();
        let shown = |class: &str| {
            let f = resolved
                .foreign
                .iter()
                .find(|f| matches!(&f.owner, Owner::Player { item, .. } if *item == format!("Fake {class}")));
            let f = f.unwrap();
            assert_eq!(f.shows, foreign::STAND_IN.get());
            f.model.clone().unwrap()
        };
        let filler = foreign::class_model("filler");
        assert_eq!(shown("progression"), foreign::class_model("progression"));
        assert_eq!(shown("useful"), foreign::class_model("useful"));
        assert_eq!(shown("filler"), filler);
        assert_eq!(shown("trap"), filler);
    }

    #[test]
    fn a_seed_with_traps_holds_link_s_own_and_gives_the_room_s() {
        let Some(romfs) = dev_dump() else { return };
        let mut seed = two_slots();
        let trap = crate::ice_traps::POOLED;
        let without = seed.resolve(&romfs).unwrap();
        assert!(!without.foreign.iter().any(|f| f.actor == trap));
        let id = Ids::load().unwrap().item_id(trap).unwrap();
        let mut spots = seed.placements.values_mut();
        *spots.next().unwrap() = Placed::Own(id);
        // Link's trap in Zelda's world: hers to find, shown as a trap.
        *spots.next().unwrap() = Placed::Foreign(ForeignItem {
            player: 2,
            player_name: "Zelda".into(),
            game: GAME.into(),
            item: "Ice Trap".into(),
            class: TRAP.into(),
            id: Some(id),
        });
        seed.settings.set(Setting::IceTraps, IceTraps::Some);
        let resolved = seed.resolve(&romfs).unwrap();
        assert!(resolved.fixed.values().any(|i| i == trap));
        let received = resolved.foreign.iter().find(|f| f.actor == trap).unwrap();
        assert!(matches!(received.owner, Owner::Trap { .. }));
        // The received notice names it: the trap's own name, not a disguise.
        let named = crate::copies::label(&crate::ice_traps::pooled());
        let captions = foreign::captions(&resolved.foreign);
        let name = captions.new.iter().find(|l| l.label == named).unwrap();
        assert!(matches!(&name.says, crate::text::Says::Text(t) if t == crate::ice_traps::NAME));
        let hers = (resolved.foreign.iter())
            .find(|f| matches!(&f.owner, Owner::Player { item, .. } if item == "Ice Trap"))
            .unwrap();
        assert_eq!(hers.model, Some(foreign::class_model(TRAP)));
    }

    /// What `extras` installs from `seed` with the fixture's settings.
    fn installed(romfs: &Romfs, seed: u64, extras: &Extras) -> crate::generate::Report {
        let settings = two_slots().full_settings();
        let dir = scratch::dir(&format!("zootr-ap-{seed}"));
        generate(romfs, &dir, seed, &settings, extras, &Run::silent()).unwrap()
    }

    #[test]
    fn a_seed_from_ap_always_installs_the_same_mod_with_its_items_for_others() {
        let Some(romfs) = dev_dump() else { return };
        let ap = two_slots();
        let extras = Extras::ap(ap.clone());
        let report = installed(&romfs, ap.seed, &extras);
        assert_eq!(report, installed(&romfs, ap.seed, &extras));
        let others = (report.spots.iter())
            .filter(|s| foreign::is_foreign(&s.item))
            .count();
        let foreign = (ap.placements.values())
            .filter(|p| matches!(p, Placed::Foreign(_)))
            .count();
        assert_eq!(others, foreign);
        assert!(
            report
                .spots
                .iter()
                .any(|s| s.item_name.ends_with(" for Zelda"))
        );
    }

    #[test]
    fn a_seed_from_ap_of_our_own_items_installs_what_the_shuffle_dealt() {
        let Some(romfs) = dev_dump() else { return };
        let shuffled = installed(&romfs, 7, &Extras::default());
        let ids = Ids::load().unwrap();
        let mut ap = two_slots();
        let free = Dealt::new(&romfs, &ap.full_settings()).unwrap().free;
        ap.placements = (shuffled.spots.iter())
            .filter(|s| free.contains(&s.hash))
            .map(|s| {
                (
                    s.hash,
                    Placed::Own(ids.item_id(same(&ItemName::of(&s.item))).unwrap()),
                )
            })
            .collect();
        ap.start.clear();
        let from_ap = installed(&romfs, 7, &Extras::ap(ap));
        let items = |r: &crate::generate::Report| {
            (r.spots.iter())
                .map(|s| (s.hash, *same(&ItemName::of(&s.item))))
                .collect::<BTreeMap<_, _>>()
        };
        assert_eq!(items(&from_ap), items(&shuffled));
    }

    /// Why a seed from AP won't install once a setting is put at `at`.
    fn refusal(romfs: &Romfs, at: At) -> String {
        let ap = two_slots();
        let mut settings = ap.full_settings();
        settings.choose(at);
        refused(romfs, ap, &settings)
    }

    /// Why `ap` won't install with `settings`.
    fn refused(romfs: &Romfs, ap: ApSeed, settings: &Settings) -> String {
        let dir = scratch::dir("zootr-ap-refused");
        let refused = generate(
            romfs,
            &dir,
            ap.seed,
            settings,
            &Extras::ap(ap),
            &Run::silent(),
        );
        refused.unwrap_err().to_string()
    }

    /// The world rolls the doors and starts, so a seed that moves any
    /// carries every one.
    #[test]
    fn a_seed_from_ap_refuses_doors_its_world_didnt_roll() {
        let Some(romfs) = dev_dump() else { return };
        let (doors, starts) = ("doors its world rolled", "starts its world rolled");
        for (at, why) in [
            (DungeonEntrances::On.at(), doors),
            (At::On(Setting::ShuffleOverworldEntrances), doors),
            (BossEntrances::On.at(), doors),
            (At::On(Setting::ShuffleSpawns), starts),
        ] {
            let refused = refusal(&romfs, at);
            assert!(refused.contains(why), "{refused}");
        }
    }

    /// The world rolls the prices, so a seed file carries them.
    #[test]
    fn a_seed_from_ap_without_its_prices_is_refused() {
        let Some(romfs) = dev_dump() else { return };
        let mut ap = two_slots();
        ap.rolls.prices.clear();
        let refused = refused(&romfs, ap.clone(), &ap.full_settings());
        assert!(refused.contains("prices its world rolled"), "{refused}");
    }

    /// The world rolls Fortress Keys Mixed, so a seed file never holds it.
    #[test]
    fn a_seed_from_ap_refuses_an_option_its_world_rolls() {
        let Some(romfs) = dev_dump() else { return };
        let refused = refusal(&romfs, FortressKeys::Mixed.at());
        assert!(refused.contains("never fortress-keys=mixed"), "{refused}");
    }

    #[test]
    fn a_start_item_outside_the_pool_is_given() {
        let Some(romfs) = dev_dump() else { return };
        let mut seed = two_slots();
        // The fixture deals no medallions: only AP's start inventory could.
        let medal = crate::known::item::MEDAL_LIGHT.get();
        seed.start = vec![Ids::load().unwrap().item_id(medal).unwrap()];
        assert_eq!(seed.resolve(&romfs).unwrap().give, [medal]);
    }

    #[test]
    fn a_seed_missing_a_check_is_refused() {
        let Some(romfs) = dev_dump() else { return };
        let mut seed = two_slots();
        seed.placements.pop_first();
        let refused = seed.resolve(&romfs).err().unwrap().to_string();
        assert!(refused.contains("none placed at"), "{refused}");
    }
}
