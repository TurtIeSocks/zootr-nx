//! The tab's graphs. Key Items leaves on L or ZL with `Prev`, which the −
//! menu routes to our page's module. Our page leaves on R or ZR with
//! `Next` (to Key Items, as from the Log) and on B or − with `Main`.
//!
//! ```text
//! our page
//!   in order: open our screen, its in-animation, our header preset,
//!             the menu scene's lighting; no model in the 3D view
//!   then each frame:
//!     B or −, and the menu may close   -> Main
//!     R or ZR                          -> our out-animation, Next
//! Key Items
//!   L or ZL      -> close its content, load our screen, Prev
//!   each frame   if our screen is open: wait out its animation, unload it
//! closing the menu
//!   with the header: unload our screen if it's open
//! ```

use anyhow::{Context, Result, ensure};
use ounce_formats::ModBuilder;
use ounce_formats::ainb::{File, Graph, Link, NodeKind, Value, kind};

use super::{MODULE, SCREEN};
use crate::known::{Name, field, menu};

/// A graph's path.
fn path(module: &str) -> String {
    format!("Sequence/{module}.ainb")
}

/// The display type with nothing in the menu's 3D view, as the game's
/// own graphs set it on leaving the menu: the detail panel stands where
/// Link would.
const NO_MODEL: i32 = 5;
/// A bool selector's input and children.
const INPUT: &str = "Input";
const YES: &str = "True";
const NO: &str = "False";

/// Writes our page's graph and wires it into the − menu.
pub fn write(builder: &mut ModBuilder) -> Result<()> {
    let read = |m: &Name| -> Result<Vec<u8>> { builder.read(&path(m.get())) };
    let key_items = read(menu::KEY_ITEMS_MODULE)?;
    let minus = read(menu::MINUS_MENU_MODULE)?;
    let to_main = read(menu::TO_MAIN_MODULE)?;
    let t = Templates {
        key_items: File::parse(&key_items)?,
        plus: File::parse(&read(menu::PLUS_MENU_MODULE)?)?,
        after: File::parse(&read(menu::AFTER_EVENT_MODULE)?)?,
    };
    let like = path(menu::KEY_ITEMS_MODULE.get());
    builder.add(&path(MODULE), &page(&t)?.to_bytes()?, &like)?;
    builder.write(&like, &key_items_leaves(&t, &key_items)?.to_bytes()?)?;
    let minus_path = path(menu::MINUS_MENU_MODULE.get());
    builder.write(&minus_path, &route(&minus)?.to_bytes()?)?;
    let to_main_path = path(menu::TO_MAIN_MODULE.get());
    builder.write(&to_main_path, &close_with_menu(&t, &to_main)?.to_bytes()?)
}

/// The game's graphs our nodes are copied from.
struct Templates {
    key_items: File,
    plus: File,
    after: File,
}

/// A graph being built from [`Templates`]' nodes.
struct Nodes<'a> {
    f: File,
    t: &'a Templates,
}

