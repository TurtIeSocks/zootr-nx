//! Starter bags: with a bag setting on, Link holds no Deku Nuts, Deku
//! Sticks or Bombchus before he finds their bag, and each bag is an item
//! in the pool.

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlDoc, BymlMap};
use ounce_romfs::{ActorPack, ModBuilder, Romfs, pack_file};

use crate::actors::{Tables, actor_path, component, doc, path_of, raw, renamed, with_ref};
use crate::bombchu_bags;
use crate::checks::swap_strings;
use crate::copies::TEXT_PARTS;
use crate::known::{Name, actor, field, item};
use crate::settings::{Bombchus, NewGame, Setting};
use crate::text::{Copies, CopyLine, Says};

mod wallet;
pub use wallet::{
    CAP as WALLET_CAP, NAME as WALLET_NAME, WALLET, copy_pack as wallet_pack,
    game_data as wallet_game_data, rows as wallet_rows, take_in_opening as take_wallet,
    write as wallet_write,
};

/// A starter bag's ammo: the pouch slot its rows cap it by, then each
/// pouch param that hands the bag over with the first one picked up and
/// the packs carrying a copy of it.
struct Ammo {
    slot: &'static str,
    param: &'static Name,
    packs: &'static [&'static Name],
    /// The Small bag, which has no get of its own, then the bags whose
    /// packs carry its param as their parent's: the Medium, whose get it
    /// takes, and the Large.
    bags: [&'static Name; 3],
}

const NUTS: Ammo = Ammo {
    slot: "DekuNut",
    param: item::DEKU_NUT,
    packs: &[item::DEKU_NUT, actor::OBJ_DEKU_NUT, actor::POUCH_DEKU_NUT],
    bags: [
        item::NUT_BAG_SMALL,
        item::NUT_BAG_MEDIUM,
        item::NUT_BAG_LARGE,
    ],
};
const STICKS: Ammo = Ammo {
    slot: "DekuStick",
    param: actor::OBJ_DEKU_STICK,
    packs: &[
        item::DEKU_STICK,
        actor::OBJ_DEKU_STICK,
        actor::POUCH_DEKU_STICK,
        actor::SHOP_DEKU_STICK,
        actor::WEAPON_DEKU_STICK,
    ],
    bags: [
        item::STICK_BAG_SMALL,
        item::STICK_BAG_MEDIUM,
        item::STICK_BAG_LARGE,
    ],
};

/// The components a get plays: its scene, the animation set it runs and
/// the model's own animation. The Medium bags have all three, the Small
/// ones none, and a get missing them can hold a chest open.
const GET_REFS: [&Name; 3] = [field::AS_INFO_REF, field::AS_REF, field::ANIMATION_REF];
const SCENE: &Name = GET_REFS[0];
const ANIMATION: &Name = GET_REFS[2];

/// The pouch param `name` in its packs.
fn pouch_param(name: &str) -> String {
    let param = field::POUCH_CONTENT_PARAM;
    format!("Component/{param}/{name}.game__component__{param}.bgyml")
}

/// Whether `map` hands over its bag with the first one picked up.
fn gives_bag(map: &BymlMap) -> bool {
    map.get(&**field::IS_ABLE_TO_GET_BAG_IF_GET) == Some(&Byml::Bool(true))
}

/// `map` keeps its bag: picking one up adds only what the bag holds.
fn keep_bag(map: &mut BymlMap) {
    map.insert(
        field::IS_ABLE_TO_GET_BAG_IF_GET.to_string().into(),
        Byml::Bool(false),
    );
}

