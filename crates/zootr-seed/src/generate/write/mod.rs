//! Writes a seed's drops, new-game edits and flows into a mod.

mod banc;
mod hook_flags;
mod parts;

use hook_flags::hook_flags;
use parts::Parts;

use std::collections::{HashMap, HashSet};
use std::path::Path;

use anyhow::{Result, bail, ensure};
use ounce_formats::Byml;
use ounce_romfs::{ModBuilder, Romfs, pack_file};
use zootr_hook::Cursor;
use zootr_hook::look::LookSpec;

use super::{Rolled, Spot, Written};
use crate::actors;
use crate::ageless::toggles::Enabled;
use crate::checks::{self, Dropped, ItemCheck};
use crate::events::Flows;
use crate::flows::Rewrites;
use crate::game::Release;
use crate::gamedata::{GameData, Op};
use crate::goals::Gate;
use crate::hints::{Dedicated, Hint};
use crate::holders::links::Links;
use crate::keys::KeyModes;
use crate::known::ItemName;
use crate::made::Wanted;
use crate::narrowing::maps_move;
use crate::progress::{Run, Step};
use crate::progressive::Lines;
use crate::settings::{Scrubs, Setting, SilverModes, Trials};
use crate::starter_bags;
use crate::world::Era;
use crate::{
    adult_jabu, ageless, ammo, blue_warps, bombchus, bombs, bridge, carpenters, chest_fairies,
    chest_levels, chest_twins, cows, cutscenes, dampe, day_skulltulas, dig, door, entrances,
    fairies, fish, foreign, gamedata, get_window, gifts, goron_door, goron_pot, held, hints,
    hook_event, ice_traps, jabu_mood, jabu_mouth, jabu_wall, key_tints, keys, map_copies, navi,
    notes, notice, opening, patch, picked, pickups, presets, retry, rsdb, scrubs, sheik_crater,
    shops, spawn, starting, text, trade_chain, trap_chests, twins, woods_tunnel,
};

/// What both the flows and the mod's files need from the dump for a seed,
/// read once.
struct Reads {
    /// The people who wait for their souls.
    people: Vec<crate::statues::Person>,
    /// Whether Sheik stands in Ganon's Castle, with a hint to say.
    castle_sheik: bool,
    /// The cows, when they give what's dealt.
    cows: Vec<cows::Cow>,
    /// The pond's fish, when they give what's dealt.
    fish: Vec<fish::Fish>,
    /// The readable signs, when they give what's dealt.
    signs: Vec<crate::signs::Sign>,
    /// The fairies, when they give what's dealt.
    fairies: Vec<fairies::Fairy>,
    pieces: Vec<ItemCheck>,
    /// Which placements count as which check.
    links: &'static Links,
    levels: chest_levels::Levels,
    twins: chest_twins::Twins,
    /// With shuffled entrances.
    doors: Option<Doors>,
    /// With hints on, the stones in the order the read flow takes them,
    /// each setting its read Bool (`hints::cases`).
    stones: Vec<String>,
    /// The hints people, signs and doors tell, each setting its read Bool
    /// too.
    spoken: Vec<Dedicated>,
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
    fn load(
        romfs: &Romfs,
        drops: &HashMap<u64, Dropped>,
        new_game: &Rolled,
        spoken: &[Dedicated],
    ) -> Result<Self> {
        // Any shuffle rewrites doors, and each target it lists reveals.
        let shuffle = entrances::Shuffle::of(new_game);
        let doors = match shuffle.any() {
            false => None,
            true => {
                let mut table = entrances::Table::read(romfs)?;
                cutscenes::doors(new_game, &mut table)?;
                crate::presets::doors(&new_game.on, &mut table)?;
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
        let links = Links::of(new_game);
        let (mut fish, mut signs, mut fairies) = (Vec::new(), Vec::new(), Vec::new());
        if new_game.on.has(Setting::Fishsanity) {
            fish = fish::find(romfs)?;
            fish.iter_mut().for_each(|f| f.check = links.main(f.hash));
        }
        if new_game.on.has(Setting::Signs) {
            signs = crate::signs::find(romfs)?;
            signs.iter_mut().for_each(|s| s.check = links.main(s.hash));
        }
        if new_game.on.has(Setting::Fairies) {
            fairies = fairies::find(romfs)?;
            (fairies.iter_mut()).for_each(|f| f.check = links.main(f.hash));
        }
        let pieces = pickups::dealt(romfs, new_game)?;
        let mut people =
            crate::statues::find(romfs, new_game, &scrubs::gone(drops, new_game.scrubs))?;
        crate::statues::mark(romfs, &mut people, &pieces)?;
        let castle_sheik = hints::says(spoken, Setting::SheikLightArrowsHint);
        if castle_sheik {
            people.extend(crate::castle_sheik::person(new_game));
        }
        people.extend(dogs(new_game).people(new_game));
        Ok(Self {
            people,
            castle_sheik,
            cows: match new_game.on.has(Setting::Cows) {
                true => cows::find(romfs)?,
                false => Vec::new(),
            },
            fish,
            signs,
            fairies,
            pieces,
            links,
            levels: levels(romfs, drops, new_game, &twins)?,
            twins,
            doors,
            stones: match new_game.stone_hints.on() {
                true => hints::cases(romfs)?,
                false => Vec::new(),
            },
            spoken: spoken.to_vec(),
        })
    }
}

/// The flows `new_game` and the gifts in `drops` rewrite, and the GameData
/// edits the skips need.
fn flows<'a>(
    romfs: &'a Romfs,
    all: &Flows,
    new_game: &Rolled,
    drops: &HashMap<u64, Dropped>,
    reads: &Reads,
) -> Result<(Rewrites<'a>, Vec<String>)> {
    let (mut rewrites, flags) = opening(romfs, all, new_game, &reads.stones)?;
    crate::foe_drops::scenes::write(&mut rewrites, new_game, &reads.pieces, reads.links)?;
    deals(all, &mut rewrites, new_game, drops, reads)?;
    crate::time_savers::after_gifts(&mut rewrites, &new_game.on)?;
    crate::wrapper::pass(all, &mut rewrites)?;
    Ok((rewrites, flags))
}

/// [`flows`], reading what it needs.
#[cfg(test)]
pub(super) fn flows_alone<'a>(
    romfs: &'a Romfs,
    all: &Flows,
    new_game: &Rolled,
    drops: &HashMap<u64, Dropped>,
) -> Result<(Rewrites<'a>, Vec<String>)> {
    let reads = Reads::load(romfs, drops, new_game, &[])?;
    flows(romfs, all, new_game, drops, &reads)
}

