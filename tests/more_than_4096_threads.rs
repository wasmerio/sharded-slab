//! Wasmer fork: the default config must serve more than upstream's 4096
//! concurrently live threads (`tracing-subscriber`'s `Registry` uses it).
#![cfg(not(loom))]

use sharded_slab::Slab;
use std::sync::{Arc, Barrier};

#[test]
#[cfg(target_pointer_width = "64")]
fn default_slab_serves_more_than_4096_live_threads() {
    const THREADS: usize = 4096 + 512;
    let slab = Arc::new(Slab::<usize>::new());
    // Keep every thread alive until all have inserted, so no thread ID is reused.
    let barrier = Arc::new(Barrier::new(THREADS));
    let handles: Vec<_> = (0..THREADS)
        .map(|i| {
            let slab = slab.clone();
            let barrier = barrier.clone();
            std::thread::Builder::new()
                .stack_size(64 * 1024)
                .spawn(move || {
                    // Upstream panics here past 4096 threads; reach the
                    // barrier anyway so the other threads do not hang.
                    let inserted =
                        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| slab.insert(i)));
                    barrier.wait();
                    let key = match inserted {
                        Ok(key) => key.expect("slab must have room"),
                        Err(panic) => std::panic::resume_unwind(panic),
                    };
                    assert_eq!(slab.get(key).map(|v| *v), Some(i));
                    assert_eq!(slab.take(key), Some(i));
                })
                .expect("spawn test thread")
        })
        .collect();
    let failed = handles
        .into_iter()
        .map(|handle| handle.join())
        .filter(Result::is_err)
        .count();
    assert_eq!(failed, 0, "threads overflowed the slab's shards");
}
