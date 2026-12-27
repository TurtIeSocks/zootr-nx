//! Where each hook entry sits in the hook's branch table, as an offset
//! from its start (`CAVE`): one `b` a word, in the order `game/mod.rs` lays
//! them out under `entries:`. The patch points each call site and hooked
//! function at one of these. A test holds them to that layout.

/// The event request's string argument calls, as an opening chest sets
/// its `ContentName`.
pub const CONTENT_NAME: u32 = 0;
/// The drop reader, as a loading room reads a chest's placement.
pub const DROP_ACTOR: u32 = 4;
pub const MAP_LOADED: u32 = 8;
pub const CHEST_MADE: u32 = 12;
pub const GRANTED: u32 = 16;
pub const LINK_UPDATE: u32 = 20;
/// The speed setter's calls from the run, the hop's takeoff and the stop.
pub const HOOD_SPEED: u32 = 24;
pub const PICKED: u32 = 28;
/// The controller reads: full key, handheld, joy dual.
pub const NPAD_FULL: u32 = 32;
pub const NPAD_HANDHELD: u32 = 36;
pub const NPAD_DUAL: u32 = 40;
pub const ITEMS_BUILT: u32 = 44;
pub const ITEMS_LEFT: u32 = 48;
pub const UI_UPDATE: u32 = 52;
pub const TAKEN: u32 = 56;
pub const NOCKED: u32 = 60;
pub const EMPTIED: u32 = 64;
/// The bow draw's child test.
pub const SEED_GUIDE: u32 = 68;
pub const EQUIPMENT_BUILT: u32 = 72;
pub const EQUIPMENT_LEFT: u32 = 76;
pub const RESIDENT_MADE: u32 = 80;
/// The equipment slots' child tests.
pub const GEAR_CHILD: u32 = 84;
/// The D-pad boots icon's read of whether Link is a child.
pub const GEAR_HUD: u32 = 88;
/// The equipment code's calls to the actor creator.
pub const GEAR_CREATE: u32 = 92;
/// The pause menu's read of whether Link is a child.
pub const GEAR_MENU: u32 = 96;
/// The equipment cells' child test for the worn armor mark.
pub const GEAR_WORN: u32 = 100;
/// The equipment cells' call to the worn test.
pub const GEAR_MARK: u32 = 104;
/// The ocarina's input, each frame it's out.
pub const OCARINA_INPUT: u32 = 108;
/// The drop selector, before an actor's drops are created.
pub const SELECT_DROPS: u32 = 112;
/// The pickup window's pouch count of the item Link got.
pub const PICKUP_COUNT: u32 = 116;
/// The shop shelf's placing of its cursor on the goods just selected.
pub const SHOP_SELECT: u32 = 120;
/// The catch's size read, which hands over the landed fish.
pub const FISH_SIZE: u32 = 124;
/// The pouch add's first pick for an empty ZR.
pub const ZR_FIRST: u32 = 128;
/// Link's lift grade getter, which a seed without a lift lowers.
pub const LIFT_GRADE: u32 = 132;
/// The can-lift checks' reads of the target's grade, which a bag bomb
/// passes without the bracelet.
pub const LIFT_TARGET: u32 = 136;
/// The equip request's read of whether Link has the Goron Bracelet, which
/// the Power Bracelet passes too.
pub const BRACELET_WORN: u32 = 140;
/// The pause overlay's guide strip set, which Return to Start adds to.
pub const GUIDES_SET: u32 = 144;
/// The System page's update, which marks it up for that frame.
pub const SYSTEM_UPDATE: u32 = 148;
/// The pause overlay's preset map and tab sound pick, which the
/// Randomizer tab's preset joins, and the header build's − branch, which
/// builds its four tabs.
pub const PRESET_MAP: u32 = 152;
pub const PRESET_SOUND: u32 = 156;
pub const MINUS_HEADER: u32 = 160;
/// Link's jump check, which a seed with jumping shuffled refuses while
/// he wears no feather.
pub const JUMP_CHECK: u32 = 164;
/// The songbook's guide strip, which the one-tap songs add Y to.
pub const SONG_GUIDES: u32 = 168;
/// The pickup update's drop of a pickup the pouch has no room for.
pub const TAKEN_FULL: u32 = 172;
/// The Goron City spinning pot's update, which holds its prize at the
/// level Link would get.
pub const POT_UPDATED: u32 = 176;
/// The gauntlets' equip, where it stops for a child.
pub const GEAR_HANDS: u32 = 180;
/// Link's side hop, backflip and jump attack checks, refused as the
/// jump's.
pub const SIDE_HOP_CHECK: u32 = 184;
pub const BACKFLIP_CHECK: u32 = 188;
pub const JUMP_ATTACK_CHECK: u32 = 192;
/// The Equipment page's A press on a cell, and the worn test after it and
/// in the item panel.
pub const CELL_EQUIP: u32 = 196;
pub const CELL_WORN: u32 = 200;