/// The flows the skips, the starting items and the boot rewrite make, and
/// the GameData edits they need. `stones` are the read flow's cases.
pub(super) fn opening<'a>(
    romfs: &'a Romfs,
    all: &Flows,
    new_game: &Rolled,
    stones: &[String],
) -> Result<(Rewrites<'a>, Vec<String>)> {
    // The opening movie and Navi's wake-up play in Kokiri Forest only.
    let skips = crate::settings::Skips {
        intro: new_game.skips.intro || boot(new_game).is_some(),
        ..new_game.skips.clone()
    };
    let (mut rewrites, mut flags) = cutscenes::skip(romfs, all, &skips)?;
    if new_game.randomized {
        flags.extend(goron_door::flags(all));
        goron_door::talk(&mut rewrites)?;
        crate::counter::show(&mut rewrites)?;
    }
    if crate::door_keys::locked(new_game) {
        crate::door_keys::lines::ask(&mut rewrites)?;
    }
    if crate::trial_doors::on(new_game) {
        crate::trial_doors::ask(&mut rewrites)?;
    }
    if crate::boss_doors::on(new_game) {
        crate::boss_doors::ask(&mut rewrites)?;
    }
    if skips.ganon() {
        crate::ganon_refill::write(&mut rewrites)?;
    }
    if new_game.on.has(Setting::DreamBreakables) {
        crate::dream::drops_on(&mut rewrites)?;
    }
    if new_game.on.has(Setting::QuietNavi) {
        navi::quiet(&mut rewrites)?;
    }
    // Before the gifts, which rename the grants these rewire.
    crate::time_savers::flows(&mut rewrites, new_game)?;
    // After the skips, whose owl skip makes the lake ride a map change.
    crate::rolled_warps::write(&mut rewrites, &new_game.entrances.warps)?;
    if new_game.bridge.preset().is_some() {
        bridge::keep_step(&mut rewrites)?;
        flags.push(bridge::start());
    }
    // Before the signs, whose altar runs a copy of the talk.
    if new_game.on.has(Setting::AltarHint) {
        crate::altar::ask(&mut rewrites)?;
    }
    if new_game.stone_hints.on() {
        hints::quiet(&mut rewrites, stones, new_game.stone_hints)?;
    }
    if new_game.on.has(Setting::ShuffleMagicMeter) {
        crate::magic::quiet(&mut rewrites)?;
    }
    flags.extend(gifts::egg::hatched(&new_game.on));
    if trade_chain::untimed(&new_game.on) {
        trade_chain::cut_timers(&mut rewrites)?;
    }
    crate::masks::write(new_game, &mut rewrites)?;
    if new_game.on.has(Setting::ZorasDomainThawed) {
        crate::thaw::flows(&mut rewrites)?;
    }
    if crate::gate_letter::decides(&new_game.on) {
        crate::gate_letter::flows(&mut rewrites)?;
    }
    // Rauru's gift, the Light Medallion or what was dealt there, comes in
    // the opening unless the door is Closed: `gifts::give_all`.
    flags.extend(door::write(
        &mut rewrites,
        new_game.door,
        new_game.age == Era::Adult,
    )?);
    crate::moat::flows(&mut rewrites, new_game)?;
    // Before the grants, so a starting wallet or rupees land in it.
    if new_game.on.has(Setting::ShuffleKokiriWallet) {
        starter_bags::take_wallet(&mut rewrites, new_game.start.rupees())?;
    }
    let pouch = crate::inventory::seeded(crate::pouch::Pouch::load(romfs)?, new_game);
    let grants = starting::with_gives(new_game.start.grants(&pouch), &new_game.give);
    opening::grant(&mut rewrites, &grants)?;
    let city = new_game.randomized.then(goron_door::progress);
    let progress = [city.into_iter().collect(), new_game.progress.clone()].concat();
    opening::replay(&mut rewrites, &progress)?;
    crate::time_savers::opening(&mut rewrites, &new_game.on)?;
    opening::hold(&mut rewrites, all, &progress)?;
    hook_event::dev_branch(&mut rewrites)?;
    crate::statues::mute::talk(&mut rewrites, new_game)?;
    crate::statues::scenes::flows(&mut rewrites, new_game)?;
    crate::statues::cells::doors(&mut rewrites, new_game)?;
    crate::statues::doors::plain(&mut rewrites, new_game)?;
    crate::statues::thieves::stay_away(&mut rewrites, new_game)?;
    crate::statues::serenade::split(&mut rewrites, new_game)?;
    dogs(new_game).flows(&mut rewrites)?;
    crate::return_prompt::branch(&mut rewrites, &new_game.entrances.spawns, new_game)?;
    if Gate::GanonsBossKey.goal(new_game).is_some() {
        crate::goal_key::entry(&mut rewrites)?;
    }
    if new_game.win().is_some() {
        crate::hunt::ending::entry(&mut rewrites)?;
    }
    if let Some((spawn, adult)) = boot(new_game) {
        let spawn = crate::thaw::lands(&new_game.on, spawn);
        let owned = new_game.start.owned();
        flags.extend(spawn::boot(
            all,
            &mut rewrites,
            &spawn,
            adult,
            &owned,
            &new_game.give,
        )?);
    }
    Ok((rewrites, flags))
}

