//! Writes a seed's drops, new-game edits and flows into a mod.

mod banc;
mod hook_flags;

use hook_flags::hook_flags;

use std::collections::{HashMap, HashSet};
use std::path::Path;

use anyhow::{Result, bail};
use ounce_formats::{Byml, BymlDoc, ModBuilder, Romfs, pack_file};
use zootr_hook::Cursor;
use zootr_hook::look::LookSpec;

use super::{Spot, Written};
use crate::ageless::toggles::Enabled;
use crate::bombchu_bags;
use crate::checks::{self, Drop, ItemCheck};
use crate::events::Flows;
use crate::flows::Rewrites;
use crate::game::Release;
use crate::gamedata::{GameData, Op};
use crate::hints::{Dedicated, Hint};
use crate::narrowing::maps_move;
use crate::prices::Pricing;
use crate::progress::Run;
use crate::progressive::Lines;
use crate::settings::{Bombchus, Bridge, Scrubs};
use crate::settings::{GATE_SHOP_SHIELDS, NewGame, TRADE_CHAIN};
use crate::starter_bags;
use crate::world::Era;
use crate::{
    ageless, ammo, blue_warps, bombchus, bombs, bridge, carpenters, chest_levels, chest_twins,
    cows, cutscenes, dampe, day_skulltulas, dig, door, enemies, entrances, fish, foreign, gamedata,
    gifts, goron_door, goron_pot, held, hints, ice_traps, jabu_mood, jabu_mouth, key_tints, keys,
    map_copies, medallions, navi, notice, patch, picked, pickups, presets, retry, rsdb, scrubs,
    sheik_crater, shops, spawn, standins, starting, steps, text, tracker, trade_chain, trap_chests,
    twins, woods_tunnel,
};

/// What both the flows and the mod's files need from the dump for a seed,
/// read once.
pub(super) struct Reads {
    /// The cows, when they give what's dealt.
    cows: Vec<cows::Cow>,
    /// The pond's fish, when they give what's dealt.
    fish: Vec<fish::Fish>,
    pieces: Vec<ItemCheck>,
    levels: chest_levels::Levels,
    twins: chest_twins::Twins,
    /// With shuffled entrances.
    doors: Option<Doors>,
    /// With hints on, the stones in the order the read flow takes them,
    /// each setting its read Bool (`hints::cases`).
    stones: Vec<String>,
}

/// What shuffled entrances write.
struct Doors {
    /// The writer's copy of the table, its arrival events renamed by the
    /// reveal.
    table: entrances::Table,
    /// The Bool each listed target sets, and the arrivals that set them.
    flags: Vec<String>,
    arrivals: Vec<entrances::reveal::Arrival>,
    /// Each landing marker and the event it stands in for.
    fallbacks: Vec<(String, String)>,
}

impl Reads {
    pub(super) fn load(
        romfs: &Romfs,
        drops: &HashMap<u64, Drop>,
        new_game: &NewGame,
    ) -> Result<Self> {
        // Any shuffle rewrites doors, and each target it lists reveals.
        let shuffle = entrances::Shuffle::of(new_game);
        let doors = match shuffle.any() {
            false => None,
            true => {
                let table = entrances::Table::read(romfs)?;
                let targets = shuffle.listed(&table)?;
                Some(Doors {
                    flags: entrances::reveal::flags(&table, &targets),
                    arrivals: entrances::reveal::plan(&table, &targets)?,
                    fallbacks: entrances::landing::fallbacks(&table)?,
                    table,
                })
            }
        };
        let twins = chest_twins::Twins::load(romfs)?;
        Ok(Self {
            cows: match new_game.cows {
                true => cows::find(romfs)?,
                false => Vec::new(),
            },
            fish: match new_game.fishsanity {
                true => fish::find(romfs)?,
                false => Vec::new(),
            },
            pieces: pickups::dealt(romfs, new_game)?,
            levels: levels(romfs, drops, new_game, &twins)?,
            twins,
            doors,
            stones: match new_game.stone_hints.on() {
                true => hints::cases(romfs)?,
                false => Vec::new(),
            },
        })
    }
}

/// The flows `new_game` and the gifts in `drops` rewrite, and the GameData
/// edits the skips need.
pub(super) fn flows(
    romfs: &Romfs,
    all: &Flows,
    new_game: &NewGame,
    drops: &HashMap<u64, Drop>,
    reads: &Reads,
) -> Result<(Rewrites, Vec<String>)> {
    let (mut rewrites, flags) = opening(romfs, all, new_game, &reads.stones)?;
    deals(romfs, all, &mut rewrites, new_game, drops, reads)?;
    crate::wrapper::pass(romfs, all, &mut rewrites)?;
    Ok((rewrites, flags))
}

/// [`flows`], reading what it needs.
#[cfg(test)]
pub(super) fn flows_alone(
    romfs: &Romfs,
    all: &Flows,
    new_game: &NewGame,
    drops: &HashMap<u64, Drop>,
) -> Result<(Rewrites, Vec<String>)> {
    let reads = Reads::load(romfs, drops, new_game)?;
    flows(romfs, all, new_game, drops, &reads)
}