impl Nodes<'_> {
    /// A copy of `from`'s first node of class `class`.
    fn class(&mut self, from: &File, class: &Name) -> Result<usize> {
        let n = (from.find(class.get())).with_context(|| format!("no {class} to copy"))?;
        self.f.copy_node(from, n)
    }

    /// A copy of Key Items' first node of class `class`.
    fn key(&mut self, class: &Name) -> Result<usize> {
        let from = &self.t.key_items;
        let n = (from.find(class.get())).with_context(|| format!("no {class} to copy"))?;
        self.f.copy_node(from, n)
    }

    fn set_str(&mut self, node: usize, input: &Name, value: &str) -> Result<()> {
        self.f
            .set_input(node, input.get(), &Value::String(value.into()))
    }

    /// `children`, run together.
    fn together(&mut self, children: &[usize]) -> Result<usize> {
        let k = &self.t.key_items;
        let n = (k.find_kind(kind::SIMULTANEOUS)).context("no simultaneous node")?;
        let n = self.f.copy_node(k, n)?;
        self.f.set_root(n, false)?;
        self.children(n, children)
    }

    /// `children`, run in order, as Key Items' own entry.
    fn in_order(&mut self, children: &[usize]) -> Result<usize> {
        let k = &self.t.key_items;
        let root = k.root()?;
        ensure!(
            k.class(root)?.is_empty(),
            "Key Items starts at a {}",
            k.class(root)?
        );
        let n = self.f.copy_node(k, root)?;
        self.f.set_root(n, false)?;
        self.children(n, children)
    }

    fn children(&mut self, n: usize, children: &[usize]) -> Result<usize> {
        self.f.clear_children(n)?;
        for &c in children {
            self.f.add_child(n, "", c)?;
        }
        Ok(n)
    }

    /// `yes` while `source`'s bool `output` holds, else `no`.
    fn pick(&mut self, source: usize, output: &Name, yes: usize, no: usize) -> Result<usize> {
        let k = &self.t.key_items;
        let n = (k.find_kind(kind::BOOL_SELECTOR)).context("no bool selector")?;
        let n = self.f.copy_node(k, n)?;
        self.f.link(n, INPUT, source, output.get())?;
        self.f.set_child(n, YES, yes)?;
        self.f.set_child(n, NO, no)?;
        Ok(n)
    }

    /// Ends here and goes to `to`.
    fn end(&mut self, to: usize) -> Result<usize> {
        let n = self.key(menu::END)?;
        self.f.add_transition(n, None, to)?;
        Ok(n)
    }

    /// Leaves the module with `command`.
    fn state_end(&mut self, command: &Name) -> Result<usize> {
        let k = &self.t.key_items;
        let n = (k.find_kind(kind::STATE_END)).context("no state end")?;
        let n = self.f.copy_node(k, n)?;
        let command = Value::String(command.get().into());
        self.f
            .set_property(n, menu::TRANSITION_COMMAND.get(), &command)?;
        Ok(n)
    }

    fn sound(&mut self, key: &Name) -> Result<usize> {
        let n = self.key(menu::START_SOUND)?;
        self.set_str(n, menu::SCREEN_NAME, field::MENU_OVERLAY_00.get())?;
        self.set_str(n, menu::SLINK_KEY, key.get())?;
        Ok(n)
    }

    /// Plays our screen's `anim`, or with `class` [`menu::STOP_ANIM`]
    /// stops it at its start.
    fn anim(&mut self, class: &Name, anim: &Name) -> Result<usize> {
        let n = self.key(class)?;
        self.set_str(n, menu::SCREEN_NAME, SCREEN)?;
        self.set_str(n, menu::ANIMATION_NAME, anim.get())?;
        match class == menu::PLAY_ANIM {
            true => self
                .f
                .set_input(n, menu::IS_REVERSE.get(), &Value::Bool(false))?,
            false => self
                .f
                .set_input(n, field::FRAME.get(), &Value::Float(0.0))?,
        }
        Ok(n)
    }

    /// Closes and unloads our screen while it's open, else idles.
    fn unload_if_open(&mut self, closing: Option<usize>) -> Result<usize> {
        let after = &self.t.after;
        let unload = self.class(after, menu::CLOSE_UNLOAD_SCREEN)?;
        self.set_str(unload, menu::SCREEN_NAME, SCREEN)?;
        self.f
            .set_input(unload, menu::IS_DIRECT.get(), &Value::Bool(true))?;
        let open = match closing {
            Some(wait) => self.in_order(&[wait, unload])?,
            None => unload,
        };
        let idle = self.key(menu::DUMMY)?;
        let state = self.key(menu::SCREEN_STATE)?;
        self.set_str(state, menu::SCREEN_NAME, SCREEN)?;
        for (name, _) in self.f.children(state)? {
            let to = if name == menu::CLOSED.get() {
                idle
            } else {
                open
            };
            self.f.set_child(state, &name, to)?;
        }
        Ok(state)
    }
}

