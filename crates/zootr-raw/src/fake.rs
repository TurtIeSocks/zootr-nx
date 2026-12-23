//! Made-up packs for the tests.

use ounce_formats::Byml;
use ounce_romfs::ActorPack;
use roead::Endian;
use roead::sarc::SarcWriter;

/// A map of `pairs`.
pub fn fields<const N: usize>(pairs: [(&str, Byml); N]) -> Byml {
    Byml::from_iter(pairs)
}

/// Actor `name`'s pack, holding `files` by path.
pub fn pack<const N: usize>(name: &str, files: [(&str, Byml); N]) -> ActorPack {
    let mut writer = SarcWriter::new(Endian::Little);
    for (path, file) in files {
        writer.add_file(path, file.to_binary(Endian::Little));
    }
    ActorPack::from_bytes(name, writer.to_binary()).unwrap()
}