/// The flows the skips, the starting items and the boot rewrite make, and
/// the GameData edits they need. `stones` are the read flow's cases.
fn opening(
    romfs: &Romfs,
    all: &Flows,
    new_game: &NewGame,
    stones: &[String],
) -> Result<(Rewrites, Vec<String>)> {
    // The opening movie and Navi's wake-up play in Kokiri Forest only.
    let skips = cutscenes::Skips {
        intro: new_game.skips.intro || boot(new_game).is_some(),
        ..new_game.skips.clone()
    };
    let (mut rewrites, mut flags) = cutscenes::skip(romfs, all, &skips)?;
    flags.extend(goron_door::flags(all));
    goron_door::talk(romfs, &mut rewrites)?;
    if new_game.quiet_navi {
        navi::quiet(romfs, &mut rewrites)?;
    }
    if new_game.bridge == Bridge::SixMedallions {
        bridge::keep_step(romfs, &mut rewrites)?;
        flags.push(bridge::start());
    }
    if new_game.stone_hints.on() {
        hints::quiet(romfs, &mut rewrites, stones, new_game.stone_hints)?;
    }
    if !new_game.magic_with_first_item {
        crate::magic::quiet(romfs, &mut rewrites)?;
    }
    flags.push(starting::navi_guide());
    flags.extend(gifts::egg::hatched(&new_game.on));
    trade_chain::cut_timers(romfs, &mut rewrites)?;
    crate::masks::write(romfs, new_game, &mut rewrites)?;
    // Rauru's gift, the Light Medallion or what was dealt there, comes in
    // the opening with the door open: `gifts::give_all`.
    if new_game.open_door {
        flags.extend(door::open(
            romfs,
            &mut rewrites,
            new_game.age == Era::Adult,
        )?);
    }
    // Before the grants, so a starting wallet or rupees land in it.
    if new_game.shuffle_kokiri_wallet {
        starter_bags::take_wallet(romfs, &mut rewrites)?;
    }
    let pouch = crate::inventory::Pouch::load(romfs)?.seeded(new_game);
    let grants = starting::with_gives(new_game.start.grants(&pouch), &new_game.give);
    starting::grant(romfs, &mut rewrites, &grants)?;
    let progress = [vec![goron_door::progress()], new_game.progress.clone()].concat();
    starting::replay(romfs, &mut rewrites, &progress)?;
    steps::hold(romfs, &mut rewrites, all, &progress)?;
    steps::dev_branch(romfs, &mut rewrites)?;
    crate::return_start::branch(romfs, &mut rewrites)?;
    if let Some(spawn) = boot(new_game) {
        let owned = new_game.start.owned();
        flags.extend(spawn::boot(romfs, all, &mut rewrites, &spawn, &owned)?);
    }
    Ok((rewrites, flags))
}

/// Rewrite the flows that give what `drops` dealt, and those the settings
/// change around them.
fn deals(
    romfs: &Romfs,
    all: &Flows,
    rewrites: &mut Rewrites,
    new_game: &NewGame,
    drops: &HashMap<u64, Drop>,
    reads: &Reads,
) -> Result<()> {
    if new_game.on.contains(TRADE_CHAIN) {
        trade_chain::deal(romfs, rewrites, drops)?;
    }
    // First: the race swaps its own questions about the Hookshot for its
    // Bools, and a chain by level the passes below put in its flow asks
    // the pouch for the Hookshot too.
    dampe::give(romfs, rewrites, drops)?;
    gifts::give_all(
        romfs,
        all,
        rewrites,
        drops,
        Lines::of(new_game),
        &new_game.on,
        Pricing::on(new_game.prices.merchants, new_game.seed),
    )?;
    reads.twins.write_moved(romfs, rewrites)?;
    reads.levels.give(romfs, all, rewrites)?;
    if new_game.shop_slots.is_some() {
        let slots = shops::slots(romfs)?;
        shops::sold::write(romfs, rewrites, &slots, new_game, drops)?;
        shops::rupees::write(romfs, rewrites)?;
        shops::bombs::write(romfs, rewrites)?;
    }
    if new_game.freestanding {
        goron_pot::rename(romfs, rewrites, drops)?;
    }
    carpenters::flows(romfs, rewrites, drops)?;
    let model = gifts::levels::model(all)?;
    let level = gifts::levels::Level {
        model: &model,
        lines: Lines::of(new_game),
    };
    if new_game.scrubs != Scrubs::Off {
        let scrubs = Pricing::on(new_game.prices.scrubs, new_game.seed);
        scrubs::write(romfs, rewrites, drops, new_game.scrubs, scrubs, level)?;
    }
    if new_game.cows {
        cows::give(romfs, rewrites, &reads.cows, drops, level)?;
    }
    fish::give(romfs, rewrites, &reads.fish, drops, level)?;
    if new_game.fortress_keys.moved() {
        carpenters::keys::give(romfs, rewrites, &reads.pieces, drops, Lines::of(new_game))?;
    }
    picked::delete_letter(romfs, rewrites, &picked::holders(&reads.pieces, drops))?;
    if ice_traps::springs(new_game) {
        ice_traps::flow(romfs, rewrites)?;
        let traps: Vec<&str> = ice_traps::actors(&new_game.foreign).collect();
        ice_traps::one_page(romfs, rewrites, &traps)?;
    }
    // Shuffled doors turn the adult Deku Tree on, so this covers them too.
    if new_game.on.contains(presets::ADULT_DEKU_TREE) {
        blue_warps::keep_age(romfs, rewrites)?;
    }
    if let Some(d) = &reads.doors {
        let runs = rsdb::events(romfs)?;
        entrances::reveal::flows(romfs, rewrites, &runs, &d.arrivals)?;
        entrances::landing::flows(romfs, rewrites, &runs, &d.fallbacks)?;
    }
    reads.twins.write_pointed(romfs, rewrites)?;
    Ok(())
}

