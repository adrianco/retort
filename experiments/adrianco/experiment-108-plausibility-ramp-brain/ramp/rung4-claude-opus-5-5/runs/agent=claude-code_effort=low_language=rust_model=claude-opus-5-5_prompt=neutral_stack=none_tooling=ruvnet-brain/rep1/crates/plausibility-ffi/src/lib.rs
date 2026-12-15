//! C ABI over `plausibility-core` with batch calls (ADR 3). For languages
//! without a native port; the Go processor does not use it.
//!
//! ```c
//! pl_filter *f = pl_filter_new(NULL);            // default config
//! size_t n = pl_observe_batch(f, samples, k, out, cap);
//! n = pl_tick(f, now_ns, out, cap);
//! n = pl_flush(f, out, cap);
//! pl_filter_free(f);
//! ```
//! Output beyond `cap` is counted in `pl_dropped` (never silently lost).

use plausibility_core::{Config, Filter, Record, Sample, ValueKind};

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct PlSample {
    pub series: u64,
    pub seq: u64,
    pub event_ns: i64,
    pub arrival_ns: i64,
    pub value: f64,
    /// 0 gauge, 1 counter
    pub kind: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct PlRecord {
    /// 0 sample, 1 run, 2 summary, 3 missing
    pub kind: u8,
    pub series: u64,
    pub first_ns: i64,
    pub last_ns: i64,
    pub value: f64,
    pub count: u32,
    pub sum: f64,
    pub min: f64,
    pub max: f64,
    /// The 16-byte verdict, wire format of ADR 2.
    pub verdict: [u8; 16],
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct PlConfig {
    pub max_series: u64,
    pub window_ns: i64,
    pub budget: u32,
    pub global_budget: u32,
    pub sample_keep: u32,
    pub cold_enabled: u8,
    pub threshold_version: u16,
}

pub struct PlFilter {
    f: Filter,
    dropped: u64,
}

fn conv(r: &Record) -> PlRecord {
    PlRecord {
        kind: r.kind as u8,
        series: r.series,
        first_ns: r.first_ns,
        last_ns: r.last_ns,
        value: r.value,
        count: r.count,
        sum: r.sum,
        min: r.min,
        max: r.max,
        verdict: r.verdict.to_bytes(),
    }
}

/// # Safety
/// `cfg` must be null or point to a valid `PlConfig`.
#[no_mangle]
pub unsafe extern "C" fn pl_filter_new(cfg: *const PlConfig) -> *mut PlFilter {
    let mut c = Config::default();
    if let Some(p) = cfg.as_ref() {
        c.max_series = p.max_series as usize;
        c.window_ns = p.window_ns;
        c.budget = p.budget;
        c.global_budget = p.global_budget;
        c.sample_keep = p.sample_keep;
        c.cold_enabled = p.cold_enabled != 0;
        c.threshold_version = p.threshold_version;
    }
    Box::into_raw(Box::new(PlFilter { f: Filter::new(c), dropped: 0 }))
}

/// # Safety
/// `f` must come from `pl_filter_new` and not be used afterwards.
#[no_mangle]
pub unsafe extern "C" fn pl_filter_free(f: *mut PlFilter) {
    if !f.is_null() {
        drop(Box::from_raw(f));
    }
}

struct Sink<'a> {
    out: &'a mut [PlRecord],
    n: usize,
    dropped: &'a mut u64,
}

impl Sink<'_> {
    fn push(&mut self, r: &Record) {
        if self.n < self.out.len() {
            self.out[self.n] = conv(r);
            self.n += 1;
        } else {
            *self.dropped += 1;
        }
    }
}

unsafe fn sink<'a>(f: &'a mut PlFilter, out: *mut PlRecord, cap: usize) -> (&'a mut Filter, Sink<'a>) {
    let out = if out.is_null() || cap == 0 { &mut [][..] } else { std::slice::from_raw_parts_mut(out, cap) };
    (&mut f.f, Sink { out, n: 0, dropped: &mut f.dropped })
}

