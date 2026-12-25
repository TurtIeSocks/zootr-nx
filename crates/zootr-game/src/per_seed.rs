//! What a seed in the making keeps of its dump, for as long as the seed
//! takes and no longer. A cold seed asks for the same big things several
//! times over (every map parsed, every logic graph, every flow), from
//! parts of the code that know nothing of each other.
//! [`crate::per_dump::PerDump`] keeps the small answers for the process.
//! These are too big for that, so they're kept while a [`Hold`] lives and
//! dropped with it.

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, TryLockError};

use anyhow::Result;
use ounce_romfs::Romfs;

use crate::lock;

/// One thing a hold keeps.
#[derive(Default)]
enum Slot {
    /// Nobody asked yet.
    #[default]
    Unbuilt,
    Kept(Arc<dyn Any + Send + Sync>),
    /// [`take`] gave it up.
    Taken,
}

/// What one hold keeps, by its type.
type Kept = Mutex<HashMap<TypeId, Arc<Mutex<Slot>>>>;

/// What's kept for each romfs folder held, with the hold it's kept for.
static HELD: Mutex<Vec<(PathBuf, u64, Arc<Kept>)>> = Mutex::new(Vec::new());

/// The hold of a folder held for good: no [`Hold`] has its number.
const FOR_GOOD: u64 = u64::MAX;

/// Keeps what [`held`] and [`shared`] build for a romfs until it drops.
pub struct Hold(u64);

/// Hold `romfs` for the seed being made from it. With one already held
/// (two seeds made at once), this one keeps nothing of its own: its seed
/// reads what the other keeps for as long as that one lasts.
pub fn hold(romfs: &Romfs) -> Hold {
    hold_at(romfs.root())
}

fn hold_at(root: &Path) -> Hold {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let hold = Hold(NEXT.fetch_add(1, Ordering::Relaxed));
    let mut all = lock(&HELD);
    if !all.iter().any(|(held, ..)| held == root) {
        all.push((root.to_path_buf(), hold.0, Arc::default()));
    }
    hold
}

/// Holds `romfs` for the rest of the process, and [`take`] then hands out
/// what's kept without giving it up. For the tests' dev dump, which every
/// test reads alike: what a seed parses of it (every map, every flow), the
/// test binary parses once instead of once a seed.
#[cfg(any(test, feature = "fixture"))]
pub(crate) fn hold_for_good(romfs: &Romfs) {
    hold_for_good_at(romfs.root());
}

#[cfg(any(test, feature = "fixture"))]
fn hold_for_good_at(root: &Path) {
    let mut all = lock(&HELD);
    match all.iter_mut().find(|(held, ..)| held == root) {
        // A seed's hold already: what it kept lasts past it now.
        Some((_, id, _)) => *id = FOR_GOOD,
        None => all.push((root.to_path_buf(), FOR_GOOD, Arc::default())),
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        lock(&HELD).retain(|(_, id, _)| *id != self.0);
    }
}

/// The slot `root`'s hold keeps its `T` in, if it's held.
fn slot<T: 'static>(root: &Path) -> Option<Arc<Mutex<Slot>>> {
    let all = lock(&HELD);
    let (.., kept) = all.iter().find(|(held, ..)| held == root)?;
    Some(lock(kept).entry(TypeId::of::<T>()).or_default().clone())
}

fn as_its_type<T: Send + Sync + 'static>(kept: &Arc<dyn Any + Send + Sync>) -> Arc<T> {
    let kept = kept.clone().downcast();
    kept.unwrap_or_else(|_| unreachable!("kept under its own type"))
}

/// The `T` kept for `romfs`, built by `build` the first time a held seed
/// asks. `None` when no seed holds `romfs`, or once [`take`] gave its `T`
/// up: the caller then does without, a file at a time.
pub fn held<T: Send + Sync + 'static>(
    romfs: &Romfs,
    build: impl FnOnce() -> Result<T>,
) -> Result<Option<Arc<T>>> {
    held_at(romfs.root(), build)
}

fn held_at<T: Send + Sync + 'static>(
    root: &Path,
    build: impl FnOnce() -> Result<T>,
) -> Result<Option<Arc<T>>> {
    let Some(slot) = slot::<T>(root) else {
        return Ok(None);
    };
    // Locked through the build, so a thread asking for what another is
    // building waits for it. A build may ask for another type's, never
    // its own.
    let mut slot = lock(&slot);
    if let Slot::Unbuilt = *slot {
        *slot = Slot::Kept(Arc::new(build()?));
    }
    Ok(match &*slot {
        Slot::Kept(kept) => Some(as_its_type(kept)),
        _ => None,
    })
}

/// The `T` [`held`] built already, if it did. It builds none, and doesn't wait
/// for one being built: for a caller that needs a little of what a `T` holds.
pub fn built<T: Send + Sync + 'static>(romfs: &Romfs) -> Option<Arc<T>> {
    built_at(romfs.root())
}

fn built_at<T: Send + Sync + 'static>(root: &Path) -> Option<Arc<T>> {
    let slot = slot::<T>(root)?;
    let slot = match slot.try_lock() {
        Ok(slot) => slot,
        Err(TryLockError::Poisoned(slot)) => slot.into_inner(),
        Err(TryLockError::WouldBlock) => return None,
    };
    match &*slot {
        Slot::Kept(kept) => Some(as_its_type(kept)),
        _ => None,
    }
}

