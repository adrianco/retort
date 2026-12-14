//! `plausibility-ffi`: a C ABI over the `plausibility-core` hot path.
//!
//! Records produced by `pl_observe_batch`, `pl_tick` and `pl_flush` are queued
//! inside the handle and copied out with `pl_drain`, so no record is ever lost
//! because a caller's output buffer was too small. All functions catch panics
//! and return a negative status instead of unwinding across the boundary.
//! See `include/plausibility.h`.

use plausibility_core::{Filter, Record, Sample, Table};
use std::collections::VecDeque;
use std::panic::{catch_unwind, AssertUnwindSafe};

pub const PL_OK: i64 = 0;
pub const PL_ERR_NULL: i64 = -1;
pub const PL_ERR_PANIC: i64 = -2;

/// C view of an input sample. `has_seq` = 0 means no sequence number.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct PlSample {
    pub series: u64,
    pub event_ns: i64,
    pub arrival_ns: i64,
    pub seq: u64,
    pub has_seq: u8,
    pub value: f64,
}

/// C view of an output record. `verdict` is the 16-byte ADR 2 encoding.
/// `kind`: 0 sample, 1 run, 2 summary, 3 missing.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct PlRecord {
    pub series: u64,
    pub first_ns: i64,
    pub last_ns: i64,
    pub count: u32,
    pub kind: u8,
    pub sum: f64,
    pub min: f64,
    pub max: f64,
    pub last: f64,
    pub verdict: [u8; 16],
}

impl From<&Record> for PlRecord {
    fn from(r: &Record) -> Self {
        use plausibility_core::RecordKind::*;
        PlRecord {
            series: r.series,
            first_ns: r.first_ns,
            last_ns: r.last_ns,
            count: r.count,
            kind: match r.kind { Sample => 0, Run => 1, Summary => 2, Missing => 3 },
            sum: r.sum,
            min: r.min,
            max: r.max,
            last: r.last,
            verdict: r.verdict.to_bytes(),
        }
    }
}

pub struct PlFilter {
    filter: Filter,
    out: VecDeque<PlRecord>,
}

fn guard<F: FnOnce() -> i64>(f: F) -> i64 {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(PL_ERR_PANIC)
}

/// Create a filter with a fixed series capacity and the default table.
#[no_mangle]
pub extern "C" fn pl_filter_new(max_series: u32) -> *mut PlFilter {
    catch_unwind(|| {
        Box::into_raw(Box::new(PlFilter {
            filter: Filter::new(max_series as usize, Table::default()),
            out: VecDeque::with_capacity(1024),
        }))
    })
    .unwrap_or(std::ptr::null_mut())
}

/// # Safety
/// `h` must come from `pl_filter_new` and not be used afterwards.
#[no_mangle]
pub unsafe extern "C" fn pl_filter_free(h: *mut PlFilter) {
    if !h.is_null() {
        drop(Box::from_raw(h));
    }
}

/// Observe `n` samples. Returns the number of records now pending, or < 0.
///
/// # Safety
/// `h` valid; `samples` points to `n` readable `PlSample`s.
#[no_mangle]
pub unsafe extern "C" fn pl_observe_batch(h: *mut PlFilter, samples: *const PlSample, n: usize) -> i64 {
    if h.is_null() || (samples.is_null() && n > 0) {
        return PL_ERR_NULL;
    }
    let h = &mut *h;
    let xs = if n == 0 { &[][..] } else { std::slice::from_raw_parts(samples, n) };
    guard(|| {
        let PlFilter { filter, out } = h;
        for s in xs {
            let x = Sample {
                series: s.series,
                event_ns: s.event_ns,
                arrival_ns: s.arrival_ns,
                seq: if s.has_seq != 0 { Some(s.seq) } else { None },
                value: s.value,
            };
            filter.observe(&x, &mut |r: &Record| out.push_back(r.into()));
        }
        out.len() as i64
    })
}

/// Advance time (missing-update detection). Returns pending count or < 0.
///
/// # Safety
/// `h` valid.
#[no_mangle]
pub unsafe extern "C" fn pl_tick(h: *mut PlFilter, now_ns: i64) -> i64 {
    if h.is_null() {
        return PL_ERR_NULL;
    }
    let PlFilter { filter, out } = &mut *h;
    guard(|| {
        filter.tick(now_ns, &mut |r: &Record| out.push_back(r.into()));
        out.len() as i64
    })
}

