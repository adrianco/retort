//! Bounded micro-batch ring between the hot path and the cold path (ADR 8).
//! When full, the oldest batch is dropped and counted; the hot path never blocks.

use std::collections::VecDeque;

pub struct BatchRing<T> {
    buf: VecDeque<T>,
    cap: usize,
    dropped: u64,
}

impl<T> BatchRing<T> {
    pub fn new(cap: usize) -> Self {
        let cap = cap.max(1);
        BatchRing { buf: VecDeque::with_capacity(cap), cap, dropped: 0 }
    }

    /// Push a batch. Returns true if an older batch was dropped to make room.
    pub fn push(&mut self, batch: T) -> bool {
        let dropped_one = self.buf.len() == self.cap;
        if dropped_one {
            self.buf.pop_front();
            self.dropped += 1;
        }
        self.buf.push_back(batch);
        dropped_one
    }

    pub fn drain(&mut self) -> Vec<T> {
        self.buf.drain(..).collect()
    }

    pub fn len(&self) -> usize {
        self.buf.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    /// Batches dropped because the ring was full.
    pub fn dropped(&self) -> u64 {
        self.dropped
    }
}
