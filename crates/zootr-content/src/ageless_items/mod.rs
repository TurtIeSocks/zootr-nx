//! Items for both ages: each Link uses items only the other uses in the
//! game. Child Link takes the Megaton Hammer, Hookshot, Longshot, Bow,
//! magic arrows and the two-handed swords, adult Link the Deku Sticks, the
//! Slingshot and the Boomerang, each by its own toggle
//! ([`crate::ageless::toggles`]). Any of them on lends everything here
//! (`superpowers/specs/2026-11-21-ageless-items-design.md`).
//!
//! Each gate is data, and each Link's state machine already has every
//! item's branches:
//!
//! - The pause menu's table lets the item be equipped at both ages, row by
//!   row as its toggle opens it.
//! - Link's holder makes the item's actor at load. Only an actor made
//!   there can be drawn.
//! - Link's shooter makes the other Link's projectiles: the hooks for the
//!   child, the Boomerang for the adult.
//! - Link's animations gain the other Link's archives, resized to his
//!   skeleton and renamed, beside his own.
//! - Child Link takes the adult's effects, where the Hammer's dust and
//!   camera shake are.
//! - The hook's nock gives Link the drawn bow's projectile, so the child's
//!   Bow fires arrows, not his seeds (`zootr-hook`, `game/arrows.rs`).
//! - Each Link aims the Bow with the Bow's clips and the Slingshot with
//!   the Slingshot's ([`aim`]).
//! - Each Link's sounds gain the calls of what he borrows: the child's the
//!   Hammer's and the yells of the adult's two-handed swings, the adult's
//!   the Boomerang's. Each loads the other's sound bank ([`sounds`]).
//!
//! The holder, shooter and animation files size their work from their
//! RESTBL entry, and each row costs more than its bytes, so each gets
//! [`SLACK`]. Without it, only one borrowed actor is made, and the
//! animation file's parse runs out of room and crashes the game at load.

use std::collections::HashMap;

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlMap, Fields};
use ounce_romfs::{ActorPack, ModBuilder, Romfs};

use crate::actors::{Edit, component_edited, path_of, rewrite_with};
use crate::known::{ActorName, ItemName, Name, actor, field, item};
use crate::paths::anim_file;

mod aim;
mod fska;
mod sounds;

pub use sounds::{write_boots as lend_boot_sounds, write_lift as lend_lift_sounds};

/// RESTBL room past a holder, shooter or animation file's new size (research
/// note, "The multi-copy limit was the RESTBL").
const SLACK: usize = 64 << 10;

/// The age words in a grown copy of a child archive's name and a shrunk
/// copy of an adult one, as long as either Link's.
const GROWN: &str = "Grown";
const SMALL: &str = "Small";

/// An archive a Link borrows from the other: `from`, resized to his
/// skeleton, renamed with `word` for the other Link's age word.
struct Archive {
    from: &'static Name,
    word: Word,
}

/// The age word a borrowed archive's name takes.
enum Word {
    /// The borrowing Link's own, for an archive he has no copy of.
    Own,
    /// Another, beside his own archive of the same number.
    Other(&'static str),
}

/// What one Link borrows from the other.
struct Link {
    who: &'static ActorName,
    from: &'static ActorName,
    /// The other Link's holder rows, by key.
    holds: &'static [&'static ItemName],
    /// The words the borrowed items' clips carry in their names: the long
    /// roll with the hook is the plain long roll's name with `_Hook` added,
    /// with a two-handed sword `_LSword`.
    words: &'static [&'static str],
    /// The archive of his own whose skeleton the borrowed ones are resized
    /// to.
    skeleton: &'static Name,
    archives: &'static [Archive],
}