/// Where `new_game` boots other than Link's bed, as `MAP/SPOT`: the
/// `--spawn` a test sets, else its age's start unless that's the bed.
fn boot(new_game: &NewGame) -> Option<String> {
    let start = new_game.entrances.spawns.of(new_game.age);
    let moved = *start != crate::entrances::Spawns::default().child;
    (new_game.spawn.clone()).or_else(|| moved.then(|| start.spawn()))
}

/// What every seed reads of the dump whatever it deals, read while the
/// caller reads the checks and places the items: those keep one core
/// busy, and these wait for no answer of theirs. Each is kept
/// ([`crate::per_seed`], [`crate::per_dump`]), so the step that wants it
/// finds it read, or waits for it here. A failure is that step's to
/// report: it asks again.
pub(super) fn read_ahead(romfs: &Romfs) {
    let read = || -> Result<()> {
        crate::gates::creators(romfs)?;
        let all = Flows::shared(romfs)?;
        crate::cutscenes::Catalogue::load_with(romfs, &all)?;
        crate::arrivals::all(romfs, &all)?;
        Ok(())
    };
    _ = read();
}

/// Apply `drops` (actor hash -> drop) to every Banc file, `new_game` to
/// GameData and the cutscenes, `hints` to the gossip stones, and `spoken`
/// to the lines the game says itself, and write the changed files as a mod.
/// A stop lands before each Banc file, and leaves the mod as it was.
#[allow(clippy::too_many_arguments)]
pub fn write_mod(
    romfs: &Romfs,
    mod_dir: &Path,
    drops: &HashMap<u64, Drop>,
    new_game: &NewGame,
    hints: &[Hint],
    spoken: &[Dedicated],
    spots: &[Spot],
    run: &Run,
) -> Result<Written> {
    check_drops(romfs, drops)?;
    let mut builder = ModBuilder::new(romfs, mod_dir)?;
    let all = Flows::shared(romfs)?;
    let reads = Reads::load(romfs, drops, new_game)?;
    let expanded = pickups::variants::drops(&reads.pieces, drops);
    let drops = &expanded;
    let (rewrites, flags) = flows(romfs, &all, new_game, drops, &reads)?;
    for (rel, data) in &rewrites {
        for to in crate::flows::copies(romfs, rel) {
            builder.write(&to, data)?;
        }
    }
    let gd = GameData::load(romfs)?;
    let slots = match new_game.shop_slots {
        None => Vec::new(),
        Some(_) => shops::slots(romfs)?,
    };
    let mut tables = standins::Tables::load(romfs)?;
    let shelves = shops::Shelves::new(&slots, drops, new_game, &gd, &tables)?;
    let mut parts = Parts::new(romfs, drops, new_game, reads, &gd)?;
    let stand_ins: Vec<(u64, String)> = (parts.stand_ins.iter())
        .map(|(hash, actor)| (pickups::variants::canonical(*hash), actor.clone()))
        .collect();
    let mut dealt = spots.to_vec();
    pickups::taken::put(&mut dealt, &stand_ins);
    let page = crate::znx_menu::page_text(romfs, &gd, &dealt, &new_game.entrances, hints)?;
    write_text(
        romfs,
        &mut builder,
        drops,
        new_game,
        &shelves,
        hints,
        spoken,
        page,
    )?;
    // Presets and `--default` edits go last, so they win over a skip's.
    let mut edits = flags;
    edits.extend(carpenters::start::edits(&gd, new_game.gerudo_fortress)?);
    edits.extend(new_game.defaults.iter().cloned());
    let mut data = BymlDoc::parse(&romfs.read(gamedata::PATH)?)?;
    let defaults = parts.game_data(&mut data.root, &gd, &slots, &shelves, &edits)?;
    let (fields, look, cursors) = parts.assets(&mut builder, &shelves, &mut tables)?;
    let mut maps = banc::Banc::new(&parts, &all, &shelves, &fields)?;
    for (rel, doc) in checks::take_bancs(romfs)? {
        run.check()?;
        maps.edit(&mut builder, rel, doc?)?;
    }
    let (actors, mut spots) = maps.finish(&mut builder)?;
    spots.extend(parts.fish.spots.iter().copied());
    // Last, once every holder's spot is known.
    gamedata::add_u64s(&mut data.root, &picked::entries(&spots))?;
    gamedata::add_u64s(&mut data.root, &shops::cursors::words(&cursors))?;
    // After the reveal renames the landings' arrival events.
    if let Some(d) = &parts.reads.doors {
        let (texts, flags) = entrances::landing::rows(&d.table)?;
        let texts: Vec<(u32, &str)> = texts.iter().map(|(h, t)| (*h, t.as_str())).collect();
        gamedata::add_unsaved_string64s(&mut data.root, &texts)?;
        gamedata::add_u64s(&mut data.root, &flags)?;
    }
    // Every stand-in is built by now.
    gamedata::add_bools(&mut data.root, &pickups::taken::flags(builder.written()))?;
    gamedata::add_valued_ints(&mut data.root, &crate::silver::ints(new_game.silver_rupees))?;
    builder.write(gamedata::PATH, &data.to_binary())?;
    bombs::write(&mut builder)?;
    if new_game.fast_fishing {
        crate::fishing::write_fast(&mut builder)?;
    }
    crate::menu_slots::write(&mut builder)?;
    crate::znx_menu::write(&mut builder)?;
    dig::write(romfs, &mut builder, drops, new_game)?;
    // After the seed's own files, which win over every mod, and before the
    // looks, which apply on top of the mods.
    let laid = crate::overlay::write(romfs, &mut builder, &new_game.overlays)?;
    // After ageless items, which add to the same sound users.
    crate::audio::write(&mut builder, &new_game.audio, new_game.seed)?;
    // Last: a feature copying a texture copies it as the dump has it.
    let mut custom_files = laid.notes;
    let colors = crate::colors::write(&mut builder, &new_game.colors, &laid.files)?;
    custom_files.extend(colors.into_iter().map(crate::overlay::ModNote::from));
    run.check()?;
    let files = builder.finish()?.len();
    run.mark_replaced();
    let keyed: Vec<_> = (parts.rupees.iter())
        .filter_map(|r| ammo::line(ammo::copied(r)?, Lines::of(new_game)))
        .collect();
    let release = Release::of(romfs.root());
    let table = patch::SeedTable {
        progressive: Lines::of(new_game),
        keyed: &keyed,
        flags: hook_flags(new_game),
        credits: &credits(new_game),
        spots: &spots,
        look: look.as_ref(),
        starts: &crate::return_start::seed_starts(&new_game.entrances.spawns),
        dream: &crate::dream::table(&dealt),
        no_randomizer_tab: new_game.no_randomizer_tab,
    };
    patch::install(mod_dir, release, &table)?;
    Ok(Written {
        defaults,
        actors,
        files,
        stand_ins,
        release,
        custom_files,
    })
}

