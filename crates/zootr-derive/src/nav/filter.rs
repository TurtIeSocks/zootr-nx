//! What the game lets touch Link, read from its collision filter by
//! `zootr-raw`.

pub use zootr_raw::filter::*;

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_game::known::field;

    /// The game's own filter: an airwall's preset touches Link on foot,
    /// the climbing airwall's only while he climbs, and the unridable
    /// preset's shape is a wall he can't stand on.
    #[test]
    fn the_game_filter_sorts_what_touches_link() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let f = Filter::get(&romfs).unwrap();
        let all = [u64::MAX; 2];
        assert!(!f.presets.is_empty() && !f.layers.is_empty());
        let unridable = field::UNRIDABLE.get();
        let wall = f.presets(all, [unridable]);
        assert!(wall.on_foot && !wall.ridable, "{wall:?}");
        let climb = field::CLIMBING_PLAYER.get();
        let climb = 1 << f.sub_layers.iter().position(|n| n == climb).unwrap();
        // The climbing airwall's preset is named for it: the one preset
        // whose sub-layer mask holds only the climbing bit.
        let only_climb = (f.presets.iter())
            .find(|(_, p)| p.sub_layers == Some(climb))
            .map(|(n, _)| n.as_str())
            .unwrap();
        let t = f.presets(all, [only_climb]);
        assert!(t.climbing && !t.on_foot, "{only_climb}: {t:?}");
        // A preset that names no masks leaves the body's alone.
        let plain = (f.presets.iter())
            .find(|(_, p)| p.layers.is_none() && p.sub_layers.is_none() && p.tags == 0)
            .map(|(n, _)| n.as_str())
            .unwrap();
        assert!(f.presets(all, [plain]).on_foot);
    }
}