/// Observe `n` samples; writes up to `cap` records to `out`, returns the
/// number written.
///
/// # Safety
/// Pointers must be valid for the given lengths.
#[no_mangle]
pub unsafe extern "C" fn pl_observe_batch(f: *mut PlFilter, samples: *const PlSample, n: usize, out: *mut PlRecord, cap: usize) -> usize {
    let Some(f) = f.as_mut() else { return 0 };
    let ss = if samples.is_null() { &[][..] } else { std::slice::from_raw_parts(samples, n) };
    let (filter, mut s) = sink(f, out, cap);
    for p in ss {
        let smp = Sample {
            series: p.series,
            seq: p.seq,
            event_ns: p.event_ns,
            arrival_ns: p.arrival_ns,
            value: p.value,
            kind: if p.kind == 1 { ValueKind::Counter } else { ValueKind::Gauge },
        };
        filter.observe(&smp, |r| s.push(r));
    }
    s.n
}

/// # Safety
/// As `pl_observe_batch`.
#[no_mangle]
pub unsafe extern "C" fn pl_tick(f: *mut PlFilter, now_ns: i64, out: *mut PlRecord, cap: usize) -> usize {
    let Some(f) = f.as_mut() else { return 0 };
    let (filter, mut s) = sink(f, out, cap);
    filter.tick(now_ns, |r| s.push(r));
    s.n
}

/// # Safety
/// As `pl_observe_batch`.
#[no_mangle]
pub unsafe extern "C" fn pl_flush(f: *mut PlFilter, out: *mut PlRecord, cap: usize) -> usize {
    let Some(f) = f.as_mut() else { return 0 };
    let (filter, mut s) = sink(f, out, cap);
    filter.flush(|r| s.push(r));
    s.n
}

/// Install cold-path flags for a series.
///
/// # Safety
/// `f` must be valid.
#[no_mangle]
pub unsafe extern "C" fn pl_apply_cold(f: *mut PlFilter, series: u64, flags: u16, valid_until_ns: i64) -> bool {
    f.as_mut().is_some_and(|f| f.f.apply_cold(series, flags, valid_until_ns))
}

/// Records that did not fit in caller buffers so far.
///
/// # Safety
/// `f` must be valid.
#[no_mangle]
pub unsafe extern "C" fn pl_dropped(f: *const PlFilter) -> u64 {
    f.as_ref().map_or(0, |f| f.dropped)
}

#[cfg(test)]
mod tests {
    use super::*;
    use plausibility_core::{Verdict, CORRUPTED};

    #[test]
    fn batch_roundtrip_through_c_abi() {
        unsafe {
            let f = pl_filter_new(std::ptr::null());
            let ss: Vec<PlSample> = (1..=10)
                .map(|i| PlSample { series: 7, seq: i, event_ns: i as i64 * 1_000_000_000, arrival_ns: i as i64 * 1_000_000_000 + 5, value: if i == 10 { f64::NAN } else { 1.0 }, kind: 0 })
                .collect();
            let mut out = vec![PlRecord::default(); 4];
            let n = pl_observe_batch(f, ss.as_ptr(), ss.len(), out.as_mut_ptr(), out.len());
            assert_eq!(n, 4);
            assert_eq!(pl_dropped(f), 6, "overflow is counted");
            let mut out = vec![PlRecord::default(); 16];
            let s = [ss[9]];
            let n = pl_observe_batch(f, s.as_ptr(), 1, out.as_mut_ptr(), 16);
            let v = Verdict::from_bytes(&out[n - 1].verdict).unwrap();
            assert!(v.flags & CORRUPTED != 0);
            assert_eq!(pl_tick(f, 100_000_000_000, out.as_mut_ptr(), 16), 1); // missing
            assert_eq!(pl_flush(f, out.as_mut_ptr(), 16), 0);
            assert!(pl_apply_cold(f, 7, 0, 0));
            pl_filter_free(f);
        }
    }
}
