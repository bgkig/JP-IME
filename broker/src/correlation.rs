//! Request/response correlation table for the async broker.
//!
//! The broker multiplexes many in-flight requests over a single duplex pipe.
//! Each outbound `Request` gets a monotonically increasing `request_id`; the
//! engine echoes it on the `Response`. This table maps ids back to the waiting
//! client channel. Kept as its own module so it can be unit-tested without any
//! Windows transport.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

// Phase 2 wires this into the async event loop; for now it is exercised only by
// unit tests, so silence the dead-code lint without deleting verified logic.
#[allow(dead_code)]
#[derive(Default)]
pub struct Correlator<T> {
    next_id: AtomicU64,
    pending: HashMap<u64, T>,
}

#[allow(dead_code)]
impl<T> Correlator<T> {
    pub fn new() -> Self {
        Correlator { next_id: AtomicU64::new(1), pending: HashMap::new() }
    }

    /// Allocate a fresh request id and stash the waiter `slot`.
    pub fn register(&mut self, slot: T) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.pending.insert(id, slot);
        id
    }

    /// Resolve an incoming response by id, returning the waiter if present.
    pub fn take(&mut self, id: u64) -> Option<T> {
        self.pending.remove(&id)
    }

    pub fn in_flight(&self) -> usize {
        self.pending.len()
    }

    /// Drain all waiters (used on engine crash to fail in-flight requests fast
    /// so the TIP can fall back to the classic engine within the 200 ms SLA).
    pub fn drain(&mut self) -> Vec<T> {
        self.pending.drain().map(|(_, v)| v).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_monotonic() {
        let mut c: Correlator<&str> = Correlator::new();
        let a = c.register("a");
        let b = c.register("b");
        assert!(b > a);
        assert_eq!(c.in_flight(), 2);
    }

    #[test]
    fn take_resolves_and_removes() {
        let mut c: Correlator<i32> = Correlator::new();
        let id = c.register(99);
        assert_eq!(c.take(id), Some(99));
        assert_eq!(c.take(id), None);
        assert_eq!(c.in_flight(), 0);
    }

    #[test]
    fn drain_fails_all_inflight() {
        let mut c: Correlator<i32> = Correlator::new();
        c.register(1);
        c.register(2);
        let drained = c.drain();
        assert_eq!(drained.len(), 2);
        assert_eq!(c.in_flight(), 0);
    }
}
