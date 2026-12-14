//! Per-series state and the bounded, deterministic series table
//! (SPEC.md §6; ADR 7).
//!
//! Fixed-capacity open-addressing table sized at construction. Slot placement
//! uses the SplitMix64 finaliser (SPEC.md §6.2) with linear probing; iteration
//! order is ascending slot index, which is part of the observable contract.

use crate::config::NO_TIME;

pub const SKETCH_BUCKETS: usize = 64;

/// Open dedup run (SPEC.md §5.3).
#[derive(Debug, Clone, Copy)]
pub struct RunState {
    pub value_bits: u64,
    pub count: u32,
    pub first_event_ns: i64,
    pub last_event_ns: i64,
    pub first_arrival_ns: i64,
    pub last_arrival_ns: i64,
    pub flags: u16,
    pub last_lag_ms: u32,
}

/// Open window summary (SPEC.md §5.4).
#[derive(Debug, Clone, Copy)]
pub struct SummaryState {
    pub count: u32,
    pub sum: f64,
    pub min: f64,
    pub max: f64,
    pub last: f64,
    pub first_arrival_ns: i64,
    pub last_arrival_ns: i64,
    pub window_start_ns: i64,
    pub window_end_ns: i64,
    pub flags: u16,
    pub last_lag_ms: u32,
    pub sketch: [u32; SKETCH_BUCKETS],
}

impl SummaryState {
    pub fn new(window_start_ns: i64, window_end_ns: i64) -> SummaryState {
        SummaryState {
            count: 0,
            sum: 0.0,
            min: f64::INFINITY,
            max: f64::NEG_INFINITY,
            last: 0.0,
            first_arrival_ns: NO_TIME,
            last_arrival_ns: NO_TIME,
            window_start_ns,
            window_end_ns,
            flags: 0,
            last_lag_ms: 0,
            sketch: [0; SKETCH_BUCKETS],
        }
    }
}

/// Fixed per-series state (SPEC.md §6.1). No heap allocation.
#[derive(Debug, Clone)]
pub struct SeriesState {
    pub window_index: i64,
    pub window_count: u32,
    pub rung: u8,
    pub sample_counter: u64,
    pub pending_suppressed: u32,
    pub last_event_time_ns: i64,
    pub last_arrival_ns: i64,
    pub seq_seen: bool,
    pub last_seq: u64,
    pub has_value: bool,
    pub last_value: f64,
    pub interval_ewma_ns: i64,
    pub deadline_ns: i64,
    pub open_run: Option<RunState>,
    pub open_summary: Option<SummaryState>,
    pub initialised: bool,
}

impl SeriesState {
    fn new() -> SeriesState {
        SeriesState {
            window_index: NO_TIME,
            window_count: 0,
            rung: 0,
            sample_counter: 0,
            pending_suppressed: 0,
            last_event_time_ns: NO_TIME,
            last_arrival_ns: NO_TIME,
            seq_seen: false,
            last_seq: 0,
            has_value: false,
            last_value: 0.0,
            interval_ewma_ns: 0,
            deadline_ns: NO_TIME,
            open_run: None,
            open_summary: None,
            initialised: false,
        }
    }
}

/// The SplitMix64 finaliser used as the slot hash (SPEC.md §6.2). Kept
/// identical in `go/core` and `plausibility-spec` (this crate may not depend
/// on anything else, ADR 10).
#[inline]
pub fn splitmix64_final(x: u64) -> u64 {
    let mut z = x.wrapping_add(0x9E3779B97F4A7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
    z ^ (z >> 31)
}

#[derive(Debug, Clone)]
pub struct Slot {
    pub occupied: bool,
    pub series_id: u64,
    pub state: SeriesState,
}

/// Outcome of a lookup-or-insert (SPEC.md §6.2, §6.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lookup {
    Found(usize),
    Inserted(usize),
    /// Table is full: the sample passes through UNCHECKED (ADR 7).
    Rejected,
}

/// Bounded open-addressing series table (SPEC.md §6.2).
#[derive(Debug, Clone)]
pub struct SeriesTable {
    pub slots: Vec<Slot>,
    pub len: usize,
    pub max_series: usize,
}

impl SeriesTable {
    pub fn new(max_series: usize) -> SeriesTable {
        let slots = (0..max_series)
            .map(|_| Slot {
                occupied: false,
                series_id: 0,
                state: SeriesState::new(),
            })
            .collect();
        SeriesTable {
            slots,
            len: 0,
            max_series,
        }
    }

    #[inline]
    fn start_slot(&self, series_id: u64) -> usize {
        if self.slots.is_empty() {
            0
        } else {
            (splitmix64_final(series_id) as usize) % self.slots.len()
        }
    }

    /// Find the slot index holding `series_id`, or None.
    pub fn find(&self, series_id: u64) -> Option<usize> {
        if self.slots.is_empty() {
            return None;
        }
        let mut i = self.start_slot(series_id);
        for _ in 0..self.slots.len() {
            let slot = &self.slots[i];
            if !slot.occupied {
                return None;
            }
            if slot.series_id == series_id {
                return Some(i);
            }
            i = (i + 1) % self.slots.len();
        }
        None
    }

