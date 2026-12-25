//! Input samples and output records.

use crate::sketch::Sketch;
use crate::verdict::Verdict;

/// One input sample. Times are integer nanoseconds (ADR 5).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub series: u64,
    pub seq: u64,
    pub event_ns: i64,
    pub arrival_ns: i64,
    pub value: f64,
}

/// What an output record stands for. SPEC.md section 5.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordKind {
    /// One sample, possibly with the samples the sampling rung dropped before it.
    Sample,
    /// Consecutive identical values collapsed (dedup rung).
    Run,
    /// Exact count, sum, min and max plus a sketch of a window (summarise rung).
    Summary,
    /// Samples that the sampling rung dropped and no later kept record reported.
    Dropped,
    /// The series went silent past its deadline. Counts as one, carries no value.
    Missing,
}

impl RecordKind {
    pub fn name(self) -> &'static str {
        match self {
            RecordKind::Sample => "sample",
            RecordKind::Run => "run",
            RecordKind::Summary => "summary",
            RecordKind::Dropped => "dropped",
            RecordKind::Missing => "missing",
        }
    }
}

/// One output record. Every field is defined for every kind; SPEC.md section 5 says which
/// ones carry meaning for which kind. Fixed size, `Copy`, no heap data.
#[derive(Clone, Copy, Debug)]
pub struct Record {
    pub kind: RecordKind,
    /// Effective series id (`rep` of the received id, ADR 20).
    pub series: u64,
    pub first_seq: u64,
    pub last_seq: u64,
    pub first_event_ns: i64,
    pub last_event_ns: i64,
    pub first_arrival_ns: i64,
    pub last_arrival_ns: i64,
    /// Last value seen (NaN for missing and dropped records).
    pub value: f64,
    /// Samples this record stands for. Missing records count as one.
    pub count: u64,
    /// Sum, min and max over the finite values the record carries.
    pub sum: f64,
    pub min: f64,
    pub max: f64,
    /// Sketch of the finite values (summary records only; empty otherwise).
    pub sketch: Sketch,
    pub verdict: Verdict,
}

/// Receives output records. Implemented for any `FnMut(&Record)`.
pub trait Sink {
    fn record(&mut self, r: &Record);
}

impl<F: FnMut(&Record)> Sink for F {
    #[inline]
    fn record(&mut self, r: &Record) {
        self(r)
    }
}

/// A sink that stores every record. For tests and tools, not the hot path.
#[derive(Default, Debug)]
pub struct VecSink(pub Vec<Record>);

impl Sink for VecSink {
    fn record(&mut self, r: &Record) {
        self.0.push(*r);
    }
}