/// Our page's own graph.
fn page(t: &Templates) -> Result<File> {
    let mut n = Nodes {
        f: File::blank(&t.key_items, MODULE)?,
        t,
    };
    let mask = n.key(menu::CONTROLLER_MASK)?;
    let trig = n.key(menu::TRIG_CHECKER)?;
    let mask_out = menu::CONTROLLER_TRIG_MASK.get();
    n.f.link(trig, mask_out, mask, mask_out)?;
    let closable = n.key(menu::CLOSABLE)?;
    let idle = n.key(menu::DUMMY)?;

    let main_end = n.state_end(menu::MAIN)?;
    let to_main = n.end(main_end)?;
    let next_end = n.state_end(menu::NEXT)?;
    let sound = n.sound(menu::TAB_TO_RIGHT)?;
    let stop = n.anim(menu::STOP_ANIM, menu::IN_FROM_CHALLENGE)?;
    let fade = n.anim(menu::PLAY_ANIM, menu::IN_CHALLENGE)?;
    let out = n.together(&[sound, stop, fade])?;
    n.f.add_transition(out, None, next_end)?;
    let to_next = n.end(out)?;

    let zr = n.pick(trig, menu::TRIG_ZR, to_next, idle)?;
    let r = n.pick(trig, menu::TRIG_R, to_next, zr)?;
    let close = n.pick(closable, menu::IS_CLOSABLE, to_main, r)?;
    let minus = n.pick(trig, menu::TRIG_MINUS, close, r)?;
    let b = n.pick(trig, menu::TRIG_B, close, minus)?;
    let main = n.together(&[b])?;

    let open = n.key(menu::OPEN_SCREEN)?;
    n.set_str(open, menu::SCREEN_NAME, SCREEN)?;
    let mut enter = vec![open];
    for anim in [
        menu::IN_CHALLENGE,
        menu::DETAIL_IN,
        menu::GUIDE_IN,
        menu::DEMO_MESSAGE_IN,
    ] {
        enter.push(n.anim(menu::STOP_ANIM, anim)?);
    }
    enter.push(n.anim(menu::PLAY_ANIM, menu::IN_FROM_CHALLENGE)?);
    let overlay = n.key(menu::OVERLAY_MODULE)?;
    let preset = Value::Int(zootr_hook::ZNX_PRESET as i32);
    n.f.set_input(overlay, menu::PRESET.get(), &preset)?;
    enter.push(overlay);
    let env = n.key(menu::ENV_SET)?;
    n.set_str(env, menu::ENV_SET_NAME, menu::POUCH_ENV.get())?;
    enter.push(env);
    let enter = n.together(&enter)?;
    let display = n.key(menu::DISPLAY_TYPE)?;
    let show = Value::Int(NO_MODEL);
    n.f.set_input(display, menu::DISPLAY_TYPE_INPUT.get(), &show)?;

    let root = n.in_order(&[enter, display])?;
    n.f.add_transition(root, None, main)?;
    n.f.add_command(field::ROOT.get(), root)?;
    let overlay = format!("{}.ainb", menu::OVERLAY_MODULE.get());
    n.f.add_module(&overlay, menu::SEQUENCE.get())?;
    Ok(n.f)
}

/// The bool selector reading `trig`'s `output`.
fn selector(g: &Graph, trig: usize, output: &Name) -> Result<usize> {
    let reads = Link {
        node: trig,
        output: output.get().into(),
    };
    let found = g.nodes.iter().position(|n| {
        n.kind == NodeKind::Other(kind::BOOL_SELECTOR)
            && n.input(INPUT).is_some_and(|i| i.sources == [reads.clone()])
    });
    found.with_context(|| format!("no selector on {output}"))
}

/// Key Items with L and ZL leaving for our page, and its main loop
/// unloading our screen once our out-animation is done.
fn key_items_leaves(t: &Templates, data: &[u8]) -> Result<File> {
    let g = Graph::parse(data)?;
    let mut n = Nodes {
        f: t.key_items.clone(),
        t,
    };
    let f = &t.key_items;
    let trig = (f.find(menu::TRIG_CHECKER.get())).context("Key Items reads no buttons")?;
    let zr = selector(&g, trig, menu::TRIG_ZR)?;
    let after_zr = n.f.children(zr)?;
    let idle = (after_zr.iter().find(|(name, _)| name == NO))
        .context("ZR has no False")?
        .1 as usize;
    ensure!(
        f.class(idle)? == menu::DUMMY.get(),
        "ZR's False is a {}",
        f.class(idle)?
    );

    let is_ours = |i: usize| {
        g.nodes[i].name == menu::CLOSE_CONTENT_MODULE.get()
            && g.nodes[i].value(menu::IS_CLOSE_KEY_ITEMS_TO_LOG.get()) == Some(&Value::Bool(true))
    };
    let close = (0..g.nodes.len()).find(|&i| is_ours(i));
    let close = close.context("Key Items closes nothing for the Log")?;
    let close = n.f.copy_node(f, close)?;
    let sound = n.sound(menu::TAB_TO_LEFT)?;
    let load = n.class(&t.plus, menu::LOAD_SCREEN)?;
    n.set_str(load, menu::SCREEN_NAME, SCREEN)?;
    let leave = n.together(&[close, sound, load])?;
    let prev = n.state_end(menu::PREV)?;
    n.f.add_transition(leave, None, prev)?;
    let end = n.end(leave)?;
    let zl = n.pick(trig, menu::TRIG_ZL, end, idle)?;
    let l = n.pick(trig, menu::TRIG_L, end, zl)?;
    n.f.set_child(zr, NO, l)?;

    let b = selector(&g, trig, menu::TRIG_B)?;
    let holds_b = |i: &usize| {
        g.nodes[*i].kind == NodeKind::Other(kind::SIMULTANEOUS)
            && f.children(*i)
                .is_ok_and(|c| c.iter().any(|(_, to)| *to == b as i32))
    };
    let main = (0..g.nodes.len()).find(holds_b);
    let main = main.context("Key Items has no main loop")?;
    let wait = n.key(menu::WAIT_ANIM)?;
    n.set_str(wait, menu::SCREEN_NAME, SCREEN)?;
    n.set_str(wait, menu::ANIM_NAME, menu::IN_CHALLENGE.get())?;
    let unload = n.unload_if_open(Some(wait))?;
    n.f.add_child(main, "", unload)?;
    Ok(n.f)
}