/// Fail on an item in `drops` the mod can't place: one with no actor that
/// it doesn't write itself.
fn check_drops(romfs: &Romfs, drops: &HashMap<u64, Drop>) -> Result<()> {
    if let Some(item) = drops
        .values()
        .flat_map(|d| {
            [d.item.as_str()]
                .into_iter()
                .chain(d.swap.iter().flat_map(|s| [s.check, s.then]))
        })
        // Key copies, Red Rupee copies, other players' items, ice traps and
        // Bombchu Bags are written with the mod.
        .find(|i| {
            !keys::is_shuffled(i)
                && !foreign::is_copy(i)
                && !crate::known::is_ours(i)
                && ammo::copied(i).is_none()
                && !romfs.root().join(pack_file(i)).is_file()
        })
    {
        bail!("{item} isn't an actor");
    }
    Ok(())
}

/// Write the gifts' and the copies' captions, `hints` to the gossip stones,
/// and `spoken` to the lines the game says itself.
#[allow(clippy::too_many_arguments)]
fn write_text(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    drops: &HashMap<u64, Drop>,
    new_game: &NewGame,
    shelves: &shops::Shelves,
    hints: &[Hint],
    spoken: &[Dedicated],
    page: crate::text::NewFile,
) -> Result<()> {
    let mut lines = gifts::lines(drops, Lines::of(new_game));
    lines.push(scrubs::lines(drops, new_game.scrubs, Lines::of(new_game)));
    lines.extend(scrubs::sold_out(drops, new_game.scrubs));
    let fortress = new_game.fortress_keys.copies();
    let mut key_lines = key_tints::captions(&new_game.key_modes(), BOSS_COPIES, fortress);
    if maps_move(new_game).dealt() {
        key_lines.new.extend(map_copies::captions());
    }
    // Copies' own lines before the shelves', so a copy on a shelf takes its
    // caption from its own lines.
    let silver = crate::silver::items::captions(new_game.silver_rupees)?;
    let mut copies = vec![key_lines, silver, foreign::captions(&new_game.foreign)];
    if new_game.shop_slots.is_some() {
        copies.push(shops::captions(romfs, shelves, &new_game.foreign)?);
    }
    copies.extend([
        starter_bags::captions(new_game),
        crate::beans::captions(new_game.beans),
        notice::banners(),
        notice::senders(&new_game.players),
    ]);
    copies.extend(crate::return_start::captions(&new_game.entrances.spawns));
    if new_game.on.contains(crate::settings::ONE_TAP_SONGS) {
        copies.push(crate::songbook::captions());
    }
    copies.push(crate::znx_menu::captions());
    let files = [page];
    text::write(romfs, builder, &files, &lines, &copies, hints, spoken)
}

