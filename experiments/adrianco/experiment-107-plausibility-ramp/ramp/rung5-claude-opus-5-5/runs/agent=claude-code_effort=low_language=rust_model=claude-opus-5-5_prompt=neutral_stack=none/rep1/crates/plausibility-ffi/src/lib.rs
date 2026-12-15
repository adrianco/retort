//! C ABI over `plausibility-core` with batch calls. See `plausibility.h`.
use plausibility_core::*;
use std::panic::{catch_unwind, AssertUnwindSafe};

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct PlausSample { pub series: u64, pub event_ns: i64, pub arrival_ns: i64, pub seq: u64, pub value: f64 }

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct PlausOutput { pub series: u64, pub kind: u32, pub count: u32, pub time_ns: i64, pub first_ns: i64, pub last_ns: i64, pub value: f64, pub sum: f64, pub min: f64, pub max: f64, pub verdict: [u8; 16] }

fn conv(o: &Output) -> PlausOutput {
    let kind = match o.kind { Kind::Sample => 0, Kind::Run => 1, Kind::Summary => 2, Kind::Dropped => 3, Kind::Missing => 4 };
    PlausOutput { series: o.series, kind, count: o.count, time_ns: o.time_ns, first_ns: o.first_ns, last_ns: o.last_ns, value: o.value, sum: o.sum, min: o.min, max: o.max, verdict: o.verdict.to_bytes() }
}

struct Writer<'a> { out: &'a mut [PlausOutput], n: usize }
impl Writer<'_> { fn push(&mut self, o: &Output) { if self.n < self.out.len() { self.out[self.n] = conv(o); } self.n += 1; } }

unsafe fn out_slice<'a>(out: *mut PlausOutput, cap: usize) -> &'a mut [PlausOutput] {
    if out.is_null() || cap == 0 { &mut [] } else { std::slice::from_raw_parts_mut(out, cap) }
}

/// # Safety
/// Returns an owned pointer; free with `plaus_free`.
#[no_mangle]
pub extern "C" fn plaus_new(max_series: u32, cold_enabled: i32) -> *mut Filter {
    catch_unwind(|| Box::into_raw(Box::new(Filter::new(Params { max_series: max_series.max(1), cold_enabled: cold_enabled != 0, ..Params::default() })))).unwrap_or(std::ptr::null_mut())
}

/// # Safety
/// `f` must come from `plaus_new` and not be used afterwards.
#[no_mangle]
pub unsafe extern "C" fn plaus_free(f: *mut Filter) { if !f.is_null() { drop(Box::from_raw(f)); } }

/// # Safety
/// `f` must be a live filter.
#[no_mangle]
pub unsafe extern "C" fn plaus_configure(f: *mut Filter, series: u64, interval_ns: i64, max_lag_ns: i64, min: f64, max: f64, max_step: f64, counter: i32, budget: u32) -> i32 {
    let Some(f) = f.as_mut() else { return 0 };
    f.configure(series, SeriesConfig { interval_ns, max_lag_ns, min, max, max_step, counter: counter != 0, budget }) as i32
}

/// # Safety
/// `f` must be a live filter.
#[no_mangle]
pub unsafe extern "C" fn plaus_set_cold(f: *mut Filter, series: u64, flags: u16, valid_until_ns: i64, version: u16) -> i32 {
    let Some(f) = f.as_mut() else { return 0 };
    f.set_cold(series, flags, valid_until_ns, version) as i32
}

/// # Safety
/// `s` must point to `n` samples and `out` to `cap` records (or be null).
#[no_mangle]
pub unsafe extern "C" fn plaus_observe_batch(f: *mut Filter, s: *const PlausSample, n: usize, out: *mut PlausOutput, cap: usize) -> usize {
    let Some(f) = f.as_mut() else { return 0 };
    let samples = if s.is_null() { &[][..] } else { std::slice::from_raw_parts(s, n) };
    let mut w = Writer { out: out_slice(out, cap), n: 0 };
    let r = catch_unwind(AssertUnwindSafe(|| {
        for x in samples {
            f.observe(&Sample { series: x.series, event_ns: x.event_ns, arrival_ns: x.arrival_ns, seq: x.seq, value: x.value }, &mut |o| w.push(o));
        }
    }));
    if r.is_err() { 0 } else { w.n }
}

/// # Safety
/// As `plaus_observe_batch`.
#[no_mangle]
pub unsafe extern "C" fn plaus_tick(f: *mut Filter, now_ns: i64, out: *mut PlausOutput, cap: usize) -> usize {
    let Some(f) = f.as_mut() else { return 0 };
    let mut w = Writer { out: out_slice(out, cap), n: 0 };
    f.tick(now_ns, &mut |o| w.push(o));
    w.n
}

/// # Safety
/// As `plaus_observe_batch`.
#[no_mangle]
pub unsafe extern "C" fn plaus_flush(f: *mut Filter, now_ns: i64, out: *mut PlausOutput, cap: usize) -> usize {
    let Some(f) = f.as_mut() else { return 0 };
    let mut w = Writer { out: out_slice(out, cap), n: 0 };
    f.flush(now_ns, &mut |o| w.push(o));
    w.n
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn batch_roundtrip() {
        unsafe {
            let f = plaus_new(16, 0);
            assert!(!f.is_null());
            assert_eq!(plaus_configure(f, 1, 1_000_000_000, 2_000_000_000, 0.0, 10.0, 0.0, 0, 10), 1);
            let s: Vec<PlausSample> = (0..3).map(|i| PlausSample { series: 1, event_ns: i * 1_000_000_000, arrival_ns: i * 1_000_000_000 + 3_000_000_000 * (i == 2) as i64, seq: 0, value: if i == 1 { 50.0 } else { 1.0 } }).collect();
            let mut out = vec![PlausOutput { series: 0, kind: 9, count: 0, time_ns: 0, first_ns: 0, last_ns: 0, value: 0.0, sum: 0.0, min: 0.0, max: 0.0, verdict: [0; 16] }; 2];
            let n = plaus_observe_batch(f, s.as_ptr(), s.len(), out.as_mut_ptr(), out.len());
            assert_eq!(n, 3, "third record counted beyond capacity");
            let v1 = Verdict::from_bytes(&out[1].verdict).unwrap();
            assert_eq!(v1.flags, flags::CORRUPTED);
            assert_eq!(plaus_tick(f, 100_000_000_000, out.as_mut_ptr(), out.len()), 1);
            assert_eq!(out[0].kind, 4);
            plaus_free(f);
        }
    }
}
