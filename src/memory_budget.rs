use std::fs;
use std::path::Path;
use std::sync::{Condvar, Mutex};

// Caps the memory taken by images processed at once
// Thread count alone isn't enough, a few high resolution images can use up the available memory
pub struct MemoryBudget {
    limit: u64,
    used: Mutex<u64>,
    freed: Condvar,
}

// Gives its bytes back when dropped, so an early return or an error can't leak them
pub struct Permit<'a> {
    budget: &'a MemoryBudget,
    bytes: u64,
}

impl MemoryBudget {
    pub fn new(limit: u64) -> Self {
        Self {
            limit,
            used: Mutex::new(0),
            freed: Condvar::new(),
        }
    }

    // Half of what's available, the estimates are rough and other programs need memory too
    // The process's own memory is taken off once here, the per image estimates leave it out
    pub fn from_available_memory() -> Self {
        Self::new((available_memory() / 2).saturating_sub(PROCESS_OVERHEAD))
    }

    // Blocks until the bytes fit
    pub fn acquire(&self, bytes: u64) -> Permit<'_> {
        let mut used = self.used.lock().unwrap();
        // An image larger than the whole budget still runs, alone, instead of waiting forever
        while *used > 0 && *used + bytes > self.limit {
            used = self.freed.wait(used).unwrap();
        }
        *used += bytes;
        Permit {
            budget: self,
            bytes,
        }
    }

    // Takes the bytes only if they fit right now, for work that can also run later under an existing permit
    pub fn try_acquire(&self, bytes: u64) -> Option<Permit<'_>> {
        let mut used = self.used.lock().unwrap();
        if *used + bytes > self.limit {
            return None;
        }
        *used += bytes;
        Some(Permit {
            budget: self,
            bytes,
        })
    }

    #[cfg(test)]
    fn used(&self) -> u64 {
        *self.used.lock().unwrap()
    }
}

impl Drop for Permit<'_> {
    fn drop(&mut self) {
        *self.budget.used.lock().unwrap() -= self.bytes;
        // Every waiter checks again, a small image may fit where a large one doesn't
        self.budget.freed.notify_all();
    }
}

// The binary, thread stacks and small buffers, measured at 4 to 10 MiB with a tiny image
const PROCESS_OVERHEAD: u64 = 16 << 20;

// The lower of the machine's and the cgroup's free memory, a container or systemd limit is invisible in /proc/meminfo
// Elsewhere, or when nothing can be read, a guess that fits most machines
fn available_memory() -> u64 {
    const FALLBACK: u64 = 4 << 30;
    let host = host_available().unwrap_or(FALLBACK);
    let cgroup = fs::read_to_string("/proc/self/cgroup")
        .ok()
        .and_then(|own| cgroup_available(Path::new("/sys/fs/cgroup"), &own));
    cgroup.map_or(host, |c| c.min(host))
}

fn host_available() -> Option<u64> {
    let info = fs::read_to_string("/proc/meminfo").ok()?;
    info.lines()
        .find_map(|line| line.strip_prefix("MemAvailable:"))
        .and_then(|rest| rest.trim().strip_suffix("kB"))
        .and_then(|kb| kb.trim().parse::<u64>().ok())
        .map(|kb| kb * 1024)
}

// cgroup v2 lists its single hierarchy as "0::<path>", v1 has no such line and is skipped
// A limit on any ancestor applies too, so the lowest free amount on the way to the root wins
fn cgroup_available(root: &Path, own: &str) -> Option<u64> {
    let path = own.lines().find_map(|line| line.strip_prefix("0::"))?;
    let mut dir = root.join(path.trim_start_matches('/'));
    let mut lowest: Option<u64> = None;
    loop {
        if let Some(free) = cgroup_free(&dir) {
            lowest = Some(lowest.map_or(free, |l| l.min(free)));
        }
        if dir == root || !dir.pop() {
            return lowest;
        }
    }
}

// None when the cgroup has no limit, memory.max then reads "max"
fn cgroup_free(dir: &Path) -> Option<u64> {
    let read = |name: &str| fs::read_to_string(dir.join(name)).ok();
    let max = read("memory.max")?.trim().parse::<u64>().ok()?;
    let current = read("memory.current")?.trim().parse::<u64>().ok()?;
    // Inactive page cache is reclaimed before the limit is hit, so it doesn't count as used
    let inactive = read("memory.stat")
        .and_then(|stat| {
            stat.lines()
                .find_map(|line| line.strip_prefix("inactive_file "))
                .and_then(|v| v.trim().parse::<u64>().ok())
        })
        .unwrap_or(0);
    Some(max.saturating_sub(current.saturating_sub(inactive)))
}

#[cfg(test)]
mod tests;
