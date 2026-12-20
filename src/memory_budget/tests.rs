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

#[test]
fn try_acquire_takes_bytes_that_fit() {
    let budget = MemoryBudget::new(100);
    let _first = budget.acquire(60);
    let second = budget.try_acquire(40);
    assert!(second.is_some());
    assert_eq!(budget.used(), 100);
}

#[test]
fn try_acquire_refuses_without_waiting() {
    let budget = MemoryBudget::new(100);
    let _first = budget.acquire(60);
    assert!(budget.try_acquire(41).is_none());
    assert_eq!(budget.used(), 60);
}

fn cgroup_root(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("pineforge_cgroup_{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_cgroup(dir: &Path, max: &str, current: u64, inactive: u64) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join("memory.max"), format!("{max}\n")).unwrap();
    std::fs::write(dir.join("memory.current"), format!("{current}\n")).unwrap();
    std::fs::write(
        dir.join("memory.stat"),
        format!("anon 1\ninactive_file {inactive}\nactive_file 2\n"),
    )
    .unwrap();
}

#[test]
fn cgroup_limit_minus_usage_without_reclaimable_cache() {
    let root = cgroup_root("limit");
    write_cgroup(&root.join("app"), "1000", 600, 100);
    assert_eq!(cgroup_available(&root, "0::/app\n"), Some(500));
}

#[test]
fn unlimited_cgroup_gives_nothing() {
    let root = cgroup_root("unlimited");
    write_cgroup(&root.join("app"), "max", 600, 0);
    assert_eq!(cgroup_available(&root, "0::/app\n"), None);
}

#[test]
fn ancestor_limit_applies() {
    let root = cgroup_root("ancestor");
    write_cgroup(&root.join("slice"), "1000", 900, 0);
    write_cgroup(&root.join("slice/app"), "max", 300, 0);
    assert_eq!(cgroup_available(&root, "0::/slice/app\n"), Some(100));
}

#[test]
fn lowest_free_amount_wins() {
    let root = cgroup_root("lowest");
    write_cgroup(&root.join("slice"), "1000", 200, 0);
    write_cgroup(&root.join("slice/app"), "500", 100, 0);
    assert_eq!(cgroup_available(&root, "0::/slice/app\n"), Some(400));
}

#[test]
fn container_root_cgroup_is_read() {
    // Inside a cgroup namespace the process sits at "/", the root itself carries the limit
    let root = cgroup_root("namespace");
    write_cgroup(&root, "1000", 250, 0);
    assert_eq!(cgroup_available(&root, "0::/\n"), Some(750));
}

#[test]
fn cgroup_v1_is_skipped() {
    let root = cgroup_root("v1");
    write_cgroup(&root.join("app"), "1000", 0, 0);
    assert_eq!(
        cgroup_available(&root, "4:memory:/app\n1:name=systemd:/app\n"),
        None
    );
}

#[test]
fn usage_over_the_limit_gives_zero() {
    let root = cgroup_root("over");
    write_cgroup(&root.join("app"), "1000", 1200, 0);
    assert_eq!(cgroup_available(&root, "0::/app\n"), Some(0));
}