/// `small`'s pack rewritten in place with `medium`'s get: its scene and
/// animation set as they are, and an animation param of its own naming
/// `small`'s model animation where `medium`'s names its own. `medium` and
/// `large` carry `small`'s param as their parent's, and the game keeps
/// whichever copy loads first: theirs get the same rewrite, or a Small
/// bag loading after them overflows the components it read from theirs.
fn take_get(
    builder: &mut ModBuilder,
    small: &ActorPack,
    [medium, large]: [&ActorPack; 2],
) -> Result<()> {
    let actor_at = actor_path(&small.name);
    let actor_raw = raw(small, &actor_at)?;
    let actor_doc = BymlDoc::parse(&actor_raw)?;
    let lender = medium.actor_param()?.context("no ActorParam")?;
    let mut actor = actor_doc.root.as_map()?.clone();
    let mut writer = small.writer();
    for key in GET_REFS {
        let r = component(&lender, key).with_context(|| format!("{} has no {key}", medium.name))?;
        actor = with_ref(&actor, key, r.trim_start_matches('?'))?;
    }
    let anim_like = path_of(medium, ANIMATION)?;
    let anim_at = renamed(&anim_like, &small.name);
    let anim_raw = raw(medium, &anim_like)?;
    let anim_doc = BymlDoc::parse(&anim_raw)?;
    let mut anim = anim_doc.root.as_map()?.clone();
    let own = format!("{}_Animation", medium.name);
    let swapped = swap_strings(&mut anim, &own, &format!("{}_Animation", small.name));
    ensure!(
        swapped == 1,
        "{} names its animation {swapped} times",
        medium.name
    );
    actor = with_ref(&actor, ANIMATION, &anim_at)?;
    let anim = doc(anim, &anim_doc).to_binary();
    builder.add_entry(&anim_at, &anim_like, anim_raw.len(), anim.len())?;
    writer.add_file(anim_at.clone(), anim.clone());
    // Of the Medium's files, the animation goes in renamed (above) and
    // the scene as it is.
    let scene = path_of(medium, SCENE)?;
    writer.add_file(scene.clone(), raw(medium, &scene)?);
    let actor = doc(actor, &actor_doc).to_binary();
    // Each component costs the game more than its bytes: sized by its
    // bytes alone, the param's table didn't fit and the game crashed
    // loading a chest holding the bag. The Medium's has the same parts.
    let like = actor_path(&medium.name);
    let like_size = raw(medium, &like)?.len();
    builder.resize_like(&actor_at, actor_raw.len(), actor.len(), &like, like_size)?;
    writer.add_file(actor_at.clone(), actor.clone());
    builder.write(&pack_file(&small.name), &writer.to_binary())?;
    for heir in [medium, large] {
        ensure!(
            heir.raw(&actor_at).is_some(),
            "{} doesn't carry {actor_at}",
            heir.name
        );
        let mut writer = heir.writer();
        writer.add_file(actor_at.clone(), actor.clone());
        writer.add_file(anim_at.clone(), anim.clone());
        builder.write(&pack_file(&heir.name), &writer.to_binary())?;
    }
    Ok(())
}

impl Ammo {
    /// Give the Small bag the Medium one's get.
    fn take_get(&self, romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
        let [small, medium, large] = self.bags.map(|b| ActorPack::load(romfs, b));
        take_get(builder, &small?, [&medium?, &large?])
    }

    /// Whether pouch row `row` is capped by this ammo's slot.
    fn slot(&self, row: &BymlMap) -> bool {
        let cap = row.get(&**field::MAX_NUM_GAME_DATA);
        cap.and_then(|c| c.as_string().ok())
            .is_some_and(|c| c == self.slot)
    }

    /// Make every row and param of this ammo keep its bag.
    fn keep_bag(&self, builder: &mut ModBuilder, tables: &mut Tables) -> Result<()> {
        let rows = tables.edit_pouch(|row| {
            let hit = self.slot(row) && gives_bag(row);
            if hit {
                keep_bag(row);
            }
            hit
        })?;
        ensure!(rows > 0, "no {} row hands over its bag", self.slot);
        let packs: Vec<&str> = self.packs.iter().map(|p| &***p).collect();
        builder.edit_param(&packs, &pouch_param(self.param), |param| {
            let mut doc = BymlDoc::parse(param)?;
            let map = doc.root.as_mut_map()?;
            ensure!(gives_bag(map), "{} hands over no bag", self.param);
            keep_bag(map);
            Ok(doc.to_binary())
        })
    }

