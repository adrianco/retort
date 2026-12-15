//! C ABI for the hot path. Opaque handle + single and batch observe. No panics cross the boundary.
use plausibility_core::{Config, Core, Record, Sample};
use std::panic::{catch_unwind, AssertUnwindSafe};

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct PlSample {
    pub series: u64,
    pub t: i64,
    pub a: i64,
    pub seq: u64,
    pub has_seq: u8,
    pub counter: u8,
    pub value: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct PlRecord {
    /// 0 sample, 1 run, 2 summary, 3 missing
    pub kind: u8,
    pub series: u64,
    pub t_first: i64,
    pub t: i64,
    pub a: i64,
    pub value: f64,
    pub count: u64,
    pub sum: f64,
    pub min: f64,
    pub max: f64,
    /// 16-byte little-endian verdict (ADR 2)
    pub verdict: [u8; 16],
}

pub struct PlCore(Core);

fn conv(r: &Record) -> PlRecord {
    use plausibility_core::Kind::*;
    PlRecord {
        kind: match r.kind { Sample => 0, Run => 1, Summary => 2, Missing => 3 },
        series: r.series, t_first: r.t_first, t: r.t, a: r.a, value: r.value, count: r.count,
        sum: r.sum, min: r.min, max: r.max, verdict: r.verdict.to_bytes(),
    }
}

fn to_sample(s: &PlSample) -> Sample {
    Sample { series: s.series, t: s.t, a: s.a, seq: if s.has_seq != 0 { Some(s.seq) } else { None }, value: s.value, counter: s.counter != 0 }
}

/// Create a core with default config and the given series capacity. Returns null on failure.
#[no_mangle]
pub extern "C" fn pl_core_new(max_series: usize) -> *mut PlCore {
    catch_unwind(|| {
        let cfg = Config { max_series, ..Config::default() };
        Box::into_raw(Box::new(PlCore(Core::new(cfg))))
    })
    .unwrap_or(std::ptr::null_mut())
}

/// # Safety
/// `c` must come from `pl_core_new` and not be used afterwards.
#[no_mangle]
pub unsafe extern "C" fn pl_core_free(c: *mut PlCore) {
    if !c.is_null() {
        drop(Box::from_raw(c));
    }
}

/// Write the 16-byte verdict size (constant) — lets callers check ABI.
#[no_mangle]
pub extern "C" fn pl_verdict_size() -> usize {
    16
}

/// Observe one sample; up to `cap` records written to `out`. Returns the number of records
/// produced (may exceed `cap`; extras are dropped), or -1 on error.
///
/// # Safety
/// Pointers must be valid; `out` must hold `cap` records.
#[no_mangle]
pub unsafe extern "C" fn pl_observe(c: *mut PlCore, s: *const PlSample, out: *mut PlRecord, cap: usize) -> i64 {
    if c.is_null() || s.is_null() {
        return -1;
    }
    batch(c, s, 1, out, cap)
}

/// Observe `n` samples in one call. Returns total records produced (written up to `cap`), -1 on error.
///
/// # Safety
/// Pointers must be valid for `n` samples / `cap` records.
#[no_mangle]
pub unsafe extern "C" fn pl_observe_batch(c: *mut PlCore, s: *const PlSample, n: usize, out: *mut PlRecord, cap: usize) -> i64 {
    if c.is_null() || (s.is_null() && n > 0) {
        return -1;
    }
    batch(c, s, n, out, cap)
}

unsafe fn batch(c: *mut PlCore, s: *const PlSample, n: usize, out: *mut PlRecord, cap: usize) -> i64 {
    let core = &mut (*c).0;
    let ins = if n == 0 { &[][..] } else { std::slice::from_raw_parts(s, n) };
    catch_unwind(AssertUnwindSafe(|| {
        let mut total = 0usize;
        for x in ins {
            core.observe(&to_sample(x), |r| {
                if total < cap && !out.is_null() {
                    *out.add(total) = conv(r);
                }
                total += 1;
            });
        }
        total as i64
    }))
    .unwrap_or(-1)
}

/// Time-driven staleness: emits missing-update records.
///
/// # Safety
/// Pointers must be valid for `cap` records.
#[no_mangle]
pub unsafe extern "C" fn pl_tick(c: *mut PlCore, now: i64, out: *mut PlRecord, cap: usize) -> i64 {
    if c.is_null() {
        return -1;
    }
    let core = &mut (*c).0;
    catch_unwind(AssertUnwindSafe(|| {
        let mut total = 0usize;
        core.tick(now, |r| {
            if total < cap && !out.is_null() {
                *out.add(total) = conv(r);
            }
            total += 1;
        });
        total as i64
    }))
    .unwrap_or(-1)
}

/// Flush pending dedup/summary accumulators.
///
/// # Safety
/// Pointers must be valid for `cap` records.
#[no_mangle]
pub unsafe extern "C" fn pl_flush(c: *mut PlCore, out: *mut PlRecord, cap: usize) -> i64 {
    if c.is_null() {
        return -1;
    }
    let core = &mut (*c).0;
    catch_unwind(AssertUnwindSafe(|| {
        let mut total = 0usize;
        core.flush(|r| {
            if total < cap && !out.is_null() {
                *out.add(total) = conv(r);
            }
            total += 1;
        });
        total as i64
    }))
    .unwrap_or(-1)
}