/// What `write_mod`'s passes share: the seed, and what's read and worked
/// out for it once.
struct Parts<'a> {
    romfs: &'a Romfs,
    drops: &'a HashMap<u64, Drop>,
    new_game: &'a NewGame,
    reads: Reads,
    picked: Vec<picked::Holder>,
    steps: pickups::steps::Steps,
    /// What each fish shows, a step at a time.
    fish: fish::Display,
    /// Each holder whose step copies stand by their module's own gate, with
    /// the program each waits on (`pickups::nodes::gates`).
    gates: HashMap<u64, Vec<Op>>,
    seats: pickups::seats::Seats,
    /// Every placement copied from a holder's, by the one it copies: each
    /// step's, then each boulder's seat.
    copies: Vec<(u64, u64)>,
    stand_ins: Vec<(u64, String)>,
    /// Every dealt check, a kept item's too: its map's alternative needs it.
    dealt: HashSet<u64>,
    twins: Vec<twins::Twin>,
    /// The scrubs that leave once they've sold.
    gone: Vec<(u64, String)>,
    /// The Red Rupee copies dealt.
    rupees: Vec<String>,
    /// Each enemy placement's drawn kind, when enemies shuffle.
    enemies: crate::enemies::shuffle::EnemyMap,
}

/// Each holder whose step copies can stand by its module's own gate instead
/// of a duplicated node (`pickups::nodes::gates`): one that lies until picked,
/// and whose drop no event names and puts in place.
///
/// A thief's call picks which step's key to drop by a Switch on each step's
/// BoolExp, and the flag that lets the key appear is set inside that very
/// call. A step gated on it reads false at the Switch, so her call always
/// drops the holder's own step: a key dealt 10 Arrows would hand a Red Rupee
/// to a Link holding a bow, and one dealt the Hookshot a second Hookshot
/// instead of the Longshot. The four Fortress keys keep their nodes.
fn module_gates(
    romfs: &Romfs,
    gd: &GameData,
    pieces: &[ItemCheck],
    picked: &[picked::Holder],
) -> Result<HashMap<u64, Vec<Op>>> {
    Ok((pickups::nodes::gates(romfs, gd)?)
        .into_iter()
        .filter(|(hash, _)| {
            (picked.iter()).any(|h| {
                h.hash == *hash
                    && matches!(h.after, picked::After::Taken(_))
                    && !(pieces.iter()).any(|c| c.hash == *hash && pickups::is_named(c))
            })
        })
        .collect())
}

impl<'a> Parts<'a> {
    fn new(
        romfs: &'a Romfs,
        drops: &'a HashMap<u64, Drop>,
        new_game: &'a NewGame,
        reads: Reads,
        gd: &GameData,
    ) -> Result<Self> {
        let pieces = &reads.pieces;
        let mut picked = picked::holders(pieces, drops);
        picked::hold(&mut picked, gd);
        let gates = module_gates(romfs, gd, pieces, &picked)?;
        let steps =
            pickups::steps::Steps::new(pieces, drops, Lines::of(new_game), &picked, gd, &gates)?;
        let seats = pickups::seats::Seats::new(pieces, drops, Lines::of(new_game));
        let fish = fish::Display::new(romfs, &reads.fish, drops, new_game)?;
        let copies = [steps.copies.as_slice(), &seats.pairs].concat();
        let stand_ins = pickups::stand_ins(pieces, drops, Lines::of(new_game));
        let dealt: HashSet<u64> = (checks::dealt(romfs, new_game)?.iter())
            .map(|c| c.hash)
            .collect();
        let twins = twins::find(romfs, |h| dealt.contains(&h), tracker::chest_flags(gd)?)?;
        let gone = scrubs::gone(drops, new_game.scrubs);
        Ok(Self {
            romfs,
            drops,
            new_game,
            reads,
            picked,
            steps,
            fish,
            gates,
            seats,
            copies,
            stand_ins,
            dealt,
            twins,
            gone,
            rupees: ammo::copies(drops.values().map(|d| d.item.as_str())),
            enemies: crate::enemies::shuffle::draw(romfs, new_game)?,
        })
    }

    /// The Bools the seed adds to GameData.
    fn bools(&self, slots: &[shops::Slot], shelves: &shops::Shelves) -> Vec<String> {
        let new_game = self.new_game;
        let mut bools = cows::flags(&self.reads.cows);
        bools.extend(fish::flags(&self.reads.fish));
        bools.extend(picked::flags(&self.picked));
        if new_game.shop_slots.is_some() {
            bools.extend(shops::sold::flags(slots, shops::Counts::of(new_game)));
            bools.extend(shelves.bools.iter().cloned());
        }
        bools.extend(gifts::flags(&new_game.on));
        bools.extend(dampe::flags(self.drops));
        bools.extend(crate::dream::flags(self.drops));
        if new_game.enemies == crate::settings::Enemies::None {
            bools.push(enemies::FLAG.into());
        }
        if new_game.fortress_keys.moved() {
            bools.extend(carpenters::keys::flags());
        }
        if let Some(d) = &self.reads.doors {
            bools.extend(d.flags.iter().cloned());
        }
        bools.extend(scrubs::flags(self.drops, new_game.scrubs));
        bools.extend(self.reads.stones.iter().map(|s| hints::read_flag(s)));
        bools
    }

