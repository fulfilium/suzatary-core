//! THE AGENT'S `context` AT THE LIVE SHAPE: `agent::context` folds every line into the digest
//! and reads its view, so work done for each line that grows with the store costs the square of
//! the store. Two laws bound the call: its allocations grow with the store and not with its
//! square, and at the live shape an optimised build answers in under two seconds of one core.
//! The live shape here is `live_shape`'s size, each conversation one block in time with no
//! claims, verbs, acts or notes: a box's store of that size interleaves them, and is not
//! measured here.

use std::time::Duration;

use suzatary_secretary::secretary::live_shape::{self, Shape, Stores, Summaries};

/// `lines` lines over `conversations` conversations, the secretary's answers about 3 kB.
fn store(lines: usize, conversations: usize) -> Stores {
    Shape {
        lines,
        conversations,
        answer_bytes: 3_000,
        summaries: Summaries::Every,
    }
    .build()
}

/// One `context` call over `stores`, as the verb makes it.
fn answer(stores: &Stores) {
    let recollection = stores.recollection(16 * 1024);
    let answer = live_shape::context(&recollection);
    assert!(
        answer["memory"]
            .as_str()
            .is_some_and(|memory| memory.contains("derived:")),
        "{answer}"
    );
}

/// The CPU time this thread has run, which the kernel counts in nanoseconds: what other
/// processes and threads do on the machine does not add to it, as it adds to wall time.
fn cpu() -> Duration {
    let read = std::fs::read_to_string("/proc/thread-self/schedstat")
        .expect("Linux counts a thread's CPU time in /proc/thread-self/schedstat");
    let nanoseconds = read
        .split_whitespace()
        .next()
        .and_then(|first| first.parse().ok())
        .expect("its first field is the nanoseconds the thread ran");
    Duration::from_nanos(nanoseconds)
}

/// The least of three CPU times of one `context` call over `stores`.
fn context(stores: &Stores) -> Duration {
    (0..3)
        .map(|_| {
            let started = cpu();
            answer(stores);
            cpu().saturating_sub(started)
        })
        .min()
        .expect("three timings")
}

/// Each doubling of the lines, from 1,000 to 4,000, costs `context` less than 2.25 times the
/// allocations and less than 2.25 times their bytes; a square would cost four times. The law
/// counts allocations and not CPU time, because the count is the same on every machine and under
/// any load. CPU time is not: `/proc/thread-self/schedstat` can advance only at the scheduler's
/// tick, 4 ms at 250 Hz, which is most of the 1,000-line call in a debug build, and the larger
/// store leaves the cache, so its time grows faster than its work. A search that allocates
/// nothing is not counted.
#[test]
fn the_context_costs_what_the_store_holds_and_not_its_square() {
    let made = [1_000, 2_000, 4_000].map(|lines| {
        let stores = store(lines, lines / 125);
        let made = allocation_counter::measure(|| answer(&stores));
        (lines, made.count_total, made.bytes_total)
    });
    for ((fewer, count, bytes), (more, more_count, more_bytes)) in made.iter().zip(&made[1..]) {
        assert!(
            more_count * 4 < count * 9 && more_bytes * 4 < bytes * 9,
            "{fewer} lines made {count} allocations of {bytes} bytes, and {more} made \
             {more_count} of {more_bytes}"
        );
    }
}

/// The live shape, about 13,000 lines over 100 conversations under a summarised tree, costs
/// under two seconds of CPU in an optimised build.
#[test]
#[cfg_attr(
    debug_assertions,
    ignore = "a bound on the optimised build: cargo test --release -p suzatary-secretary --test all context_cost"
)]
fn the_context_at_the_live_shape_answers_in_two_seconds() {
    let took = context(&store(13_000, 100));
    assert!(took < Duration::from_secs(2), "{took:?} of CPU");
}
