//! The one-tap songs' line in the songbook's guide strip: Y's "Play this
//! melody", beside A's "Listen to the melody", which the hook shows.

use zootr_hook::ui::songs::{GUIDE, GUIDE_FILE};

use crate::text::{Copies, CopyLine, Says};

/// A's guide line, which Y's copies.
const PREVIEW: &str = "PlayExample";
const LABEL: &str = "Play this melody";

/// Y's guide line, in every language.
pub fn captions() -> Copies<'static> {
    Copies {
        file: unnul(GUIDE_FILE),
        new: vec![CopyLine {
            label: unnul(GUIDE).into(),
            sources: vec![PREVIEW.into()],
            says: Says::Text(LABEL.into()),
        }],
    }
}

/// A name the hook keeps nul-terminated, as the seed writes it.
fn unnul(name: &'static str) -> &'static str {
    name.trim_end_matches('\0')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn y_s_line_goes_beside_a_s_under_the_hook_s_names() {
        let copies = captions();
        assert_eq!(copies.file, "LayoutMsg/Ocarina_00");
        assert_eq!(copies.new[0].label, "PlayMelody");
        assert_eq!(copies.new[0].sources, ["PlayExample"]);
    }
}
