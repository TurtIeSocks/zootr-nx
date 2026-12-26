//! Starter bags: with a bag setting on, Link holds no Deku Nuts, Deku
//! Sticks or Bombchus before he finds their bag, and each bag is an item
//! in the pool.

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlDoc, BymlMap, Fields};
use ounce_romfs::{ActorPack, ModBuilder, Romfs, pack_file};

use crate::actors::{
    Tables, actor_path, component, component_path, doc, path_of, raw, renamed, with_ref,
};
use crate::bombchu_bags;
use crate::checks::swap_strings;
use crate::copies::TEXT_PARTS;
use crate::known::{ItemName, Name, field, item};
use crate::settings::{NewGame, Setting};
use crate::text::{Copies, CopyLine, Says};

mod wallet;
pub use wallet::{OURS as WALLET_OURS, WALLET, take_in_opening as take_wallet};

/// A starter bag's ammo: the pouch slot its rows cap it by, then each
/// pouch param that hands the bag over with the first one picked up and
/// the packs carrying a copy of it.
struct Ammo {
    slot: &'static str,
    param: &'static ItemName,
    packs: &'static [&'static ItemName],
    /// The Small bag, which has no get of its own, then the bags whose
    /// packs carry its param as their parent's: the Medium, whose get it
    /// takes, and the Large.
    bags: [&'static ItemName; 3],
}

