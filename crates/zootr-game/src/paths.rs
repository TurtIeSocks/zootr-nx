//! Where the game keeps a model, its textures, its particles and the UI's
//! layouts.

/// The model named `name` in its own model project.
pub fn model_path(name: &str) -> String {
    model_file(name, name)
}

/// Model `fmdb`'s file in model project `project`.
pub fn model_file(project: &str, fmdb: &str) -> String {
    format!("Model/{project}.{fmdb}.bfres.zs")
}

/// Model project `project`'s animation archive.
pub fn anim_file(project: impl std::fmt::Display) -> String {
    format!("Model/{project}.anim.bfres.zs")
}

/// Texture `kind` of the model named `name`.
pub fn texture_path(name: &str, kind: &str) -> String {
    format!("Tex/Mt_{name}_{kind}.bntx.zs")
}

/// The particle file each effect user loads besides the one always loaded.
pub const EFFECT_INDEX: &str = "Effect/EffectFileInfo.Product.110.Nin_Ounce_NVN2.byml.zs";
/// Its rows, by effect user.
// Not a word of the dump's name tables.
pub const EFFECT_FILES: &str = "BinaryDict";

/// Pouch icons, one BNTX each, named by actor.
pub const ICONS: &str = "UI/Tex/Icon/";
/// The menus' textures, which hold what [`ICONS`] lacks: the songbook and
/// file select art.
pub const UI_TEXTURES: &str = "UI/Layout2Archive/Common.Product.100.Nin_Ounce_NVN2.bntx.zs";

/// `item`'s pouch icon.
pub fn icon_path(item: impl std::fmt::Display) -> String {
    format!("{ICONS}{item}.bntx.zs")
}

/// A UI layout archive, by its name.
macro_rules! layouts {
    ($name:literal) => {
        concat!(
            "UI/Layout2Archive/",
            $name,
            ".Product.100.Nin_Ounce_NVN2.blarc.zs"
        )
    };
}

/// The HUD's and menus' layouts.
pub const COMMON_UI: &str = layouts!("Common");
/// The title screen's layouts.
pub const TITLE_UI: &str = layouts!("Title");
/// The notes' layouts.
pub const NOTES_UI: &str = layouts!("ZeldaNotes");
/// Every UI layout archive.
pub const LAYOUT_ARCHIVES: [&str; 4] = [COMMON_UI, TITLE_UI, NOTES_UI, layouts!("Boot")];
