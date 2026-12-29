//! Every offset in a [`Build`], each with how the matcher finds it, and the
//! source of a generated build.

use zootr_hook::{Build, Func};

/// How a row's offset is found in the other build.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// Code: a function's entry or a word in it, by a masked window.
    Code,
    /// Where the branch at the named row goes, read from its matched word.
    Target(&'static str),
    /// Code the game has more than once: of its window's matches, the one
    /// as far from the named code row's match as it sits from that row.
    Beside(&'static str),
    /// The end of the last function before it, with its padding: where the next
    /// one starts.
    End,
    /// An import's stub, by the import's name.
    Import,
    /// A GOT slot or a bss global, by the code that loads it.
    Global,
    /// A string in rodata no code loads by itself (a list holds it), by its
    /// text.
    Text,
    /// A vtable, slot by slot.
    Vtable,
    /// From the NSO header and MOD0.
    Header(Rule),
}

/// A place the NSO header and MOD0 give.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rule {
    /// Text's end.
    TextEnd,
    /// Rodata's end, rounded up to 8 bytes.
    RodataEnd,
    /// Data's start.
    DataStart,
    /// bss's end, rounded up to 16 bytes.
    BssEnd,
    /// bss's end, rounded up to its page.
    ListEnd,
    /// 16 bytes short of that.
    Panic,
}

/// One offset of a [`Build`].
#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub group: &'static str,
    pub field: &'static str,
    pub kind: Kind,
}

impl Row {
    pub fn name(&self) -> String {
        format!("{}.{}", self.group, self.field)
    }
}

/// What a row holds: a number, on its own or in a type that says what's
/// there.
trait Value {
    fn of(number: u32) -> Self;
    fn number(&self) -> u32;
    /// As the source writes it.
    fn source(&self) -> String;
}

impl Value for u32 {
    fn of(number: u32) -> Self {
        number
    }
    fn number(&self) -> u32 {
        *self
    }
    fn source(&self) -> String {
        hex(*self)
    }
}

impl<F> Value for Func<F> {
    fn of(number: u32) -> Self {
        Self::new(number)
    }
    fn number(&self) -> u32 {
        self.at()
    }
    fn source(&self) -> String {
        format!("Func::new({})", hex(self.at()))
    }
}

impl<T> Value for zootr_hook::Global<T> {
    fn of(number: u32) -> Self {
        Self::new(number)
    }
    fn number(&self) -> u32 {
        self.at()
    }
    fn source(&self) -> String {
        format!("Global::new({})", hex(self.at()))
    }
}

/// Lists every field of [`Build`] once, in order, with its kind: the rows,
/// a build's values in that order, and a build from them. A field left out
/// doesn't compile.
macro_rules! rows {
    ($($group:ident: $ty:ident { $($field:ident: $kind:expr,)* })*) => {
        pub const ROWS: &[Row] = &[$($(Row {
            group: stringify!($group),
            field: stringify!($field),
            kind: $kind,
        },)*)*];

        /// `b`'s offsets, in [`ROWS`]' order.
        pub fn values(b: &Build) -> Vec<u32> {
            vec![$($(b.$group.$field.number(),)*)*]
        }

        /// The same, each as the source writes it.
        fn sources(b: &Build) -> Vec<String> {
            vec![$($(b.$group.$field.source(),)*)*]
        }

        /// The build holding `values`, in [`ROWS`]' order.
        pub fn assemble(values: &[u32]) -> Build {
            assert_eq!(values.len(), ROWS.len());
            let mut v = values.iter().copied();
            Build {$($group: zootr_hook::$ty {$($field: Value::of(v.next().unwrap()),)*},)*}
        }

        /// A group's type, as the source names it.
        fn type_name(group: &str) -> &'static str {
            match group {
                $(stringify!($group) => stringify!($ty),)*
                _ => unreachable!("no group {group}"),
            }
        }
    };
}

use Kind::{Beside, Code, End, Global, Header, Import, Target, Text, Vtable};

