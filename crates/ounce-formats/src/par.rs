//! Work spread over every core, for the independent jobs a seed is made
//! of: blocks to encode, files to read and parse, files to compress.

use std::num::NonZero;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The most threads kept busy at once unless `ZOOTR_THREADS` says
/// otherwise: past it the work gains little and crowds the machine's
/// other jobs out.
const MOST: usize = 16;

/// How many helper threads are at work, across every call.
static HELPING: AtomicUsize = AtomicUsize::new(0);

/// A helper thread's place among the [`threads`] at work at once, given
/// back when it's dropped.
struct Place;

impl Place {
    /// As many of the free places as `want` asks for. The caller's own
    /// thread works too and needs none.
    fn take(want: usize) -> Vec<Self> {
        let most = threads() - 1;
        let mut got = 0;
        HELPING.update(Ordering::Relaxed, Ordering::Relaxed, |busy| {
            got = want.min(most.saturating_sub(busy));
            busy + got
        });
        (0..got).map(|_| Self).collect()
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        HELPING.fetch_sub(1, Ordering::Relaxed);
    }
}

/// `f` over each of `items` on every thread free to help, the results
/// in `items`' order. Each thread, the caller's too, takes the next
/// handful of items as it finishes one, so a few slow items don't hold
/// the rest. A call made from inside another shares the same threads: with
/// none free it runs on its caller's alone. A panic in `f` panics here.
pub fn par_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    par_few(items, usize::MAX, f)
}