/// [`held`], else built for this caller alone.
pub fn shared<T: Send + Sync + 'static>(
    romfs: &Romfs,
    build: impl Fn() -> Result<T>,
) -> Result<Arc<T>> {
    shared_at(romfs.root(), build)
}

fn shared_at<T: Send + Sync + 'static>(
    root: &Path,
    build: impl Fn() -> Result<T>,
) -> Result<Arc<T>> {
    match held_at(root, &build)? {
        Some(found) => Ok(found),
        None => build().map(Arc::new),
    }
}

/// The `T` kept for `romfs`, given up: [`held`] finds none after this.
/// For the caller that changes it, so the last to want it.
pub fn take<T: Send + Sync + 'static>(romfs: &Romfs) -> Option<Arc<T>> {
    take_at(romfs.root())
}

fn take_at<T: Send + Sync + 'static>(root: &Path) -> Option<Arc<T>> {
    let for_good = (lock(&HELD).iter()).any(|(held, id, _)| held == root && *id == FOR_GOOD);
    let slot = slot::<T>(root)?;
    if for_good {
        return match &*lock(&slot) {
            Slot::Kept(kept) => Some(as_its_type(kept)),
            _ => None,
        };
    }
    let taken = std::mem::replace(&mut *lock(&slot), Slot::Taken);
    match taken {
        Slot::Kept(kept) => Some(as_its_type(&kept)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    #[test]
    fn kept_only_while_held_and_until_taken() {
        let root = Path::new("dump/per-seed");
        let builds = Cell::new(0u32);
        let build = || {
            builds.set(builds.get() + 1);
            Ok(builds.get())
        };
        // Nothing held: each caller builds its own.
        assert_eq!(held_at(root, build).unwrap(), None);
        assert_eq!(*shared_at(root, build).unwrap(), 1);
        assert_eq!(*shared_at(root, build).unwrap(), 2);
        let first = hold_at(root);
        assert_eq!(*shared_at(root, build).unwrap(), 3);
        assert_eq!(*held_at(root, build).unwrap().unwrap(), 3);
        // A second hold keeps nothing of its own, and ends nothing.
        drop(hold_at(root));
        assert_eq!(*shared_at(root, build).unwrap(), 3);
        // Another type is kept apart, another folder's not at all.
        assert_eq!(*shared_at(root, || Ok("graphs")).unwrap(), "graphs");
        assert_eq!(held_at(Path::new("dump/other"), build).unwrap(), None);
        assert_eq!(*take_at::<u32>(root).unwrap(), 3);
        assert_eq!(held_at(root, build).unwrap(), None);
        assert_eq!(*shared_at(root, build).unwrap(), 4, "built for one caller");
        assert_eq!(take_at::<u32>(root), None);
        drop(first);
        assert_eq!(held_at(root, || Ok("graphs")).unwrap(), None);
        // A failed build keeps nothing.
        let _hold = hold_at(root);
        assert!(built_at::<u32>(root).is_none(), "nobody asked yet");
        let fails = || {
            assert!(built_at::<u32>(root).is_none(), "still being built");
            anyhow::bail!("no")
        };
        assert!(held_at::<u32>(root, fails).is_err());
        assert_eq!(*shared_at(root, build).unwrap(), 5);
    }

    /// A folder held for good keeps what was built for it past the seed
    /// that built it, and past a take.
    #[test]
    fn held_for_good_outlasts_seeds_and_takes() {
        let root = Path::new("dump/per-seed-for-good");
        let seed = hold_at(root);
        assert_eq!(*shared_at(root, || Ok(1u32)).unwrap(), 1);
        hold_for_good_at(root);
        drop(seed);
        assert_eq!(*take_at::<u32>(root).unwrap(), 1);
        assert_eq!(*shared_at(root, || Ok(2u32)).unwrap(), 1, "still kept");
        drop(hold_at(root));
        assert_eq!(*held_at(root, || Ok(3u32)).unwrap().unwrap(), 1);
        // Built for good the first time it's asked, too.
        assert_eq!(*shared_at(root, || Ok("flows")).unwrap(), "flows");
        assert_eq!(*take_at::<&str>(root).unwrap(), "flows");
        assert_eq!(*shared_at(root, || Ok("again")).unwrap(), "flows");
    }

    /// A thread asking for what another is building waits for that one.
    #[test]
    fn two_askers_build_once() {
        let root = Path::new("dump/per-seed-twice");
        let _hold = hold_at(root);
        let builds = AtomicU64::new(0);
        let build = || {
            std::thread::sleep(std::time::Duration::from_millis(20));
            Ok(builds.fetch_add(1, Ordering::Relaxed))
        };
        let got: Vec<u64> = std::thread::scope(|s| {
            let asks: Vec<_> = (0..4).map(|_| s.spawn(|| shared_at(root, build))).collect();
            asks.into_iter()
                .map(|a| *a.join().unwrap().unwrap())
                .collect()
        });
        assert_eq!((got, builds.into_inner()), (vec![0; 4], 1));
    }
}
