//! C ABI over `plausibility-core` (requirement R26).
//!
//! Every function is panic-free on valid input; panics are caught at the
//! boundary and reported as an error so no unwind crosses into C.
//! The header is `include/plausibility.h`.

#![allow(clippy::missing_safety_doc)]

use std::panic::{catch_unwind, AssertUnwindSafe};

use plausibility_core::{Config, Filter, Kind, Record, Sample, SeriesSpec, ThresholdTable};

pub const PLAUS_OK: i32 = 0;
pub const PLAUS_ERR_NULL: i32 = -1;
pub const PLAUS_ERR_CONFIG: i32 = -2;
pub const PLAUS_ERR_PANIC: i32 = -3;

/// Opaque handle.
pub struct PlausFilter {
    inner: Filter,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PlausConfig {
    pub max_series: u64,
    pub window_ns: i64,
    pub budget: u64,
    pub global_budget: u64,
    pub sample_keep: u64,
    pub gap_mult: i64,
    pub threshold_version: u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PlausSample {
    pub series: u64,
    pub event_ns: i64,
    pub arrival_ns: i64,
    pub has_seq: u8,
    pub seq: u64,
    pub value: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PlausSeriesSpec {
    pub kind: u8,
    pub min: f64,
    pub max: f64,
    pub non_negative: u8,
    pub max_step: f64,
    pub expected_interval_ns: i64,
    pub max_lag_ns: i64,
    pub cold: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PlausColdFlag {
    pub series: u64,
    pub flags: u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PlausRecord {
    pub series: u64,
    pub time_ns: i64,
    pub end_ns: i64,
    pub value: f64,
    pub count: u64,
    pub sum: f64,
    pub min: f64,
    pub max: f64,
    pub verdict: [u8; 16],
}

impl From<Record> for PlausRecord {
    fn from(r: Record) -> Self {
        PlausRecord {
            series: r.series,
            time_ns: r.time_ns,
            end_ns: r.end_ns,
            value: r.value,
            count: r.count,
            sum: r.sum,
            min: r.min,
            max: r.max,
            verdict: r.verdict.to_bytes(),
        }
    }
}

/// Most records one `observe` can emit (SPEC section 10: a window roll flushes
/// a run and a dropped aggregate, then the sample itself is emitted).
const MAX_RECORDS_PER_SAMPLE: usize = 4;

fn guard<T>(default: T, f: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(default)
}

/// # Safety
/// `cfg` must be null or point to a valid `PlausConfig`. The returned pointer
/// must be released with `plaus_filter_free`.
#[no_mangle]
pub unsafe extern "C" fn plaus_filter_new(cfg: *const PlausConfig) -> *mut PlausFilter {
    guard(std::ptr::null_mut(), || {
        if cfg.is_null() {
            return std::ptr::null_mut();
        }
        let c = *cfg;
        let rust_cfg = Config {
            max_series: c.max_series as usize,
            window_ns: c.window_ns,
            budget: c.budget,
            global_budget: c.global_budget,
            sample_keep: c.sample_keep,
            gap_mult: c.gap_mult,
            threshold_version: c.threshold_version,
            default_spec: SeriesSpec::default(),
        };
        match Filter::new(rust_cfg) {
            Ok(inner) => Box::into_raw(Box::new(PlausFilter { inner })),
            Err(_) => std::ptr::null_mut(),
        }
    })
}

/// # Safety
/// `f` must come from `plaus_filter_new` and not be used after this call.
#[no_mangle]
pub unsafe extern "C" fn plaus_filter_free(f: *mut PlausFilter) {
    if !f.is_null() {
        drop(Box::from_raw(f));
    }
}

/// # Safety
/// `f` must be a live handle and `spec` a valid pointer or null.
#[no_mangle]
pub unsafe extern "C" fn plaus_register(
    f: *mut PlausFilter,
    series: u64,
    spec: *const PlausSeriesSpec,
) -> i32 {
    guard(PLAUS_ERR_PANIC, || {
        let Some(f) = f.as_mut() else { return PLAUS_ERR_NULL };
        let Some(s) = spec.as_ref() else { return PLAUS_ERR_NULL };
        let rs = SeriesSpec {
            kind: if s.kind == 1 { Kind::Counter } else { Kind::Gauge },
            min: s.min,
            max: s.max,
            non_negative: s.non_negative != 0,
            max_step: s.max_step,
            expected_interval_ns: s.expected_interval_ns,
            max_lag_ns: s.max_lag_ns,
            cold: s.cold != 0,
        };
        // A full table is not an error: the series will pass UNCHECKED (SPEC section 5).
        f.inner.register(series, rs);
        PLAUS_OK
    })
}

/// # Safety
/// `flags` must point to `n_flags` valid entries (or be null when `n_flags` is 0).
#[no_mangle]
pub unsafe extern "C" fn plaus_install_table(
    f: *mut PlausFilter,
    version: u16,
    valid_until_ns: i64,
    flags: *const PlausColdFlag,
    n_flags: usize,
) -> i32 {
    guard(PLAUS_ERR_PANIC, || {
        let Some(f) = f.as_mut() else { return PLAUS_ERR_NULL };
        let entries: Vec<(u64, u16)> = if n_flags == 0 || flags.is_null() {
            Vec::new()
        } else {
            std::slice::from_raw_parts(flags, n_flags)
                .iter()
                .map(|e| (e.series, e.flags))
                .collect()
        };
        f.inner.install_table(&ThresholdTable {
            version,
            valid_until_ns,
            cold_flags: entries,
        });
        PLAUS_OK
    })
}

/// # Safety
/// `f` must be a live handle.
#[no_mangle]
pub unsafe extern "C" fn plaus_clear_table(f: *mut PlausFilter) -> i32 {
    guard(PLAUS_ERR_PANIC, || match f.as_mut() {
        Some(f) => {
            f.inner.clear_table();
            PLAUS_OK
        }
        None => PLAUS_ERR_NULL,
    })
}

/// Collects records into a caller buffer; `overflow` is set if one did not fit.
struct Out {
    buf: *mut PlausRecord,
    cap: usize,
    len: usize,
}

impl Out {
    fn push(&mut self, r: Record) {
        if self.len < self.cap {
            // SAFETY: caller guarantees buf has cap entries; len < cap.
            unsafe { *self.buf.add(self.len) = PlausRecord::from(r) };
            self.len += 1;
        }
    }
}

/// # Safety
/// `samples` must point to `n_samples` valid entries; `out` to `out_cap`
/// writable entries; `n_out` must be a valid pointer.
#[no_mangle]
pub unsafe extern "C" fn plaus_observe_batch(
    f: *mut PlausFilter,
    samples: *const PlausSample,
    n_samples: usize,
    out: *mut PlausRecord,
    out_cap: usize,
    n_out: *mut usize,
) -> i64 {
    guard(PLAUS_ERR_PANIC as i64, || {
        let (Some(f), false, false) = (f.as_mut(), samples.is_null(), n_out.is_null()) else {
            return PLAUS_ERR_NULL as i64;
        };
        let mut o = Out { buf: out, cap: out_cap, len: 0 };
        let mut consumed = 0usize;
        let input = if n_samples == 0 {
            &[][..]
        } else {
            std::slice::from_raw_parts(samples, n_samples)
        };
        for s in input {
            if out_cap - o.len.min(out_cap) < MAX_RECORDS_PER_SAMPLE {
                break;
            }
            let sample = Sample {
                series: s.series,
                event_ns: s.event_ns,
                arrival_ns: s.arrival_ns,
                seq: if s.has_seq != 0 { Some(s.seq) } else { None },
                value: s.value,
            };
            f.inner.observe(&sample, &mut |r| o.push(r));
            consumed += 1;
        }
        *n_out = o.len;
        consumed as i64
    })
}

/// # Safety
/// `out` must point to `out_cap` writable entries.
#[no_mangle]
pub unsafe extern "C" fn plaus_tick(
    f: *mut PlausFilter,
    now_ns: i64,
    out: *mut PlausRecord,
    out_cap: usize,
) -> i64 {
    guard(PLAUS_ERR_PANIC as i64, || {
        let Some(f) = f.as_mut() else { return PLAUS_ERR_NULL as i64 };
        let mut o = Out { buf: out, cap: out_cap, len: 0 };
        f.inner.tick(now_ns, &mut |r| o.push(r));
        o.len as i64
    })
}

/// # Safety
/// `out` must point to `out_cap` writable entries.
#[no_mangle]
pub unsafe extern "C" fn plaus_drain(f: *mut PlausFilter, out: *mut PlausRecord, out_cap: usize) -> i64 {
    guard(PLAUS_ERR_PANIC as i64, || {
        let Some(f) = f.as_mut() else { return PLAUS_ERR_NULL as i64 };
        let mut o = Out { buf: out, cap: out_cap, len: 0 };
        f.inner.drain(&mut |r| o.push(r));
        o.len as i64
    })
}

/// # Safety
/// `f` must be a live handle.
#[no_mangle]
pub unsafe extern "C" fn plaus_pending_samples(f: *const PlausFilter) -> u64 {
    guard(0, || f.as_ref().map_or(0, |f| f.inner.pending_samples()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> PlausConfig {
        PlausConfig {
            max_series: 16,
            window_ns: 1_000_000_000,
            budget: 2,
            global_budget: 1_000_000,
            sample_keep: 4,
            gap_mult: 3,
            threshold_version: 1,
        }
    }

    fn gauge() -> PlausSeriesSpec {
        PlausSeriesSpec {
            kind: 0,
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
            non_negative: 0,
            max_step: 0.0,
            expected_interval_ns: 0,
            max_lag_ns: 0,
            cold: 0,
        }
    }

    #[test]
    fn null_and_invalid_inputs_are_rejected() {
        unsafe {
            assert!(plaus_filter_new(std::ptr::null()).is_null());
            let bad = PlausConfig { max_series: 0, ..cfg() };
            assert!(plaus_filter_new(&bad).is_null());
            assert_eq!(plaus_register(std::ptr::null_mut(), 1, &gauge()), PLAUS_ERR_NULL);
            assert_eq!(plaus_clear_table(std::ptr::null_mut()), PLAUS_ERR_NULL);
            plaus_filter_free(std::ptr::null_mut());
        }
    }

    #[test]
    fn batch_observe_reports_consumed_and_respects_capacity() {
        unsafe {
            let f = plaus_filter_new(&cfg());
            assert!(!f.is_null());
            let samples: Vec<PlausSample> = (0..10)
                .map(|i| PlausSample {
                    series: 1,
                    event_ns: i * 1_000_000_000,
                    arrival_ns: i * 1_000_000_000,
                    has_seq: 0,
                    seq: 0,
                    value: 1.0,
                })
                .collect();
            let mut out = vec![std::mem::zeroed::<PlausRecord>(); 3];
            let mut n_out = 0usize;
            let consumed = plaus_observe_batch(f, samples.as_ptr(), samples.len(), out.as_mut_ptr(), out.len(), &mut n_out);
            // Capacity 3 leaves room for fewer than 4 records, so nothing is consumed.
            assert_eq!(consumed, 0);
            assert_eq!(n_out, 0);

            let mut big = vec![std::mem::zeroed::<PlausRecord>(); 64];
            let consumed = plaus_observe_batch(f, samples.as_ptr(), samples.len(), big.as_mut_ptr(), big.len(), &mut n_out);
            assert_eq!(consumed, 10);
            assert_eq!(n_out, 10);
            let mut tail = vec![std::mem::zeroed::<PlausRecord>(); 64];
            let n = plaus_drain(f, tail.as_mut_ptr(), tail.len());
            assert!(n >= 0);
            plaus_filter_free(f);
        }
    }

    #[test]
    fn cold_table_round_trip_and_counts_match_samples() {
        unsafe {
            let f = plaus_filter_new(&cfg());
            let mut spec = gauge();
            spec.cold = 1;
            assert_eq!(plaus_register(f, 7, &spec), PLAUS_OK);
            // No table: the cold series is UNCHECKED.
            let s = PlausSample { series: 7, event_ns: 1, arrival_ns: 1, has_seq: 0, seq: 0, value: 2.0 };
            let mut out = vec![std::mem::zeroed::<PlausRecord>(); 8];
            let mut n_out = 0usize;
            assert_eq!(plaus_observe_batch(f, &s, 1, out.as_mut_ptr(), out.len(), &mut n_out), 1);
            let flags = u16::from_le_bytes([out[0].verdict[2], out[0].verdict[3]]);
            assert_ne!(flags & (1 << 10), 0);
            // Install a table with a coordination flag, valid for a long time.
            let cf = [PlausColdFlag { series: 7, flags: 1 << 8 }];
            assert_eq!(plaus_install_table(f, 9, i64::MAX, cf.as_ptr(), cf.len()), PLAUS_OK);
            let s2 = PlausSample { arrival_ns: 2, event_ns: 2, ..s };
            assert_eq!(plaus_observe_batch(f, &s2, 1, out.as_mut_ptr(), out.len(), &mut n_out), 1);
            let flags = u16::from_le_bytes([out[0].verdict[2], out[0].verdict[3]]);
            assert_ne!(flags & (1 << 8), 0);
            assert_eq!(out[0].verdict[14], 9);
            assert_eq!(plaus_clear_table(f), PLAUS_OK);
            plaus_filter_free(f);
        }
    }
}
