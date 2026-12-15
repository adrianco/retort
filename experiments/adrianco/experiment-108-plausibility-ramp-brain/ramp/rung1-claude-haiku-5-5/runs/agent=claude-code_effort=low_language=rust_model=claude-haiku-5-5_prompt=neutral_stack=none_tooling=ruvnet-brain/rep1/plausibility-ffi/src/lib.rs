//! C ABI over `plausibility-core` (ADR 3 / ADR 4 interop). Single and batch calls.
//!
//! Ownership: `plz_filter_new` returns an opaque handle released with `plz_filter_free`.
//! Input samples are read and output records are written into caller-owned buffers.
//! Every entry point catches panics and returns a negative status; the caller should
//! then pass its data through marked UNCHECKED (fail open, ADR 7). See `include/plausibility.h`.
#![allow(clippy::missing_safety_doc)]

use plausibility_core::{Config, Filter, Kind, Record, Sample, Verdict};
use std::panic::{catch_unwind, AssertUnwindSafe};

pub const PLZ_OK: i32 = 0;
pub const PLZ_ERR_NULL: i32 = -1;
pub const PLZ_ERR_CAPACITY: i32 = -2;
pub const PLZ_ERR_PANIC: i32 = -3;

/// Wire sample. Field order and sizes are part of the C ABI.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct PlzSample {
    pub series: u64,
    /// 0 gauge, 1 counter.
    pub kind: u8,
    pub value: f64,
    pub event_ns: i64,
    pub arrival_ns: i64,
    pub seq: u64,
}

/// Wire record: the 16-byte verdict (ADR 2, little-endian) plus identity and counts.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct PlzRecord {
    pub series: u64,
    pub verdict: [u8; 16],
    pub count: u64,
    pub sum: f64,
    pub min: f64,
    pub max: f64,
    pub last: f64,
    pub first_ns: i64,
    pub last_ns: i64,
}

impl PlzRecord {
    fn from_core(r: &Record) -> PlzRecord {
        PlzRecord {
            series: r.series,
            verdict: r.verdict.to_bytes(),
            count: r.count,
            sum: r.sum,
            min: r.min,
            max: r.max,
            last: r.last,
            first_ns: r.first_ns,
            last_ns: r.last_ns,
        }
    }

    fn zeroed() -> PlzRecord {
        PlzRecord::from_core(&Record {
            series: 0,
            verdict: Verdict {
                confidence: 0,
                action: 0,
                flags: 0,
                suppressed: 0,
                lag_ms: 0,
                format_version: 1,
                rung: 0,
                threshold_version: 0,
            },
            count: 0,
            sum: 0.0,
            min: 0.0,
            max: 0.0,
            last: 0.0,
            first_ns: 0,
            last_ns: 0,
        })
    }
}

fn sample_from(s: &PlzSample) -> Sample {
    Sample {
        series: s.series,
        kind: if s.kind == 1 { Kind::Counter } else { Kind::Gauge },
        value: s.value,
        event_ns: s.event_ns,
        arrival_ns: s.arrival_ns,
        seq: s.seq,
    }
}

/// Opaque handle.
pub struct PlzFilter {
    inner: Filter,
}