rows! {
    entries: Entries {
        map_loaded: Code,
        chest_made: Code,
        granted: Code,
        link_update: Code,
        picked: Code,
        taken: Code,
        nock: Code,
        emptied: Code,
        items_built: Code,
        items_left: Code,
        ui_update: Code,
        equipment_built: Code,
        equipment_left: Code,
        resident_create: Code,
        ocarina_input: Code,
        select_drops: Code,
        lift_grade: Code,
        guides_set: Code,
        system_update: Code,
        jump_check: Code,
        side_hop_check: Code,
        backflip_check: Code,
        jump_attack_check: Code,
        song_guides: Code,
        pickup_update: Code,
        pot_update: Code,
    }
    funcs: Funcs {
        setter: Code,
        reader: Code,
        count: Code,
        hash: Code,
        delete: Code,
        create: Code,
        drawn_bow: Code,
        shootable: Code,
        name_copy: Code,
        item_of: Code,
        childhood: Code,
        make_actor: Code,
        malloc: Code,
        make_arg: Code,
        request: Code,
        set_link: Code,
        release_link: Code,
        get_bool: Code,
        set_bool: Code,
        get_u64: Code,
        get_bool_exp: Code,
        set_time: Code,
        move_to: Code,
        turn_to: Code,
        run_setter: Code,
        cell_set: Code,
        unfocus: Code,
        focus: Code,
        anim_frame: Code,
        pane_move: Code,
        equipped: Code,
        worn: Code,
        equip: Code,
        redraw: Code,
        icon: Code,
        cancel_sleep: Code,
        request_pause: Code,
        release_pause: Code,
        place_effect: Code,
        fish_size: Code,
        zr_set: Code,
        lift_target: Code,
        member_bool: Code,
        guide_count: Code,
        guide_set: Code,
        guide_base: Global,
        send: Code,
        tab_set: Code,
        tab_light: Code,
        tab_show: Code,
        guide_icon: Code,
        guide_text: Code,
        pouch_list: Code,
        item_name: Code,
        item_entry: Code,
        entry_key: Code,
        key_held: Code,
        log_open: Code,
        map_open: Code,
        message: Code,
        pane_find: Code,
        pane_text: Code,
        tab_file: Global,
        tab_pane: Global,
        page_pane: Global,
        gauntlets_silver: Text,
        gauntlets_golden: Text,
        bullet_bag_small: Text,
        quiver_small: Text,
        pot_may_drop: Code,
        pot_lay: Code,
        condition_sensors: Code,
        take_sensor: Code,
        put_on: Code,
        delete_actor: Code,
        play_clip: Code,
        cure: Code,
        fill_bottle: Code,
        set_colors: Code,
    }
    calls: Calls {
        content1: Code,
        content2: Code,
        seed_guide: Code,
        run: Code,
        hop: Code,
        hop_slow: Code,
        stop: Code,
        npad_full: Code,
        npad_handheld: Code,
        npad_dual: Code,
        gear_request: Code,
        gear_actor: Code,
        gear_hud: Code,
        gear_hands: Code,
        gear_menu: Code,
        gear_worn: Code,
        gear_mark: Code,
        cell_equip: Code,
        cell_worn: Code,
        panel_worn: Code,
        gear_create1: Code,
        gear_create2: Code,
        gear_create3: Code,
        gear_create4: Code,
        gear_create5: Code,
        pickup_count: Code,
        shelf_count1: Code,
        shelf_count2: Code,
        shelf_open1: Beside("calls.shelf_boxless"),
        shelf_open2: Beside("calls.shelf_recount"),
        shelf_boxless: Code,
        shelf_recount: Code,
        shop_select: Code,
        fish_size: Code,
        zr_first1: Code,
        zr_first2: Code,
        lift_target1: Code,
        lift_target2: Code,
        bracelet_worn: Code,
    }
    branches: Branches {
        gate: Code,
        gate_to: Code,
        fonts: Code,
        fonts_to: Code,
        catch: Code,
        catch_to: Code,
        catch_orig: Target("branches.catch"),
        boots: Code,
        boots_to: Target("branches.boots"),
        preset_map: Code,
        preset_map_to: Code,
        preset_sound: Code,
        preset_sound_to: Code,
        minus_header: Code,
        shelf_total: Code,
        shelf_total_to: Code,
        popup_deals: Code,
        popup_deals_to: Target("branches.popup_deals"),
    }
    sizes: Sizes {
        breakables: Code,
    }
    imports: Imports {
        npad_full: Import,
        npad_handheld: Import,
        npad_dual: Import,
        tick: Import,
        tick_frequency: Import,
    }
    got: Got {
        events: Global,
        gamedata: Global,
        world: Global,
        pouch_menu: Global,
        actors: Global,
        systems: Global,
    }
    bss: Bss {
        manager: Global,
        effects: Global,
        actors_table: Global,
        actors_capacity: Global,
        challenges: Global,
        messages: Global,
        screens: Global,
    }
    vtables: Vtables {
        slot: Vtable,
        link_empty: Vtable,
        player: Vtable,
        movement: Vtable,
        controller: Vtable,
        life: Vtable,
        heap_frame: Vtable,
        heap_list: Vtable,
        heap_unit: Vtable,
        heap_general: Vtable,
        shape: Vtable,
        looks: Vtable,
    }
    regions: Regions {
        cave: Code,
        cave_end: End,
        far: Code,
        far_end: Code,
        far2: Code,
        far2_end: Code,
        far3: Code,
        far3_end: Code,
        far4: Code,
        far4_end: Code,
        far5: Code,
        far5_end: Code,
        far6: Code,
        far6_end: Code,
        far7: Beside("regions.far7_end"),
        far7_end: Code,
        far8: Code,
        far8_end: Code,
        far9: Code,
        far9_end: Code,
        far10: Code,
        far10_end: Beside("regions.far10"),
        far11: Code,
        far11_end: Code,
        far12: Code,
        far12_end: Code,
        far13: Code,
        far13_end: Code,
        far14: Code,
        far14_end: Code,
        far15: Code,
        far15_end: Code,
        far16: Code,
        far16_end: Code,
        far17: Code,
        far17_end: Code,
        far18: Code,
        far18_end: Code,
        far19: Code,
        far19_end: Code,
        table: Header(Rule::RodataEnd),
        table_end: Header(Rule::DataStart),
        bss_end: Header(Rule::BssEnd),
        panic: Header(Rule::Panic),
        list_end: Header(Rule::ListEnd),
        text_end: Header(Rule::TextEnd),
    }
}