    /// Make every bag row of this ammo fill it on its get. The bigger
    /// bags' rows do (`IsItemStockMaxIfGet`), but the Small bag's never
    /// needed to, since it only came with the first one picked up.
    fn fill_on_get(&self, tables: &mut Tables) -> Result<()> {
        let fills = &**field::IS_ITEM_STOCK_MAX_IF_GET;
        let rows = tables.edit_pouch(|row| {
            let bag = self.slot(row) && row.contains_key(&**field::AFTER_EXPANSION_MAX_NUM);
            let hit = bag && row.get(fills) != Some(&Byml::Bool(true));
            if hit {
                row.insert(fills.to_string().into(), Byml::Bool(true));
            }
            hit
        })?;
        ensure!(rows > 0, "every {} bag already fills on its get", self.slot);
        Ok(())
    }
}

/// `pouch` as [`write`] leaves the table: a shuffled bag no longer comes
/// with its ammo. An unshuffled one comes with a randomizer's new game, and
/// with the first ammo in a Vanilla+ one, as the game has it. The latter
/// lacks the unshuffled abilities' items too, and either lacks the souls
/// the seed doesn't shuffle and the buildings' keys with the doors unlocked.
pub fn seed(pouch: &mut crate::pouch::Pouch, new_game: &NewGame) {
    for (on, ammo) in shuffled(new_game) {
        if on {
            pouch.keep_bag(ammo.slot);
        }
    }
    if new_game.on.has(Setting::ShuffleKokiriWallet) {
        pouch.take_wallet();
    }
    let abilities = crate::settings::unshuffled(&new_game.on);
    if new_game.randomized {
        abilities.into_iter().for_each(|a| pouch.hold(a));
    } else {
        pouch.wait_for_ammo();
        abilities.into_iter().for_each(|a| pouch.lack(a));
    }
    crate::souls::unshuffled(new_game).for_each(|s| pouch.lack(s));
    crate::door_keys::lacked(new_game).for_each(|k| pouch.lack(k));
}

/// Each starter bag's ammo, with whether its setting shuffles the bag.
fn shuffled(new_game: &NewGame) -> [(bool, Ammo); 2] {
    [
        (new_game.on.has(Setting::ShuffleNutBag), NUTS),
        (new_game.on.has(Setting::ShuffleStickBag), STICKS),
    ]
}

/// With a bag setting on, its ammo stops handing the bag over, and the
/// Small bag gets a get of its own to be dealt like any item, filling
/// its ammo as the bigger bags do.
pub fn write(
    romfs: &Romfs,
    new_game: &NewGame,
    builder: &mut ModBuilder,
    tables: &mut Tables,
) -> Result<()> {
    for (on, ammo) in shuffled(new_game) {
        if on {
            ammo.keep_bag(builder, tables)?;
            ammo.fill_on_get(tables)?;
            ammo.take_get(romfs, builder)?;
        }
    }
    if new_game.on.has(Setting::ShuffleKokiriWallet) {
        wallet::write(romfs, builder, tables)?;
    }
    // Every seed has the Power Bracelet, as the Magic Meter.
    crate::power_bracelet::write(romfs, builder, tables)?;
    // And the Bronze Scale, so the hook patch never differs by seed.
    crate::bronze_scale::write(romfs, builder, tables)?;
    // And Roc's Feather.
    crate::rocs_feather::write(romfs, builder, tables)?;
    Ok(())
}