/// The − menu with both Key Items nodes sending `Prev` to our page, which
/// leaves as Key Items does, its `Next` going to Key Items from the Log.
fn route(data: &[u8]) -> Result<File> {
    let g = Graph::parse(data)?;
    let mut f = File::parse(data)?;
    let key_items: Vec<usize> = (0..g.nodes.len())
        .filter(|&i| g.nodes[i].name == menu::KEY_ITEMS_MODULE.get())
        .collect();
    ensure!(key_items.len() == 2, "{} Key Items nodes", key_items.len());
    let from_log =
        |i: &&usize| g.nodes[**i].value(menu::IS_FROM_LOG.get()) == Some(&Value::Bool(true));
    let back = *key_items
        .iter()
        .find(from_log)
        .context("no Key Items from the Log")?;

    let source = f.clone();
    let page = f.copy_module(&source, key_items[0], MODULE)?;
    f.add_transition(page, Some(menu::NEXT.get()), back)?;
    for (command, to) in f.transitions(back)? {
        let command = command.context("Key Items leaves by a plain transition")?;
        if command != menu::NEXT.get() {
            f.add_transition(page, Some(&command), to)?;
        }
    }
    for &k in &key_items {
        let commands = f.transitions(k)?;
        ensure!(
            commands
                .iter()
                .all(|(c, _)| c.as_deref() != Some(menu::PREV.get())),
            "Key Items already leaves by Prev"
        );
        f.add_transition(k, Some(menu::PREV.get()), page)?;
    }
    f.add_module(&format!("{MODULE}.ainb"), menu::SEQUENCE.get())?;
    Ok(f)
}