const CHILD: Link = Link {
    who: actor::PLAYER_CHILD,
    from: actor::PLAYER_ADULT,
    holds: &[
        item::HAMMER,
        item::HOOKSHOT,
        item::LONGSHOT,
        item::WEAPON_RANGE_BOW,
    ],
    words: &["Hook", "Hammer", "Bow", "LSword"],
    skeleton: field::PLAYER_CHILD_01_ANIMATION,
    // Every one of the adult's: a held item's clips are spread over all
    // six (the Hook's draw in 01, lock-on in 02, its shots in 02_H, poses
    // and rolls in 03, waits in 04, a two-handed sword's charge start in
    // Cba). A state whose clip is missing plays nothing, and Link twitches
    // or skips it: without Cba the charge skips its start, and a tap of the
    // sword spins.
    archives: &[
        Archive {
            from: field::PLAYER_ADULT_01_ANIMATION,
            word: Word::Other(SMALL),
        },
        Archive {
            from: field::PLAYER_ADULT_02_ANIMATION,
            word: Word::Other(SMALL),
        },
        Archive {
            from: field::PLAYER_ADULT_02_H_ANIMATION,
            word: Word::Own,
        },
        Archive {
            from: field::PLAYER_ADULT_03_ANIMATION,
            word: Word::Other(SMALL),
        },
        Archive {
            from: field::PLAYER_ADULT_04_ANIMATION,
            word: Word::Other(SMALL),
        },
        Archive {
            from: field::PLAYER_ADULT_CBA_ANIMATION,
            word: Word::Other(SMALL),
        },
    ],
};

/// The Deku Stick and the Slingshot are held. The Boomerang is a
/// projectile, so it isn't.
const ADULT: Link = Link {
    who: actor::PLAYER_ADULT,
    from: actor::PLAYER_CHILD,
    holds: &[item::DEKU_STICK, item::WEAPON_RANGE_SLING_SHOT],
    words: &["DekuStick", "Boomerang", "Sling"],
    skeleton: field::PLAYER_ADULT_02_H_ANIMATION,
    // Every one of the child's, as for the child.
    archives: &[
        Archive {
            from: field::PLAYER_CHILD_01_ANIMATION,
            word: Word::Other(GROWN),
        },
        Archive {
            from: field::PLAYER_CHILD_02_ANIMATION,
            word: Word::Other(GROWN),
        },
        Archive {
            from: field::PLAYER_CHILD_03_ANIMATION,
            word: Word::Other(GROWN),
        },
        Archive {
            from: field::PLAYER_CHILD_04_ANIMATION,
            word: Word::Other(GROWN),
        },
        Archive {
            from: field::PLAYER_CHILD_CBA_ANIMATION,
            word: Word::Other(GROWN),
        },
    ],
};

/// The adult who only carries Princess Ruto: the child's archives with her
/// clips, the lift and the throw in 02 and the poses he holds her in in 03.
const RUTO_CARRIER: Link = Link {
    archives: &[
        Archive {
            from: field::PLAYER_CHILD_02_ANIMATION,
            word: Word::Other(GROWN),
        },
        Archive {
            from: field::PLAYER_CHILD_03_ANIMATION,
            word: Word::Other(GROWN),
        },
    ],
    ..ADULT
};

const LINKS: [Link; 2] = [CHILD, ADULT];

fn events(archive: &str) -> String {
    format!("AnimationEvent/Animation/{archive}.anim.baev.zs")
}

/// A Link's age word: `Child` from child Link's name.
fn age(link: &ActorName) -> &'static str {
    &link.get()[link.stem().len()..]
}

impl Link {
    /// The name `archive` takes for this Link: its age word swapped, so
    /// it's as long as the original and sits beside it.
    fn renamed(&self, archive: &Archive) -> Result<String> {
        let word = match archive.word {
            Word::Own => age(self.who),
            Word::Other(word) => word,
        };
        let from = archive.from.get();
        let name = from.replacen(age(self.from), word, 1);
        ensure!(
            name != from && name.len() == from.len(),
            "{from} can't be renamed {word}"
        );
        Ok(name)
    }

    /// The names of all he borrows.
    fn names(&self) -> Result<Vec<String>> {
        self.archives.iter().map(|a| self.renamed(a)).collect()
    }

