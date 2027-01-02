//! What `write_mod`'s passes share, worked out once for a seed, and the
//! passes that write the mod's game data and assets from it.

use super::*;
use crate::actors;
use crate::bronze_scale;
use crate::settings::{Setting, SilverModes};

/// What `write_mod`'s passes share: the seed, and what's read and worked
/// out for it once.
pub(super) struct Parts<'a> {
    pub(super) romfs: &'a Romfs,
    pub(super) drops: &'a HashMap<u64, Dropped>,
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
    /// Each stand-in built for one holder, by its check.
    pub(super) stand_ins: Vec<(u64, String)>,
    /// Every dealt check, a kept item's too: its map's alternative needs it.
    pub(super) dealt: HashSet<u64>,
    pub(super) twins: Vec<twins::Twin>,
    /// The scrubs that leave once they've sold.
    pub(super) gone: Vec<(u64, String)>,
    /// The Red Rupee copies dealt.
    pub(super) rupees: Vec<ItemName>,
    /// Each enemy placement's drawn kind, when enemies shuffle.
    pub(super) enemies: crate::enemies::shuffle::EnemyMap,
    /// The kinds of enemy that stand where one holds a check.
    pub(super) foes: Vec<&'static crate::known::ActorName>,
    /// What breaks in the Dream World.
    pub(super) dream: crate::dream::Breakables,
    pub(super) dogs: crate::dogs::Dogs,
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
        drops: &'a HashMap<u64, Dropped>,
        new_game: &'a Rolled,
        mut reads: Reads,
        gd: &GameData,
    ) -> Result<Self> {
        let items = &new_game.items();
        let (pieces, links) = (&reads.pieces, reads.links);
        let lines = Lines::of(new_game);
        let mut picked = picked::holders(pieces, drops, links);
        crate::statues::hold(&mut reads.people, &mut picked);
        let gates = module_gates(romfs, gd, pieces, &picked)?;
        let steps = pickups::steps::Steps::new(pieces, drops, lines, &picked, gd, &gates, links)?;
        let seats = pickups::seats::Seats::new(pieces, drops, lines, gd, links)?;
        let fish = fish::Display::new(romfs, &reads.fish, drops, items)?;
        let fairies = crate::fairies::display(romfs, &reads.fairies, drops, items)?;
        let copies = [steps.copies.as_slice(), &seats.pairs].concat();
        let dream = crate::dream::Breakables::new(pieces, drops, lines);
        let stand_ins = pickups::stand_ins(pieces, drops, lines, links);
        let dealt: HashSet<u64> = (crate::holders::roster::dealt(romfs, new_game)?.iter())
            .map(|c| c.hash)
            .collect();
        // A Vanilla+ game loses them with the map, as the game does.
        let twins = match new_game.randomized {
            true => twins::find(
                romfs,
                |h| dealt.contains(&links.folded(h)),
                |h| links.folded(h),
                gamedata::chest_flags(gd)?,
            )?,
            false => Vec::new(),
        };
        let mut gone = scrubs::gone(drops, new_game.scrubs);
        // One who waits for his soul has both on his gate.
        gone.retain(|&(hash, _)| !reads.people.iter().any(|p| p.is(hash)));
        gone.extend(gifts::cucco::gone(drops));
        let enemies = crate::enemies::shuffle::draw(romfs, new_game)?;
        Ok(Self {
            romfs,
            drops,
            new_game,
            foes: crate::foe_drops::kinds(&reads.pieces, &enemies),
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
            rupees: ammo::copies(drops.values().map(|d| &d.item)),
            enemies,
            dream,
            dogs: super::dogs(new_game),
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
        bools.extend(crate::signs::flags(&self.reads.signs));
        bools.extend(crate::fairies::flags(&self.reads.fairies));
        bools.extend(picked::flags(&self.picked));
        bools.extend(picked::known_flags(&self.reads.pieces, self.reads.links));
        if new_game.shop_slots.is_some() {
            let counts = shops::Counts::of(new_game);
            bools.extend(shops::sold::flags(slots, counts));
            bools.extend(shops::sold::known_flags(slots, counts));
            bools.extend(shelves.bools.iter().cloned());
        }
        bools.extend(crate::low::flags(Lines::of(new_game)));
        bools.extend(crate::statues::serenade::flags(new_game));
        bools.extend(gifts::flags(&new_game.on));
        bools.extend(dampe::flags(self.drops));
        bools.extend(crate::dream::flags(self.drops));
        bools.extend(self.dream.flags());
        if new_game.fortress_keys.moved() {
            bools.extend(carpenters::keys::flags());
        }
        if let Some(d) = &self.reads.doors {
            bools.extend(d.flags.iter().cloned());
        }
        bools.extend(scrubs::flags(self.drops, new_game.scrubs));
        bools.extend(self.reads.stones.iter().map(|s| hints::read_flag(s)));
        bools.extend(hints::flags(&self.reads.spoken));
        bools.extend(self.dogs.flags());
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
        exps.extend(crate::drops::bags::exps(gd, Lines::of(self.new_game))?);
        exps.extend(picked::exps(&self.picked, &self.stand_ins, gd)?);
        exps.extend(crate::foe_drops::exps(&self.picked));
        exps.extend(cows::exps(&self.reads.cows, gd)?);
        exps.extend(crate::statues::exps(&self.reads.people, gd, self.new_game)?);
        exps.extend(crate::statues::mute::exps(self.romfs, gd, self.new_game)?);
        exps.extend(crate::statues::scenes::exps(self.new_game, gd)?);
        exps.extend(crate::statues::cells::exps(self.new_game)?);
        exps.extend(crate::statues::spawns::exps(self.new_game));
        exps.extend(crate::statues::serenade::exps(self.new_game, gd)?);
        exps.extend(crate::statues::locked::exps(
            self.new_game,
            &self.reads.people,
        )?);
        exps.extend(crate::signs::exps(&self.reads.signs, gd)?);
        if !shelves.sold.is_empty() {
            exps.extend(shops::forest::exps(&shelves.exps));
        }
        exps.extend(self.steps.exps.iter().cloned());
        exps.extend(self.seats.exps.iter().cloned());
        exps.extend(self.fish.exps.iter().cloned());
        exps.extend(self.fairies.exps.iter().cloned());
        exps.extend(jabu_mood::exps(gd, self.new_game.adult_jabu)?);
        exps.extend(jabu_wall::exps(gd, self.new_game.adult_jabu)?);
        exps.extend(crate::moat::exps(self.new_game, gd)?);
        exps.extend(crate::door::exps(self.new_game, gd)?);
        exps.extend(crate::sages::exps(self.new_game, gd)?);
        exps.extend(self.dogs.exps(gd)?);
        let goal = |gate: Gate| gate.program(ours, self.new_game);
        exps.push((
            crate::saved::GANONS_BOSS_KEY_DUE.name().into(),
            goal(Gate::GanonsBossKey)?,
        ));
        exps.push(crate::fairies::give::exp(
            ours,
            &self.reads.fairies,
            self.drops,
        )?);
        exps.push(crate::hunt::exp(
            goal(Gate::Win)?,
            self.new_game.win().is_some(),
        ));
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
        gamedata::add_cleared_bools(root, &crate::foe_drops::bools(&self.picked))?;
        gamedata::add_cleared_bools(root, &self.dogs.cleared_flags())?;
        gamedata::add_ints(root, &new_game.ints)?;
        gamedata::add_exps(root, &self.exps(gd, ours, shelves)?)?;
        shops::sold::game_data(root, &shelves.sold)?;
        // Bushes take their keys first: their twins copy them below.
        if new_game.on.has(Setting::Bushes) {
            gamedata::add_keys(root, &crate::bushes::keys(self.romfs, gd)?)?;
        }
        let mut keyed = picked::pairs(&self.picked);
        // A seat both ages' boulders share is one placement.
        let mut seen = HashSet::new();
        let copies = (self.copies.iter()).filter(|(_, copy)| seen.insert(*copy));
        keyed.extend(copies.map(|&(of, copy)| (pickups::seats::keyed_as(of), copy)));
        keyed.extend(trap_chests::keyed(self.drops));
        // A fairy's copy is taken once, as its fairy: its key is how the
        // hook hears of the take.
        keyed.extend(crate::fairies::keyed(
            &self.fairies,
            &self.reads.fairies,
            self.reads.loose,
        )?);
        // Each silver rupee's spot copy is a pickup taken once, as its rupee.
        keyed.extend(crate::silver::pairs(self.romfs, new_game.silver_rupees)?);
        gamedata::add_keys(root, &keyed)?;
        trap_chests::game_data(root, self.drops)?;
        crate::foe_drops::count(root, &self.foes)?;
        if new_game.on.has(Setting::BreakablesRespawn) {
            gamedata::respawn_on_load(root)?;
        }
        let fortress = new_game.fortress_keys.copies();
        let copies = boss_copies(new_game, self.drops);
        for (copy, template, _) in
            &key_tints::made(KeyModes::of(new_game).copies(), copies, fortress)
        {
            gamedata::join_structs(root, template, &[*copy])?;
        }
        // The file keeps the order they're added in, with three of the
        // seed's own between two of our items.
        let made = Wanted::in_seed(new_game, given(new_game, self.drops));
        let (first, rest) = made.split_at(bronze_scale::SCALE);
        first.game_data(root)?;
        crate::rescue::game_data(root)?;
        if new_game.returns() {
            crate::start_card::game_data(root)?;
        }
        if new_game.on.has(Setting::RandomizerTab) {
            crate::znx_menu::game_data(root)?;
        }
        rest.game_data(root)?;
        if new_game.on.has(Setting::ShuffleJump) {
            crate::feathers::worn::game_data(root)?;
        }
        let copies: Vec<ItemName> = new_game.foreign.iter().map(|f| f.actor).collect();
        gamedata::join_structs(root, keys::SMALL, &copies)?;
        if let Some(goal) = Gate::Bridge.goal(new_game) {
            bridge::need_goal(root, ours, &goal)?;
        }
        crate::statues::scenes::game_data(root, new_game)?;
        if new_game.plant_beans {
            crate::beans::plant(root)?;
        }
        crate::door::game_data(root, new_game.door)?;
        crate::sages::game_data(root, gd, new_game)?;
        if new_game.on.has(Setting::ZorasDomainThawed) {
            crate::thaw::game_data(root)?;
        }
        if crate::gate_letter::decides(&new_game.on) {
            crate::gate_letter::game_data(root)?;
        }
        crate::left_alive::game_data(root, new_game)?;
        Ok(defaults)
    }

    /// Write the seed's events, stand-ins and other files outside the maps.
    /// Returns the fields the maps' actors take, and the ice traps' look.
    pub(super) fn assets(
        &mut self,
        builder: &mut ModBuilder,
        shelves: &shops::Shelves,
        tables: &mut actors::Tables,
        run: &Run,
    ) -> Result<(Vec<String>, Option<LookSpec>, Vec<Cursor>)> {
        let (romfs, drops, new_game) = (self.romfs, self.drops, self.new_game);
        let mut fields = new_game.fields.clone();
        let mut events = rsdb::Events::load(romfs)?;
        crate::hook_event::dev_event(&mut events)?;
        crate::return_prompt::event(&mut events, new_game)?;
        crate::time_savers::events(&mut events, &new_game.on)?;
        if Gate::GanonsBossKey.goal(new_game).is_some() {
            crate::goal_key::event(romfs, &mut events)?;
        }
        if crate::trial_doors::on(new_game) {
            crate::trial_doors::events(&mut events)?;
        }
        if crate::boss_doors::on(new_game) {
            crate::boss_doors::events(&mut events)?;
        }
        if new_game.win().is_some() {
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
        self.models(builder, tables, run)?;
        run.step(Step::Pickups)?;
        cows::write(romfs, builder, tables, &mut events, &self.reads.cows)?;
        crate::statues::write(romfs, builder, tables, &self.reads.people)?;
        crate::statues::mute::write(romfs, builder, new_game)?;
        crate::statues::gray::write(romfs, builder, tables, new_game)?;
        crate::statues::mute::event(&mut events, new_game)?;
        crate::statues::serenade::event(&mut events, new_game)?;
        fields.extend(crate::statues::scenes::fields(new_game));
        fields.extend(crate::moat::fields(new_game));
        crate::signs::rows(romfs, &mut events, &self.reads.signs)?;
        let calls = crate::fairies::call::calls(&self.reads.fairies);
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
        if !new_game.skips.saria {
            gifts::farewell::write(builder, &mut events, drops, Lines::of(new_game))?;
        }
        fields.extend(self.dogs.fields());
        self.dogs.events(&mut events)?;
        events.write(builder)?;
        let mut cursors = Vec::new();
        if new_game.shop_slots.is_some() {
            let (shelved, entries) =
                shops::write(romfs, builder, tables, shelves, &new_game.items())?;
            fields.extend(shelved);
            cursors = entries;
        }
        if new_game.on.has(Setting::GateShopShields) {
            shops::gate::write(romfs, builder)?;
        }
        if new_game.on.has(Setting::DaySkulltulas) {
            day_skulltulas::write(builder)?;
        }
        if new_game.on.has(Setting::BlueFireArrows) {
            crate::blue_fire_arrows::write(romfs, builder)?;
        }
        if new_game.randomized {
            crate::lizalfos::write(romfs, builder)?;
            sheik_crater::write(romfs, builder)?;
            crate::running_man::write(romfs, builder)?;
            woods_tunnel::write(romfs, builder)?;
            crate::standins::touch::write(romfs, builder)?;
            crate::silver::hold::write(romfs, builder)?;
            crate::sun_door::write(romfs, builder)?;
        }
        crate::left_alive::write(romfs, builder, new_game)?;
        crate::moat::write(romfs, builder, new_game)?;
        crate::sages::write(romfs, builder, new_game)?;
        if new_game.on.has(Setting::ZorasDomainThawed) {
            crate::thaw::write(builder)?;
        }
        if new_game.on.has(Setting::EarlyFireArrows) {
            crate::fire_arrows::write(builder)?;
        }
        if new_game.on.has(Setting::DungeonShortcuts) {
            crate::shortcuts::write(builder)?;
        }
        if new_game.randomized || crate::gate_letter::decides(&new_game.on) {
            crate::gate_letter::write(romfs, builder, &new_game.on)?;
        }
        jabu_mouth::write(romfs, builder, new_game)?;
        if entrances::Shuffle::of(new_game).bosses {
            entrances::blows::write(romfs, builder)?;
            entrances::bridge::write(romfs, builder)?;
            entrances::locks::write(romfs, builder)?;
        }
        if entrances::Shuffle::of(new_game).overworld {
            entrances::frozen_lake::write(romfs, builder)?;
        }
        entrances::quests::write(builder, new_game)?;
        if entrances::Shuffle::of(new_game).interiors {
            entrances::doorstep::write(romfs, builder)?;
            entrances::let_out::write(builder)?;
        }
        crate::door_keys::write_logic(romfs, builder, new_game)?;
        if crate::trial_doors::on(new_game) {
            crate::trial_doors::write_logic(romfs, builder)?;
        }
        if crate::boss_doors::on(new_game) {
            crate::boss_doors::write_logic(romfs, builder)?;
        }
        if new_game.returns() {
            crate::start_card::write(romfs, builder, new_game)?;
        }
        if crate::story_mutes::lifted(new_game) {
            crate::story_mutes::write(romfs, builder)?;
        }
        if new_game.on.has(Setting::KeepProgress) {
            retry::write(romfs, builder)?;
        }
        let items = &new_game.items();
        let pieces = &self.reads.pieces;
        fields.extend(pickups::write(
            romfs,
            builder,
            tables,
            pieces,
            drops,
            items,
            self.reads.links,
        )?);
        if new_game.fortress_keys.moved() {
            let lines = Lines::of(new_game);
            fields.extend(carpenters::keys::fields(
                romfs,
                pieces,
                drops,
                lines,
                self.reads.links,
            )?);
        }
        let stay = fairies::any_dealt(&new_game.on);
        pickups::shared::write(romfs, builder, self.steps.need, !self.foes.is_empty(), stay)?;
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
    fn models(
        &self,
        builder: &mut ModBuilder,
        tables: &mut actors::Tables,
        run: &Run,
    ) -> Result<()> {
        let (romfs, drops, new_game) = (self.romfs, self.drops, self.new_game);
        crate::bow_ring::write(tables)?;
        // Before the stand-ins, so one holding bombchus copies the freed row,
        // and one holding nuts or sticks the row that keeps its bag.
        bombchus::write(builder, tables, new_game.bombchus)?;
        starter_bags::write(romfs, new_game, builder, tables)?;
        // Before the stand-ins, so one copying a magic item copies it apart.
        if new_game.on.has(Setting::ShuffleMagicMeter) {
            crate::magic::strip(tables)?;
        }
        Wanted::in_seed(new_game, given(new_game, drops)).write(romfs, builder, tables)?;
        run.step(Step::Models)?;
        crate::hunt::piece::count_to_goal(tables, new_game.hunt)?;
        crate::counts::write(tables, new_game)?;
        if new_game.randomized {
            crate::collected::count_to_all(tables)?;
            crate::collected::write_icons(romfs, builder)?;
        }
        if new_game.on.has(Setting::ShuffleJump) {
            crate::feathers::worn::write(romfs, builder, tables)?;
        }
        Enabled::of(&new_game.on).write(romfs, builder, tables, &|palette| {
            crate::colors::first(&new_game.colors, palette)
        })?;
        // Before the stand-ins, which copy a song's model as it's shown.
        notes::write(romfs, builder, tables, given(new_game, drops))?;
        let fortress = new_game.fortress_keys.copies();
        match boss_copies(new_game, drops) {
            key_tints::Bosses::All => {
                let modes = KeyModes::of(new_game);
                key_tints::write(romfs, builder, tables, true.into(), &modes, fortress)?;
                if fortress || new_game.on.has(Setting::KeyColors) {
                    key_tints::tint_thieves(romfs, builder, tables)?;
                }
            }
            key_tints::Bosses::Castle => key_tints::write_castle(romfs, builder, tables)?,
            key_tints::Bosses::None => {}
        }
        if maps_move(new_game).dealt() {
            map_copies::write(romfs, builder, tables)?;
        }
        crate::silver_items::write(romfs, builder, tables, &SilverModes::of(new_game))?;
        // One tag table for all: each adds its copies' rows.
        let mut tags = crate::rsdb::Tags::load(romfs)?;
        let lifted = pickups::lifter_drops(
            &self.reads.pieces,
            drops,
            Lines::of(new_game),
            self.reads.links,
        );
        crate::marks::write(romfs, builder, tables, &mut tags, &lifted)?;
        // After the marks, whose copies it edits too.
        crate::signs::see_past(builder, &self.reads.signs)?;
        crate::foe_drops::copies(romfs, builder, tables, &mut tags, &self.foes)?;
        // After the marks: a bush's marked copy takes its edit too.
        if new_game.on.has(Setting::Bushes) {
            crate::bushes::write(romfs, builder, tables)?;
        }
        if new_game.on.has(Setting::Trees) {
            crate::pickups::trees::write(romfs, builder)?;
        }
        crate::chest_looks::write(romfs, builder, tables, &mut tags)?;
        crate::door_keys::write_doors(romfs, builder, tables, &mut tags, new_game)?;
        self.dogs.write(builder, tables, &mut tags)?;
        tags.write(builder)?;
        // Before the copies, so one that shows an ocarina is held up too.
        held::bind(romfs, builder, tables)?;
        foreign::write(
            romfs,
            builder,
            tables,
            &new_game.foreign,
            &KeyModes::of(new_game),
        )?;
        crate::ammo_copies::write(romfs, builder, tables, &self.rupees, Lines::of(new_game))
    }
}

#[cfg(test)]
mod tests {
    use oot_api::Check;

    use super::*;
    use crate::known::item;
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
        let arrows = item::T_BOX_ARROW_BUNDLE_SMALL;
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
        let drops: HashMap<u64, Dropped> = (pieces.iter())
            .map(|c| (c.hash, Dropped::from(arrows)))
            .collect();
        let picked = picked::holders(&pieces, &drops, Links::apart());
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
