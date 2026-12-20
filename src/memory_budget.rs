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

// Read from /proc/meminfo on Linux, elsewhere (or when it can't be read) a guess that fits most machines
fn available_memory() -> u64 {
    const FALLBACK: u64 = 4 << 30;
    let Ok(info) = std::fs::read_to_string("/proc/meminfo") else {
        return FALLBACK;
    };
    info.lines()
        .find_map(|line| line.strip_prefix("MemAvailable:"))
        .and_then(|rest| rest.trim().strip_suffix("kB"))
        .and_then(|kb| kb.trim().parse::<u64>().ok())
        .map_or(FALLBACK, |kb| kb * 1024)
}

#[cfg(test)]
mod tests;
