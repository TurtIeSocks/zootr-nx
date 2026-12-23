//! The Both Ages toggles, one per item: the pause menu rows each opens to
//! the other age, and the shared part it needs. Its label and text are the
//! schema's. See `superpowers/specs/2026-11-24-both-ages-toggles-design.md`.

use std::collections::BTreeSet;

use anyhow::{Result, bail, ensure};
use ounce_formats::BymlDoc;
use ounce_romfs::{ModBuilder, Romfs};

use super::lift::{self, Grade};
use crate::actors::Tables;
use crate::ageless_items;
use crate::colors::Colors;
use crate::game::POUCH_TABLE;
use crate::known::{Name, actor, item};
use crate::settings::{self, Setting, Words};

/// What a toggle needs beyond its rows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    /// Nothing: a one-handed sword or shield.
    Table,
    /// The other Link's clips, holders and sounds ([`crate::ageless_items`]).
    Clips,
    /// A child's boots, with the pouch row whose D-pad shortcut offers them.
    Boots(&'static Name),
    /// A child's tunic, with the adult armor his copy is made from.
    Tunic(&'static Name),
    /// The gauntlets, with the grade a child lifts up to in them.
    Lift(Grade),
}

/// One item either Link can use.
pub struct Toggle {
    pub id: Setting,
    /// Its rows in the pause menu's table, on whichever page they show.
    pub rows: &'static [&'static Name],
    pub part: Part,
}

/// Every Both Ages toggle, in the order the app shows them.
pub const TOGGLES: [Toggle; 19] = [
    Toggle {
        id: Setting::BothAgesKokiriSword,
        rows: &[actor::WEAPON_SWORD_KOKIRI],
        part: Part::Table,
    },
    Toggle {
        id: Setting::BothAgesMasterSword,
        rows: &[actor::WEAPON_SWORD_MASTER],
        part: Part::Table,
    },
    Toggle {
        id: Setting::BothAgesGiantsKnife,
        rows: &[actor::WEAPON_SWORD_GIANT, actor::WEAPON_SWORD_BROKEN_GIANT],
        part: Part::Clips,
    },
    Toggle {
        id: Setting::BothAgesBiggoronSword,
        rows: &[actor::WEAPON_SWORD_BIGGORON],
        part: Part::Clips,
    },
    Toggle {
        id: Setting::BothAgesDekuShield,
        rows: &[actor::WEAPON_SHIELD_DEKU],
        part: Part::Table,
    },
    Toggle {
        id: Setting::BothAgesMirrorShield,
        rows: &[actor::WEAPON_SHIELD_MIRROR],
        part: Part::Table,
    },
    Toggle {
        id: Setting::BothAgesBow,
        // Each slot's arrow row and loaded bow row.
        rows: &[
            item::ARROW_NORMAL,
            actor::WEAPON_RANGE_BOW,
            item::ARROW_FIRE,
            actor::POUCH_RANGE_BOW_AND_ARROW_FIRE,
            item::ARROW_ICE,
            actor::POUCH_RANGE_BOW_AND_ARROW_ICE,
            item::ARROW_LIGHT,
            actor::POUCH_RANGE_BOW_AND_ARROW_LIGHT,
        ],
        part: Part::Clips,
    },
    Toggle {
        id: Setting::BothAgesSlingshot,
        rows: &[item::DEKU_SEED, actor::WEAPON_RANGE_SLING_SHOT],
        part: Part::Clips,
    },
    Toggle {
        id: Setting::BothAgesHammer,
        rows: &[item::HAMMER],
        part: Part::Clips,
    },
    Toggle {
        id: Setting::BothAgesHookshot,
        rows: &[item::HOOKSHOT],
        part: Part::Clips,
    },
    Toggle {
        id: Setting::BothAgesLongshot,
        rows: &[item::LONGSHOT],
        part: Part::Clips,
    },
    Toggle {
        id: Setting::BothAgesBoomerang,
        rows: &[item::BOOMERANG],
        part: Part::Clips,
    },
    Toggle {
        id: Setting::BothAgesDekuSticks,
        rows: &[item::DEKU_STICK],
        part: Part::Clips,
    },
    Toggle {
        id: Setting::BothAgesIronBoots,
        rows: &[actor::ARMOR_ADULT_HEAVY_BOOT],
        part: Part::Boots(item::HEAVY_BOOT),
    },
    Toggle {
        id: Setting::BothAgesHoverBoots,
        rows: &[actor::ARMOR_ADULT_HOVER_BOOT],
        part: Part::Boots(item::HOVER_BOOT),
    },
    Toggle {
        id: Setting::BothAgesZoraTunic,
        rows: &[actor::ARMOR_ADULT_ZORA],
        part: Part::Tunic(actor::ARMOR_ADULT_ZORA),
    },
    Toggle {
        id: Setting::BothAgesGoronTunic,
        rows: &[actor::ARMOR_ADULT_GORON],
        part: Part::Tunic(actor::ARMOR_ADULT_GORON),
    },
    Toggle {
        id: Setting::BothAgesSilverGauntlets,
        rows: &[actor::ARMOR_ADULT_GAUNTLET_SILVER],
        part: Part::Lift(Grade::Middle),
    },
    Toggle {
        id: Setting::BothAgesGoldenGauntlets,
        rows: &[actor::ARMOR_ADULT_GAUNTLET_GOLD],
        part: Part::Lift(Grade::High),
    },
];