    /// The BoolExps the seed adds to GameData.
    fn exps(&self, gd: &GameData, shelves: &shops::Shelves) -> Result<Vec<(String, Vec<Op>)>> {
        let aliases = self.twins.iter().filter_map(twins::Twin::alias);
        let mut exps: Vec<_> = aliases
            .map(|(name, of)| (name, vec![Op::Bool(of)]))
            .collect();
        exps.extend(picked::exps(&self.picked, &self.stand_ins));
        exps.extend(shelves.exps.iter().cloned());
        exps.extend(self.steps.exps.iter().cloned());
        exps.extend(self.fish.exps.iter().cloned());
        exps.extend(jabu_mood::exps(gd, self.new_game.adult_jabu)?);
        exps.extend(carpenters::valley::exps(gd)?);
        exps.extend(crate::escape::exps(gd)?);
        if self.new_game.on.contains(GATE_SHOP_SHIELDS) {
            exps.extend(shops::gate::exps());
        }
        Ok(exps)
    }

    /// Edit GameData's `root` for the seed, with `edits` (presets and
    /// defaults) last. Returns the edits as `name: old -> new`.
    fn game_data(
        &self,
        root: &mut Byml,
        gd: &GameData,
        slots: &[shops::Slot],
        shelves: &shops::Shelves,
        edits: &[String],
    ) -> Result<Vec<String>> {
        let new_game = self.new_game;
        trade_chain::never_counting(root)?;
        if new_game.on.contains(TRADE_CHAIN) {
            trade_chain::by_pouch(root)?;
        }
        let defaults = presets::apply(gd, root, edits)?;
        gamedata::add_bools(root, &self.bools(slots, shelves))?;
        gamedata::add_cleared_bools(root, &picked::held_flags(&self.picked))?;
        gamedata::add_ints(root, &new_game.ints)?;
        gamedata::add_exps(root, &self.exps(gd, shelves)?)?;
        let mut keyed = picked::pairs(&self.picked);
        keyed.extend(
            self.copies
                .iter()
                .copied()
                .filter(|&(of, _)| pickups::variants::canonical(of) == of),
        );
        keyed.extend(trap_chests::keyed(self.drops));
        // Each silver rupee's spot copy is a pickup taken once, as its rupee.
        keyed.extend(crate::silver::pairs(self.romfs, new_game.silver_rupees)?);
        gamedata::add_keys(root, &keyed)?;
        trap_chests::game_data(root, self.drops)?;
        if new_game.breakables_respawn {
            gamedata::respawn_on_load(root)?;
        }
        let fortress = new_game.fortress_keys.copies();
        for (copy, template, _) in
            &key_tints::made(new_game.key_modes().copies(), BOSS_COPIES, fortress)
        {
            let names = [copy.clone()];
            gamedata::join_structs(root, template.get(), &names, &[gamedata::IS_GET])?;
        }
        if new_game.bombchus == Bombchus::Bag {
            bombchu_bags::game_data(root)?;
        }
        crate::magic::meter::game_data(root)?;
        if crate::beans::made(new_game.beans, self.drops.values().map(|d| d.item.as_str())) {
            crate::beans::game_data(root)?;
        }
        if new_game.shuffle_kokiri_wallet {
            starter_bags::wallet_game_data(root)?;
        }
        crate::power_bracelet::game_data(root)?;
        crate::rescue::game_data(root)?;
        crate::znx_menu::game_data(root)?;
        crate::bronze_scale::game_data(root)?;
        crate::rocs_feather::game_data(root)?;
        let names: Vec<String> = new_game.foreign.iter().map(|f| f.actor.clone()).collect();
        if !names.is_empty() {
            gamedata::join_structs(root, keys::SMALL.get(), &names, &[gamedata::IS_GET])?;
        }
        if new_game.bridge == Bridge::SixMedallions {
            bridge::need_medallions(root)?;
        }
        if new_game.plant_beans {
            crate::beans::plant(root)?;
        }
        Ok(defaults)
    }

