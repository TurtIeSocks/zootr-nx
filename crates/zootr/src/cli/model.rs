//! `zootr model`: a model of the game's out to glTF, for editing outside it.

use std::path::{Path, PathBuf};

use anyhow::Result;
use clap::Subcommand;
use ounce_formats::Romfs;

/// `zootr model`: what it does with a model.
#[derive(Subcommand)]
pub(super) enum ModelCommand {
    /// Write a model as glTF: its skeleton in bind pose, each shape a
    /// skinned mesh (its finest level of detail), each albedo a PNG beside
    /// it. MODEL is a model's name, or a path in the romfs.
    Export {
        model: String,
        #[arg(long)]
        out: PathBuf,
    },
}

pub(super) fn model_command(romfs: &Romfs, dump: &Path, cmd: ModelCommand) -> Result<()> {
    match cmd {
        ModelCommand::Export { model, out } => {
            let e = crate::model::export(romfs, dump, &model, &out)?;
            println!(
                "wrote {}: {} joints, {} meshes, {} images",
                out.display(),
                e.joints,
                e.meshes,
                e.images
            );
            for name in e.missing {
                eprintln!("no texture file for albedo {name}");
            }
            Ok(())
        }
    }
}
