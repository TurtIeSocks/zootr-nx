//! Writes what a seed says: captions, hints and the game's own lines.

use std::collections::HashMap;

use anyhow::Result;
use ounce_romfs::{ModBuilder, Romfs};

use super::{Rolled, boss_copies, given};
use crate::checks::Dropped;
use crate::hints::{Dedicated, Hint};
use crate::keys::KeyModes;
use crate::made::Wanted;
use crate::narrowing::maps_move;
use crate::progressive::Lines;
use crate::settings::{Setting, SilverModes};
use crate::{foreign, gifts, key_tints, map_copies, notice, scrubs, shops, starter_bags, text};

/// Write the gifts' and the copies' captions, `hints` to the gossip stones,
/// and `spoken` to the lines the game says itself.
#[allow(clippy::too_many_arguments)]
pub(super) fn write(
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