/// What `new_game` does to the dogs.
fn dogs(new_game: &Rolled) -> crate::dogs::Dogs {
    crate::dogs::Dogs::of(crate::colors::dogs(&new_game.colors), new_game)
}

/// Rewrite the flows that give what `drops` dealt, and those the settings
/// change around them.
fn deals(
    all: &Flows,
    rewrites: &mut Rewrites,
    new_game: &Rolled,
    drops: &HashMap<u64, Dropped>,
    reads: &Reads,
) -> Result<()> {
    let romfs = rewrites.romfs();
    crate::pack_rows::scrubs(rewrites, &new_game.packs)?;
    if new_game.on.has(Setting::TradeChain) {
        trade_chain::deal(rewrites, drops)?;
    }
    // First: the race swaps its own questions about the Hookshot for its
    // Bools, and a chain by level the passes below put in its flow asks
    // the pouch for the Hookshot too.
    dampe::give(rewrites, drops)?;
    gifts::give_all(
        all,
        rewrites,
        drops,
        Lines::of(new_game),
        gifts::Rules::of(new_game),
        new_game.asking(new_game.prices.merchants),
    )?;
    crate::fountain::prices::write(rewrites, &new_game.asking(new_game.prices.fairies))?;
    reads.twins.write_moved(rewrites)?;
    reads.levels.give(all, rewrites)?;
    chest_fairies::write(rewrites, drops)?;
    let [sticks, nuts] =
        [Setting::ShuffleStickBag, Setting::ShuffleNutBag].map(|bag| new_game.on.has(bag));
    if new_game.shop_slots.is_some() {
        let slots = shops::slots(romfs)?;
        shops::sold::write(rewrites, &slots, new_game, drops)?;
        shops::rupees::write(rewrites)?;
        shops::bombs::write(rewrites)?;
        shops::forest::write(rewrites)?;
        shops::discount::write(rewrites, &slots, shops::Counts::of(new_game))?;
    } else {
        // Unshuffled shops still sell the vanilla stick and nut goods, and
        // their add hands over the bag: hold a bagless buy back.
        shops::bags::write(rewrites, sticks, nuts)?;
    }
    // Before the dealt scrubs' sales, which are ours and ask for nothing.
    scrubs::bags::write(rewrites, sticks, nuts)?;
    if new_game.on.has(Setting::Freestanding) {
        goron_pot::rename(rewrites, drops, &new_game.items())?;
    }
    gifts::potion::rename(rewrites, drops)?;
    gifts::cucco::rename(rewrites, drops)?;
    crate::souls::gate::doors(rewrites, new_game)?;
    if carpenters::apart(new_game) {
        carpenters::flows(rewrites, drops)?;
    }
    let model = gifts::levels::model(all)?;
    let level = gifts::levels::Level {
        model: &model,
        lines: Lines::of(new_game),
    };
    if new_game.scrubs != Scrubs::Off {
        let scrubs = new_game.asking(new_game.prices.scrubs);
        scrubs::write(rewrites, drops, new_game.scrubs, scrubs, level)?;
    }
    if new_game.on.has(Setting::Cows) {
        cows::give(rewrites, &reads.cows, drops, level)?;
    }
    fish::give(rewrites, &reads.fish, drops, level)?;
    if hints::says(&reads.spoken, Setting::MidoHint) {
        crate::mido::ask(rewrites)?;
    }
    if reads.castle_sheik {
        crate::castle_sheik::ask(rewrites)?;
    }
    // Once every hint's line is in its flow, and before the signs, which run
    // copies of the altar's read and the mask shop's.
    hints::mark(rewrites, &reads.spoken)?;
    let junk = match new_game.randomized {
        true => get_window::silent(romfs)?,
        false => Vec::new(),
    };
    crate::signs::give(rewrites, &reads.signs, drops, level, &junk)?;
    let calls = fairies::call::calls(&reads.fairies, drops);
    fairies::call::give(rewrites, &calls)?;
    fairies::give::entry(rewrites, &reads.fairies, drops, level)?;
    if new_game.fortress_keys.moved() {
        carpenters::keys::give(
            rewrites,
            &reads.pieces,
            drops,
            Lines::of(new_game),
            reads.links,
        )?;
    }
    let holders = picked::holders(&reads.pieces, drops, reads.links);
    picked::delete_letter(rewrites, &holders)?;
    if new_game.randomized {
        get_window::no_page(rewrites, &junk)?;
        get_window::no_wallet_hold(rewrites)?;
        get_window::add_take(rewrites)?;
        get_window::no_hold(rewrites, &junk)?;
        get_window::no_heal_hold(rewrites)?;
    }
    if ice_traps::springs(&new_game.foreign) {
        ice_traps::flow(rewrites)?;
        let traps: Vec<_> = ice_traps::actors(&new_game.foreign).copied().collect();
        get_window::one_page(rewrites, &traps)?;
    }
    // Shuffled doors turn the adult Deku Tree on, so this covers them too.
    if new_game.on.has(Setting::AdultDekuTree) {
        let branched = blue_warps::keep_age(rewrites)?;
        ensure!(branched > 0, "no blue warp names an era's map");
    }
    if let Some(d) = &reads.doors {
        let runs = rsdb::events(romfs)?;
        // Before the reveal, whose flag each start of an intro sets.
        if entrances::Shuffle::of(new_game).bosses {
            entrances::intros::flows(rewrites, &runs)?;
            entrances::leave::flows(rewrites)?;
        }
        if entrances::Shuffle::of(new_game).grottos {
            entrances::grotto_door::flows(rewrites)?;
            entrances::grotto_seen::flows(rewrites, &d.table, &new_game.entrances, &d.flags)?;
        }
        entrances::reveal::flows(rewrites, &runs, &d.arrivals)?;
        entrances::landing::flows(rewrites, &runs, &d.fallbacks)?;
        if entrances::Shuffle::of(new_game).interiors {
            entrances::starter::flows(rewrites)?;
        }
    }
    reads.twins.write_pointed(rewrites)?;
    Ok(())
}

