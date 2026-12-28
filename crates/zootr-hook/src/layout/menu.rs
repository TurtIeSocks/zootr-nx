//! What the game draws over the world: the pause menu, its header and
//! guides, the ocarina's songbook, and the controller states that move them.

use super::actor::Text;
use super::{At, Pointers};

super::layout! {
    /// A page of the pause menu. Items and Equipment keep the same parts,
    /// each in its own places.
    MenuPage {
        /// The page's own, its cells' parts of it.
        LAYOUT: At<CellLayout> = 0x20,
        EQUIPMENT_COUNT: u32 = 0x48,
        EQUIPMENT: At<Pointers<Cell>> = 0x50,
        ITEM_COUNT: u32 = 0x70,
        ITEMS: At<Pointers<Cell>> = 0x78,
    }

    /// A cell of a page, one item in it. What only one of the pages has, or
    /// has in a place of its own, says so.
    Cell {
        LAYOUT: At<CellLayout> = 0x20,
        /// Its frame says whether the item is usable, or worn.
        EQUIPMENT_STATE: At<Animation> = 0x40,
        /// Its frame says whether the item is usable, or on a button.
        ITEM_STATE: At<Animation> = 0x48,
        /// Its frame is the item's place in the page's icon list.
        EQUIPMENT_ICON: At<Animation> = 0x58,
        /// Shows the Unequip prompt under the cell, off on frame 0: the game
        /// turns it on with the cursor on what Link has on.
        EQUIPMENT_PROMPT: At<Animation> = 0x60,
        /// The texture panes the game's `icon` loads by name.
        EQUIPMENT_PICTURE: At<Picture> = 0x80,
        /// The cell's copy of its actor's name.
        EQUIPMENT_NAME: At<Text> = 0x88,
        ITEM_NAME: At<Text> = 0x90,
        /// The room the name has.
        EQUIPMENT_NAME_ROOM: u32 = 0x90,
        EQUIPMENT_BUTTON: At<Button> = 0xd8,
        ITEM_BUTTON: At<Button> = 0xe8,
    }

    Picture {}

    /// What the cursor lands on.
    Button {
        /// Whether the cursor is on it.
        STATE: u8 = 0x38,
    }

    Animation {
        CONTROL: At<AnimationControl> = 0x20,
    }

    AnimationControl {
        /// The frame it's on.
        FRAME: f32 = 0x18,
    }

    /// A page's layout or a cell's.
    CellLayout {
        PANES: At<Panes> = 0x80,
    }

    Panes {
        LIST: At<Pane> = 0x100,
        COUNT: u16 = 0x13c,
    }

    /// A piece a layout draws.
    Pane [0xb0] {
        MATERIAL: At<Material> = 0x8,
        /// Its place in its parent, x and y, y up.
        PLACE: [f32; 2] = 0x6c,
    }

    /// What tints a pane, that one alone.
    Material {
        COLOR: [f32; 4] = 0x20,
    }

    /// One controller state, as the system writes it.
    PadState [0x28] {
        BUTTONS: u64 = 0x8,
        /// The left stick.
        STICK_X: i32 = 0x10,
        STICK_Y: i32 = 0x14,
    }

    /// The pause overlay: the menu's header, and its guides at the bottom.
    Overlay {
        ROOT: At<LayoutRoot> = 0x28,
        TAB_COUNT: u32 = 0x328,
        TABS: At<Pointers<Tab>> = 0x330,
        /// Which page the guides are for.
        STATE: u32 = 0x354,
        /// The category shown.
        SHOWN: u32 = 0x358,
        /// Not 0 while Key Items holds something unseen.
        KEY_ITEMS_NEW: u8 = 0x35d,
        /// The same for Threads of Time.
        LOG_NEW: u8 = 0x35e,
    }

    /// A tab of the header.
    Tab {
        ROOT: At<LayoutRoot> = 0x20,
    }

    /// Where a layout's panes are found from.
    LayoutRoot {}

    /// What the menu asks about the pouch.
    PouchMenu {}

    /// The pouch's items of one kind, as the menu lists them.
    ItemList {
        COUNT: i32 = 0x8,
        ITEMS: At<Pointers<ListedItem>> = 0x10,
    }

    ListedItem {}

    /// What holds the challenge log.
    Challenges {
        LOG: At<ChallengeLog> = 0x4f8,
    }

    /// What Threads of Time shows.
    ChallengeLog {}

    /// What holds the message system.
    Messages {
        LOOKUP: MessageLookup = [0x38, 0xc8],
    }

    /// Finds a message by its file and label.
    MessageLookup {}

    /// Every screen the game has made.
    Screens {
        COUNT: u32 = 0x8,
        LIST: At<Pointers<Screen>> = 0x10,
        NAMES: At<ScreenNames> = 0x48,
    }

    /// Finds a screen's row by its name.
    ScreenNames {
        VTABLE: At<ScreenNamesTable> = 0x0,
    }

    ScreenNamesTable {
        FIND: At<Code> = 0x50,
    }

    /// A function of the game's.
    Code {}

    Screen {
        ROOT: At<LayoutRoot> = 0x28,
        /// Not 0 while it's open.
        OPEN: u8 = 0x1a6,
    }

    /// What the HUD goes by. The gauntlets' equip asks it for the age too.
    Status {
        /// 1 while Link is a child.
        CHILD: u8 = 0x5c0,
    }

    /// The ocarina in Link's hands.
    Ocarina {
        /// The songs he has, by their place in the songbook.
        OWNED: u8 = 0x264,
        /// The songbook: 0 shut, 1 open. The input handler reads 2 as open
        /// too.
        BOOK: u32 = 0x278,
    }

    /// What the ocarina shows on the screen.
    OcarinaScreen {
        GUIDE_COUNT: u32 = 0x5e8,
        GUIDES: At<Pointers<Guide>> = 0x5f0,
    }

    /// A button and what it does, at the bottom of the screen.
    Guide {}
}