const NUTS: Ammo = Ammo {
    slot: "DekuNut",
    param: item::DEKU_NUT,
    packs: &[
        item::DEKU_NUT,
        item::OBJ_DEKU_NUT,
        item::POUCH_DEKU_NUT,
        item::SHOOTABLE_SCRUB_BUSINESS_SEES,
    ],
    bags: [
        item::NUT_BAG_SMALL,
        item::NUT_BAG_MEDIUM,
        item::NUT_BAG_LARGE,
    ],
};
const STICKS: Ammo = Ammo {
    slot: "DekuStick",
    param: item::OBJ_DEKU_STICK,
    packs: &[
        item::DEKU_STICK,
        item::OBJ_DEKU_STICK,
        item::POUCH_DEKU_STICK,
        item::SHOP_DEKU_STICK,
        item::WEAPON_DEKU_STICK,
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
    component_path(field::POUCH_CONTENT_PARAM, name)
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
    let lender = medium.param()?;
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
    fn caps(&self, row: &BymlMap) -> bool {
        row.text(field::MAX_NUM_GAME_DATA) == Some(self.slot)
    }

    /// Make every row and param of this ammo keep its bag.
    fn keep_bag(&self, builder: &mut ModBuilder, tables: &mut Tables) -> Result<()> {
        let rows = tables.edit_pouch(|row| {
            let hit = self.caps(row) && gives_bag(row);
            if hit {
                keep_bag(row);
            }
            hit
        })?;
        ensure!(rows > 0, "no {} row hands over its bag", self.slot);
        let packs: Vec<&str> = self.packs.iter().map(|p| p.get()).collect();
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
            let bag = self.caps(row) && row.contains_key(&**field::AFTER_EXPANSION_MAX_NUM);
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

/// `pouch` as [`write()`] leaves the table: a shuffled bag no longer comes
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
    // Unshuffled jumping comes with Kokiri's Feather alone.
    if !new_game.on.has(Setting::ShuffleJump) {
        pouch.lack(crate::feathers::ROCS);
    }
    crate::souls::unshuffled(new_game).for_each(|s| pouch.lack(s));
    crate::npc_souls::unshuffled(new_game).for_each(|s| pouch.lack(s));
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
    Ok(())
}

/// Each bag whose get text a seed writes, since the game has none (the
/// small nut and stick bags came only with a first nut or stick, the
/// Kokiri Wallet with a new game), with
/// the bag whose lines it's copied from in every language and its own
/// lines: name (none keeps the game's, or the copy's own, `wallet::text`),
/// get and caption. Last, whether every seed writes them, or only one that
/// adds the bag.
type GetText = (
    &'static ItemName,
    &'static ItemName,
    [Option<&'static str>; 3],
    bool,
);
const GET_TEXT: [GetText; 11] = [
    (
        item::NUT_BAG_SMALL,
        item::NUT_BAG_MEDIUM,
        [
            None,
            Some("You got a Deku-nut bag!"),
            Some("Now you can carry Deku nuts! This bag fits up to 20 of them."),
        ],
        false,
    ),
    (
        item::STICK_BAG_SMALL,
        item::STICK_BAG_MEDIUM,
        [
            None,
            Some("You got a Deku-stick bag!"),
            Some("Now you can carry Deku sticks! This bag fits up to 10 of them."),
        ],
        false,
    ),
    (
        WALLET,
        item::WALLET_MEDIUM,
        [
            None,
            Some("You got the Kokiri Wallet!"),
            Some("Now you can carry rupees! This wallet holds up to 200 of them."),
        ],
        false,
    ),
    (
        crate::power_bracelet::BRACELET,
        crate::power_bracelet::WORN,
        [
            Some("Power Bracelet"),
            Some("You got the Power Bracelet!"),
            Some("Now you can lift pots and rocks."),
        ],
        true,
    ),
    (
        crate::bronze_scale::SCALE,
        crate::bronze_scale::LIKE,
        [
            Some("Bronze Scale"),
            Some("You got the Bronze Scale!"),
            Some("Now you can swim."),
        ],
        true,
    ),
    (
        crate::feathers::KOKIRIS,
        crate::feathers::LIKE,
        [
            Some("Kokiri's Feather"),
            Some("You got Kokiri's Feather!"),
            Some("Now you can jump, backflip and side hop."),
        ],
        true,
    ),
    (
        crate::feathers::ROCS,
        crate::feathers::LIKE,
        [
            Some("Roc's Feather"),
            Some("You got Roc's Feather!"),
            Some("Now you can jump again in midair."),
        ],
        true,
    ),
    (
        bombchu_bags::SMALL,
        item::BOMB_BAG_SMALL,
        [
            Some("Bombchu Bag"),
            Some("You found a bombchu bag!"),
            Some("Now you can carry bombchus! This bag fits up to 20 of them."),
        ],
        false,
    ),
    (
        bombchu_bags::MEDIUM,
        item::BOMB_BAG_MEDIUM,
        [
            Some("Big Bombchu Bag"),
            Some("You got a bigger bombchu bag!"),
            Some("You can carry more bombchus now! This bag fits up to 30 of them."),
        ],
        false,
    ),
    (
        bombchu_bags::LARGE,
        item::BOMB_BAG_LARGE,
        [
            Some("Biggest Bombchu Bag"),
            Some("You got the biggest bombchu bag!"),
            Some("You can carry a ton of bombchus now! This bag fits up to 40 of them."),
        ],
        false,
    ),
    (
        crate::magic::meter::METER,
        item::FAIRY_BLESS_MP_DOUBLE,
        [
            Some("Magic Meter"),
            Some("You got a magic meter!"),
            Some("Now you can use magic! Spells and magic items draw on this meter."),
        ],
        true,
    ),
];

/// The starter bags and wallet `new_game` adds to the pool.
pub fn pooled(new_game: &NewGame) -> impl Iterator<Item = ItemName> + use<> {
    let bags = [
        (Setting::ShuffleNutBag, *item::NUT_BAG_SMALL),
        (Setting::ShuffleStickBag, *item::STICK_BAG_SMALL),
        (Setting::ShuffleKokiriWallet, *wallet::WALLET),
    ];
    let on = bags.map(|(id, bag)| new_game.on.has(id).then_some(bag));
    on.into_iter().flatten()
}

/// The get text of each bag `new_game` adds, which the game lacks, and the
/// Magic Meter's, Power Bracelet's, Bronze Scale's and feathers',
/// which every seed has.
pub fn captions(new_game: &NewGame) -> Copies<'static> {
    let bombchus = bombchu_bags::pooled(new_game);
    let added: Vec<_> = pooled(new_game).chain(bombchus).collect();
    let bags = (GET_TEXT.iter()).filter(|(bag, .., every)| *every || added.contains(bag));
    let new = bags
        .flat_map(|(bag, like, lines, _)| {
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
                .contains(wallet::WALLET)
                .then(wallet::text)
                .into_iter()
                .flatten(),
        )
        .chain([crate::power_bracelet::text(), crate::bronze_scale::text()])
        .chain(crate::feathers::text());
    Copies::of_items(new)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Bombchus, Words};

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
        let param = pack.param().unwrap();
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
            crate::power_bracelet::BRACELET,
            crate::bronze_scale::SCALE,
            crate::feathers::KOKIRIS,
            crate::feathers::ROCS,
            crate::magic::meter::METER,
        ];
        let labels: Vec<_> = (captions(&game).new.into_iter()).map(|l| l.label).collect();
        let mut want: Vec<_> = (every.iter())
            .flat_map(|n| TEXT_PARTS.map(|p| format!("{n}{p}")))
            .collect();
        want.push(format!("{}_Caption", crate::power_bracelet::BRACELET));
        want.push(format!("{}_Caption", crate::bronze_scale::SCALE));
        want.push(format!("{}_Caption", crate::feathers::KOKIRIS));
        want.push(format!("{}_Caption", crate::feathers::ROCS));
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
        assert_eq!(captions(&chus).new.len(), 9 + 3 + 4 + 4 + 4 + 4);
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
        let written = |drop: &ItemName| GET_TEXT.iter().any(|t| t.0 == drop);
        let levels = crate::progressive::LINES.iter().flat_map(|l| l.iter());
        for &(drop, pouch) in levels.filter(|(d, _)| !written(d)) {
            let has = |name: &str| ids.contains(&format!("{name}_GetMessage"));
            assert!(has(drop) || has(pouch), "{drop}");
        }
    }
}
