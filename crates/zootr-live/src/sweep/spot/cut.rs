//! A sign cut down once it's read: it gives nothing more, and nothing hangs.

use std::thread::sleep;

use anyhow::Result;

use super::{BEAT, Sweeper};
use crate::nav::drive::Drive;
use crate::play::Input;
use crate::sweep::judge::Judge;
use crate::sweep::plan::Planned;
use crate::sweep::verdict::Evidence;
use crate::sweep::watch::Watch;
use zootr_derive::nav::kinds::SWORD;

impl<I: Input, J: Judge> Sweeper<'_, I, J> {
    /// Cut down `p`'s sign at `at`, which Link just read, and say what went
    /// wrong, if anything did: it gave again, or started an event.
    pub(super) fn cut_down(
        &mut self,
        p: &Planned,
        name: &str,
        at: [f32; 3],
        watch: &Watch,
        evidence: &mut Evidence,
    ) -> Result<Option<String>> {
        self.calm()?;
        let before = watch.read(self.dev, self.gd)?;
        Drive::new(self.dev, &mut *self.input).face(at)?;
        for &(button, ms) in SWORD {
            self.input.hold(button, ms)?;
        }
        sleep(BEAT);
        self.shot(p, name, "cut", evidence);
        let event = self.dev.state()?.event;
        let again = watch.read(self.dev, self.gd)? != before;
        Ok(match (again, event) {
            (true, _) => Some("cut down, it gave again".into()),
            (_, true) => Some("cut down, it started an event".into()),
            _ => None,
        })
    }
}