/// The step closing the menu with its header also unloads our screen.
fn close_with_menu(t: &Templates, data: &[u8]) -> Result<File> {
    let g = Graph::parse(data)?;
    let f = File::parse(data)?;
    let shows = |i: &usize| {
        g.nodes[*i].kind == NodeKind::Other(kind::SIMULTANEOUS)
            && f.children(*i).is_ok_and(|c| {
                c.iter()
                    .any(|(_, to)| g.nodes[*to as usize].name == menu::DISPLAY_TYPE.get())
            })
    };
    let steps: Vec<usize> = (0..g.nodes.len()).filter(shows).collect();
    let [step] = steps[..] else {
        anyhow::bail!("{} steps hide the 3D view", steps.len());
    };
    let mut n = Nodes { f, t };
    let unload = n.unload_if_open(None)?;
    n.f.add_child(step, "", unload)?;
    Ok(n.f)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The game's graphs, from the dev dump.
    fn game() -> Option<(Templates, [Vec<u8>; 3])> {
        let romfs = crate::game::dev_dump()?;
        let read = |m: &Name| romfs.read(&path(m.get())).unwrap();
        let key_items = read(menu::KEY_ITEMS_MODULE);
        let t = Templates {
            key_items: File::parse(&key_items).unwrap(),
            plus: File::parse(&read(menu::PLUS_MENU_MODULE)).unwrap(),
            after: File::parse(&read(menu::AFTER_EVENT_MODULE)).unwrap(),
        };
        let others = [read(menu::MINUS_MENU_MODULE), read(menu::TO_MAIN_MODULE)];
        let [minus, to_main] = others;
        Some((t, [key_items, minus, to_main]))
    }

    fn back(f: &File) -> Graph {
        Graph::parse(&f.to_bytes().unwrap()).unwrap()
    }

    #[test]
    fn our_page_opens_our_screen_and_leaves_by_the_three_commands() {
        let Some((t, _)) = game() else {
            return;
        };
        let f = page(&t).unwrap();
        let g = back(&f);
        let screens = (g.nodes.iter())
            .filter(|n| n.name == menu::OPEN_SCREEN.get())
            .map(|n| n.str(menu::SCREEN_NAME.get()));
        assert_eq!(screens.collect::<Vec<_>>(), [Some(SCREEN)]);
        let preset = g
            .nodes
            .iter()
            .find(|n| n.name == menu::OVERLAY_MODULE.get());
        assert_eq!(
            preset.unwrap().value(menu::PRESET.get()),
            Some(&Value::Int(zootr_hook::ZNX_PRESET as i32))
        );
        let mut ends: Vec<_> = (g.nodes.iter())
            .filter(|n| n.kind == NodeKind::Other(kind::STATE_END))
            .filter_map(|n| n.str(menu::TRANSITION_COMMAND.get()))
            .collect();
        ends.sort();
        assert_eq!(ends, [menu::MAIN.get(), menu::NEXT.get()]);
        assert_eq!(
            f.modules().unwrap(),
            [format!("{}.ainb", menu::OVERLAY_MODULE.get())]
        );
        assert_eq!(f.class(f.root().unwrap()).unwrap(), "");
    }

    #[test]
    fn key_items_leaves_by_l_and_zl_and_unloads_our_screen() {
        let Some((t, [key_items, ..])) = game() else {
            return;
        };
        let before = Graph::parse(&key_items).unwrap();
        let f = key_items_leaves(&t, &key_items).unwrap();
        let g = back(&f);
        let trig = f.find(menu::TRIG_CHECKER.get()).unwrap();
        for button in [menu::TRIG_L, menu::TRIG_ZL] {
            assert!(selector(&before, trig, button).is_err());
            selector(&g, trig, button).unwrap();
        }
        let prev = (g.nodes.iter())
            .filter(|n| n.str(menu::TRANSITION_COMMAND.get()) == Some(menu::PREV.get()));
        assert_eq!(prev.count(), 1);
        let ours = |g: &Graph, class: &Name| {
            (g.nodes.iter())
                .filter(|n| n.name == class.get() && n.str(menu::SCREEN_NAME.get()) == Some(SCREEN))
                .count()
        };
        for class in [
            menu::LOAD_SCREEN,
            menu::CLOSE_UNLOAD_SCREEN,
            menu::SCREEN_STATE,
        ] {
            assert_eq!(ours(&g, class), 1, "{class}");
        }
    }

    #[test]
    fn the_minus_menu_sends_prev_to_our_page_and_its_next_to_key_items() {
        let Some((_, [_, minus, _])) = game() else {
            return;
        };
        let f = route(&minus).unwrap();
        let page = f.find(MODULE).unwrap();
        let commands = |n: usize| -> Vec<Option<String>> {
            f.transitions(n)
                .unwrap()
                .into_iter()
                .map(|(c, _)| c)
                .collect()
        };
        let mut ours = commands(page);
        let back = (0..f.node_count()).find(|&n| {
            f.transitions(n).unwrap().iter().any(|(c, to)| {
                c.as_deref() == Some(menu::NEXT.get())
                    && f.class(*to)
                        .is_ok_and(|k| k == menu::KEY_ITEMS_MODULE.get())
            }) && n == page
        });
        assert!(back.is_some(), "our Next goes to Key Items");
        let mut theirs = commands(f.transitions(page).unwrap()[0].1);
        theirs.retain(|c| c.as_deref() != Some(menu::PREV.get()));
        ours.sort();
        theirs.sort();
        assert_eq!(ours, theirs, "our page leaves as Key Items does");
        let key_items =
            (0..f.node_count()).filter(|&n| f.class(n).unwrap() == menu::KEY_ITEMS_MODULE.get());
        for k in key_items {
            let to_page = f.transitions(k).unwrap();
            assert!(to_page.contains(&(Some(menu::PREV.get().into()), page)));
        }
        assert!(f.modules().unwrap().contains(&format!("{MODULE}.ainb")));
    }

    #[test]
    fn closing_the_menu_unloads_our_screen() {
        let Some((t, [_, _, to_main])) = game() else {
            return;
        };
        let g = back(&close_with_menu(&t, &to_main).unwrap());
        let unloads = (g.nodes.iter()).filter(|n| {
            n.name == menu::CLOSE_UNLOAD_SCREEN.get()
                && n.str(menu::SCREEN_NAME.get()) == Some(SCREEN)
        });
        assert_eq!(unloads.count(), 1);
    }
}