/// Flush open runs and summaries. Returns pending count or < 0.
///
/// # Safety
/// `h` valid.
#[no_mangle]
pub unsafe extern "C" fn pl_flush(h: *mut PlFilter) -> i64 {
    if h.is_null() {
        return PL_ERR_NULL;
    }
    let PlFilter { filter, out } = &mut *h;
    guard(|| {
        filter.flush(&mut |r: &Record| out.push_back(r.into()));
        out.len() as i64
    })
}

/// Copy up to `cap` pending records into `out`. Returns the number copied.
///
/// # Safety
/// `h` valid; `out` points to `cap` writable `PlRecord`s.
#[no_mangle]
pub unsafe extern "C" fn pl_drain(h: *mut PlFilter, out: *mut PlRecord, cap: usize) -> i64 {
    if h.is_null() || (out.is_null() && cap > 0) {
        return PL_ERR_NULL;
    }
    let h = &mut *h;
    let k = cap.min(h.out.len());
    for i in 0..k {
        *out.add(i) = h.out.pop_front().unwrap();
    }
    k as i64
}

/// Number of series that overflowed the table (fail-open UNCHECKED count).
///
/// # Safety
/// `h` valid.
#[no_mangle]
pub unsafe extern "C" fn pl_overflow_series(h: *const PlFilter) -> i64 {
    if h.is_null() {
        return PL_ERR_NULL;
    }
    (*h).filter.stats().overflow_series as i64
}

#[cfg(test)]
mod tests {
    use super::*;
    use plausibility_core::{Verdict, OUT_OF_ORDER, UNCHECKED};

    fn s(series: u64, t: i64, v: f64) -> PlSample {
        PlSample { series, event_ns: t, arrival_ns: t, value: v, ..Default::default() }
    }

    unsafe fn drain_all(h: *mut PlFilter) -> Vec<PlRecord> {
        let mut buf = [PlRecord::default(); 3];
        let mut all = vec![];
        loop {
            let k = pl_drain(h, buf.as_mut_ptr(), buf.len());
            if k <= 0 {
                break;
            }
            all.extend_from_slice(&buf[..k as usize]);
        }
        all
    }

    #[test]
    fn batch_matches_rust_core_and_accounts_every_sample() {
        let xs: Vec<PlSample> = (0..5000).map(|i| s(i % 7, (i as i64 / 7) * 1_000_000, (i % 13) as f64)).collect();
        unsafe {
            let h = pl_filter_new(64);
            assert!(pl_observe_batch(h, xs.as_ptr(), xs.len()) >= 0);
            pl_flush(h);
            let got = drain_all(h);
            pl_filter_free(h);

            let mut f = Filter::new(64, Table::default());
            let mut want = vec![];
            for x in &xs {
                let x = Sample { series: x.series, event_ns: x.event_ns, arrival_ns: x.arrival_ns, seq: None, value: x.value };
                f.observe(&x, &mut |r: &Record| want.push(PlRecord::from(r)));
            }
            f.flush(&mut |r: &Record| want.push(PlRecord::from(r)));
            assert_eq!(got.len(), want.len());
            for (a, b) in got.iter().zip(&want) {
                assert_eq!(a.verdict, b.verdict);
                assert_eq!(a.last.to_bits(), b.last.to_bits());
                assert_eq!(a.count, b.count);
            }
            let total: u64 = got.iter().filter(|r| r.kind != 3).map(|r| r.count as u64).sum();
            assert_eq!(total, xs.len() as u64);
        }
    }

    #[test]
    fn out_of_order_and_overflow_through_abi() {
        unsafe {
            let h = pl_filter_new(1);
            let xs = [s(1, 2_000_000_000, 1.0), s(1, 1_000_000_000, 1.0), s(2, 2_000_000_000, 1.0)];
            pl_observe_batch(h, xs.as_ptr(), xs.len());
            let recs = drain_all(h);
            let v: Vec<Verdict> = recs.iter().map(|r| Verdict::from_bytes(&r.verdict).unwrap()).collect();
            assert!(v.iter().any(|v| v.flags & OUT_OF_ORDER != 0));
            assert!(recs.iter().zip(&v).any(|(r, v)| r.series == 2 && v.flags & UNCHECKED != 0));
            assert_eq!(pl_overflow_series(h), 1);
            pl_filter_free(h);
        }
    }

    #[test]
    fn null_handles_are_rejected() {
        unsafe {
            assert_eq!(pl_observe_batch(std::ptr::null_mut(), std::ptr::null(), 0), PL_ERR_NULL);
            assert_eq!(pl_tick(std::ptr::null_mut(), 0), PL_ERR_NULL);
            assert_eq!(pl_drain(std::ptr::null_mut(), std::ptr::null_mut(), 0), PL_ERR_NULL);
        }
    }
}