/// The toggles `on` holds.
pub struct Enabled(Vec<&'static Toggle>);

impl Enabled {
    pub fn of(on: &Words) -> Self {
        Self(
            TOGGLES
                .iter()
                .filter(|t| on.contains(t.id.word()))
                .collect(),
        )
    }

    /// The pause menu rows the toggles on open to both ages.
    pub fn rows(&self) -> Vec<&'static Name> {
        self.0.iter().flat_map(|t| t.rows.iter().copied()).collect()
    }

    /// Whether any toggle on needs the other Link's clips.
    pub fn clips(&self) -> bool {
        self.0.iter().any(|t| t.part == Part::Clips)
    }

    /// The pouch rows of the boots on.
    pub fn boots(&self) -> Vec<&'static Name> {
        (self.0.iter())
            .filter_map(|t| match t.part {
                Part::Boots(row) => Some(row),
                _ => None,
            })
            .collect()
    }

    /// The adult armor of the tunics on.
    pub fn tunics(&self) -> Vec<&'static Name> {
        (self.0.iter())
            .filter_map(|t| match t.part {
                Part::Tunic(armor) => Some(armor),
                _ => None,
            })
            .collect()
    }

    /// The grades of the gauntlets a child lifts with, lowest first: the
    /// hook's `CHILD_SILVER` and `CHILD_GOLDEN`. His cap alone would let the
    /// Silver lift with only the Golden's toggle on, and doesn't say which
    /// he wears.
    pub fn grades(&self) -> Vec<Grade> {
        (self.0.iter())
            .filter_map(|t| match t.part {
                Part::Lift(grade) => Some(grade),
                _ => None,
            })
            .collect()
    }

    /// Whether a child wears any boots or tunic: the hook's `CHILD_GEAR`.
    pub fn gear(&self) -> bool {
        !self.boots().is_empty() || !self.tunics().is_empty()
    }

    /// The pause menu's table at `table` with every row of the toggles on
    /// open to both ages, or `None` with none on. Each row must be there,
    /// and each toggle must open one that wasn't.
    pub fn opened(&self, table: &[u8]) -> Result<Option<Vec<u8>>> {
        if self.0.is_empty() {
            return Ok(None);
        }
        let mut doc = BymlDoc::parse(table)?;
        let mut found = BTreeSet::new();
        let mut changed = BTreeSet::new();
        for actor in super::rows(&mut doc.root)? {
            let Some(name) = crate::copies::row_name(actor).map(str::to_owned) else {
                continue;
            };
            let Some(toggle) = (self.0.iter()).find(|t| t.rows.iter().any(|r| r.get() == name))
            else {
                continue;
            };
            if super::open(actor) {
                changed.insert(toggle.id);
            }
            found.insert(name);
        }
        for toggle in &self.0 {
            if let Some(row) = toggle.rows.iter().find(|r| !found.contains(r.get())) {
                bail!("the pause menu lacks {row}");
            }
            ensure!(
                changed.contains(&toggle.id),
                "{} already opens to both ages",
                settings::def(toggle.id).label
            );
        }
        Ok(Some(doc.to_binary()))
    }

    /// Write the toggles on: the pause menu's rows and the child's gear.
    /// The shared parts the mods can move are [`Self::lend`]'s.
    pub fn write(
        &self,
        romfs: &Romfs,
        builder: &mut ModBuilder,
        tables: &mut Tables,
        colors: &Colors,
    ) -> Result<()> {
        if let Some(table) = self.opened(&builder.read(POUCH_TABLE)?)? {
            builder.write(POUCH_TABLE, &table)?;
        }
        if self.gear() {
            super::gear::write(romfs, builder, tables, &self.tunics(), colors)?;
        }
        Ok(())
    }

    /// Lend each Link the other's clips, holders and sounds, as the toggles
    /// on need them. After the mods: each lend edits the files Link's pack
    /// names once they're laid ([`ageless_items::write`]).
    pub fn lend(&self, romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
        let (boots, lift) = (!self.boots().is_empty(), self.grades().into_iter().max());
        // The boots' and the lift's clips and effects are the adult's, which
        // the items lend too. Their sounds don't cover either.
        if (boots || lift.is_some()) && !self.clips() {
            ageless_items::lend_child_clips(romfs, builder)?;
        }
        if boots {
            ageless_items::lend_boot_sounds(builder)?;
        }
        if let Some(grade) = lift {
            lift::write(builder, grade)?;
            ageless_items::lend_lift_sounds(builder)?;
        }
        if self.clips() {
            ageless_items::write(romfs, builder)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every row of the table at `bytes`, on every page: its name and ages.
    fn ages(bytes: &[u8]) -> Vec<(String, [bool; 2])> {
        let mut root = BymlDoc::parse(bytes).unwrap().root;
        let rows = super::super::rows(&mut root).unwrap();
        (rows.into_iter())
            .map(|a| {
                let name = crate::copies::row_name(a).unwrap_or_default().to_owned();
                (name, super::super::ages(a))
            })
            .collect()
    }

    fn on(ids: &[Setting]) -> Enabled {
        Enabled::of(&ids.iter().map(|id| id.to_string()).collect())
    }

    #[test]
    fn each_toggle_opens_its_rows_and_nothing_else() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let vanilla = romfs.read(POUCH_TABLE).unwrap();
        let before = ages(&vanilla);
        for toggle in &TOGGLES {
            let table = on(&[toggle.id]).opened(&vanilla).unwrap().unwrap();
            let after = ages(&table);
            assert_eq!(before.len(), after.len());
            for ((name, was), (_, now)) in before.iter().zip(&after) {
                match toggle.rows.iter().any(|r| r.get() == name) {
                    true => assert_eq!(*now, [true, true], "{}: {name}", toggle.id),
                    false => assert_eq!(was, now, "{}: {name} isn't its", toggle.id),
                }
            }
        }
    }

    #[test]
    fn every_toggle_together_opens_as_each_alone() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let vanilla = romfs.read(POUCH_TABLE).unwrap();
        let all = on(&TOGGLES.map(|t| t.id))
            .opened(&vanilla)
            .unwrap()
            .unwrap();
        let mut each = vanilla.clone();
        for toggle in &TOGGLES {
            each = on(&[toggle.id]).opened(&each).unwrap().unwrap();
        }
        assert_eq!(ages(&all), ages(&each));
    }

    #[test]
    fn the_check_counts_rows_by_name_not_how_many_match() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        // Every Normal Arrow row renamed to the Bow's: as many rows match
        // the Bow's as before, but its arrow row is gone.
        let mut doc = BymlDoc::parse(&romfs.read(POUCH_TABLE).unwrap()).unwrap();
        let mut renamed = 0;
        for actor in super::super::rows(&mut doc.root).unwrap() {
            if crate::copies::row_name(actor) == Some(item::ARROW_NORMAL.get()) {
                let bow = ounce_formats::Byml::String(actor::WEAPON_RANGE_BOW.get().into());
                actor.insert(crate::known::field::ACTOR_SHORT.get().into(), bow);
                renamed += 1;
            }
        }
        assert!(renamed > 0);
        let error = on(&[Setting::BothAgesBow])
            .opened(&doc.to_binary())
            .unwrap_err();
        assert!(
            error.to_string().contains(item::ARROW_NORMAL.get()),
            "{error}"
        );
    }

    #[test]
    fn no_toggle_leaves_the_table_alone() {
        assert_eq!(on(&[]).opened(b"not a table").unwrap(), None);
    }

    #[test]
    fn the_parts_follow_the_toggles_on() {
        let none = on(&[]);
        assert!(!none.clips() && !none.gear());
        let zora = on(&[Setting::BothAgesZoraTunic]);
        assert!(zora.gear() && !zora.clips() && zora.boots().is_empty());
        assert_eq!(zora.tunics(), [actor::ARMOR_ADULT_ZORA]);
        let iron = on(&[Setting::BothAgesIronBoots, Setting::BothAgesMasterSword]);
        assert!(iron.gear() && !iron.clips());
        assert_eq!(iron.boots(), [item::HEAVY_BOOT]);
        assert!(on(&[Setting::BothAgesHammer]).clips());
        let (silver, gold) = (
            Setting::BothAgesSilverGauntlets,
            Setting::BothAgesGoldenGauntlets,
        );
        for (ids, grades) in [
            (&[silver][..], &[Grade::Middle][..]),
            (&[gold], &[Grade::High]),
            (&[silver, gold], &[Grade::Middle, Grade::High]),
        ] {
            let lift = on(ids);
            assert_eq!(lift.grades(), grades);
            assert!(!lift.clips() && !lift.gear());
        }
        assert!(none.grades().is_empty());
    }

    #[test]
    fn every_both_ages_setting_has_its_rows() {
        let shown = (settings::schema().into_iter())
            .filter(|d| d.section == settings::place::BOTH_AGES.section);
        let shown: Vec<_> = shown.map(|d| d.id).collect();
        assert_eq!(shown, TOGGLES.map(|t| t.id));
    }
}
