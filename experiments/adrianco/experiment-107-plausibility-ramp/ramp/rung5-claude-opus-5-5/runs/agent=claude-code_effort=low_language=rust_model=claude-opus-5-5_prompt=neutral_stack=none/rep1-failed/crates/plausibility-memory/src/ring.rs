//! Bounded hand-off ring between hot and cold path (ADR 8): when full the
//! oldest batch is dropped and counted. Mutex-based here; the hot path only
//! pushes, never waits on the cold path's processing.
use std::collections::VecDeque;
use std::sync::Mutex;

pub struct BatchRing<T> { inner: Mutex<(VecDeque<Vec<T>>, u64)>, cap: usize }

impl<T> BatchRing<T> {
    pub fn new(cap: usize) -> Self { BatchRing { inner: Mutex::new((VecDeque::with_capacity(cap), 0)), cap: cap.max(1) } }
    pub fn push(&self, b: Vec<T>) {
        let mut g = self.inner.lock().unwrap();
        if g.0.len() == self.cap { g.0.pop_front(); g.1 += 1; }
        g.0.push_back(b);
    }
    pub fn pop(&self) -> Option<Vec<T>> { self.inner.lock().unwrap().0.pop_front() }
    pub fn dropped(&self) -> u64 { self.inner.lock().unwrap().1 }
}