    /// `archive`'s model as this Link has it, and its name: resized to
    /// his skeleton, his eyelids left to him, each clip of his `own`
    /// hidden, each item clip given the root of his plain one, and
    /// renamed. Its events are the original's. Hidden and rooted clips go
    /// uncounted: they follow his own archives, and some need none.
    fn lent(
        &self,
        romfs: &Romfs,
        archive: &Archive,
        to: &fska::Skeleton,
        own: &Own,
    ) -> Result<(String, Vec<u8>)> {
        let (name, from) = (self.renamed(archive)?, archive.from.get());
        let mut bytes = romfs.read(&anim_file(from))?;
        let sized = fska::resize(&mut bytes, to)?;
        ensure!(sized.bones > 0 && sized.curves > 0, "{from} didn't resize");
        let unbound = fska::unbind_eyelids(&mut bytes);
        ensure!(unbound > 0, "{from} has no eyelids to unbind");
        fska::hide(&mut bytes, |clip| own.clips.contains_key(clip));
        fska::rooted(&mut bytes, |clip| own.plain(self, clip))?;
        fska::rename(&mut bytes, from, &name)?;
        Ok((name, bytes))
    }

    /// Add each archive he borrows, as [`Link::lent`] makes it, with its
    /// events.
    fn lend(&self, romfs: &Romfs, builder: &mut ModBuilder, own: &Own) -> Result<()> {
        let skeleton = romfs.read(&anim_file(self.skeleton))?;
        let to = fska::skeleton(&skeleton)?;
        for archive in self.archives {
            let (name, bytes) = self.lent(romfs, archive, &to, own)?;
            let from = archive.from.get();
            builder.add(&anim_file(&name), &bytes, &anim_file(from))?;
            builder.add(&events(&name), &romfs.read(&events(from))?, &events(from))?;
        }
        Ok(())
    }
}

/// A Link's own archives, and each clip in them: the archive, and where
/// the clip's header is.
struct Own {
    archives: Vec<Vec<u8>>,
    clips: HashMap<String, (usize, usize)>,
}

impl Own {
    /// Read the archives `pack` plays, each file through `read`.
    fn read(read: impl Fn(&str) -> Result<Vec<u8>>, pack: &ActorPack) -> Result<Self> {
        let archives = own_archives(pack)?;
        let archives = archives.iter().map(|name| read(&anim_file(name)));
        Ok(Self::of(archives.collect::<Result<_>>()?))
    }

    /// Each clip `archives` hold.
    fn of(archives: Vec<Vec<u8>>) -> Self {
        let clips = (archives.iter().enumerate())
            .flat_map(|(i, d)| fska::clips(d).map(move |(clip, at)| (clip.to_string(), (i, at))))
            .collect();
        Self { archives, clips }
    }

    /// The plain clip `link` has for the item clip `clip`, its item word
    /// left out: its archive, and where its header is.
    fn plain(&self, link: &Link, clip: &str) -> Option<(&[u8], usize)> {
        link.words.iter().find_map(|word| {
            let plain = clip.replacen(&format!("_{word}"), "", 1);
            let &(i, at) = self.clips.get(&plain).filter(|_| plain != clip)?;
            Some((&self.archives[i][..], at))
        })
    }
}

/// Write what each Link needs to use the other's items: both Links'
/// packs, the borrowed archives, both Links' graphs and the sounds. The
/// pause menu's rows are [`crate::ageless::toggles`]'. Each edit goes to
/// the file his pack names as `builder` has it, a mod's when one points
/// him elsewhere, so it runs after the mods.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    let mut graphs = Vec::new();
    for link in &LINKS {
        let pack = builder.pack(link.who)?;
        let lender = ActorPack::load(romfs, link.from)?;
        let own = Own::read(|f| builder.read(f), &pack)?;
        rewrite_with(builder, &pack, borrowed(link, &pack, &lender)?)?;
        link.lend(romfs, builder, &own)?;
        graphs.push(graph(&pack)?);
    }
    graphs.dedup();
    for graph in graphs {
        builder.write(&graph, &aim::aimed(&builder.read(&graph)?)?)?;
    }
    sounds::write(builder)
}