/// Each bag whose get text a seed writes, since the game has none (the
/// small nut and stick bags came only with a first nut or stick, the
/// Kokiri Wallet with a new game), with
/// the bag whose lines it's copied from in every language and its own
/// lines: name (none keeps the game's, or the copy's own, `wallet::text`),
/// get and caption.
type GetText = (&'static Name, &'static Name, [Option<&'static str>; 3]);
const GET_TEXT: [GetText; 10] = [
    (
        item::NUT_BAG_SMALL,
        item::NUT_BAG_MEDIUM,
        [
            None,
            Some("You got a Deku-nut bag!"),
            Some("Now you can carry Deku nuts! This bag fits up to 20 of them."),
        ],
    ),
    (
        item::STICK_BAG_SMALL,
        item::STICK_BAG_MEDIUM,
        [
            None,
            Some("You got a Deku-stick bag!"),
            Some("Now you can carry Deku sticks! This bag fits up to 10 of them."),
        ],
    ),
    (
        WALLET,
        item::WALLET_MEDIUM,
        [
            None,
            Some("You got the Kokiri Wallet!"),
            Some("Now you can carry rupees! This wallet holds up to 200 of them."),
        ],
    ),
    (
        crate::power_bracelet::BRACELET,
        crate::power_bracelet::WORN,
        [
            Some("Power Bracelet"),
            Some("You got the Power Bracelet!"),
            Some("Now you can lift pots and rocks."),
        ],
    ),
    (
        crate::bronze_scale::SCALE,
        crate::bronze_scale::LIKE,
        [
            Some("Bronze Scale"),
            Some("You got the Bronze Scale!"),
            Some("Now you can swim."),
        ],
    ),
    (
        crate::rocs_feather::FEATHER,
        crate::rocs_feather::LIKE,
        [
            Some("Roc's Feather"),
            Some("You got Roc's Feather!"),
            Some("Now you can jump."),
        ],
    ),
    (
        bombchu_bags::SMALL,
        item::BOMB_BAG_SMALL,
        [
            Some("Bombchu Bag"),
            Some("You found a bombchu bag!"),
            Some("Now you can carry bombchus! This bag fits up to 20 of them."),
        ],
    ),
    (
        bombchu_bags::MEDIUM,
        item::BOMB_BAG_MEDIUM,
        [
            Some("Big Bombchu Bag"),
            Some("You got a bigger bombchu bag!"),
            Some("You can carry more bombchus now! This bag fits up to 30 of them."),
        ],
    ),
    (
        bombchu_bags::LARGE,
        item::BOMB_BAG_LARGE,
        [
            Some("Biggest Bombchu Bag"),
            Some("You got the biggest bombchu bag!"),
            Some("You can carry a ton of bombchus now! This bag fits up to 40 of them."),
        ],
    ),
    (
        crate::magic::meter::METER,
        item::FAIRY_BLESS_MP_DOUBLE,
        [
            Some("Magic Meter"),
            Some("You got a magic meter!"),
            Some("Now you can use magic! Spells and magic items draw on this meter."),
        ],
    ),
];

/// The get text of each bag `new_game` adds, which the game lacks, and the
/// Magic Meter's, Power Bracelet's, Bronze Scale's and Roc's Feather's,
/// which every seed has.
pub fn captions(new_game: &NewGame) -> Copies<'static> {
    let added = added(new_game);
    let every = [
        crate::magic::meter::NAME,
        crate::power_bracelet::NAME,
        crate::bronze_scale::NAME,
        crate::rocs_feather::NAME,
    ];
    let bags = GET_TEXT
        .iter()
        .filter(|(bag, ..)| added.contains(&bag.get()) || every.contains(&bag.get()));
    let new = bags
        .flat_map(|(bag, like, lines)| {
            let parts = TEXT_PARTS.iter().zip(lines);
            parts.filter_map(move |(part, line)| {
                Some(CopyLine {
                    label: format!("{bag}{part}"),
                    sources: vec![format!("{like}{part}")],
                    says: Says::Text((*line)?.into()),
                })
            })
        })
        .chain(
            added
                .contains(&wallet::NAME)
                .then(wallet::text)
                .into_iter()
                .flatten(),
        )
        .chain([
            crate::power_bracelet::text(),
            crate::bronze_scale::text(),
            crate::rocs_feather::text(),
        ]);
    Copies::of_items(new)
}

/// The items `new_game` adds to the pool, each taking a junk item's place:
/// the bags, wallet, bracelet, scale and feather it shuffles, the Magic Meter when magic doesn't come with
/// the first magic item or progressive items climb the magic line, and Triforce Hunt's pieces.
pub fn added(new_game: &NewGame) -> Vec<&'static str> {
    let dealt = |id: Setting, name| new_game.on.has(id).then_some(name);
    let nut = dealt(Setting::ShuffleNutBag, item::NUT_BAG_SMALL.get());
    let stick = dealt(Setting::ShuffleStickBag, item::STICK_BAG_SMALL.get());
    let wallet = dealt(Setting::ShuffleKokiriWallet, wallet::NAME);
    let bracelet = dealt(Setting::ShuffleLift, crate::power_bracelet::NAME);
    let scale = dealt(Setting::ShuffleSwim, crate::bronze_scale::NAME);
    let feather = dealt(Setting::ShuffleJump, crate::rocs_feather::NAME);
    let bombchus = match new_game.bombchus {
        Bombchus::Bag => &bombchu_bags::BAGS[..],
        _ => &[],
    };
    let meter = crate::progressive::Lines::of(new_game)
        .magic_meter
        .then_some(crate::magic::meter::NAME);
    nut.into_iter()
        .chain(stick)
        .chain(wallet)
        .chain(bracelet)
        .chain(scale)
        .chain(feather)
        .chain(bombchus.iter().copied())
        .chain(meter)
        .chain(crate::masks::pooled(new_game))
        .chain(crate::souls::pooled(new_game))
        .chain(crate::door_keys::pooled(new_game))
        .chain(crate::carpenters::pooled(&new_game.on))
        .chain(crate::hunt::piece::pooled(new_game))
        .collect()
}