/// Where `new_game` boots other than Link's bed, as `MAP/SPOT`, and
/// whether Link is adult there: the `--spawn` a test sets, adult on an
/// adult map, else its age's start unless that's the bed. An adult start
/// may be a map with one copy for both ages (Ganon's Castle).
fn boot(new_game: &Rolled) -> Option<(String, bool)> {
    if let Some(spawn) = &new_game.spawn {
        let map = spawn.split('/').next().unwrap_or(spawn);
        return Some((spawn.clone(), crate::placed::era(map) == Some(false)));
    }
    let start = new_game.entrances.spawns.of(new_game.age);
    let moved = *start != crate::entrances::Spawns::default().child;
    moved.then(|| (start.spawn(), new_game.age == Era::Adult))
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
/// A stop lands before each step and Banc file, and leaves the mod as it was.
#[allow(clippy::too_many_arguments)]
pub fn write_mod(
    romfs: &Romfs,
    mod_dir: &Path,
    drops: &HashMap<u64, Dropped>,
    new_game: &Rolled,
    hints: &[Hint],
    spoken: &[Dedicated],
    spots: &[Spot],
    run: &Run,
) -> Result<Written> {
    check_drops(romfs, drops)?;
    let mut builder = ModBuilder::new(romfs, mod_dir)?;
    let all = Flows::shared(romfs)?;
    let reads = Reads::load(romfs, drops, new_game, spoken)?;
    let expanded = reads.links.drops(&reads.pieces, drops);
    let drops = &expanded;
    let (rewrites, flags) = flows(romfs, &all, new_game, drops, &reads)?;
    for (rel, data) in rewrites.iter() {
        for to in crate::flows::copies(romfs, rel) {
            builder.write(&to, data)?;
        }
    }
    let gd = GameData::load(romfs)?;
    let slots = match new_game.shop_slots {
        None => Vec::new(),
        Some(_) => shops::slots(romfs)?,
    };
    let mut tables = actors::Tables::load(romfs)?;
    crate::pack_rows::write(&mut tables, &new_game.packs)?;
    if new_game.on.has(Setting::BombchuDrops) {
        crate::drops::bombchus::write_loose(&mut tables)?;
    }
    let shelves = shops::Shelves::new(&slots, drops, new_game, &gd, &tables, &new_game.foreign)?;
    let mut parts = Parts::new(romfs, drops, new_game, reads, &gd)?;
    let mut dealt = spots.to_vec();
    pickups::taken::put(&mut dealt, &parts.stand_ins);
    run.step(Step::Text)?;
    let page = match new_game.on.has(Setting::RandomizerTab) {
        true => Some(crate::znx_data::page_text(
            romfs,
            &gd,
            &dealt,
            new_game,
            &new_game.entrances,
            (hints, spoken),
        )?),
        false => None,
    };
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
    edits.extend(keys::doors::opened(
        &gd,
        &KeyModes::of(new_game),
        !new_game.keep_chests,
    )?);
    // The trials the seed chooses wait for its number, unlike Done's, which
    // are a default.
    if new_game.trials != Trials::Done {
        edits.extend(bridge::trials_cleared(&new_game.trials_down()));
    }
    edits.extend(new_game.defaults.iter().cloned());
    let mut data = gamedata::document(romfs)?;
    let defaults = parts.game_data(&mut data.root, &gd, &slots, &shelves, &edits)?;
    run.step(Step::Items)?;
    let (fields, look, cursors) = parts.assets(&mut builder, &shelves, &mut tables, run)?;
    run.step(Step::Maps)?;
    let mut maps = banc::Banc::new(&parts, &all, &shelves, &fields)?;
    for (rel, doc) in checks::take_bancs(romfs)? {
        run.check()?;
        maps.edit(&mut builder, rel, doc?)?;
    }
    let (actors, mut spots) = maps.finish(&mut builder)?;
    spots.extend(parts.fish.spots.iter().copied());
    spots.extend(parts.fairies.spots.iter().copied());
    // Last, once every holder's spot is known.
    let chained = crate::foe_drops::chained(&parts.picked, &parts.steps.chained);
    picked::chain(&mut spots, &chained);
    picked::alone(&mut spots, &parts.stand_ins, &parts.picked);
    gamedata::add_u64s(&mut data.root, &picked::entries(&spots))?;
    gamedata::add_unsaved_ints(&mut data.root, &[crate::saved::KNOWN_NEXT.name()])?;
    gamedata::add_u64s(&mut data.root, &shops::cursors::words(&cursors))?;
    gamedata::add_u64s(&mut data.root, &crate::counts::entries(new_game))?;
    let (texts, flags) = parts.dream.entries(&spots)?;
    gamedata::add_unsaved_string64s(&mut data.root, &texts)?;
    gamedata::add_u64s(&mut data.root, &flags)?;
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
    gamedata::add_valued_ints(&mut data.root, &crate::hunt::piece::ints(new_game.hunt))?;
    gamedata::add_valued_ints(&mut data.root, &crate::hunt::dog::ints(new_game.dog_hunt))?;
    let hearts = crate::collected::ints(new_game, &crate::pouch::Pouch::load(romfs)?);
    gamedata::add_valued_ints(&mut data.root, &hearts)?;
    let low = crate::low::rule(Lines::of(new_game), &new_game.on);
    gamedata::add_valued_ints(&mut data.root, &low)?;
    if new_game.christmas_lights {
        gamedata::add_bools(&mut data.root, &[crate::lights::FLAG.name().to_string()])?;
    }
    builder.write(gamedata::PATH, &data.to_binary())?;
    gamedata::heap::write(romfs, &mut builder)?;
    bombs::write(&mut builder)?;
    if new_game.on.has(Setting::FastFishing) {
        crate::fishing::write_fast(&mut builder, &parts.fish.looks())?;
    }
    crate::time_savers::write(romfs, &mut builder, new_game)?;
    let cycled = crate::menu_slots::Cycled::of(new_game);
    crate::menu_slots::write(&mut builder, &cycled)?;
    if new_game.on.has(Setting::RandomizerTab) {
        crate::znx_menu::write(&mut builder)?;
    }
    dig::write(romfs, &mut builder, drops, &new_game.items())?;
    crate::difficulty::write(&mut builder, new_game.difficulty)?;
    // Once every copy of a breakable's pack is made.
    let chus = new_game.on.has(Setting::BombchuDrops);
    crate::drops::write(&mut builder, &new_game.drops, chus, Lines::of(new_game))?;
    // After the seed's own files, which win over every mod, and before the
    // looks, which apply on top of the mods.
    let laid = crate::overlay::write(romfs, &mut builder, &new_game.overlays)?;
    if new_game.on.has(Setting::ShuffleJump) {
        crate::feathers::worn::bare(&mut builder)?;
        crate::feathers::flip::write(romfs, &mut builder)?;
    }
    Enabled::of(&new_game.on).lend(romfs, &mut builder)?;
    adult_jabu::lend_ruto(romfs, &mut builder, new_game)?;
    run.step(Step::Looks)?;
    // After ageless items, which add to the same sound users.
    let songs = crate::audio::custom::played(&new_game.audio, &new_game.music);
    let due: Vec<_> = (songs.iter())
        .filter(|s| new_game.audio.values().any(|d| d == s.donor()))
        .collect();
    crate::audio::custom::prepare(&due, |text| run.detail(text))?;
    crate::audio::write(&mut builder, &new_game.audio, &songs, new_game.seed)?;
    // Last: a feature copying a texture copies it as the dump has it.
    let mut custom_files = laid.notes;
    let colors = crate::colors::write(&mut builder, &new_game.colors, &laid.files)?;
    let season = crate::season::write(&mut builder, new_game.season, &laid.files)?;
    // After the season: they hang on the maps as the seed has them by now.
    let lights = crate::lights::write(&mut builder, new_game.christmas_lights, &laid.files)?;
    crate::foe_drops::keep_up(&mut builder, &parts.reads.pieces)?;
    let looks = colors.into_iter().chain(season).chain(lights);
    custom_files.extend(looks.map(crate::overlay::ModNote::from));
    let keyed: Vec<_> = (parts.rupees.iter())
        .filter_map(|r| ammo::line(ammo::copied(r)?, Lines::of(new_game)))
        .chain(parts.pot_line())
        .chain(crate::low::line(Lines::of(new_game)))
        .collect();
    let release = Release::of(romfs.root());
    let led = (parts.reads.doors.as_ref())
        .map(|d| entrances::boss::led_from(&d.table, &new_game.entrances));
    let mut spawns = new_game.entrances.spawns.clone();
    spawns.adult.map = crate::thaw::lands(&new_game.on, spawns.adult.map);
    let table = patch::SeedTable {
        progressive: Lines::of(new_game),
        keyed: &keyed,
        flags: hook_flags(new_game),
        credits: &credits(new_game, drops),
        spots: &spots,
        look: look.as_ref(),
        starts: &crate::return_start::seed_bytes(&spawns, led.as_ref().map_or(&[], |l| l)),
        dream: &crate::dream::table(&dealt),
        bunny_hood: new_game.bunny_hood,
        cycled,
        no_randomizer_tab: new_game.no_randomizer_tab,
    };
    // Built while the last install still stands: a table that doesn't fit
    // leaves it alone.
    let patches = patch::Built::of(release, &table)?;
    run.check()?;
    let files = builder.finish()?.len();
    run.mark_replaced();
    patches.write(mod_dir)?;
    Ok(Written {
        defaults,
        actors,
        files,
        stand_ins: parts.stand_ins,
        release,
        custom_files,
    })
}

/// Fail on an item in `drops` the mod can't place: one with no actor that
/// it doesn't write itself.
fn check_drops(romfs: &Romfs, drops: &HashMap<u64, Dropped>) -> Result<()> {
    if let Some(item) = drops
        .values()
        .flat_map(|d| {
            [d.item]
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
    drops: &HashMap<u64, Dropped>,
    new_game: &Rolled,
    shelves: &shops::Shelves,
    hints: &[Hint],
    spoken: &[Dedicated],
    page: Option<crate::text::NewFile>,
) -> Result<()> {
    let mut lines = gifts::lines(drops, Lines::of(new_game));
    lines.push(scrubs::lines(drops, new_game.scrubs, Lines::of(new_game)));
    lines.extend(scrubs::sold_out(drops, new_game.scrubs));
    let fortress = new_game.fortress_keys.copies();
    let mut key_lines = key_tints::captions(
        &KeyModes::of(new_game),
        boss_copies(new_game, drops),
        fortress,
    );
    if maps_move(new_game).dealt() {
        key_lines.new.extend(map_copies::captions());
    }
    // Copies' own lines before the shelves', so a copy on a shelf takes its
    // caption from its own lines.
    let silver = crate::silver_items::captions(&SilverModes::of(new_game))?;
    let packs = crate::pack_rows::captions(&new_game.packs);
    let mut copies = vec![
        packs,
        key_lines,
        silver,
        foreign::captions(&new_game.foreign),
    ];
    if new_game.shop_slots.is_some() {
        copies.push(shops::captions(romfs, shelves, &new_game.foreign)?);
    }
    copies.push(starter_bags::captions(new_game));
    copies.extend(crate::statues::mute::captions(new_game));
    copies.extend(Wanted::in_seed(new_game, given(new_game, drops)).captions(new_game));
    copies.extend([notice::banners(), notice::senders(&new_game.players)]);
    if crate::door_keys::locked(new_game) {
        copies.push(crate::door_keys::lines::captions());
    }
    if crate::trial_doors::on(new_game) {
        copies.push(crate::trial_doors::captions());
    }
    if crate::boss_doors::on(new_game) {
        copies.push(crate::boss_doors::captions(new_game));
    }
    if new_game.on.has(Setting::AltarHint) {
        copies.push(crate::altar::captions());
    }
    if crate::hints::says(spoken, Setting::MidoHint) {
        copies.push(crate::mido::captions());
    }
    if crate::hints::says(spoken, Setting::SheikLightArrowsHint) {
        copies.push(crate::castle_sheik::captions());
    }
    copies.extend(crate::return_prompt::captions(
        &new_game.entrances.spawns,
        new_game,
    ));
    copies.extend(crate::rolled_warps::captions(&new_game.entrances.warps));
    if new_game.on.has(Setting::KeepProgress) {
        copies.push(crate::retry::caption());
    }
    if new_game.on.has(Setting::OneTapSongs) {
        copies.push(crate::songbook::captions());
    }
    if !crate::menu_slots::Cycled::of(new_game).is_empty() {
        copies.push(crate::menu_slots::captions());
    }
    if new_game.on.has(Setting::RandomizerTab) {
        copies.push(crate::znx_menu::captions());
    }
    copies.extend(crate::time_savers::captions(new_game));
    let files: Vec<_> = page.into_iter().collect();
    text::write(
        romfs,
        builder,
        &files,
        &lines,
        &copies,
        crate::hints::last(hints, spoken, Lines::of(new_game)),
    )
}

/// What `drops` give, and what another player's items show.
fn given<'a>(
    new_game: &'a Rolled,
    drops: &'a HashMap<u64, Dropped>,
) -> impl Iterator<Item = &'a ItemName> {
    let shown = new_game.foreign.iter().map(|f| &f.shows);
    drops.values().map(|d| &d.item).chain(shown)
}

/// Whether the seed makes each dungeon's own copies of its keys: with Keys
/// in Dungeon Colors, or where `drops` or another world's item is such a
/// copy. Only the setting puts one in place of a key that isn't shuffled.
/// A boss key's found in a chest that runs a scene of its own is credited
/// by the hook, which every seed carries.
fn key_copies(new_game: &Rolled, drops: &HashMap<u64, Dropped>) -> bool {
    let mut items = given(new_game, drops);
    new_game.on.has(Setting::KeyColors)
        || KeyModes::of(new_game).copies()
        || new_game.fortress_keys.copies()
        || items.any(|i| key_tints::key_place(i).is_some())
}

/// Which boss key copies the seed makes: every one with [`key_copies`],
/// else Ganon's Castle's alone where its goal gives it.
fn boss_copies(new_game: &Rolled, drops: &HashMap<u64, Dropped>) -> key_tints::Bosses {
    match key_copies(new_game, drops) {
        true => key_tints::Bosses::All,
        false if Gate::GanonsBossKey.goal(new_game).is_some() => key_tints::Bosses::Castle,
        false => key_tints::Bosses::None,
    }
}

/// The items `drops` give through a chest's own copy of its event.
fn levels(
    romfs: &Romfs,
    drops: &HashMap<u64, Dropped>,
    new_game: &Rolled,
    twins: &chest_twins::Twins,
) -> Result<chest_levels::Levels> {
    chest_levels::Levels::new(
        romfs,
        drops,
        Lines::of(new_game),
        sets(new_game, drops),
        twins,
    )
}

/// What each copy `new_game` deals sets as it's found: its key copies',
/// with maps and compasses moving theirs, its silver rupees', its Triforce
/// pieces' and its hearts'. A soul
/// sets nothing: the game's own grant turns its owned flag on.
fn sets(new_game: &Rolled, drops: &HashMap<u64, Dropped>) -> Vec<(ItemName, crate::copies::Sets)> {
    let fortress = new_game.fortress_keys.copies();
    let mut sets = key_tints::sets(
        boss_copies(new_game, drops),
        &KeyModes::of(new_game),
        fortress,
    );
    if maps_move(new_game).dealt() {
        sets.extend(map_copies::sets());
    }
    sets.extend(crate::silver_items::sets(&SilverModes::of(new_game)));
    sets.extend(crate::hunt::piece::sets(new_game.hunt));
    sets.extend(crate::hunt::dog::sets(new_game.dog_hunt));
    sets.extend(crate::collected::sets(new_game));
    sets
}

/// [`sets`] as the hook's table names it. Traps need none: the hook
/// freezes Link for any of them by name.
fn credits(
    new_game: &Rolled,
    drops: &HashMap<u64, Dropped>,
) -> Vec<(ItemName, zootr_hook::Credit)> {
    crate::copies::as_credits(sets(new_game, drops))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entrances::{Spawns, Start};
    use crate::known::item;
    use crate::settings::NewGame;
    use crate::settings::StartingAge;

    /// A new file wakes in the bed unless its age starts elsewhere: an
    /// adult start, a rolled start, or a test's `--spawn` over both. It
    /// boots adult for an adult start, wherever that is, or a test's
    /// `--spawn` on an adult map.
    #[test]
    fn a_new_file_boots_at_its_ages_start() {
        let at = |age, spawns: Spawns, spawn: Option<&str>| {
            let mut new_game = Rolled::from(NewGame {
                age,
                spawn: spawn.map(str::to_owned),
                ..NewGame::default()
            });
            new_game.entrances.spawns = spawns;
            boot(&new_game)
        };
        let vanilla = Spawns::default();
        assert_eq!(at(Era::Child, vanilla.clone(), None), None);
        assert_eq!(
            at(Era::Adult, vanilla.clone(), None),
            Some((vanilla.adult.spawn(), true))
        );
        let lake = Start {
            map: "FakeLake_Child".into(),
            spot: "FakeShore".into(),
            warp: false,
            name: "Fake Lake".into(),
        };
        // A map with one copy for both ages, as Ganon's Castle.
        let castle = Start {
            map: "FakeCastle".into(),
            spot: "FakeGate".into(),
            warp: false,
            name: "Fake Castle".into(),
        };
        let rolled = Spawns {
            child: lake,
            adult: castle,
        };
        let shore = Some(("FakeLake_Child/FakeShore".to_owned(), false));
        assert_eq!(at(Era::Child, rolled.clone(), None), shore);
        let gate = Some(("FakeCastle/FakeGate".to_owned(), true));
        assert_eq!(at(Era::Adult, rolled.clone(), None), gate);
        let test = "FakeHill_Child/FakeTop";
        let booted = at(Era::Adult, rolled.clone(), Some(test));
        assert_eq!(booted, Some((test.into(), false)), "a test's spawn wins");
        for test in [
            "FakeHill_Adult/FakeTop",
            "FakeHill_Adult_Alternative/FakeTop",
        ] {
            let booted = at(Era::Child, rolled.clone(), Some(test));
            assert_eq!(booted, Some((test.into(), true)));
        }
    }

    #[test]
    fn only_a_randomizer_lands_what_goron_citys_trail_door_did() {
        use crate::goron_door::fixture::{
            flags_land, opening_stops_darunias_son, talk_skips_the_arrival,
        };
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = Flows::shared(&romfs).unwrap();
        let made = |randomized| {
            let new_game = NewGame {
                randomized,
                ..NewGame::default()
            };
            opening(&romfs, &all, &new_game.into(), &[]).unwrap()
        };
        for randomized in [false, true] {
            let (rewrites, flags) = made(randomized);
            let read = |name| rewrites.flow(name).unwrap();
            let talk = read(crate::known::flow::GET_STONE_OF_FIRE);
            assert_eq!(talk_skips_the_arrival(&talk), randomized);
            let start = read(opening::OPENING);
            assert_eq!(opening_stops_darunias_son(&start), randomized);
            assert_eq!(flags_land(&flags), randomized, "{flags:?}");
        }
    }

    #[test]
    fn ganondorfs_fight_refills_link_with_every_cutscene_skipped() {
        use crate::ganon_refill::fixture::{every_case_refills, vanilla};
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = Flows::shared(&romfs).unwrap();
        let new_game = NewGame {
            skips: crate::settings::Skips::every(),
            ..NewGame::default()
        };
        let (rewrites, _) = opening(&romfs, &all, &new_game.into(), &[]).unwrap();
        let name = crate::known::flow::DEFEAT_GANON;
        let f = crate::flows::parse(name, &rewrites[&crate::flows::rel(name)]).unwrap();
        assert!(every_case_refills(&vanilla(&romfs), &f));
        // With his entrance played, the skipped case is the game's own.
        let (played, _) = opening(&romfs, &all, &Rolled::default(), &[]).unwrap();
        let f = played.flow(name).unwrap();
        assert!(!every_case_refills(&vanilla(&romfs), &f));
    }

    /// Without it, the pedestal's swap gives it on his first pull back to
    /// adult (`gifts::pedestal`).
    #[test]
    fn an_adult_start_holds_the_master_sword_only_from_the_start_inventory() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = Flows::shared(&romfs).unwrap();
        let names_it = |start: serde_json::Value| {
            let settings = crate::settings::Settings::from([
                (Setting::StartingAge, StartingAge::Adult.into()),
                (Setting::StartInventory, start),
            ]);
            let new_game = crate::start_edits::new_game(&settings).unwrap();
            let (rewrites, _) = opening(&romfs, &all, &new_game.into(), &[]).unwrap();
            let flow = rewrites.flow(opening::OPENING).unwrap();
            crate::flows::render(&flow).contains(item::WEAPON_SWORD_MASTER.get())
        };
        assert!(!names_it(serde_json::json!({})));
        assert!(names_it(serde_json::json!({ "master-sword": 1 })));
    }
}
