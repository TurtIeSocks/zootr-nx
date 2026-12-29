//! Work spread over every core, for independent jobs: blocks to encode,
//! files to read and parse, files to compress.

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
        if HELPING.load(Ordering::Relaxed) >= most {
            return vec![];
        }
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
/// the rest. A call made from inside another, or beside it, shares the same
/// threads: with none free it begins on its caller's alone, and takes on
/// those that come free. A panic in `f` panics here.
pub fn par_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    par_few(items, usize::MAX, f)
}

/// [`par_map`] with no more than `most` of `items` in work at once, for
/// work that holds much memory an item. The threads it leaves free help
/// the calls made from inside it.
pub fn par_few<T: Sync, R: Send>(items: &[T], most: usize, f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let most = items.len().min(most).min(threads());
    if most < 2 {
        return items.iter().map(f).collect();
    }
    let handful = (items.len() / (8 * most)).max(1);
    let next = AtomicUsize::new(0);
    // The next handful's results, and where it starts: none past the last.
    let some = || {
        let from = next.fetch_add(handful, Ordering::Relaxed);
        let rest = items.get(from..).filter(|rest| !rest.is_empty())?;
        let some = &rest[..handful.min(rest.len())];
        Some((from, some.iter().map(&f).collect::<Vec<R>>()))
    };
    let left = || {
        let left = items.len().saturating_sub(next.load(Ordering::Relaxed));
        left.div_ceil(handful)
    };
    let mut done = shared(most, left, some);
    done.sort_unstable_by_key(|(from, _)| *from);
    done.into_iter().flat_map(|(_, some)| some).collect()
}

/// What `f` gives the first number under `tries` it gives anything for,
/// tried from 0 up. Threads free to help try the numbers after it at the
/// same time, so the answer is the one a lone thread finds, sooner. `f` is
/// asked past that number too, for nothing.
pub fn par_find<R: Send>(tries: usize, f: impl Fn(usize) -> Option<R> + Sync) -> Option<R> {
    let next = AtomicUsize::new(0);
    // The lowest number found so far: none past it is worth a try.
    let first = AtomicUsize::new(tries);
    let some = || {
        let at = next.fetch_add(1, Ordering::Relaxed);
        (at < first.load(Ordering::Relaxed)).then(|| {
            let found = f(at)?;
            first.fetch_min(at, Ordering::Relaxed);
            Some((at, found))
        })
    };
    let left = || (first.load(Ordering::Relaxed)).saturating_sub(next.load(Ordering::Relaxed));
    let done = shared(tries.min(threads()), left, some);
    let found = done.into_iter().flatten().min_by_key(|(at, _)| *at);
    found.map(|(_, found)| found)
}

/// Every piece `some` gives until it has none, in no order, on up to
/// `most` threads: the caller's, and those free to help. `left` counts
/// the pieces nobody has begun.
fn shared<P: Send>(
    most: usize,
    left: impl Fn() -> usize,
    some: impl Fn() -> Option<P> + Sync,
) -> Vec<P> {
    let some = &some;
    std::thread::scope(|scope| {
        let mut helpers = vec![];
        let mut mine = vec![];
        loop {
            // Asked again at each piece: another call may have had them all.
            let want = (most.saturating_sub(1 + helpers.len())).min(left().saturating_sub(1));
            if want > 0 {
                helpers.extend(Place::take(want).into_iter().map(|place| {
                    scope.spawn(move || {
                        // Its place is free again as soon as its work is done.
                        let _place = place;
                        std::iter::from_fn(some).collect::<Vec<_>>()
                    })
                }));
            }
            let Some(made) = some() else { break };
            mine.push(made);
        }
        (helpers.into_iter())
            .flat_map(|w| w.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .chain(mine)
            .collect()
    })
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
/// call: one per core, up to `MOST`, or `ZOOTR_THREADS` when it's set.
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

    /// Two calls at once: the one that found every thread taken isn't left
    /// on its caller's alone once the other is done.
    #[test]
    fn a_call_that_began_alone_gets_the_threads_that_come_free() {
        let taken = std::sync::Mutex::new(Place::take(usize::MAX));
        let me = std::thread::current().id();
        let helped = AtomicUsize::new(0);
        let items: Vec<u32> = (0..2000).collect();
        let got = par_map(&items, |n| {
            taken.lock().unwrap().clear();
            if std::thread::current().id() != me {
                helped.fetch_add(1, Ordering::Relaxed);
            } else if helped.load(Ordering::Relaxed) == 0 {
                std::thread::sleep(std::time::Duration::from_micros(200));
            }
            n * 2
        });
        assert_eq!(got, (0..2000).map(|n| n * 2).collect::<Vec<_>>());
        assert!(threads() == 1 || helped.load(Ordering::Relaxed) > 0);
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
    fn a_find_gives_the_first_number_even_when_a_later_one_is_quicker() {
        let slow_first = |n: usize| {
            if n == 20 {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            (n >= 20).then_some(n)
        };
        assert_eq!(par_find(1000, slow_first), Some(20));
        assert_eq!(par_find(20, slow_first), None);
        assert_eq!(par_find(0, slow_first), None);
        let inside = par_map(&[3, 40, 7], |&from| {
            par_find(50, |n| (n >= from).then_some(n))
        });
        assert_eq!(inside, [Some(3), Some(40), Some(7)]);
    }

    #[test]
    fn no_items_no_results() {
        assert!(par_map(&[] as &[u8], |n| *n).is_empty());
    }
}