/// Lend child Link the adult's archives and effects and nothing else: the
/// clips his graph names for the boots (`Heavy_*`, `Hover*`) and for a
/// silver rock's lift (`Lift_*_RockM`), and the Hover Boots' dust, are only
/// the adult's. [`write()`] lends them too, so
/// only one of the two runs.
pub fn lend_child_clips(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    lend_clips(&CHILD, romfs, builder)
}

/// Lend adult Link the child's clips for carrying Princess Ruto and nothing
/// else. His graph throws her with the child's clip, and lets go of her at a
/// frame of it: without it he never does, and she falls behind him.
/// [`write()`] lends them too, so only one of the two runs.
pub fn lend_ruto_clips(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    lend_clips(&RUTO_CARRIER, romfs, builder)
}

/// Lend `link` his archives, and the effects their clips need.
fn lend_clips(link: &Link, romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    let pack = builder.pack(link.who)?;
    let own = Own::read(|f| builder.read(f), &pack)?;
    rewrite_with(builder, &pack, clips(link, &pack, &pack.param()?)?)?;
    link.lend(romfs, builder, &own)
}

/// The animation graph `pack` plays, by its path in the romfs.
fn graph(pack: &ActorPack) -> Result<String> {
    let at = crate::actors::component(&pack.param()?, field::AS_REF.get())
        .with_context(|| format!("{} has no {}", pack.name, field::AS_REF))?;
    Ok(format!("{}.zs", at.trim_start_matches('?')))
}

/// The archives `pack` plays, by name. A Link plays some.
fn own_archives(pack: &ActorPack) -> Result<Vec<String>> {
    let names = crate::heights::archives(pack)?;
    ensure!(
        !names.is_empty(),
        "{} plays no animation archive",
        pack.name
    );
    Ok(names)
}

/// A file of a pack edited, and the RESTBL room it needs past its size.
pub(crate) type Borrowed = (Edit, usize);

/// `pack`'s files, as `link` borrows from `lender`: its holder, shooter
/// and animations.
fn borrowed(link: &Link, pack: &ActorPack, lender: &ActorPack) -> Result<Vec<Borrowed>> {
    let param = pack.param()?;
    let theirs = |key: &Name| -> Result<BymlMap> {
        let at = path_of(lender, key)?;
        crate::actors::resolved(lender, &at)
    };
    let held = theirs(field::ACTOR_HOLDER_REF)?;
    let held = map(&held, field::ACTOR_HOLD_SETTINGS)?;
    let holder = component_edited(pack, &param, field::ACTOR_HOLDER_REF, |_, own| {
        let rows = own_map(own, field::ACTOR_HOLD_SETTINGS)?;
        for key in link.holds {
            let row = held
                .get(key.get())
                .with_context(|| format!("{} holds no {key}", link.from))?;
            rows.insert(key.get().into(), row.clone());
        }
        Ok(())
    })?;
    let shot = theirs(field::SHOOTER_REF)?;
    let shot = array(&shot, field::SHOOTABLE_ACTOR_SETTINGS)?;
    let shooter = component_edited(pack, &param, field::SHOOTER_REF, |_, own| {
        let rows = own_array(own, field::SHOOTABLE_ACTOR_SETTINGS)?;
        let mine: Vec<Byml> = rows.iter().filter_map(shoots).cloned().collect();
        rows.extend(
            shot.iter()
                .filter(|r| shoots(r).is_some_and(|a| !mine.contains(a)))
                .cloned(),
        );
        Ok(())
    })?;
    let roomy = |edit: Edit| (edit, SLACK);
    let mut edits = vec![roomy(holder), roomy(shooter)];
    edits.extend(clips(link, pack, &param)?);
    Ok(edits)
}