/// [`par_map`] with no more than `most` of `items` in work at once, for
/// work that holds much memory an item. The threads it leaves free help
/// the calls made from inside it.
pub fn par_few<T: Sync, R: Send>(items: &[T], most: usize, f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let places = Place::take(items.len().min(most).saturating_sub(1));
    if places.is_empty() {
        return items.iter().map(f).collect();
    }
    let handful = (items.len() / (8 * (places.len() + 1))).max(1);
    let next = AtomicUsize::new(0);
    let work = || {
        let mut done = Vec::new();
        loop {
            let from = next.fetch_add(handful, Ordering::Relaxed);
            let Some(some) = items.get(from..).filter(|rest| !rest.is_empty()) else {
                break done;
            };
            let some = &some[..handful.min(some.len())];
            done.push((from, some.iter().map(&f).collect::<Vec<R>>()));
        }
    };
    let mut done: Vec<(usize, Vec<R>)> = std::thread::scope(|scope| {
        let helpers: Vec<_> = (places.into_iter())
            .map(|place| {
                scope.spawn(|| {
                    // Its place is free again as soon as its work is done.
                    let _place = place;
                    work()
                })
            })
            .collect();
        let mine = work();
        (helpers.into_iter())
            .flat_map(|w| w.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .chain(mine)
            .collect()
    });
    done.sort_unstable_by_key(|(from, _)| *from);
    done.into_iter().flat_map(|(_, some)| some).collect()
}

/// `a` and `b`, at once when a thread is free to help: `a` on it, `b` on
/// the caller's. With none free, `a` then `b` on the caller's alone. A
/// panic in either panics here.
pub fn par_join<A: Send, B>(a: impl FnOnce() -> A + Send, b: impl FnOnce() -> B) -> (A, B) {
    let Some(place) = Place::take(1).pop() else {
        return (a(), b());
    };
    std::thread::scope(|scope| {
        let helper = scope.spawn(move || {
            let _place = place;
            a()
        });
        let b = b();
        match helper.join() {
            Ok(a) => (a, b),
            Err(panic) => std::panic::resume_unwind(panic),
        }
    })
}

/// [`par_map`] over a few of `items` per core at a time, each item with
/// its result, so only one batch of results is held at once: for results
/// much bigger than their items, like parsed files.
pub fn par_batches<T: Sync, R: Send>(
    items: Vec<T>,
    f: impl Fn(&T) -> R + Sync,
) -> impl Iterator<Item = (T, R)> {
    let batch = 2 * threads();
    let mut items = items.into_iter();
    std::iter::from_fn(move || {
        let chunk: Vec<T> = items.by_ref().take(batch).collect();
        (!chunk.is_empty()).then(|| {
            let done = par_map(&chunk, &f);
            chunk.into_iter().zip(done)
        })
    })
    .flatten()
}

/// How many threads the parallel helpers keep busy at once, across every
/// call: one per core, up to [`MOST`], or `ZOOTR_THREADS` when it's set.
pub fn threads() -> usize {
    static THREADS: OnceLock<usize> = OnceLock::new();
    *THREADS.get_or_init(|| {
        let cores = std::thread::available_parallelism().map_or(1, NonZero::get);
        let asked = std::env::var("ZOOTR_THREADS").ok();
        let asked = asked.and_then(|n| n.parse::<usize>().ok());
        asked.unwrap_or(cores.min(MOST)).max(1)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_come_back_in_order() {
        let items: Vec<u32> = (0..1000).collect();
        assert_eq!(
            par_map(&items, |n| n * 2),
            (0..1000).map(|n| n * 2).collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_call_inside_another_keeps_its_order_and_the_thread_limit() {
        let rows: Vec<u32> = (0..40).collect();
        let cells: Vec<u32> = (0..300).collect();
        let got = par_map(&rows, |row| {
            par_map(&cells, |cell| {
                assert!(HELPING.load(Ordering::Relaxed) < threads().max(2));
                row * 1000 + cell
            })
        });
        let want: Vec<Vec<u32>> = (rows.iter())
            .map(|row| cells.iter().map(|cell| row * 1000 + cell).collect())
            .collect();
        assert_eq!(got, want);
    }

    #[test]
    fn a_panic_in_the_work_reaches_the_caller() {
        let items: Vec<u32> = (0..64).collect();
        let fell = std::panic::catch_unwind(|| par_map(&items, |n| assert!(*n != 40, "forty")));
        assert!(fell.is_err());
    }

    #[test]
    fn a_join_gives_both_results_and_passes_on_a_panic() {
        /// A sum by halves, each pair of halves joined.
        fn sum(of: &[u64]) -> u64 {
            match of {
                [] => 0,
                [one] => *one,
                _ => {
                    let (a, b) = of.split_at(of.len() / 2);
                    let (a, b) = par_join(|| sum(a), || sum(b));
                    a + b
                }
            }
        }
        let numbers: Vec<u64> = (1..=2000).collect();
        assert_eq!(sum(&numbers), 2000 * 2001 / 2);
        assert_eq!(par_join(|| "one", || 2), ("one", 2));
        let fell = std::panic::catch_unwind(|| par_join(|| panic!("the first"), || 2));
        assert!(fell.is_err());
        let fell = std::panic::catch_unwind(|| par_join(|| 1, || panic!("the second")));
        assert!(fell.is_err());
    }

    #[test]
    fn batches_pair_each_item_with_its_result_in_order() {
        let items: Vec<u32> = (0..1000).collect();
        let got: Vec<(u32, u32)> = par_batches(items, |n| n * 2).collect();
        assert_eq!(got, (0..1000).map(|n| (n, n * 2)).collect::<Vec<_>>());
    }

    #[test]
    fn a_few_at_once_keeps_no_more_in_work_and_the_order() {
        let items: Vec<u32> = (0..24).collect();
        let (busy, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let got = par_few(&items, 2, |n| {
            most.fetch_max(busy.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(2));
            busy.fetch_sub(1, Ordering::SeqCst);
            n * 2
        });
        assert_eq!(got, (0..24).map(|n| n * 2).collect::<Vec<_>>());
        assert!(most.load(Ordering::SeqCst) <= 2);
    }

    #[test]
    fn no_items_no_results() {
        assert!(par_map(&[] as &[u8], |n| *n).is_empty());
    }
}
