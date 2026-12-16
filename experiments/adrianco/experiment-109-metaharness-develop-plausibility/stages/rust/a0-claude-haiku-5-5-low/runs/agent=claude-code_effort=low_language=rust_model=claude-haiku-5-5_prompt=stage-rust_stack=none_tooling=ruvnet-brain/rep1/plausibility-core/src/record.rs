//! Output records (SPEC section 7). A record is what the engine emits: one per
//! sample that passes straight through, one per run, summary or kept sample
//! under the ladder, and one per missing-update deadline.

use crate::sketch::Sketch;
use crate::verdict::{Action, Verdict};

/// Statistics of a summary window (rung 2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Summary {
    /// Number of finite values; sum, min, max and the sketch cover these only.
    pub finite: u64,
    /// Sum of finite values (IEEE binary64, left-to-right in arrival order).
    pub sum: f64,
    /// Smallest finite value, NaN when there are none.
    pub min: f64,
    /// Largest finite value, NaN when there are none.
    pub max: f64,
    pub sketch: Sketch,
}

/// One output record. `count` is the exact number of samples the record stands
/// for (`1 + suppressed`); `verdict.suppressed` saturates at `u32::MAX`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Record {
    pub series: u64,
    pub action: Action,
    pub rung: u8,
    /// Arrival time of the first represented sample. For a missing record, its deadline.
    pub first_ns: i64,
    /// Arrival time of the last represented sample. For a missing record, its deadline.
    pub last_ns: i64,
    pub count: u64,
    /// The last value represented (NaN when none).
    pub value: f64,
    /// Present for `Summarise` records only.
    pub summary: Option<Summary>,
    pub verdict: Verdict,
}

/// Receives records in emission order. Implemented for any `FnMut(&Record)`.
pub trait Sink {
    fn emit(&mut self, record: &Record);
}

impl<F: FnMut(&Record)> Sink for F {
    fn emit(&mut self, record: &Record) {
        self(record)
    }
}
