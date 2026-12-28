//! The trail a weapon's swing leaves: a white effect, tinted.

use ounce_formats::xlink;

use super::*;
use crate::known::{ItemName, Name};

/// How bright a tint's brightest channel is. At 1 a slash is lost against
/// a floor in daylight.
const STRENGTH: f32 = 4.0;

/// `file`, the game's effects, with each of `jobs`' calls in its color. One
/// still white is left as it is.
pub(super) fn paint_calls(file: &[u8], jobs: &[Job]) -> Result<Vec<u8>> {
    let picked = jobs
        .iter()
        .filter(|job| job.write.vanilla() != Some(job.goal));
    let tints = picked.map(|job| {
        let (user, call) = called(job.write)?;
        let [r, g, b, _] = param_value(job.goal, [STRENGTH; 4]);
        Ok(xlink::Tint {
            user: user.get(),
            call: call.get(),
            rgb: [r, g, b],
            alpha: None,
            scale: None,
        })
    });
    xlink::tint_calls(file, &tints.collect::<Result<Vec<_>>>()?)
}

/// Fails unless `write`'s call plays an effect in `file` with no tint.
pub(super) fn check_call(file: &[u8], write: &Write) -> Result<()> {
    let (user, call) = called(write)?;
    let tint = tint_of(file, write)?;
    ensure!(tint.is_none(), "{user}'s {call} is tinted {tint:?}");
    Ok(())
}

/// The tint `write`'s call has in `file`, if any. Fails when it plays no
/// effect there.
pub(super) fn tint_of(file: &[u8], write: &Write) -> Result<Option<[f32; 3]>> {
    let (user, call) = called(write)?;
    xlink::tint_of(file, user, call)
}

fn called(write: &Write) -> Result<(&'static ItemName, &'static Name)> {
    match write.kind {
        Kind::Call { user, call } => Ok((user, call)),
        _ => anyhow::bail!("not an effect call"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::{EFFECTS, field, item};
    use ounce_formats::xlink;

    fn tint(file: &[u8], user: &ItemName, call: &Name) -> Option<[f32; 3]> {
        xlink::tint_of(file, user, call).unwrap()
    }

    /// Split, each weapon takes its own color, and one left white is the
    /// game's.
    #[test]
    fn each_weapon_slashes_in_its_own_color() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-colors-slashes");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let picked = Picked {
            hex: "#ff0000".into(),
            split: ["#0000ff", "#ffffff", "#00ff00", "#ffffff"]
                .map(Into::into)
                .into(),
        };
        let colors = Colors::from([("slashes".to_owned(), picked)]);
        write(&mut builder, &colors, &[]).unwrap();
        let file = builder.read(EFFECTS).unwrap();
        let s = STRENGTH;
        for (user, call, want) in [
            (
                item::WEAPON_SWORD_KOKIRI,
                field::BLUR_DEFAULT,
                Some([s, 0.0, 0.0]),
            ),
            (
                item::WEAPON_SWORD_KOKIRI,
                field::SPEAR_ATTACK,
                Some([s, 0.0, 0.0]),
            ),
            (
                item::WEAPON_SWORD_MASTER,
                field::BLUR_DEFAULT_00,
                Some([0.0, 0.0, s]),
            ),
            (item::WEAPON_SWORD_GIANT, field::BLUR_DEFAULT, None),
            (item::WEAPON_SWORD_BROKEN_GIANT, field::BLUR_DEFAULT, None),
            (
                item::WEAPON_SWORD_BIGGORON,
                field::BLUR_DEFAULT,
                Some([0.0, s, 0.0]),
            ),
            (item::DEKU_STICK, field::BLUR_DEFAULT, None),
        ] {
            assert_eq!(tint(&file, user, call), want, "{user} {call}");
        }
        // Enemies' slashes share the effect, not the color.
        let lizalfos = crate::known::actor::ENEMY_LIZALFOS;
        let theirs = xlink::tint_of(&file, lizalfos, field::BLUR_DEFAULT).unwrap();
        assert_eq!(theirs, None);
    }

    /// Ice traps write the same file first: their freeze keeps its size.
    #[test]
    fn slashes_leave_the_ice_traps_look() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-colors-slashes-ice");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let spec = zootr_content::ice_traps::look(&romfs, &mut builder).unwrap();
        let before = builder.read(EFFECTS).unwrap();
        let colors = Colors::from([("slashes".to_owned(), Picked::of([200, 40, 90]))]);
        write(&mut builder, &colors, &[]).unwrap();
        let after = builder.read(EFFECTS).unwrap();
        let scale = spec.sizes.values[1] as usize;
        let value = |file: &[u8]| xlink::direct_values(file).unwrap()[scale];
        assert_eq!(value(&after), value(&before));
        assert!(before != after);
        let start = ounce_formats::xlink::asset_params(&after).unwrap();
        for at in spec.records.iter().map(|r| start + *r as usize) {
            assert_eq!(after[at..at + 16], before[at..at + 16]);
        }
    }
}