/// Create a filter with the SPEC.md default table, except `max_series`.
/// Returns null if `max_series` is zero or construction panics.
#[no_mangle]
pub extern "C" fn plz_filter_new(max_series: u64) -> *mut PlzFilter {
    if max_series == 0 {
        return std::ptr::null_mut();
    }
    let cfg = Config { max_series: max_series as usize, ..Config::default() };
    match catch_unwind(|| Box::new(PlzFilter { inner: Filter::new(cfg) })) {
        Ok(b) => Box::into_raw(b),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Release a handle from `plz_filter_new`. Null is ignored.
#[no_mangle]
pub unsafe extern "C" fn plz_filter_free(f: *mut PlzFilter) {
    if !f.is_null() {
        drop(Box::from_raw(f));
    }
}

/// Judge `n` samples in order. Each sample yields at most one record, so `out_cap` must be
/// at least `n`, otherwise `PLZ_ERR_CAPACITY` is returned and nothing is judged. Returns the
/// number of records written (absorbed samples write none) or a negative status.
#[no_mangle]
pub unsafe extern "C" fn plz_observe_batch(
    f: *mut PlzFilter,
    samples: *const PlzSample,
    n: usize,
    out: *mut PlzRecord,
    out_cap: usize,
) -> i64 {
    if f.is_null() || (n > 0 && (samples.is_null() || out.is_null())) {
        return PLZ_ERR_NULL as i64;
    }
    if out_cap < n {
        return PLZ_ERR_CAPACITY as i64;
    }
    let r = catch_unwind(AssertUnwindSafe(|| {
        let filter = &mut (*f).inner;
        let input = std::slice::from_raw_parts(samples, n);
        let output = std::slice::from_raw_parts_mut(out, out_cap);
        let mut written = 0usize;
        for s in input {
            if let Some(rec) = filter.observe(&sample_from(s)) {
                output[written] = PlzRecord::from_core(&rec);
                written += 1;
            }
        }
        written as i64
    }));
    r.unwrap_or(PLZ_ERR_PANIC as i64)
}

/// Advance stream time to `now_ns`, emitting MISSING records. Writes at most `out_cap`
/// records and returns the total produced. The state has advanced either way, so if the
/// return value exceeds `out_cap` the excess records are lost; size `out_cap` to the
/// number of live series.
#[no_mangle]
pub unsafe extern "C" fn plz_tick(f: *mut PlzFilter, now_ns: i64, out: *mut PlzRecord, out_cap: usize) -> i64 {
    if f.is_null() || (out_cap > 0 && out.is_null()) {
        return PLZ_ERR_NULL as i64;
    }
    let r = catch_unwind(AssertUnwindSafe(|| {
        let mut recs = Vec::new();
        (*f).inner.tick(now_ns, &mut recs);
        let n = recs.len().min(out_cap);
        for (i, rec) in recs.iter().take(n).enumerate() {
            *out.add(i) = PlzRecord::from_core(rec);
        }
        recs.len() as i64
    }));
    r.unwrap_or(PLZ_ERR_PANIC as i64)
}

/// Samples passed through unjudged because the series table was full.
#[no_mangle]
pub unsafe extern "C" fn plz_unchecked_samples(f: *const PlzFilter) -> u64 {
    if f.is_null() {
        0
    } else {
        (*f).inner.unchecked_samples()
    }
}

/// Size in bytes of the verdict field, for ABI checks by callers.
#[no_mangle]
pub extern "C" fn plz_verdict_size() -> usize {
    16
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(series: u64, t: i64, value: f64) -> PlzSample {
        PlzSample { series, kind: 0, value, event_ns: t, arrival_ns: t, seq: 0 }
    }

    #[test]
    fn batch_matches_core() {
        let samples: Vec<PlzSample> =
            (0..50).map(|i| s(i % 3, i as i64 * 1_000_000_000, i as f64)).collect();
        let mut out = vec![PlzRecord::zeroed(); samples.len()];
        let mut core = Filter::new(Config { max_series: 1000, ..Config::default() });
        let mut expected = Vec::new();
        for x in &samples {
            if let Some(r) = core.observe(&sample_from(x)) {
                expected.push(PlzRecord::from_core(&r));
            }
        }
        unsafe {
            let f = plz_filter_new(1000);
            let n = plz_observe_batch(f, samples.as_ptr(), samples.len(), out.as_mut_ptr(), out.len());
            assert_eq!(n as usize, expected.len());
            for (a, b) in out.iter().zip(expected.iter()) {
                assert_eq!(a.verdict, b.verdict);
                assert_eq!(a.series, b.series);
                assert_eq!(a.count, b.count);
                assert_eq!(a.sum.to_bits(), b.sum.to_bits());
            }
            plz_filter_free(f);
        }
    }

    #[test]
    fn rejects_bad_arguments() {
        unsafe {
            assert!(plz_filter_new(0).is_null());
            let f = plz_filter_new(10);
            let samples = [s(1, 0, 1.0), s(2, 0, 1.0)];
            let mut out = [PlzRecord::zeroed()];
            assert_eq!(plz_observe_batch(f, samples.as_ptr(), 2, out.as_mut_ptr(), 1), PLZ_ERR_CAPACITY as i64);
            assert_eq!(plz_observe_batch(std::ptr::null_mut(), samples.as_ptr(), 2, out.as_mut_ptr(), 2), PLZ_ERR_NULL as i64);
            plz_filter_free(f);
            plz_filter_free(std::ptr::null_mut());
        }
    }

    #[test]
    fn tick_reports_missing_and_sizes_match() {
        unsafe {
            assert_eq!(plz_verdict_size(), 16);
            let f = plz_filter_new(10);
            let samples = [s(7, 0, 1.0)];
            let mut out = vec![PlzRecord::zeroed(); 4];
            assert_eq!(plz_observe_batch(f, samples.as_ptr(), 1, out.as_mut_ptr(), 4), 1);
            assert_eq!(plz_tick(f, 60_000_000_000, out.as_mut_ptr(), 4), 1);
            let v = Verdict::from_bytes(&out[0].verdict);
            assert_ne!(v.flags & plausibility_core::flag::MISSING, 0);
            plz_filter_free(f);
        }
    }
}