/// The junk an added item takes the place of, cheapest first.
pub const JUNK: [&Name; 4] = [
    actor::T_BOX_RUPEE_GREEN,
    actor::T_BOX_RUPEE_BLUE,
    actor::T_BOX_RUPEE_RED,
    actor::T_BOX_RUPEE_PURPLE,
];

/// Where `pool` holds what an added item takes with no [`JUNK`] left: a
/// Recovery Heart, then ammo. The last pack of a kind stays, since a check
/// can need it.
fn spare(pool: &[&str]) -> Option<usize> {
    let heart = pool.iter().position(|i| *actor::OBJ_HEART == **i);
    let twice = |i: &&&str| pool.iter().filter(|o| o == i).count() > 1;
    heart.or_else(|| {
        let mut slots = pool.iter().enumerate();
        slots.find_map(|(at, i)| (crate::packs::is_ammo(i) && twice(&i)).then_some(at))
    })
}

/// Put each of `added` in `pool` in place of the cheapest rupee it holds,
/// or of what it can [`spare`]. Returns each one with what it took, or
/// refuses the seed when one finds nothing, naming it: left out, the item
/// would never come.
/// An empty pool trades nothing: plando placed every check (an
/// Archipelago seed's world traded before it did).
pub fn swap_in<'a>(pool: &mut [&'a str], added: &[&'a str]) -> Result<Vec<(&'a str, &'a str)>> {
    let mut traded = Vec::new();
    let mut left = Vec::new();
    for &item in added {
        let at = JUNK
            .iter()
            .find_map(|j| pool.iter().position(|i| *i == j.get()))
            .or_else(|| spare(pool));
        match at {
            Some(at) => {
                traded.push((item, pool[at]));
                pool[at] = item;
            }
            None => match left.last_mut() {
                // Many copies of one item, as Triforce pieces, name it once.
                Some((last, n)) if *last == item => *n += 1,
                _ => left.push((item, 1)),
            },
        }
    }
    let left: Vec<String> = (left.into_iter())
        .map(|(item, n)| match n {
            1 => crate::names::pretty(item),
            n => format!("{n} × {}", crate::names::pretty(item)),
        })
        .collect();
    ensure!(
        left.is_empty() || pool.is_empty(),
        "no junk left in the pool for {}: turn on Chests, whose rupees make room for what settings add",
        left.join(", ")
    );
    Ok(traded)
}

