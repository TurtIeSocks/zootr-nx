//! The map tracker's upper half: the floor plans, sketched from the
//! navmesh where the game draws no map. The rest is
//! [`zootr_seed::map`].

pub mod dog_spots;
pub mod doors;
pub mod drawn;
pub mod fountains;
pub mod ground;
pub mod hooks;
pub mod landmarks;
pub mod missing;
pub mod narrow;
pub mod objects;
pub mod outlines;
pub mod plan;
pub mod room_links;
pub mod room_names;
pub mod room_plans;
pub mod rooms;
pub mod sketch;
pub mod switches;
pub mod unmapped;
pub mod walked;
pub mod with_plans;
pub mod zones;