    /// Look up `series_id`, inserting fresh state (with `init_ewma`) if absent
    /// and space allows. Returns [`Lookup::Rejected`] when the table is full.
    pub fn get_or_insert(&mut self, series_id: u64, init_ewma: i64) -> Lookup {
        if let Some(idx) = self.find(series_id) {
            return Lookup::Found(idx);
        }
        if self.slots.is_empty() || self.len >= self.max_series {
            return Lookup::Rejected;
        }
        let mut i = self.start_slot(series_id);
        for _ in 0..self.slots.len() {
            if !self.slots[i].occupied {
                self.slots[i].occupied = true;
                self.slots[i].series_id = series_id;
                let mut st = SeriesState::new();
                st.interval_ewma_ns = init_ewma;
                self.slots[i].state = st;
                self.len += 1;
                return Lookup::Inserted(i);
            }
            i = (i + 1) % self.slots.len();
        }
        Lookup::Rejected
    }

    /// Iterate live slots in ascending slot index (observable contract).
    pub fn iter_live(&self) -> LiveIter<'_> {
        LiveIter {
            slots: &self.slots,
            idx: 0,
        }
    }
}

/// Iterator over live slots (immutable), ascending slot index.
pub struct LiveIter<'a> {
    slots: &'a [Slot],
    idx: usize,
}

impl<'a> Iterator for LiveIter<'a> {
    type Item = (usize, &'a Slot);
    fn next(&mut self) -> Option<(usize, &'a Slot)> {
        while self.idx < self.slots.len() {
            let i = self.idx;
            self.idx += 1;
            if self.slots[i].occupied {
                return Some((i, &self.slots[i]));
            }
        }
        None
    }
}

/// Bucket index for the summary sketch (SPEC.md §5.5). None for NaN.
#[inline]
pub fn sketch_bucket(x: f64) -> Option<usize> {
    if x.is_nan() {
        return None;
    }
    let bits = x.to_bits();
    let sign = (bits >> 63) as usize;
    let mag = bits & 0x7FFF_FFFF_FFFF_FFFF;
    let top5 = (mag >> 58) as usize; // 0..=31
    Some(sign * 32 + top5)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_and_find() {
        let mut t = SeriesTable::new(8);
        let r = t.get_or_insert(100, 1000);
        assert!(matches!(r, Lookup::Inserted(_)));
        let idx = match r {
            Lookup::Inserted(i) => i,
            _ => unreachable!(),
        };
        assert_eq!(t.slots[idx].state.interval_ewma_ns, 1000);
        assert_eq!(t.find(100), Some(idx));
        assert_eq!(t.get_or_insert(100, 999), Lookup::Found(idx));
        // existing series keeps its ewma
        assert_eq!(t.slots[idx].state.interval_ewma_ns, 1000);
        assert_eq!(t.len, 1);
    }

    #[test]
    fn rejects_when_full() {
        let mut t = SeriesTable::new(2);
        assert!(matches!(t.get_or_insert(1, 0), Lookup::Inserted(_)));
        assert!(matches!(t.get_or_insert(2, 0), Lookup::Inserted(_)));
        assert_eq!(t.get_or_insert(3, 0), Lookup::Rejected);
        // existing still found
        assert!(t.find(1).is_some());
        assert_eq!(t.len, 2);
    }

    #[test]
    fn linear_probing_no_collision_loss() {
        // insert many keys; all must be findable
        let mut t = SeriesTable::new(64);
        for i in 0..64u64 {
            assert!(matches!(t.get_or_insert(i * 7919, 0), Lookup::Inserted(_)));
        }
        for i in 0..64u64 {
            assert!(t.find(i * 7919).is_some(), "missing {i}");
        }
        assert_eq!(t.len, 64);
        assert_eq!(t.get_or_insert(999, 0), Lookup::Rejected);
    }

    #[test]
    fn iteration_is_slot_order() {
        let mut t = SeriesTable::new(16);
        let mut inserted = Vec::new();
        for id in [5u64, 9, 2, 7] {
            if let Lookup::Inserted(i) = t.get_or_insert(id, 0) {
                inserted.push((i, id));
            }
        }
        let iterated: Vec<usize> = t.iter_live().map(|(i, _)| i).collect();
        let mut expected = inserted.iter().map(|(i, _)| *i).collect::<Vec<_>>();
        expected.sort();
        assert_eq!(iterated, expected);
    }

    #[test]
    fn sketch_buckets() {
        assert_eq!(sketch_bucket(f64::NAN), None);
        assert_eq!(sketch_bucket(0.0), Some(0));
        assert_eq!(sketch_bucket(-0.0), Some(32));
        // positive magnitudes map to 0..=31, negative to 32..=63
        for x in [1.0f64, 2.0, 1000.0, 1e-9, 1e9] {
            let b = sketch_bucket(x).unwrap();
            assert!((0..32).contains(&b), "pos {x} -> {b}");
        }
        for x in [-1.0f64, -2.0, -1000.0, -1e-9, -1e9] {
            let b = sketch_bucket(x).unwrap();
            assert!((32..64).contains(&b), "neg {x} -> {b}");
        }
    }

    #[test]
    fn splitmix_known() {
        // reference value for splitmix64 finaliser of 0
        assert_eq!(splitmix64_final(0), 0xE220A8397B1DCDAF);
    }
}
