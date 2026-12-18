use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use super::*;

#[test]
fn permit_gives_bytes_back() {
    let budget = MemoryBudget::new(100);
    let permit = budget.acquire(60);
    assert_eq!(budget.used(), 60);
    drop(permit);
    assert_eq!(budget.used(), 0);
}

#[test]
fn oversized_request_runs_alone() {
    let budget = MemoryBudget::new(100);
    // would block forever if it had to fit the limit
    let _permit = budget.acquire(500);
    assert_eq!(budget.used(), 500);
}

#[test]
fn waits_until_bytes_fit() {
    let budget = MemoryBudget::new(100);
    let done = AtomicBool::new(false);
    let first = budget.acquire(60);
    std::thread::scope(|s| {
        s.spawn(|| {
            let _second = budget.acquire(60);
            done.store(true, Ordering::SeqCst);
        });
        // a sleep can't prove it blocks, but without the check it would finish well within it
        std::thread::sleep(Duration::from_millis(50));
        assert!(!done.load(Ordering::SeqCst));
        drop(first);
    });
    assert!(done.load(Ordering::SeqCst));
}
