//! What Dog Hunt counts: an item of our own that a dog's first greeting adds
//! one of, for the ammo counter to show how many Link has found. The game's
//! pouch keeps no count of it, so it's one more on ours ([`DOGS_FOUND`]).
//! It's in no pool. The win reads the dogs' own flags ([`zootr_ids::dogs`]).

use anyhow::{Context, Result};
use ounce_formats::{Texture, top_level};
use ounce_romfs::{ActorPack, ModBuilder, Romfs};
use zootr_ids::dogs::Dog;

use crate::actors::Tables;
use crate::copies::{self, AnswersTo, Sets};
use crate::ghosts::portrait;
use crate::keys::SMALL;
use crate::known::{ItemName, actor, ours};
use crate::made::{Made, write_icon};
use crate::paths::icon_path;
use crate::saved::DOGS_FOUND;
use crate::settings::NewGame;
use crate::shown::Shown;

pub const DOG: &ItemName = ours::name::DOG_FOUND;

/// Its icon: a dog's face, in the small key's icon's place.
pub fn icon(romfs: &Romfs) -> Result<Texture> {
    drawn(romfs, &romfs.read(&icon_path(SMALL))?)
}

fn drawn(romfs: &Romfs, like: &[u8]) -> Result<Texture> {
    let like = top_level(like)?;
    let dog = ActorPack::load(romfs, actor::ANIMAL_DOG_BROWN)?;
    portrait(romfs, &Shown::of(&dog)?, (like.width, like.height))
}

/// Its pack, row and icon. Nothing shows its model, which is the small key's.
fn write(romfs: &Romfs, builder: &mut ModBuilder, tables: &mut Tables) -> Result<()> {
    let key = ActorPack::load(romfs, SMALL)?;
    copies::copy(builder, tables, &key, DOG, SMALL, AnswersTo::Itself)?;
    tables.plain_deal(&[*DOG])?;
    let all = i32::try_from(Dog::ALL.len())?;
    tables.count_to(DOG, all)?;
    let paint = |like: &[u8]| drawn(romfs, like);
    write_icon(romfs, builder, DOG, &icon_path(SMALL), paint).context("the dog's icon")
}

fn copy_pack(romfs: &Romfs, item: &ItemName) -> Result<Option<ActorPack>> {
    if item != DOG {
        return Ok(None);
    }
    copies::own_pack(&ActorPack::load(romfs, SMALL)?, DOG, SMALL).map(Some)
}

/// The found dogs, where the seed hunts them.
fn in_seed(new_game: &NewGame, _: &[ItemName]) -> Vec<ItemName> {
    new_game.dog_hunt.then_some(*DOG).into_iter().collect()
}

/// What a found dog sets: one more on the count.
pub fn sets(hunts: bool) -> Vec<(ItemName, Sets)> {
    let each = hunts.then(|| (*DOG, Sets::Add(DOGS_FOUND.name().into(), 1)));
    each.into_iter().collect()
}

/// The count, at none, when the seed hunts them.
pub fn ints(hunts: bool) -> Vec<(String, i64)> {
    let each = hunts.then(|| (DOGS_FOUND.name().to_owned(), 0));
    each.into_iter().collect()
}

pub static OURS: Made = Made {
    items: || vec![*DOG],
    in_seed,
    pack: |romfs, item, _| copy_pack(romfs, item),
    write: |romfs, builder, tables, _| write(romfs, builder, tables),
    game_data: None,
    captions: None,
    icon: Some(|romfs, _| icon(romfs)),
    models: None,
    looks: &[],
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_dog_hunt_counts_dogs() {
        let mut new_game = NewGame::default();
        assert!(in_seed(&new_game, &[*DOG]).is_empty());
        new_game.dog_hunt = true;
        assert_eq!(in_seed(&new_game, &[]), [*DOG]);
        assert!(sets(false).is_empty() && ints(false).is_empty());
        let count = DOGS_FOUND.name().to_owned();
        assert_eq!(sets(true), [(*DOG, Sets::Add(count.clone(), 1))]);
        assert_eq!(ints(true), [(count, 0)]);
    }

    #[test]
    fn its_icon_is_a_dogs_head_with_nothing_behind() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let icon = icon(&romfs).unwrap();
        let alpha = |x: usize, y: usize| icon.rgba[(y * icon.width + x) * 4 + 3];
        assert_eq!(alpha(icon.width / 2, icon.height / 2), 255);
        assert_eq!(alpha(0, 0), 0);
    }
}
