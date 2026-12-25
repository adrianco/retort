//! A discrete-event queue over integer nanoseconds, ordered by `(time, sequence)` so that
//! events scheduled at the same instant run in the order they were scheduled (ADR 12).

use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Emit the next sample of signal `index` at this instant.
    Emit(usize),
}

#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub time: i64,
    pub seq: u64,
    pub kind: Kind,
}

impl PartialEq for Event {
    fn eq(&self, other: &Self) -> bool {
        (self.time, self.seq) == (other.time, other.seq)
    }
}
impl Eq for Event {}
impl PartialOrd for Event {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Event {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.time, self.seq).cmp(&(other.time, other.seq))
    }
}

#[derive(Default)]
pub struct Queue {
    heap: BinaryHeap<Reverse<Event>>,
    next_seq: u64,
}

impl Queue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn schedule(&mut self, time: i64, kind: Kind) {
        let seq = self.next_seq;
        self.next_seq += 1;
        self.heap.push(Reverse(Event { time, seq, kind }));
    }

    pub fn pop(&mut self) -> Option<Event> {
        self.heap.pop().map(|Reverse(e)| e)
    }

    pub fn is_empty(&self) -> bool {
        self.heap.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_pop_in_time_then_schedule_order() {
        let mut q = Queue::new();
        q.schedule(20, Kind::Emit(2));
        q.schedule(10, Kind::Emit(1));
        q.schedule(10, Kind::Emit(0));
        let order: Vec<(i64, Kind)> = std::iter::from_fn(|| q.pop()).map(|e| (e.time, e.kind)).collect();
        assert_eq!(order, vec![(10, Kind::Emit(1)), (10, Kind::Emit(0)), (20, Kind::Emit(2))]);
        assert!(q.is_empty());
    }
}