/// `added` less what Link starts with, and `owned` less those: each of
/// `owned` that `added` holds, as itself or its `level`, leaves both. An
/// added item Link owns never joins the pool, so it takes no junk rupee.
pub fn less_owned<'a>(
    mut added: Vec<&'a str>,
    owned: Vec<&'static str>,
    level: impl Fn(&'a str) -> &'a str,
) -> (Vec<&'a str>, Vec<&'static str>) {
    let slots = crate::starting::swap_out(&mut added, &owned, level);
    let added = (added.into_iter().enumerate())
        .filter(|(at, _)| !slots.contains(&Some(*at)))
        .map(|(_, i)| i)
        .collect();
    let owned = (owned.into_iter().zip(slots))
        .filter(|(_, at)| at.is_none())
        .map(|(i, _)| i)
        .collect();
    (added, owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Words;

    #[test]
    fn an_added_item_link_starts_with_leaves_both_lists() {
        needs_names!();
        let meter = crate::magic::meter::NAME;
        let added = vec![bombchu_bags::BAGS[0], bombchu_bags::BAGS[2], meter];
        // Progressive items hold Double Magic at the meter's level.
        let double = item::FAIRY_BLESS_MP_DOUBLE.get();
        let owned = vec![bombchu_bags::BAGS[0], double, item::SWORD_KOKIRI.get()];
        let level = |i| if i == double { meter } else { i };
        let (added, owned) = less_owned(added, owned, level);
        assert_eq!(added, [bombchu_bags::BAGS[2]]);
        assert_eq!(owned, [item::SWORD_KOKIRI.get()]);
    }

    #[test]
    fn each_setting_adds_its_items() {
        needs_names!();
        let meter = crate::magic::meter::NAME;
        let shuffled = NewGame {
            on: Words::of([Setting::ShuffleMagicMeter]),
            ..Default::default()
        };
        assert_eq!(added(&shuffled), [meter]);
        let game = NewGame::default();
        assert!(added(&game).is_empty());
        // Progressive items keep the meter in the pool, so the line climbs.
        let climbing = NewGame {
            on: Words::of([Setting::ProgressiveItems]),
            ..game.clone()
        };
        assert_eq!(added(&climbing), [meter]);
        // Swimming shuffled puts the Bronze Scale in the pool.
        let swim = NewGame {
            on: Words::of([Setting::ShuffleSwim]),
            ..game.clone()
        };
        assert_eq!(added(&swim), [crate::bronze_scale::NAME]);
        let all = NewGame {
            on: Words::of([
                Setting::ShuffleNutBag,
                Setting::ShuffleStickBag,
                Setting::ShuffleMagicMeter,
            ]),
            bombchus: Bombchus::Bag,
            ..Default::default()
        };
        let mut want = vec![item::NUT_BAG_SMALL.get(), item::STICK_BAG_SMALL.get()];
        want.extend(bombchu_bags::BAGS);
        want.push(meter);
        assert_eq!(added(&all), want);
    }

    #[test]
    fn a_shuffled_bag_stays_with_its_bag_and_the_other_hands_its_over() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-bags");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        let new_game = NewGame {
            on: Words::of([Setting::ShuffleNutBag]),
            ..Default::default()
        };
        write(&romfs, &new_game, &mut builder, &mut tables).unwrap();
        tables.write(&mut builder).unwrap();
        let written = builder.finish().unwrap();
        let sticks = ounce_romfs::pack_file(item::DEKU_STICK);
        assert!(!written.contains(&sticks));
        for pack in NUTS.packs {
            let file = ounce_romfs::pack_file(pack);
            assert!(written.contains(&file), "{file}");
            let data = crate::game::read_built(&romfs, &dir, &file);
            let sarc = roead::sarc::Sarc::new(data).unwrap();
            let param = sarc.get_data(&pouch_param(NUTS.param)).unwrap();
            let doc = BymlDoc::parse(param).unwrap();
            assert!(!gives_bag(doc.root.as_map().unwrap()), "{pack}");
        }
        // Every nut bag fills its nuts on its get, the Small one too, and
        // the unshuffled Small Stick Bag still fills nothing.
        let pouch = crate::game::read_built(&romfs, &dir, crate::actors::POUCH_ACTOR_INFO);
        let pouch = BymlDoc::parse(&pouch).unwrap();
        let fills = |id: &str| {
            let rows = pouch.root.as_array().unwrap();
            let row = rows.iter().find(|r| crate::actors::row_id(r) == id);
            let row = row.unwrap_or_else(|| panic!("no {id}")).as_map().unwrap();
            row.get(&**field::IS_ITEM_STOCK_MAX_IF_GET) == Some(&Byml::Bool(true))
        };
        for bag in NUTS.bags.iter().chain(&STICKS.bags[1..]) {
            let pouched = bag.get().replacen("Item_", "Pouch_", 1);
            assert!(fills(bag.get()) && fills(&pouched), "{bag}");
        }
        let unshuffled = STICKS.bags[0].get();
        assert!(!fills(unshuffled), "{unshuffled}");
        let small = NUTS.bags[0];
        let file = ounce_romfs::pack_file(small);
        let data = crate::game::read_built(&romfs, &dir, &file);
        let pack = ActorPack::from_bytes(small, data).unwrap();
        let param = pack.actor_param().unwrap().unwrap();
        for key in GET_REFS {
            assert!(component(&param, key).is_some(), "{key}");
        }
        let anim = path_of(&pack, ANIMATION).unwrap();
        let anim = pack.resolve(&anim).unwrap().unwrap();
        let names = format!("{:?}", anim);
        assert!(names.contains(&format!("{small}_Animation")), "{names}");
        assert!(pack.raw(&path_of(&pack, SCENE).unwrap()).is_some());
        // The game keeps one copy of a param by its path, whichever pack
        // loads it first: every bag above the Small carries the same one.
        let own = actor_path(small);
        for heir in &NUTS.bags[1..] {
            let file = ounce_romfs::pack_file(heir);
            let data = crate::game::read_built(&romfs, &dir, &file);
            let heir = ActorPack::from_bytes(heir, data).unwrap();
            assert_eq!(heir.raw(&own), pack.raw(&own), "{}", heir.name);
        }
        // Sized by its bytes alone, the game crashed loading a chest
        // holding the bag: past its bytes, it costs what the Medium's does.
        let table = romfs.restbl_rel().unwrap();
        let written = crate::game::read_built(&romfs, &dir, &table);
        let restbl = ounce_formats::Restbl::parse(&written).unwrap();
        let medium = ActorPack::load(&romfs, NUTS.bags[1]).unwrap();
        let over = |name, size: usize| {
            restbl.get(&actor_path(name)).unwrap() as usize - size.next_multiple_of(32)
        };
        let small_size = pack.raw(&own).unwrap().len();
        let medium_size = medium.raw(&actor_path(NUTS.bags[1])).unwrap().len();
        assert!(over(small, small_size) >= over(NUTS.bags[1], medium_size));
    }

    #[test]
    fn each_added_bag_gets_its_missing_lines_and_keeps_the_rest() {
        needs_names!();
        let game = NewGame::default();
        let every = [
            crate::power_bracelet::NAME,
            crate::bronze_scale::NAME,
            crate::rocs_feather::NAME,
            crate::magic::meter::NAME,
        ];
        let labels: Vec<_> = (captions(&game).new.into_iter()).map(|l| l.label).collect();
        let mut want: Vec<_> = (every.iter())
            .flat_map(|n| TEXT_PARTS.map(|p| format!("{n}{p}")))
            .collect();
        want.push(format!("{}_Caption", crate::power_bracelet::NAME));
        want.push(format!("{}_Caption", crate::bronze_scale::NAME));
        want.push(format!("{}_Caption", crate::rocs_feather::NAME));
        assert_eq!(labels, want);
        let nuts = NewGame {
            on: Words::of([Setting::ShuffleNutBag]),
            ..game.clone()
        };
        let labels: Vec<_> = captions(&nuts).new.into_iter().map(|l| l.label).collect();
        let bag = item::NUT_BAG_SMALL;
        assert_eq!(
            labels[..2],
            [format!("{bag}_GetMessage"), format!("{bag}_GetCaption")]
        );
        let chus = NewGame {
            bombchus: Bombchus::Bag,
            ..game
        };
        assert_eq!(captions(&chus).new.len(), 9 + 3 + 4 + 4 + 4);
    }

    #[test]
    fn a_bag_takes_the_cheapest_rupee() {
        needs_names!();
        let (red, green) = (actor::T_BOX_RUPEE_RED.get(), actor::T_BOX_RUPEE_GREEN.get());
        let mut pool = [red, "Item_A", green, green];
        let traded = swap_in(
            &mut pool,
            &["Item_FakeBag", "Item_FakeBag2", "Item_FakeBag3"],
        )
        .unwrap();
        assert_eq!(
            pool,
            ["Item_FakeBag3", "Item_A", "Item_FakeBag", "Item_FakeBag2"]
        );
        assert_eq!(
            traded,
            [
                ("Item_FakeBag", green),
                ("Item_FakeBag2", green),
                ("Item_FakeBag3", red)
            ]
        );
    }

    #[test]
    fn a_bag_takes_a_heart_then_ammo_once_the_rupees_are_gone() {
        needs_names!();
        let green = actor::T_BOX_RUPEE_GREEN.get();
        let heart = actor::OBJ_HEART.get();
        let [bombs, chus] = [0, 1].map(|n| crate::packs::AMMO[n].pack.get());
        let mut pool = [chus, bombs, bombs, heart, green];
        let bags = ["Item_FakeBag", "Item_FakeBag2", "Item_FakeBag3"];
        let traded = swap_in(&mut pool, &bags).unwrap();
        assert_eq!(
            traded,
            [(bags[0], green), (bags[1], heart), (bags[2], bombs)]
        );
        // The last pack of a kind stays: a check can need it.
        assert_eq!(pool, [chus, bags[2], bombs, bags[1], bags[0]]);
        assert!(swap_in(&mut pool, &bags[..1]).is_err());
    }

    #[test]
    fn a_bag_with_no_rupee_left_refuses_the_seed() {
        needs_names!();
        let green = actor::T_BOX_RUPEE_GREEN.get();
        let mut pool = [green, "Item_A"];
        let err = swap_in(
            &mut pool,
            &["Item_FakeBag", "Item_FakeBag2", "Item_FakeBag3"],
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("for Fake Bag2, Fake Bag3:"), "{err}");
        assert_eq!(swap_in(&mut [], &["Item_FakeBag"]).unwrap(), []);
        // Many of one item name it once, with how many found no rupee.
        let mut pool = [green];
        let err = swap_in(&mut pool, &["Item_FakePiece"; 4]).unwrap_err();
        assert!(err.to_string().contains("for 3 × Fake Piece:"), "{err}");
    }

    /// The game has every other level's.
    #[test]
    fn every_level_has_get_text() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let sarc = roead::sarc::Sarc::new(romfs.read(crate::names::TEXT).unwrap()).unwrap();
        let ids: Vec<String> = sarc
            .files()
            .filter(|f| f.name().is_some_and(|n| n.ends_with(".msbt")))
            .flat_map(|f| ounce_formats::messages(f.data()).unwrap().into_keys())
            .collect();
        let written = |drop: &Name| GET_TEXT.iter().any(|t| t.0 == drop);
        let levels = crate::progressive::LINES.iter().flat_map(|l| l.iter());
        for &(drop, pouch) in levels.filter(|(d, _)| !written(d)) {
            let has = |name: &str| ids.contains(&format!("{name}_GetMessage"));
            assert!(has(drop) || has(pouch), "{drop}");
        }
    }
}
