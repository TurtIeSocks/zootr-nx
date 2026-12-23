//! The Archipelago client's upper half: its real game, read and written
//! through `dev` and `live`, and the bench that times it there. The rest is
//! [`zootr_ap`].

pub mod bench_live;
pub mod live;
