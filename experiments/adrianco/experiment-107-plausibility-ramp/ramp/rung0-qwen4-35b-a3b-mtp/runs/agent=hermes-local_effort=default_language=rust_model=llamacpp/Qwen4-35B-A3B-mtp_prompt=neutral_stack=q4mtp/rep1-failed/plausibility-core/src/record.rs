//! Output records emitted by the hot path (SPEC.md §5, §8, §9).
//!
//! A `Record` is a verdict plus a payload. All payloads are fixed-size so a
//! record can live in the pre-allocated pending slot without heap allocation
//! during `observe`. The summary sketch is a fixed `[u32; 64]`; corpus
//! serialisation turns non-zero buckets into `[bucket, count]` pairs.

use crate::series::SKETCH_BUCKETS;
use crate::verdict::Verdict;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordKind {
    Sample,
    Run,
    Summary,
    Missing,
}

impl RecordKind {
    pub fn name(self) -> &'static str {
        match self {
            RecordKind::Sample => "sample",
            RecordKind::Run => "run",
            RecordKind::Summary => "summary",
            RecordKind::Missing => "missing",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Payload {
    Sample {
        value: f64,
        event_time_ns: i64,
        arrival_time_ns: i64,
        seq: Option<u64>,
    },
    Run {
        value: f64,
        count: u32,
        first_event_ns: i64,
        last_event_ns: i64,
        first_arrival_ns: i64,
        last_arrival_ns: i64,
    },
    Summary {
        count: u32,
        sum: f64,
        min: f64,
        max: f64,
        last: f64,
        window_start_ns: i64,
        window_end_ns: i64,
        first_arrival_ns: i64,
        last_arrival_ns: i64,
        sketch: [u32; SKETCH_BUCKETS],
    },
    Missing {
        deadline_ns: i64,
    },
}

#[derive(Debug, Clone, Copy)]
pub struct Record {
    pub kind: RecordKind,
    pub series_id: u64,
    pub verdict: Verdict,
    pub payload: Payload,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::verdict::Verdict;

    #[test]
    fn record_is_copy_and_small() {
        // Records must be fixed-size (no heap) to live in the pending slot.
        let r = Record {
            kind: RecordKind::Summary,
            series_id: 1,
            verdict: Verdict::default(),
            payload: Payload::Summary {
                count: 3,
                sum: 6.0,
                min: 1.0,
                max: 3.0,
                last: 2.0,
                window_start_ns: 0,
                window_end_ns: 1,
                first_arrival_ns: 0,
                last_arrival_ns: 1,
                sketch: [0; SKETCH_BUCKETS],
            },
        };
        let c = r; // Copy
        assert_eq!(c.kind, RecordKind::Summary);
        assert!(std::mem::size_of::<Record>() < 1024);
    }
}
