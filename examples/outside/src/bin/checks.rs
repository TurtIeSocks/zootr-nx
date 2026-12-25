//! Which checks hold a heart container in the vanilla game, and how many are on
//! each map of Kokiri Forest. Needs no dump.
//!
//! `cargo run --bin checks`

use oot_api::Check;
use oot_api::known::{item, map};

fn main() {
    println!("Heart containers:");
    for check in Check::ALL {
        if check.item() == Some(item::OBJ_HEART_CONTAINER) {
            println!("  {} ({})", check.name(), check.area());
        }
    }
    for (age, forest) in [
        ("child", map::KOKIRI_FOREST_CHILD),
        ("adult", map::KOKIRI_FOREST_ADULT),
    ] {
        let here = Check::ALL.iter().filter(|c| c.maps().contains(&forest));
        println!("Kokiri Forest, {age}: {} checks", here.count());
    }
}