    /// Write the seed's events, stand-ins and other files outside the maps.
    /// Returns the fields the maps' actors take, and the ice traps' look.
    fn assets(
        &mut self,
        builder: &mut ModBuilder,
        shelves: &shops::Shelves,
        tables: &mut standins::Tables,
    ) -> Result<(Vec<String>, Option<LookSpec>, Vec<Cursor>)> {
        let (romfs, drops, new_game) = (self.romfs, self.drops, self.new_game);
        let mut fields = new_game.fields.clone();
        let mut events = rsdb::Events::load(romfs)?;
        steps::dev_event(&mut events)?;
        crate::return_start::event(&mut events)?;
        fields.extend(scrubs::fields(drops, new_game.scrubs));
        scrubs::events(drops, new_game.scrubs, &mut events)?;
        fields.extend(cows::fields(&self.reads.cows));
        self.models(builder, tables)?;
        cows::write(romfs, builder, tables, &mut events, &self.reads.cows)?;
        self.reads.twins.events(&mut events)?;
        self.reads.levels.events(&mut events)?;
        let look = if ice_traps::springs(new_game) {
            ice_traps::event(&mut events)?;
            ice_traps::sensor(romfs, builder, tables)?;
            ice_traps::thaw(builder)?;
            Some(ice_traps::look(romfs, builder)?)
        } else {
            None
        };
        if let Some(d) = &mut self.reads.doors {
            entrances::reveal::events(&d.arrivals, &mut events)?;
            entrances::landing::events(&d.fallbacks, &mut events)?;
            entrances::reveal::retarget(&mut d.table, &d.arrivals)?;
        }
        events.write(builder)?;
        let mut cursors = Vec::new();
        if new_game.shop_slots.is_some() {
            let (shelved, entries) = shops::write(romfs, builder, tables, shelves, new_game)?;
            fields.extend(shelved);
            cursors = entries;
        }
        if new_game.on.contains(GATE_SHOP_SHIELDS) {
            shops::gate::write(romfs, builder, &shelves.sold)?;
        }
        if new_game.day_skulltulas {
            day_skulltulas::write(romfs, builder)?;
        }
        sheik_crater::write(romfs, builder)?;
        jabu_mouth::write(romfs, builder, new_game.on.contains(presets::JABU_OPEN))?;
        woods_tunnel::write(romfs, builder)?;
        retry::write(romfs, builder)?;
        let pieces = &self.reads.pieces;
        fields.extend(pickups::write(
            romfs, builder, tables, pieces, drops, new_game,
        )?);
        if new_game.fortress_keys.moved() {
            let lines = Lines::of(new_game);
            fields.extend(carpenters::keys::fields(romfs, pieces, drops, lines)?);
        }
        self.steps.write(romfs, builder)?;
        held::write(romfs, builder, tables)?;
        if new_game.freestanding {
            goron_pot::write(romfs, builder, tables, drops, new_game)?;
        }
        let boots = Enabled::of(&new_game.on).boots();
        if !boots.is_empty() {
            ageless::gear::shortcut(tables, &boots)?;
        }
        crate::silver::write(romfs, builder, tables, new_game.silver_rupees)?;
        crate::escape::write(romfs, builder, tables)?;
        // Last, so a look reads every model the seed makes.
        self.fish.write(romfs, builder, tables)?;
        tables.write(builder)?;
        Ok((fields, look, cursors))
    }

    /// Write the item models the seed changes or adds, and their rows in
    /// `tables`.
    fn models(&self, builder: &mut ModBuilder, tables: &mut standins::Tables) -> Result<()> {
        let (romfs, drops, new_game) = (self.romfs, self.drops, self.new_game);
        // Before the stand-ins, so one holding bombchus copies the freed row,
        // and one holding nuts or sticks the row that keeps its bag.
        bombchus::write(builder, tables, new_game.bombchus)?;
        if new_game.bombchus == Bombchus::Bag {
            bombchu_bags::write(romfs, builder, tables)?;
        }
        starter_bags::write(romfs, new_game, builder, tables)?;
        if crate::beans::made(new_game.beans, drops.values().map(|d| d.item.as_str())) {
            crate::beans::write(romfs, builder, tables)?;
        }
        // Before the stand-ins, so one copying a magic item copies it apart.
        crate::magic::write(romfs, builder, tables, !new_game.magic_with_first_item)?;
        Enabled::of(&new_game.on).write(romfs, builder, tables, &new_game.colors)?;
        // Before the stand-ins, which copy a song's model as it's shown.
        let shown = new_game.foreign.iter().map(|f| f.shows.as_str());
        let items = drops.values().map(|d| d.item.as_str()).chain(shown);
        medallions::write(romfs, builder, tables, items)?;
        let fortress = new_game.fortress_keys.copies();
        key_tints::write(
            romfs,
            builder,
            tables,
            BOSS_COPIES,
            &new_game.key_modes(),
            fortress,
        )?;
        if maps_move(new_game).dealt() {
            map_copies::write(romfs, builder, tables)?;
        }
        crate::silver::items::write(romfs, builder, tables, new_game.silver_rupees)?;
        // One tag table for both: each adds its copies' rows.
        let mut tags = crate::rsdb::Tags::load(romfs)?;
        crate::marks::write(romfs, builder, tables, &mut tags)?;
        crate::chest_looks::write(romfs, builder, tables, &mut tags)?;
        tags.write(builder)?;
        foreign::write(
            romfs,
            builder,
            tables,
            &new_game.foreign,
            &new_game.key_modes(),
        )?;
        ammo::write(romfs, builder, tables, &self.rupees)
    }
}

/// Every seed deals boss key copies. A copy found in a chest that runs a
/// scene of its own is credited by the hook, which every seed carries.
const BOSS_COPIES: bool = true;

/// The items `drops` give through a chest's own copy of its event.
fn levels(
    romfs: &Romfs,
    drops: &HashMap<u64, Drop>,
    new_game: &NewGame,
    twins: &chest_twins::Twins,
) -> Result<chest_levels::Levels> {
    chest_levels::Levels::new(romfs, drops, Lines::of(new_game), sets(new_game), twins)
}

/// What each copy `new_game` deals sets as it's found: its key copies',
/// with maps and compasses moving theirs, and its silver rupees'.
fn sets(new_game: &NewGame) -> Vec<(String, crate::copies::Sets)> {
    let fortress = new_game.fortress_keys.copies();
    let mut sets = key_tints::sets(BOSS_COPIES, &new_game.key_modes(), fortress);
    if maps_move(new_game).dealt() {
        sets.extend(map_copies::sets());
    }
    sets.extend(crate::silver::items::sets(new_game.silver_rupees));
    sets
}

