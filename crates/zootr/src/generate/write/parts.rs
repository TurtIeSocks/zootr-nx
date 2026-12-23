//! What `write_mod`'s passes share, worked out once for a seed, and the
//! passes that write the mod's game data and assets from it.

use super::*;
use crate::actors;
use crate::settings::Setting;

/// What `write_mod`'s passes share: the seed, and what's read and worked
/// out for it once.
pub(super) struct Parts<'a> {
    pub(super) romfs: &'a Romfs,
    pub(super) drops: &'a HashMap<u64, Drop>,
    pub(super) new_game: &'a Rolled,
    pub(super) reads: Reads,
    pub(super) picked: Vec<picked::Holder>,
    pub(super) steps: pickups::steps::Steps,
    /// What each fish shows, a step at a time.
    pub(super) fish: fish::Display,
    /// What each fairy shows, a step at a time.
    pub(super) fairies: fish::Display,
    /// Each holder whose step copies stand by their module's own gate, with
    /// the program each waits on (`pickups::nodes::gates`).
    pub(super) gates: HashMap<u64, Vec<Op>>,
    pub(super) seats: pickups::seats::Seats,
    /// Every placement copied from a holder's, by the one it copies: each
    /// step's, then each boulder's seat.
    pub(super) copies: Vec<(u64, u64)>,
    pub(super) stand_ins: Vec<(u64, String)>,
    /// Every dealt check, a kept item's too: its map's alternative needs it.
    pub(super) dealt: HashSet<u64>,
    pub(super) twins: Vec<twins::Twin>,
    /// The scrubs that leave once they've sold.
    pub(super) gone: Vec<(u64, String)>,
    /// The Red Rupee copies dealt.
    pub(super) rupees: Vec<String>,
    /// Each enemy placement's drawn kind, when enemies shuffle.
    pub(super) enemies: crate::enemies::shuffle::EnemyMap,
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
    pub(super) fn new(
        romfs: &'a Romfs,
        drops: &'a HashMap<u64, Drop>,
        new_game: &'a Rolled,
        reads: Reads,
        gd: &GameData,
    ) -> Result<Self> {
        let items = &new_game.items();
        let pieces = &reads.pieces;
        let picked = picked::holders(pieces, drops);
        let gates = module_gates(romfs, gd, pieces, &picked)?;
        let steps =
            pickups::steps::Steps::new(pieces, drops, Lines::of(new_game), &picked, gd, &gates)?;
        let seats = pickups::seats::Seats::new(pieces, drops, Lines::of(new_game));
        let fish = fish::Display::new(romfs, &reads.fish, drops, items)?;
        let fairies = crate::fairies::display(romfs, &reads.fairies, drops, items)?;
        let copies = [steps.copies.as_slice(), &seats.pairs].concat();
        let stand_ins = pickups::stand_ins(pieces, drops, Lines::of(new_game));
        let dealt: HashSet<u64> = (crate::roster::dealt(romfs, new_game)?.iter())
            .map(|c| c.hash)
            .collect();
        // A Vanilla+ game loses them with the map, as the game does.
        let twins = match new_game.randomized {
            true => twins::find(romfs, |h| dealt.contains(&h), tracker::chest_flags(gd)?)?,
            false => Vec::new(),
        };
        let mut gone = scrubs::gone(drops, new_game.scrubs);
        gone.extend(gifts::cucco::gone(drops));
        Ok(Self {
            romfs,
            drops,
            new_game,
            reads,
            picked,
            steps,
            fish,
            fairies,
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

    /// The hook's keyed line for the Goron City spinning pot, if its prize
    /// shows a step at a time.
    pub(super) fn pot_line(&self) -> Option<Vec<(String, String)>> {
        let lines = Lines::of(self.new_game);
        self.new_game
            .on
            .has(Setting::Freestanding)
            .then(|| goron_pot::line(self.drops, lines))?
    }

    /// The Bools the seed adds to GameData.
    fn bools(&self, slots: &[shops::Slot], shelves: &shops::Shelves) -> Vec<String> {
        let new_game = self.new_game;
        let mut bools = vec![checks::NEVER.to_string()];
        bools.extend(cows::flags(&self.reads.cows));
        bools.extend(fish::flags(&self.reads.fish));
        bools.extend(self.reads.signs.iter().map(crate::signs::Sign::flag));
        bools.extend(crate::fairies::flags(&self.reads.fairies));
        bools.extend(picked::flags(&self.picked));
        bools.extend(picked::known_flags(&self.reads.pieces));
        if new_game.shop_slots.is_some() {
            bools.extend(shops::sold::flags(slots, shops::Counts::of(new_game)));
            bools.extend(shelves.bools.iter().cloned());
        }
        bools.extend(crate::low::flags(Lines::of(new_game)));
        bools.extend(gifts::flags(&new_game.on));
        bools.extend(dampe::flags(self.drops));
        bools.extend(crate::dream::flags(self.drops));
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
    /// `ours` is `gd` with our own items, which a goal can name.
    fn exps(
        &self,
        gd: &GameData,
        ours: &GameData,
        shelves: &shops::Shelves,
    ) -> Result<Vec<(String, Vec<Op>)>> {
        let aliases = self.twins.iter().filter_map(twins::Twin::alias);
        let mut exps: Vec<_> = aliases
            .map(|(name, of)| (name, vec![Op::Bool(of)]))
            .collect();
        exps.extend(ammo::exps(Lines::of(self.new_game)));
        exps.extend(picked::exps(&self.picked, &self.stand_ins));
        exps.extend(cows::exps(&self.reads.cows, gd)?);
        exps.extend(shelves.exps.iter().cloned());
        exps.extend(self.steps.exps.iter().cloned());
        exps.extend(self.fish.exps.iter().cloned());
        exps.extend(self.fairies.exps.iter().cloned());
        exps.extend(jabu_mood::exps(gd, self.new_game.adult_jabu)?);
        exps.extend(jabu_wall::exps(gd, self.new_game.adult_jabu)?);
        exps.push(crate::goal_key::exp(ours, self.new_game)?);
        exps.push(crate::fairies::give::exp(
            ours,
            &self.reads.fairies,
            self.drops,
        )?);
        exps.push(crate::hunt::exp(ours, self.new_game.hunt)?);
        if carpenters::apart(self.new_game) {
            exps.extend(carpenters::valley::exps(gd)?);
        }
        if self.new_game.on.has(Setting::Freestanding) {
            exps.extend(goron_pot::exps(self.drops, Lines::of(self.new_game)));
        }
        if self.new_game.on.has(Setting::GateShopShields) {
            exps.extend(shops::gate::exps());
        }
        Ok(exps)
    }

    /// Edit GameData's `root` for the seed, with `edits` (presets and
    /// defaults) last. Returns the edits as `name: old -> new`.
    pub(super) fn game_data(
        &self,
        root: &mut Byml,
        gd: &GameData,
        slots: &[shops::Slot],
        shelves: &shops::Shelves,
        edits: &[String],
    ) -> Result<Vec<String>> {
        let new_game = self.new_game;
        if trade_chain::untimed(&new_game.on) {
            trade_chain::never_counting(root)?;
        }
        if new_game.on.has(Setting::TradeChain) {
            trade_chain::by_pouch(root)?;
        }
        // Each Great Fairy's lines show her price by an Int's default.
        let fairies = new_game.asking(new_game.prices.fairies);
        let edits = [crate::fountain::prices::defaults(&fairies), edits.to_vec()].concat();
        let defaults = presets::apply(gd, root, &edits)?;
        let goals =
            Gate::Bridge.goal(new_game).is_some() || Gate::GanonsBossKey.goal(new_game).is_some();
        let ours = goals
            .then(|| crate::inventory::with_ours(self.romfs))
            .transpose()?;
        let ours = ours.as_ref().unwrap_or(gd);
        let mut bools = self.bools(slots, shelves);
        bools.extend(crate::time_savers::flags(new_game)?);
        gamedata::add_bools(root, &bools)?;
        gamedata::add_cleared_bools(root, &picked::held_flags(&self.picked))?;
        gamedata::add_cleared_bools(root, &cows::held_flags(&self.reads.cows))?;
        gamedata::add_ints(root, &new_game.ints)?;
        gamedata::add_exps(root, &self.exps(gd, ours, shelves)?)?;
        // Bushes take their keys first: their twins copy them below.
        if new_game.on.has(Setting::Bushes) {
            gamedata::add_keys(root, &crate::bushes::keys(self.romfs, gd)?)?;
        }
        let mut keyed = picked::pairs(&self.picked);
        keyed.extend(
            self.copies
                .iter()
                .copied()
                .filter(|&(of, _)| pickups::variants::canonical(of) == of),
        );
        keyed.extend(trap_chests::keyed(self.drops));
        // A fairy's copy is taken once, as its fairy: its key is how the
        // hook hears of the take.
        keyed.extend(crate::fairies::keyed(&self.fairies, &self.reads.fairies)?);
        // Each silver rupee's spot copy is a pickup taken once, as its rupee.
        keyed.extend(crate::silver::pairs(self.romfs, new_game.silver_rupees)?);
        gamedata::add_keys(root, &keyed)?;
        trap_chests::game_data(root, self.drops)?;
        if new_game.on.has(Setting::BreakablesRespawn) {
            gamedata::respawn_on_load(root)?;
        }
        let fortress = new_game.fortress_keys.copies();
        let copies = boss_copies(new_game, self.drops);
        for (copy, template, _) in
            &key_tints::made(KeyModes::of(new_game).copies(), copies, fortress)
        {
            let names = [copy.clone()];
            gamedata::join_structs(root, template.get(), &names)?;
        }
        if new_game.bombchus == Bombchus::Bag {
            bombchu_bags::game_data(root)?;
        }
        crate::magic::meter::game_data(root)?;
        if crate::beans::made(new_game.beans, self.drops.values().map(|d| d.item.as_str())) {
            crate::beans::game_data(root)?;
        }
        if new_game.on.has(Setting::ShuffleKokiriWallet) {
            starter_bags::wallet_game_data(root)?;
        }
        crate::power_bracelet::game_data(root)?;
        crate::rescue::game_data(root)?;
        if new_game.returns() {
            crate::start_card::game_data(root)?;
        }
        crate::znx_menu::game_data(root)?;
        crate::bronze_scale::game_data(root)?;
        crate::rocs_feather::game_data(root)?;
        crate::souls::game_data(root, new_game, given(new_game, self.drops))?;
        crate::door_keys::game_data(root, new_game, given(new_game, self.drops))?;
        let names: Vec<String> = new_game.foreign.iter().map(|f| f.actor.clone()).collect();
        gamedata::join_structs(root, keys::SMALL.get(), &names)?;
        if let Some(goal) = Gate::Bridge.goal(new_game) {
            bridge::need_goal(root, ours, &goal)?;
        }
        if new_game.plant_beans {
            crate::beans::plant(root)?;
        }
        crate::door::game_data(root, new_game.door)?;
        if new_game.on.has(Setting::ZorasDomainThawed) {
            crate::thaw::game_data(root)?;
        }
        if crate::gate_letter::decides(&new_game.on) {
            crate::gate_letter::game_data(root)?;
        }
        Ok(defaults)
    }

    /// Write the seed's events, stand-ins and other files outside the maps.
    /// Returns the fields the maps' actors take, and the ice traps' look.
    pub(super) fn assets(
        &mut self,
        builder: &mut ModBuilder,
        shelves: &shops::Shelves,
        tables: &mut actors::Tables,
    ) -> Result<(Vec<String>, Option<LookSpec>, Vec<Cursor>)> {
        let (romfs, drops, new_game) = (self.romfs, self.drops, self.new_game);
        let mut fields = new_game.fields.clone();
        let mut events = rsdb::Events::load(romfs)?;
        crate::hook_event::dev_event(&mut events)?;
        crate::return_start::event(&mut events, new_game.returns())?;
        if Gate::GanonsBossKey.goal(new_game).is_some() {
            crate::goal_key::event(romfs, &mut events)?;
        }
        if new_game.hunt.is_some() {
            crate::hunt::ending::event(&mut events)?;
        }
        if crate::fairies::give::due(&self.reads.fairies, drops) {
            crate::fairies::give::event(&mut events)?;
        }
        if entrances::Shuffle::of(new_game).bosses {
            entrances::leave::event(&mut events)?;
        }
        if entrances::Shuffle::of(new_game).grottos {
            entrances::grotto_door::event(&mut events)?;
        }
        fields.extend(scrubs::fields(drops, new_game.scrubs));
        scrubs::events(drops, new_game.scrubs, &mut events)?;
        fields.extend(cows::fields(&self.reads.cows)?);
        fields.extend(crate::souls::gate::fields(new_game));
        fields.extend(crate::time_savers::fields(romfs, new_game)?);
        self.models(builder, tables)?;
        cows::write(romfs, builder, tables, &mut events, &self.reads.cows)?;
        crate::signs::rows(romfs, &mut events, &self.reads.signs)?;
        let calls = crate::fairies::call::calls(&self.reads.fairies, drops);
        crate::fairies::call::write(romfs, builder, tables, &mut events, &calls)?;
        self.reads.twins.events(&mut events)?;
        self.reads.levels.events(&mut events)?;
        let look = if ice_traps::springs(&new_game.foreign) {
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
            let (shelved, entries) =
                shops::write(romfs, builder, tables, shelves, &new_game.items())?;
            fields.extend(shelved);
            cursors = entries;
        }
        if new_game.on.has(Setting::GateShopShields) {
            shops::gate::write(romfs, builder, &shelves.sold)?;
        }
        if new_game.on.has(Setting::DaySkulltulas) {
            day_skulltulas::write(romfs, builder)?;
        }
        if new_game.on.has(Setting::BlueFireArrows) {
            crate::blue_fire_arrows::write(romfs, builder)?;
        }
        if new_game.randomized {
            crate::lizalfos::write(romfs, builder)?;
            sheik_crater::write(romfs, builder)?;
            crate::running_man::write(romfs, builder)?;
            woods_tunnel::write(romfs, builder)?;
        }
        if new_game.on.has(Setting::ZorasDomainThawed) {
            crate::thaw::write(builder)?;
        }
        if new_game.on.has(Setting::EarlyFireArrows) {
            crate::fire_arrows::write(builder)?;
        }
        if new_game.on.has(Setting::DungeonShortcuts) {
            crate::shortcuts::write(builder)?;
        }
        if crate::gate_letter::decides(&new_game.on) {
            crate::gate_letter::write(romfs, builder)?;
        }
        jabu_mouth::write(romfs, builder, new_game)?;
        if entrances::Shuffle::of(new_game).bosses {
            entrances::blows::write(romfs, builder)?;
            entrances::bridge::write(romfs, builder)?;
            entrances::locks::write(romfs, builder)?;
            entrances::quests::write(builder)?;
        }
        if entrances::Shuffle::of(new_game).interiors {
            entrances::doorstep::write(romfs, builder)?;
            entrances::let_out::write(builder)?;
        }
        crate::door_keys::write_logic(romfs, builder, new_game)?;
        if new_game.returns() {
            crate::start_card::write(romfs, builder)?;
        }
        if new_game.on.has(Setting::KeepProgress) {
            retry::write(romfs, builder)?;
        }
        let items = &new_game.items();
        let pieces = &self.reads.pieces;
        fields.extend(pickups::write(
            romfs, builder, tables, pieces, drops, items,
        )?);
        if new_game.fortress_keys.moved() {
            let lines = Lines::of(new_game);
            fields.extend(carpenters::keys::fields(romfs, pieces, drops, lines)?);
        }
        self.steps.write(romfs, builder)?;
        held::write(romfs, builder, tables)?;
        fields.extend(gifts::potion::write(romfs, builder, tables, drops, items)?);
        fields.extend(gifts::cucco::write(romfs, builder, tables, drops, items)?);
        if new_game.on.has(Setting::Freestanding) {
            goron_pot::write(romfs, builder, tables, drops, items)?;
        }
        let boots = Enabled::of(&new_game.on).boots();
        if !boots.is_empty() {
            ageless::gear::shortcut(tables, &boots)?;
        }
        crate::silver::write(romfs, builder, tables, new_game.silver_rupees)?;
        // Last, so a look reads every model the seed makes.
        self.fish.write(romfs, builder, tables)?;
        self.fairies.write(romfs, builder, tables)?;
        tables.write(builder)?;
        Ok((fields, look, cursors))
    }

    /// Write the item models the seed changes or adds, and their rows in
    /// `tables`.
    fn models(&self, builder: &mut ModBuilder, tables: &mut actors::Tables) -> Result<()> {
        let (romfs, drops, new_game) = (self.romfs, self.drops, self.new_game);
        crate::bow_ring::write(tables)?;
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
        crate::magic::write(
            romfs,
            builder,
            tables,
            new_game.on.has(Setting::ShuffleMagicMeter),
        )?;
        Enabled::of(&new_game.on).write(romfs, builder, tables, &new_game.colors)?;
        // Before the stand-ins, which copy a song's model as it's shown.
        notes::write(romfs, builder, tables, given(new_game, drops))?;
        crate::souls::write(romfs, builder, tables, new_game, given(new_game, drops))?;
        crate::door_keys::write(romfs, builder, tables, new_game, given(new_game, drops))?;
        let fortress = new_game.fortress_keys.copies();
        match boss_copies(new_game, drops) {
            key_tints::Bosses::All => {
                let modes = KeyModes::of(new_game);
                key_tints::write(romfs, builder, tables, true.into(), &modes, fortress)?;
            }
            key_tints::Bosses::Castle => key_tints::write_castle(romfs, builder, tables)?,
            key_tints::Bosses::None => {}
        }
        if maps_move(new_game).dealt() {
            map_copies::write(romfs, builder, tables)?;
        }
        crate::silver::items::write(romfs, builder, tables, new_game.silver_rupees)?;
        crate::hunt::piece::write(romfs, builder, tables, new_game.hunt)?;
        // One tag table for all: each adds its copies' rows.
        let mut tags = crate::rsdb::Tags::load(romfs)?;
        let lifted = pickups::lifter_drops(&self.reads.pieces, drops, Lines::of(new_game));
        crate::marks::write(romfs, builder, tables, &mut tags, &lifted)?;
        // After the marks: a bush's marked copy takes its edit too.
        if new_game.on.has(Setting::Bushes) {
            crate::bushes::write(romfs, builder, tables)?;
        }
        if new_game.on.has(Setting::Trees) {
            crate::pickups::trees::write(romfs, builder)?;
        }
        crate::chest_looks::write(romfs, builder, tables, &mut tags)?;
        crate::door_keys::write_doors(romfs, builder, tables, &mut tags, new_game)?;
        tags.write(builder)?;
        foreign::write(
            romfs,
            builder,
            tables,
            &new_game.foreign,
            &KeyModes::of(new_game),
        )?;
        ammo::write(romfs, builder, tables, &self.rupees, Lines::of(new_game))
    }
}

#[cfg(test)]
mod tests {
    use oot_api::Check;

    use super::*;
    use crate::known::actor;
    use crate::pickups::{BOSS_HEARTS, FORTRESS_KEYS};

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
        let heart = Check::DekuTreeB2QueenGohmaHeart.hash();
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
}
