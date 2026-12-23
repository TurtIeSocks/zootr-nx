//! `zootr model`: a model of the game's out to glTF, for editing outside it.

use std::path::{Path, PathBuf};

use anyhow::Result;
use clap::Subcommand;
use ounce_romfs::Romfs;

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
    /// Write a model with a glTF's meshes in place of its shapes, as MAP
    /// (TOML) says, into a folder in romfs layout: the model, and each
    /// texture the map draws. Shapes the map doesn't name are hidden.
    Import {
        /// The model the meshes go into: a name, or a path in the romfs.
        #[arg(long)]
        base: String,
        #[arg(long)]
        gltf: PathBuf,
        #[arg(long)]
        map: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
}

pub(super) fn model_command(romfs: &Romfs, dump: &Path, cmd: ModelCommand) -> Result<()> {
    match cmd {
        ModelCommand::Export { model, out } => {
            let e = zootr_cosmetics::model::export(romfs, dump, &model, &out)?;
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
        ModelCommand::Import {
            base,
            gltf,
            map,
            out,
        } => {
            let i = zootr_cosmetics::model::import(romfs, dump, &base, &gltf, &map, &out)?;
            println!(
                "wrote {}: {} meshes, {} shapes hidden, {} textures, {} flat maps",
                out.display(),
                i.meshes,
                i.hidden,
                i.textures,
                i.neutral
            );
            for file in i.files {
                println!("  {file}");
            }
            Ok(())
        }
    }
}
