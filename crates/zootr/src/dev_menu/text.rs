//! The card's message file: every word the hook puts in it, as its own
//! label. Short ids, no underscore pairs, as the znx menu's are.

use crate::known::pane;
use crate::text::{Line, NewFile};
use zootr_hook::ui::dev;

/// The file our lines start from: the game's own hint band, the strip our
/// card sits beside.
fn from() -> String {
    format!("LayoutMsg/{}", pane::CTRL_GUIDE_00.get())
}

pub fn file() -> NewFile {
    let line = |(label, text): (&str, &str)| Line::from((label.into(), text.into()));
    let words = [dev::TITLE].into_iter().chain(dev::AGES).chain([dev::LINE]);
    // A day of hours: `H00` to `H23`, each its time.
    let hours = (0..dev::HOURS).map(|h| (dev::hour(h).text().to_string(), format!("{h:02}:00")));
    NewFile {
        file: format!("LayoutMsg/{}", zootr_hook::DEV_SCREEN),
        from: from(),
        lines: (words.map(line))
            .chain(hours.map(Line::from))
            .chain([line(dev::NO_DATA)])
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;

    #[test]
    fn every_word_the_hook_asks_for_is_in_the_file() {
        let file = file();
        let lines: Vec<&str> = (file.lines.iter()).map(|l| l.label.as_str()).collect();
        for (label, _) in [dev::TITLE]
            .into_iter()
            .chain(dev::AGES)
            .chain([dev::LINE, dev::NO_DATA])
        {
            assert!(lines.contains(&label), "{label}");
        }
        for h in 0..dev::HOURS {
            assert!(lines.contains(&dev::hour(h).text()), "hour {h}");
        }
    }

    #[test]
    fn our_message_file_is_in_every_language() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let file = file();
        for rel in crate::text::archives(&romfs).unwrap() {
            let data = crate::text::added(&romfs.read(&rel).unwrap(), &rel, &file).unwrap();
            let sarc = roead::sarc::Sarc::new(&data).unwrap();
            let msbt = sarc.get_data(&format!("{}.msbt", file.file)).unwrap();
            let lines = ounce_formats::messages(msbt).unwrap();
            assert_eq!(
                lines.get(dev::TITLE.0).map(String::as_str),
                Some(dev::TITLE.1),
                "{rel}"
            );
            assert_eq!(
                lines.get(dev::hour(9).text()).map(String::as_str),
                Some("09:00"),
                "{rel}"
            );
        }
    }
}
