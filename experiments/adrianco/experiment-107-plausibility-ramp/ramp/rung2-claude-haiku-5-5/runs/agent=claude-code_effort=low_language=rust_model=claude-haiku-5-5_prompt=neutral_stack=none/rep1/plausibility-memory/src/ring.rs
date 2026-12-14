//! Bounded micro-batch ring between the hot path and the cold path (ADR 8).
//! When full, the oldest entry is dropped and counted.

use std::collections::VecDeque;

pub struct BoundedRing<T> {
    buf: VecDeque<T>,
    cap: usize,
    dropped: u64,
}

impl<T> BoundedRing<T> {
    pub fn new(cap: usize) -> Self {
        assert!(cap >= 1, "ring capacity must be at least 1");
        BoundedRing { buf: VecDeque::with_capacity(cap), cap, dropped: 0 }
    }

    /// Push one item, dropping the oldest if the ring is full.
    pub fn push(&mut self, item: T) {
        if self.buf.len() == self.cap {
            self.buf.pop_front();
            self.dropped += 1;
        }
        self.buf.push_back(item);
    }

    /// Remove up to `max` items, oldest first, as one micro-batch.
    pub fn take_batch(&mut self, max: usize) -> Vec<T> {
        let n = max.min(self.buf.len());
        self.buf.drain(..n).collect()
    }

    pub fn len(&self) -> usize {
        self.buf.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    /// Items dropped because the ring was full.
    pub fn dropped(&self) -> u64 {
        self.dropped
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oldest_is_dropped_and_counted() {
        let mut r = BoundedRing::new(3);
        for i in 0..5 {
            r.push(i);
        }
        assert_eq!(r.dropped(), 2);
        assert_eq!(r.take_batch(10), vec![2, 3, 4]);
        assert!(r.is_empty());
    }

    #[test]
    fn batches_are_bounded_and_ordered() {
        let mut r = BoundedRing::new(10);
        for i in 0..7 {
            r.push(i);
        }
        assert_eq!(r.take_batch(4), vec![0, 1, 2, 3]);
        assert_eq!(r.len(), 3);
        assert_eq!(r.take_batch(4), vec![4, 5, 6]);
        assert_eq!(r.dropped(), 0);
    }
}
