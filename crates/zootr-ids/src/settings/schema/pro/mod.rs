use crate::settings::{self, Place, Role, Setting, SettingDef, TrickItem, place, tricks};

/// Tricks a seasoned player does that logic leaves out by default.
pub(crate) const PRO_GROUP: &str = "Pro";

pub(crate) const LENS_OF_TRUTH_PLACE: Place = place::rows(
    Role::Extras,
    PRO_GROUP,
    "Lens of Truth",
    "Places logic expects Link through without the Lens of Truth, all off by default",
);
pub(crate) const GORON_TUNIC_PLACE: Place = place::rows(
    Role::Extras,
    PRO_GROUP,
    "Goron Tunic",
    "Hot places logic expects Link through on the heat timer, all off by default",
);
pub(crate) const ZORA_TUNIC_PLACE: Place = place::rows(
    Role::Extras,
    PRO_GROUP,
    "Zora Tunic",
    "Underwater places logic expects Link through on the drowning timer, all off by default",
);
pub(crate) const TRICKS_PLACE: Place = place::rows(
    Role::Extras,
    PRO_GROUP,
    "Tricks",
    "What logic expects Link to manage without, all off by default",
);

/// The panel's sections, in the order the app shows them.
pub(crate) const SECTIONS: [Place; 4] = [
    LENS_OF_TRUTH_PLACE,
    GORON_TUNIC_PLACE,
    ZORA_TUNIC_PLACE,
    TRICKS_PLACE,
];

pub(super) fn pro_defs() -> Vec<SettingDef> {
    let mut all: Vec<SettingDef> = (tricks::ITEMS.iter()).flat_map(spared_defs).collect();
    all.extend(trick_defs());
    all
}

/// Pro: `item`'s own toggle, then each place's, which it turns on.
fn spared_defs(item: &'static TrickItem) -> impl Iterator<Item = SettingDef> {
    let everywhere = settings::toggle(item.everywhere, item.section, item.label, item.about);
    let places = item.places().map(|at| SettingDef {
        parent: Some(item.everywhere),
        ..settings::toggle(at.setting(), item.section, at.label(), at.about())
    });
    [everywhere].into_iter().chain(places)
}

/// Pro: tricks logic leaves out until one is on. Each only changes what a
/// logic word expects.
fn trick_defs() -> Vec<SettingDef> {
    vec![
        settings::toggle(
            Setting::TrickDeku3fNoRange,
            TRICKS_PLACE,
            "3F Deku Without Range",
            "Logic expects Link up the ivy by the Deku Tree's Map chest to its 3F past the Skullwalltulas on it, without killing them first. Off, it asks for something that kills them from the ivy's foot: the Slingshot, Bow, Boomerang, Hookshot, Longshot or Megaton Hammer",
        ),
        settings::toggle(
            Setting::TrickReverseMirageDesert,
            TRICKS_PLACE,
            "Reverse Mirage Desert",
            "Logic expects an adult Link back across the Mirage Desert from the Desert Colossus, following the guide the Lens of Truth shows, so its checks open from either end. Off, logic reaches them only from the Gerudo Fortress's side",
        ),
        settings::toggle(
            Setting::TrickLakeBeanHover,
            TRICKS_PLACE,
            "Lake Hylia Bean Hover",
            "Logic expects an adult Link off Lake Hylia's bean leaf in the Hover Boots, onto the small island where the Fire Arrows land. Off, it asks for a full lake and the swim",
        ),
        settings::toggle(
            Setting::TrickDekuWaterRoom,
            TRICKS_PLACE,
            "Adult Deku Water Room",
            "Logic expects an adult Link across the Deku Tree's water room, on the platform under its turning spiked log. Off, only a child crosses it",
        ),
        settings::toggle(
            Setting::TrickDekuBasementDinsFire,
            TRICKS_PLACE,
            "Deku Basement by Din's Fire",
            "Logic expects Link to burn the web in the Deku Tree's lobby with Din's Fire and come down on the basement's dry floor, with no swim and no jump. Off, it asks for either",
        ),
        settings::toggle(
            Setting::TrickDcTorchesBow,
            TRICKS_PLACE,
            "Dodongo's Cavern Torches by Bow",
            "Logic expects Link to light the torches of Dodongo's Cavern's torch room with arrows shot through its lit one, each new torch lighting the next. Off, it asks for Deku Sticks or fire",
        ),
        settings::toggle(
            Setting::TrickDcBabyDodongoWall,
            TRICKS_PLACE,
            "Dodongo's Cavern Side Room by Baby Dodongo",
            "Logic expects Link to beat a Baby Dodongo beside the cracked wall of the Gold Skulltula's side room in Dodongo's Cavern, so its blast opens the wall. Off, it asks for a bomb or the hammer",
        ),
        settings::toggle(
            Setting::TrickWindmillBoomerang,
            TRICKS_PLACE,
            "Kakariko Village Windmill by Boomerang",
            "Logic expects Link to be able to get the Freestanding PoH check in the Windmill using a boomerang. Off, it asks for adult",
        ),
    ]
}
