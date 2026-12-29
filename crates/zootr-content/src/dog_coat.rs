//! The dogs' one model names the white coat, and an animation swaps in the
//! brown.

use anyhow::Result;
use ounce_formats::rename_whole;

use crate::known::flow;

/// `model`, a dog's, naming the brown coat.
pub fn brown(model: &[u8]) -> Result<Vec<u8>> {
    let coat = |n: u8| format!("Mt_Body_{}_Alb.{n}", flow::ANIMAL_DOG);
    rename_whole(model, &coat(0), &coat(1))
}