/// [`sets`] as the hook's table names it. Traps need none: the hook
/// freezes Link for any of them by name.
fn credits(new_game: &NewGame) -> Vec<(String, zootr_hook::Credit)> {
    crate::copies::as_credits(sets(new_game))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entrances::{Spawns, Start};
    use crate::known::actor;
    use crate::pickups::{BOSS_HEARTS, FORTRESS_KEYS};

    /// A new file wakes in the bed unless its age starts elsewhere: an
    /// adult start, a rolled start, or a test's `--spawn` over both.
    #[test]
    fn a_new_file_boots_at_its_ages_start() {
        let at = |age, spawns: Spawns, spawn: Option<&str>| {
            let mut new_game = NewGame {
                age,
                spawn: spawn.map(str::to_owned),
                ..NewGame::default()
            };
            new_game.entrances.spawns = spawns;
            boot(&new_game)
        };
        let vanilla = Spawns::default();
        assert_eq!(at(Era::Child, vanilla.clone(), None), None);
        assert_eq!(
            at(Era::Adult, vanilla.clone(), None),
            Some(vanilla.adult.spawn())
        );
        let lake = Start {
            map: "FakeLake_Child".into(),
            spot: "FakeShore".into(),
            warp: false,
            name: "Fake Lake".into(),
        };
        let rolled = Spawns {
            child: lake,
            ..vanilla
        };
        let shore = Some("FakeLake_Child/FakeShore".to_owned());
        assert_eq!(at(Era::Child, rolled.clone(), None), shore);
        let test = Some("FakeHill_Child/FakeTop");
        let booted = at(Era::Child, rolled, test);
        assert_eq!(booted.as_deref(), test, "a test's spawn wins");
    }

    /// A thief dealt ammo keeps its node, and a boss heart dealt the same
    /// doesn't: her call names each step's key and picks one by its BoolExp,
    /// and the flag that lets the key appear is set inside that call.
    #[test]
    fn a_called_holder_keeps_the_module_gate_out() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let arrows = actor::T_BOX_ARROW_BUNDLE_SMALL.get();
        let heart = 17948245526767051747;
        let keys: Vec<ItemCheck> = FORTRESS_KEYS.checks(&romfs).unwrap();
        let mut pieces: Vec<ItemCheck> = keys.clone();
        pieces.extend(
            BOSS_HEARTS
                .checks(&romfs)
                .unwrap()
                .into_iter()
                .filter(|c| c.hash == heart),
        );
        let drops: HashMap<u64, Drop> = (pieces.iter())
            .map(|c| (c.hash, Drop::from(arrows.to_owned())))
            .collect();
        let picked = picked::holders(&pieces, &drops);
        let gates = module_gates(&romfs, &gd, &pieces, &picked).unwrap();
        assert!(
            gates.contains_key(&heart),
            "a heart dealt ammo stands on Gohma's own flag"
        );
        for key in &keys {
            assert!(
                !gates.contains_key(&key.hash),
                "{} waits on her call",
                key.hash
            );
        }
    }

    #[test]
    fn every_seed_lands_what_goron_citys_trail_door_did() {
        use crate::goron_door::tests::{
            flags_land, opening_stops_darunias_son, talk_skips_the_arrival,
        };
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = Flows::load(&romfs).unwrap();
        let (rewrites, flags) =
            flows_alone(&romfs, &all, &NewGame::default(), &HashMap::new()).unwrap();
        let read = |name: &crate::known::Name| {
            let flow = ounce_formats::Flowchart::parse(&rewrites[&crate::flows::rel(name)]);
            flow.unwrap().unwrap()
        };
        assert!(talk_skips_the_arrival(&read(
            crate::known::flow::GET_STONE_OF_FIRE
        )));
        assert!(opening_stops_darunias_son(&read(starting::OPENING)));
        assert!(flags_land(&flags), "{flags:?}");
    }

    #[test]
    fn an_adult_start_holds_the_master_sword_only_from_the_start_inventory() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = Flows::load(&romfs).unwrap();
        let sword = actor::WEAPON_SWORD_MASTER.get();
        let opening = |start: serde_json::Value| {
            let settings = crate::settings::Settings::from([
                (crate::settings::STARTING_AGE.into(), "adult".into()),
                (starting::SETTING.into(), start),
            ]);
            let new_game = NewGame::from_settings(&settings, &[]).unwrap();
            let (rewrites, _) = flows_alone(&romfs, &all, &new_game, &HashMap::new()).unwrap();
            let rendered = |name: &crate::known::Name| {
                let flow = ounce_formats::Flowchart::parse(&rewrites[&crate::flows::rel(name)]);
                crate::flows::render(&flow.unwrap().unwrap())
            };
            (
                rendered(starting::OPENING),
                rendered(crate::known::flow::MARKET_CHILD_FIELD_CHILD_TO_ADULT),
            )
        };
        // Without it, the opening never names it: the pedestal's swap
        // gives it on his first pull back to adult.
        let (without, swap) = opening(serde_json::json!({}));
        assert!(!without.contains(sword));
        assert!(swap.contains(sword));
        let (with, _) = opening(serde_json::json!({ "master-sword": 1 }));
        assert!(with.contains(sword));
    }
}