/// `pack`'s files, as `link`'s borrowed clips need them: his animations,
/// and child Link's effects, which are the adult's.
fn clips(link: &Link, pack: &ActorPack, param: &BymlMap) -> Result<Vec<Borrowed>> {
    let mut edits = vec![listed(pack, param, &link.names()?)?];
    if link.who == CHILD.who {
        edits.push((crate::ice_traps::adult_effects(pack, param)?, 0));
    }
    Ok(edits)
}

/// `pack`'s animations with each archive of `names` listed after its own.
pub(crate) fn listed(pack: &ActorPack, param: &BymlMap, names: &[String]) -> Result<Borrowed> {
    let edit = component_edited(pack, param, field::ANIMATION_REF, |_, own| {
        let list = own_array(own, field::ANIMATION_RESOURCES)?;
        for name in names {
            let mut archive = BymlMap::default();
            archive.insert(
                field::MODEL_PROJECT_NAME.get().into(),
                Byml::String(name.as_str().into()),
            );
            list.push(Byml::Map(archive));
        }
        Ok(())
    })?;
    Ok((edit, SLACK))
}

/// The actor a shooter row makes.
fn shoots(row: &Byml) -> Option<&Byml> {
    row.look(field::ACTOR)
}

fn map<'a>(m: &'a BymlMap, key: &Name) -> Result<&'a BymlMap> {
    Ok(m.get(key.get())
        .with_context(|| format!("no {key}"))?
        .as_map()?)
}

fn array<'a>(m: &'a BymlMap, key: &Name) -> Result<&'a [Byml]> {
    match m.get(key.get()) {
        Some(Byml::Array(a)) => Ok(a),
        _ => anyhow::bail!("no {key}"),
    }
}

fn own_map<'a>(m: &'a mut BymlMap, key: &Name) -> Result<&'a mut BymlMap> {
    Ok(m.get_mut(key.get())
        .with_context(|| format!("no {key}"))?
        .as_mut_map()?)
}