/// Where the row named `name` is in [`ROWS`].
pub fn position(name: &str) -> Option<usize> {
    ROWS.iter().position(|r| r.name() == name)
}

/// `v` in hex as the source writes offsets: groups of four digits.
pub fn hex(v: u32) -> String {
    let digits = format!("{v:x}");
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(4) {
            out.push('_');
        }
        out.push(c);
    }
    format!("0x{out}")
}

/// The source of a generated build module: `name`, a doc line `about`,
/// and a header naming `command`.
pub fn source(b: &Build, name: &str, about: &str, command: &str) -> String {
    let mut out = format!(
        "//! Generated by `{command}`: don't edit, run it again.\n\n\
         use super::*;\n\n/// {about}\npub const {name}: Build = Build {{\n"
    );
    let mut group = "";
    for (row, value) in ROWS.iter().zip(sources(b)) {
        if row.group != group {
            if !group.is_empty() {
                out += "    },\n";
            }
            group = row.group;
            out += &format!("    {group}: {} {{\n", type_name(group));
        }
        out += &format!("        {}: {value},\n", row.field);
    }
    out + "    },\n};\n"
}

#[cfg(test)]
mod tests {
    use zootr_hook::V131072;

    use super::*;

    #[test]
    fn the_rows_are_every_field_once() {
        assert_eq!(ROWS.len() * 4, size_of::<Build>());
        let values = values(&V131072);
        assert_eq!(assemble(&values), V131072);
        let mut names: Vec<_> = ROWS.iter().map(Row::name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), ROWS.len());
        for row in ROWS {
            if let Kind::Target(of) = row.kind {
                assert!(position(of).is_some(), "{of}");
            }
            if let Kind::Beside(of) = row.kind {
                let anchor = position(of).map(|i| ROWS[i].kind);
                assert_eq!(anchor, Some(Kind::Code), "{of}, beside {}", row.name());
            }
        }
    }

    #[test]
    fn offsets_print_as_the_source_writes_them() {
        assert_eq!(hex(0x108_3e20), "0x108_3e20");
        assert_eq!(hex(0x4e9_a4d0), "0x4e9_a4d0");
        assert_eq!(hex(0x3e20), "0x3e20");
        assert_eq!(hex(0), "0x0");
    }

    #[test]
    fn the_source_holds_every_value() {
        let text = source(&V131072, "V1", "Doc.", "zootr probe port");
        assert!(text.starts_with("//! Generated by `zootr probe port`"));
        assert!(text.contains("    entries: Entries {\n        map_loaded: 0x108_3e20,\n"));
        // A typed row says what it is, where the group's type has it so.
        let row = |name: &str, value: String| format!("        {name}: {value},\n");
        let (f, g) = (V131072.funcs, V131072.got);
        assert!(text.contains(&row("setter", format!("Func::new({})", hex(f.setter.at())))));
        assert!(text.contains(&row("reader", hex(f.reader))));
        assert!(text.contains(&row(
            "events",
            format!("Global::new({})", hex(g.events.at()))
        )));
        assert!(text.ends_with("        text_end: 0x3c4_61d0,\n    },\n};\n"));
    }
}