#[cfg(test)]
mod tests {
    use super::*;

    /// Each entry's branch target in `game/mod.rs`, and its offset here.
    const ENTRIES: [(&str, u32); 51] = [
        ("content_name_entry", CONTENT_NAME),
        ("drop_actor_entry", DROP_ACTOR),
        ("map_loaded_entry", MAP_LOADED),
        ("chest_made_entry", CHEST_MADE),
        ("granted_entry", GRANTED),
        ("link_update_entry", LINK_UPDATE),
        ("hood_speed", HOOD_SPEED),
        ("picked_entry", PICKED),
        ("npad_full_entry", NPAD_FULL),
        ("npad_handheld_entry", NPAD_HANDHELD),
        ("npad_dual_entry", NPAD_DUAL),
        ("items_built_entry", ITEMS_BUILT),
        ("items_left_entry", ITEMS_LEFT),
        ("ui_update_entry", UI_UPDATE),
        ("taken_entry", TAKEN),
        ("nocked_entry", NOCKED),
        ("emptied_entry", EMPTIED),
        ("seed_guide", SEED_GUIDE),
        ("equipment_built_entry", EQUIPMENT_BUILT),
        ("equipment_left_entry", EQUIPMENT_LEFT),
        ("resident_made_entry", RESIDENT_MADE),
        ("gear_child_entry", GEAR_CHILD),
        ("gear_hud_entry", GEAR_HUD),
        ("gear_create_entry", GEAR_CREATE),
        ("gear_menu_entry", GEAR_MENU),
        ("gear_worn_entry", GEAR_WORN),
        ("gear_mark_entry", GEAR_MARK),
        ("ocarina_input_entry", OCARINA_INPUT),
        ("select_drops_entry", SELECT_DROPS),
        ("pickup_count", PICKUP_COUNT),
        ("shop_select", SHOP_SELECT),
        ("fish_size", FISH_SIZE),
        ("zr_first", ZR_FIRST),
        ("lift_grade_entry", LIFT_GRADE),
        ("lift_target", LIFT_TARGET),
        ("bracelet_worn", BRACELET_WORN),
        ("guides_set_entry", GUIDES_SET),
        ("system_update_entry", SYSTEM_UPDATE),
        ("preset_map_entry", PRESET_MAP),
        ("preset_sound_entry", PRESET_SOUND),
        ("minus_header_entry", MINUS_HEADER),
        ("jump_check_entry", JUMP_CHECK),
        ("song_guides_entry", SONG_GUIDES),
        ("taken_full_entry", TAKEN_FULL),
        ("pot_updated_entry", POT_UPDATED),
        ("gear_hands_entry", GEAR_HANDS),
        ("side_hop_check_entry", SIDE_HOP_CHECK),
        ("backflip_check_entry", BACKFLIP_CHECK),
        ("jump_attack_check_entry", JUMP_ATTACK_CHECK),
        ("cell_equip", CELL_EQUIP),
        ("cell_worn", CELL_WORN),
    ];

    #[test]
    fn each_entry_is_where_the_branch_table_puts_it() {
        let asm = include_str!("game/mod.rs");
        let table = asm.split("\"entries:\",").nth(1).unwrap();
        let table = table.split("\"entries_end:\",").next().unwrap();
        let targets: Vec<&str> = table
            .lines()
            .map(|l| l.trim().trim_end_matches(','))
            .filter(|l| !l.is_empty())
            .map(|l| l.strip_prefix("\"b ").unwrap().strip_suffix('"').unwrap())
            .collect();
        let named: Vec<&str> = ENTRIES.iter().map(|&(name, _)| name).collect();
        assert_eq!(targets, named);
        for (i, &(name, offset)) in ENTRIES.iter().enumerate() {
            assert_eq!(offset as usize, i * 4, "{name}");
        }
    }
}