fn own_array<'a>(m: &'a mut BymlMap, key: &Name) -> Result<&'a mut Vec<Byml>> {
    match m.get_mut(key.get()) {
        Some(Byml::Array(a)) => Ok(a),
        _ => anyhow::bail!("no {key}"),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::sync::OnceLock;

    use ounce_formats::BymlDoc;

    use super::*;
    use crate::game::dev_dump;

    /// The value under `key` in `pack`'s component file `at`, resolved.
    fn file(pack: &ActorPack, at: &Name) -> BymlMap {
        crate::actors::resolved(pack, &path_of(pack, at).unwrap()).unwrap()
    }

    /// `pack` with `link`'s borrowed files in it.
    fn borrowing(romfs: &Romfs, link: &Link) -> ActorPack {
        let pack = ActorPack::load(romfs, link.who).unwrap();
        let lender = ActorPack::load(romfs, link.from).unwrap();
        let mut writer = pack.writer();
        for ((path, _, new), _) in borrowed(link, &pack, &lender).unwrap() {
            writer.add_file(path, new);
        }
        ActorPack::from_bytes(link.who, writer.to_binary()).unwrap()
    }

    /// The actors `pack`'s shooter makes.
    fn shot(pack: &ActorPack) -> HashSet<String> {
        let file = file(pack, field::SHOOTER_REF);
        let rows = array(&file, field::SHOOTABLE_ACTOR_SETTINGS).unwrap();
        (rows.iter().filter_map(shoots))
            .map(|a| a.as_string().unwrap().to_string())
            .collect()
    }

    #[test]
    fn each_link_holds_the_borrowed_items_and_both_shoot_alike() {
        let Some(romfs) = dev_dump() else { return };
        let [child, adult] = LINKS.map(|l| borrowing(&romfs, &l));
        for (pack, link) in [(&child, &CHILD), (&adult, &ADULT)] {
            let lender = ActorPack::load(&romfs, link.from).unwrap();
            let theirs = file(&lender, field::ACTOR_HOLDER_REF);
            let theirs = map(&theirs, field::ACTOR_HOLD_SETTINGS).unwrap();
            let mine = file(pack, field::ACTOR_HOLDER_REF);
            let mine = map(&mine, field::ACTOR_HOLD_SETTINGS).unwrap();
            for key in link.holds {
                assert_eq!(mine.get(key.get()), theirs.get(key.get()), "{key}");
            }
        }
        let vanilla = LINKS.map(|l| shot(&ActorPack::load(&romfs, l.who).unwrap()));
        let union: HashSet<String> = vanilla.iter().flatten().cloned().collect();
        assert!(
            vanilla.iter().all(|v| v.len() < union.len()),
            "each lacks some"
        );
        assert_eq!(shot(&child), union);
        assert_eq!(shot(&adult), union);
    }

    #[test]
    fn each_link_plays_the_lent_archives() {
        let Some(romfs) = dev_dump() else { return };
        for link in &LINKS {
            let pack = borrowing(&romfs, link);
            let animations = file(&pack, field::ANIMATION_REF);
            let list = array(&animations, field::ANIMATION_RESOURCES).unwrap();
            let names: Vec<String> = (list.iter().rev().take(link.archives.len()))
                .map(|a| {
                    a.as_map().unwrap()[field::MODEL_PROJECT_NAME.get()]
                        .as_string()
                        .unwrap()
                        .to_string()
                })
                .collect();
            let want: Vec<String> = (link.archives.iter().rev())
                .map(|a| link.renamed(a).unwrap())
                .collect();
            assert_eq!(names, want);
        }
    }

    /// The boots' clips (ageless gear): without them, child Link in either
    /// pair stood frozen, since his steps are their root motion. None is in
    /// an archive he doesn't borrow.
    #[test]
    fn the_child_borrows_every_boot_clip_the_adult_has() {
        let Some(romfs) = dev_dump() else { return };
        let boots = |archive: &str| -> Vec<String> {
            let bytes = romfs.read(&anim_file(archive)).unwrap();
            fska::clips(&bytes)
                .map(|(clip, _)| clip.to_string())
                .filter(|clip| clip.starts_with("Heavy") || clip.starts_with("Hover"))
                .collect()
        };
        let lent = |archive: &str| CHILD.archives.iter().any(|a| a.from.get() == archive);
        let adult = ActorPack::load(&romfs, CHILD.from).unwrap();
        let mut left = own_archives(&adult).unwrap();
        left.retain(|a| !lent(a));
        assert!(!left.is_empty());
        for archive in left {
            assert_eq!(boots(&archive), [""; 0], "{archive}");
        }
        assert!(boots(field::PLAYER_ADULT_CBA_ANIMATION.get()).len() > 1);
    }

    /// Cba was missed once: the child's two-handed charge skipped its start
    /// and every tap spun.
    #[test]
    fn each_link_borrows_every_archive_the_other_plays_but_cutscenes() {
        let Some(romfs) = dev_dump() else { return };
        for link in &LINKS {
            let lender = ActorPack::load(&romfs, link.from).unwrap();
            let theirs: HashSet<String> = (own_archives(&lender).unwrap().into_iter())
                .filter(|a| a.contains(age(link.from)) && !a.contains("_Demo_"))
                .collect();
            let lent: HashSet<String> = (link.archives.iter())
                .map(|a| a.from.get().to_string())
                .collect();
            assert_eq!(lent, theirs, "{}", link.who);
        }
    }

    #[test]
    fn each_lent_archive_has_a_name_of_its_own_and_the_dump_its_files() {
        let Some(romfs) = dev_dump() else { return };
        let mut names = HashSet::new();
        let mut read = vec![];
        for link in &LINKS {
            let pack = ActorPack::load(&romfs, link.who).unwrap();
            read.extend(own_archives(&pack).unwrap().iter().map(anim_file));
            read.push(anim_file(link.skeleton));
            for archive in link.archives {
                let name = link.renamed(archive).unwrap();
                assert_eq!(name.len(), archive.from.len());
                assert!(romfs.read(&anim_file(&name)).is_err(), "{name} ships");
                assert!(names.insert(name));
                read.extend([anim_file(archive.from), events(archive.from)]);
            }
        }
        read.extend([crate::known::SOUNDS, crate::known::BANKS].map(String::from));
        read.extend(aim::graphs());
        for file in read {
            assert!(romfs.has(&file), "{file}");
        }
    }

    /// The adult's archive with his rolls, 12 of them with a two-handed
    /// sword, and the archive of child Link's with his.
    fn rolls(romfs: &Romfs) -> (&'static Archive, Own) {
        let from = field::PLAYER_ADULT_03_ANIMATION;
        let archive = CHILD.archives.iter().find(|a| a.from == from).unwrap();
        let his = romfs.read(&anim_file(field::PLAYER_CHILD_03_ANIMATION));
        (archive, Own::of(vec![his.unwrap()]))
    }

    /// [`rolls`]' archive as child Link has it, lent once for the tests that
    /// ask about it.
    fn lent(romfs: &Romfs) -> &'static [u8] {
        static LENT: OnceLock<Vec<u8>> = OnceLock::new();
        LENT.get_or_init(|| {
            let (archive, own) = rolls(romfs);
            let skeleton = romfs.read(&anim_file(CHILD.skeleton)).unwrap();
            let to = fska::skeleton(&skeleton).unwrap();
            CHILD.lent(romfs, archive, &to, &own).unwrap().1
        })
    }

    #[test]
    fn a_lent_archive_hides_every_clip_its_link_has_and_keeps_the_rest() {
        let Some(romfs) = dev_dump() else { return };
        let (archive, own) = rolls(&romfs);
        let shipped = romfs.read(&anim_file(archive.from)).unwrap();
        let shipped: Vec<&str> = fska::clips(&shipped).map(|(c, _)| c).collect();
        let lent: Vec<&str> = fska::clips(lent(&romfs)).map(|(c, _)| c).collect();
        assert_eq!(lent.len(), shipped.len());
        for (was, now) in shipped.iter().zip(&lent) {
            match own.clips.contains_key(*was) {
                true => assert_eq!(now.as_bytes()[0], b'~', "{was}"),
                false => assert_eq!(was, now),
            }
        }
        assert!(lent.iter().all(|c| !own.clips.contains_key(*c)));
    }

    /// Room for the roots is what only hidden clips use: taken from more
    /// than that, it's another clip's motion.
    #[test]
    fn rooting_writes_over_no_clip_that_still_plays() {
        let Some(romfs) = dev_dump() else { return };
        let (archive, own) = rolls(&romfs);
        let mut bytes = romfs.read(&anim_file(archive.from.get())).unwrap();
        fska::hide(&mut bytes, |clip| own.clips.contains_key(clip));
        let before = fska::playing(&bytes);
        fska::rooted(&mut bytes, |clip| own.plain(&CHILD, clip)).unwrap();
        for (at, was) in before {
            let now = &bytes[at..at + was.len()];
            assert!(now == was, "written at {at:#x}");
        }
    }

    /// Every archive's is asked of a whole seed (the suite's `ages`).
    #[test]
    fn a_lent_item_clip_moves_as_its_links_plain_one() {
        let Some(romfs) = dev_dump() else { return };
        let (_, own) = rolls(&romfs);
        let lent = lent(&romfs);
        let moves = |d: &[u8], clip: &str| -> Vec<_> {
            let frames = ounce_formats::fska::frames(d, clip, field::ROOT.get());
            let frames = frames.unwrap().unwrap().into_iter();
            frames.map(|b| b.translate).collect()
        };
        let two_handed = fska::clips(lent)
            .filter(|(clip, _)| clip.contains("_LSword"))
            .filter(|(clip, _)| {
                let Some((own, _)) = own.plain(&CHILD, clip) else {
                    return false;
                };
                let theirs = moves(own, &clip.replacen("_LSword", "", 1));
                assert_eq!(moves(lent, clip), theirs, "{clip}");
                theirs.len() > 1
            });
        assert_eq!(two_handed.count(), 12);
    }

    /// Each map's hasher is seeded anew, so rooting that followed a map's
    /// order took room in a different order each time.
    #[test]
    fn rooting_writes_the_same_bytes_every_time() {
        let Some(romfs) = dev_dump() else { return };
        let (archive, own) = rolls(&romfs);
        let mut once = romfs.read(&anim_file(archive.from.get())).unwrap();
        fska::hide(&mut once, |clip| own.clips.contains_key(clip));
        let mut again = once.clone();
        for bytes in [&mut once, &mut again] {
            let few = |clip: &str| own.plain(&CHILD, clip).filter(|_| clip.contains("_LSword"));
            assert_eq!(fska::rooted(bytes, few).unwrap(), 12);
        }
        assert!(once == again);
    }

    fn effects_user(pack: &ActorPack) -> String {
        let effects = file(pack, field::E_LINK_REF);
        effects[field::USER_NAME.get()]
            .as_string()
            .unwrap()
            .to_string()
    }

    #[test]
    fn child_link_takes_the_adults_effects_and_the_adult_keeps_his() {
        let Some(romfs) = dev_dump() else { return };
        let child = borrowing(&romfs, &CHILD);
        assert_eq!(effects_user(&child), actor::PLAYER_ADULT.get());
        let shipped = ActorPack::load(&romfs, ADULT.who).unwrap();
        assert_eq!(
            effects_user(&borrowing(&romfs, &ADULT)),
            effects_user(&shipped)
        );
    }

    /// An overlay pointed the child at animations of its own: the lent
    /// archives went to the file it left behind, and child Link drew the Bow
    /// and never aimed it.
    #[test]
    fn the_lent_archives_land_in_the_animations_his_pack_points_at() {
        let Some(romfs) = dev_dump() else { return };
        let shipped = ActorPack::load(&romfs, CHILD.who).unwrap();
        let fake = |path: &str| path.replacen(CHILD.who.get(), "Player_FakeChild", 1);
        let at = path_of(&shipped, field::ANIMATION_REF).unwrap();
        let actor = crate::actors::actor_path(CHILD.who.get());
        let mut param = BymlDoc::parse(shipped.raw(&actor).unwrap()).unwrap();
        let reference =
            crate::actors::component(&shipped.param().unwrap(), field::ANIMATION_REF.get());
        let refs = (param.root.as_mut_map().unwrap()).get_mut(crate::actors::COMPONENTS);
        (refs.unwrap().as_mut_map().unwrap()).insert(
            field::ANIMATION_REF.get().into(),
            Byml::String(fake(&reference.unwrap()).into()),
        );
        let mut writer = shipped.writer();
        writer.add_file(fake(&at), shipped.raw(&at).unwrap());
        writer.add_file(actor, param.to_binary());
        let pack = ActorPack::from_bytes(CHILD.who, writer.to_binary()).unwrap();

        let lent = CHILD.names().unwrap();
        let ((path, _, new), _) = listed(&pack, &pack.param().unwrap(), &lent).unwrap();
        assert_eq!(path, fake(&at));
        let names = |bytes: &[u8]| -> Vec<String> {
            let doc = BymlDoc::parse(bytes).unwrap();
            let list = array(doc.root.as_map().unwrap(), field::ANIMATION_RESOURCES).unwrap();
            (list.iter())
                .map(|a| a.text(field::MODEL_PROJECT_NAME).unwrap().to_string())
                .collect()
        };
        let own = names(shipped.raw(&at).unwrap());
        assert_eq!(names(&new), own.into_iter().chain(lent).collect::<Vec<_>>());
    }
}
