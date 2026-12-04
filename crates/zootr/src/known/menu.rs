//! The pause menu's graphs, screens and their parts, by name: what the
//! Randomizer tab (`znx_menu`) copies and wires.

use super::Name;

// Graphs, as `Sequence/<name>.ainb`, and the module nodes naming them.
pub const KEY_ITEMS_MODULE: &Name = &n!(0x85d11d4bcbd217b4);
pub const MINUS_MENU_MODULE: &Name = &n!(0x6392539215611636);
pub const TO_MAIN_MODULE: &Name = &n!(0xd89e380b424c9842);
pub const PLUS_MENU_MODULE: &Name = &n!(0xae75a631053b2224);
pub const AFTER_EVENT_MODULE: &Name = &n!(0xb70d416c8bc85e53);
pub const OVERLAY_MODULE: &Name = &n!(0xe8234c26326b05e9);
pub const CLOSE_CONTENT_MODULE: &Name = &n!(0x4aae3ecd7b5fe568);
/// A module list entry's category.
pub const SEQUENCE: &Name = &n!(0x5eb9c175b78abf88);

// Node classes.
pub const END: &Name = &n!(0x41b351c3b9a1adc5);
pub const START_SOUND: &Name = &n!(0xb2274f2f50af70a3);
pub const OPEN_SCREEN: &Name = &n!(0x662a683d6d0f76dc);
pub const LOAD_SCREEN: &Name = &n!(0xd0bee1588a331718);
pub const CLOSE_UNLOAD_SCREEN: &Name = &n!(0x014549c6321bd621);
pub const SCREEN_STATE: &Name = &n!(0xafd0a938dc982140);
pub const STOP_ANIM: &Name = &n!(0x5c453d70ba7b3fad);
pub const PLAY_ANIM: &Name = &n!(0xc9cc03bbb55c66f3);
pub const ENV_SET: &Name = &n!(0xc5d9da24ee82b9c4);
pub const DISPLAY_TYPE: &Name = &n!(0x2df9eaf2e604fcae);
pub const CONTROLLER_MASK: &Name = &n!(0xcb44b4a1d029a67c);
pub const TRIG_CHECKER: &Name = &n!(0x37ad04efbe353205);
pub const CLOSABLE: &Name = &n!(0x2612fadc433eed6d);

// Inputs, outputs and properties.
pub const SCREEN_NAME: &Name = &n!(0x0f8585c1e50d416a);
pub const ANIMATION_NAME: &Name = &n!(0x619ada2b9bb9541e);
pub const SLINK_KEY: &Name = &n!(0x5e4f970d2b07bd71);
pub const PRESET: &Name = &n!(0x57ce5bc9b2b4287e);
pub const ENV_SET_NAME: &Name = &n!(0x896ab7801e064257);
pub const DISPLAY_TYPE_INPUT: &Name = &n!(0x494e41ce5e87227d);
pub const IS_DIRECT: &Name = &n!(0x957b086b2e803cec);
pub const TRANSITION_COMMAND: &Name = &n!(0x062ef98e6138c663);
pub const IS_CLOSABLE: &Name = &n!(0x2bb0ea2d8fcb1c9c);
pub const TRIG_B: &Name = &n!(0xe3c3a90d5e3524bb);
pub const TRIG_MINUS: &Name = &n!(0x8cb9c9c594a46e81);
pub const TRIG_R: &Name = &n!(0xe3c3990d5e35098b);
pub const TRIG_ZR: &Name = &n!(0x3a4b1ab714079293);
pub const TRIG_L: &Name = &n!(0xe3c3a70d5e352155);
pub const TRIG_ZL: &Name = &n!(0x3a4b38b71407c58d);

// The page commands a module's state end gives.
pub const NEXT: &Name = &n!(0x0fbf6dc6a1966408);
pub const PREV: &Name = &n!(0xafec7f1a369755f0);
pub const MAIN: &Name = &n!(0x49e763aed00877a8);

// Screens, layouts and their animations.
pub const KEY_ITEMS_SCREEN: &Name = &n!(0x9b011aa989539097);
/// The overlay itself: the screen every pause tab lives in, which the dev
/// menu's card keeps clear of.
pub const PAUSE_SCREEN: &Name = &n!(0x0c9aa706e3dab757);
pub const KEY_ITEMS_LAYOUT: &Name = &n!(0x9b0119a989538ee4);
pub const CATEGORY_LAYOUT: &Name = &n!(0x873bc8783df6d5c2);
pub const IN_CHALLENGE: &Name = &n!(0xa0c562505614f7d7);
pub const IN_FROM_CHALLENGE: &Name = &n!(0xfc9d3d579c183dfb);
pub const DETAIL_IN: &Name = &n!(0x8f91f7b29a73f72b);
pub const GUIDE_IN: &Name = &n!(0x57e8358be6d23298);
pub const DEMO_MESSAGE_IN: &Name = &n!(0x1cda0da26fe7d14e);
pub const PLUS_TO_MINUS: &Name = &n!(0x6af085e564f7201c);
pub const MINUS_HEADER_STATE: &Name = &n!(0x7eeb6213e90111e6);
pub const PLUS_HEADER_STATE: &Name = &n!(0xc61800b97d6be164);
/// A header tab's backgrounds (materials) and their first textures.
pub const MINUS_TAB_BG: &Name = &n!(0x4630e8e04427bf35);
pub const PLUS_TAB_BG: &Name = &n!(0x74a267aa37859b8d);
pub const HEADER_SELECT_00: &Name = &n!(0xd6d7a04fe1050be4);
pub const HEADER_SELECT_04: &Name = &n!(0xd6d79c4fe1050518);
/// The header's label for the Key Items tab, in its message file.
pub const KEY_ITEMS_LABEL: &Name = &n!(0xc22a58aa660981da);

// Sounds and the 3D scene's lighting.
pub const TAB_TO_RIGHT: &Name = &n!(0xd32bafca15f7576a);
pub const TAB_TO_LEFT: &Name = &n!(0x9e5a00aa6c13de09);
pub const POUCH_ENV: &Name = &n!(0xf31964970a7bed24);

// `RSDB/UIScreen` fields.
pub const SCREEN_CLASS: &Name = &n!(0x90d53cfba1df4aff);
pub const LIFETIME_GROUP: &Name = &n!(0xf733e8d8a47b5981);
pub const IS_ENABLE_CONTROL: &Name = &n!(0xa0221d2c4899bed3);
pub const IS_HEAP_REVERSE: &Name = &n!(0x5bc085662caf575b);
pub const SCREEN_ROW_NAME: &Name = &n!(0xef49aec68fd1dc66);
pub const BODY_LAYOUT_FILE: &Name = &n!(0x54ca0992302140e1);
pub const CONTROLLER_TRIG_MASK: &Name = &n!(0xc237ea9c187e1bd3);
pub const IS_CLOSE_KEY_ITEMS_TO_LOG: &Name = &n!(0x2c111d88ac0307ff);
pub const IS_FROM_LOG: &Name = &n!(0x6cac0237f7aebb91);
pub const IS_REVERSE: &Name = &n!(0x2354d088aea6c135);
/// A screen state selector's child while its screen is closed.
pub const CLOSED: &Name = &n!(0x6dbbe2646b239ca5);
/// Does nothing: a selector's idle child.
pub const DUMMY: &Name = &n!(0x530bce2d2a9279f2);
