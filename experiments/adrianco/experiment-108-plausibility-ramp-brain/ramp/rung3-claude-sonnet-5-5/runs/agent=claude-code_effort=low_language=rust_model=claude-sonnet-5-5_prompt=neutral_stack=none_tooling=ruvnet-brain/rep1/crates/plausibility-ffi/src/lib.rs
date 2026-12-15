//! C ABI over the Rust hot path, with batch calls. Verdicts are the 16-byte wire record.
use plausibility_core::*;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PlSample {
    pub series: u64,
    pub t: i64,
    pub a: i64,
    pub seq: i64,
    pub has_seq: u8,
    pub v: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PlRecord {
    pub series: u64,
    /// 0 sample, 1 run, 2 summary, 3 missing
    pub kind: u8,
    pub t0: i64,
    pub t1: i64,
    pub a: i64,
    pub v: f64,
    pub sum: f64,
    pub min: f64,
    pub max: f64,
    pub verdict: [u8; 16],
}

fn conv(r: &Record) -> PlRecord {
    PlRecord {
        series: r.series,
        kind: match r.kind { Kind::Sample => 0, Kind::Run => 1, Kind::Summary => 2, Kind::Missing => 3 },
        t0: r.t0, t1: r.t1, a: r.a, v: r.v, sum: r.sum, min: r.min, max: r.max,
        verdict: r.verdict.to_bytes(),
    }
}

/// Create a core with default config and the given series cap.
#[no_mangle]
pub extern "C" fn pl_new(max_series: usize) -> *mut Core {
    let cfg = Config { max_series, ..Config::default() };
    Box::into_raw(Box::new(Core::new(cfg)))
}

/// # Safety
/// `c` must come from `pl_new` and not be used afterwards.
#[no_mangle]
pub unsafe extern "C" fn pl_free(c: *mut Core) {
    if !c.is_null() {
        drop(Box::from_raw(c));
    }
}

/// Configure a series. Returns 1 on success, 0 if the table is full.
/// # Safety
/// `c` must be valid.
#[no_mangle]
pub unsafe extern "C" fn pl_configure(c: *mut Core, series: u64, expected_interval_ns: i64, min: f64, max: f64,
    max_step: f64, monotonic: u8, lag_limit_ns: i64) -> i32 {
    let Some(c) = c.as_mut() else { return 0 };
    c.configure(series, SeriesConfig { expected_interval_ns, min, max, max_step, monotonic: monotonic != 0, lag_limit_ns }) as i32
}

/// Observe a batch. Writes up to `out_cap` records and returns the number *produced* (may exceed
/// `out_cap`; extra records are counted but not written).
/// # Safety
/// Pointers must be valid for the given lengths.
#[no_mangle]
pub unsafe extern "C" fn pl_observe_batch(c: *mut Core, samples: *const PlSample, n: usize, out: *mut PlRecord, out_cap: usize) -> usize {
    let Some(c) = c.as_mut() else { return 0 };
    if samples.is_null() && n > 0 { return 0 }
    let mut produced = 0usize;
    for i in 0..n {
        let s = *samples.add(i);
        let smp = Sample { series: s.series, t: s.t, a: s.a, seq: if s.has_seq != 0 { Some(s.seq) } else { None }, v: s.v };
        c.observe(&smp, &mut |r| {
            if produced < out_cap && !out.is_null() { *out.add(produced) = conv(r); }
            produced += 1;
        });
    }
    produced
}

/// Single-sample convenience wrapper.
/// # Safety
/// Pointers must be valid.
#[no_mangle]
pub unsafe extern "C" fn pl_observe(c: *mut Core, s: *const PlSample, out: *mut PlRecord, out_cap: usize) -> usize {
    pl_observe_batch(c, s, 1, out, out_cap)
}

/// Time-driven staleness tick; emits missing-update records.
/// # Safety
/// Pointers must be valid.
#[no_mangle]
pub unsafe extern "C" fn pl_tick(c: *mut Core, now: i64, out: *mut PlRecord, out_cap: usize) -> usize {
    let Some(c) = c.as_mut() else { return 0 };
    let mut produced = 0usize;
    c.tick(now, &mut |r| {
        if produced < out_cap && !out.is_null() { *out.add(produced) = conv(r); }
        produced += 1;
    });
    produced
}

/// Flush pending runs/summaries.
/// # Safety
/// Pointers must be valid.
#[no_mangle]
pub unsafe extern "C" fn pl_flush(c: *mut Core, out: *mut PlRecord, out_cap: usize) -> usize {
    let Some(c) = c.as_mut() else { return 0 };
    let mut produced = 0usize;
    c.flush(&mut |r| {
        if produced < out_cap && !out.is_null() { *out.add(produced) = conv(r); }
        produced += 1;
    });
    produced
}

#[no_mangle]
pub extern "C" fn pl_format_version() -> u8 { FORMAT_VERSION }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn batch_matches_direct() {
        unsafe {
            let c = pl_new(16);
            let s: Vec<PlSample> = (0..5).map(|i| PlSample { series: 1, t: i * 10, a: i * 10, seq: i, has_seq: 1, v: 1.0 }).collect();
            let mut out = vec![std::mem::zeroed::<PlRecord>(); 8];
            let n = pl_observe_batch(c, s.as_ptr(), 5, out.as_mut_ptr(), 8);
            assert_eq!(n, 5);
            let v = Verdict::from_bytes(&out[0].verdict);
            assert_eq!(v.confidence, 255);
            assert_eq!(v.format_version, 1);
            // reorder
            let bad = PlSample { series: 1, t: 5, a: 60, seq: 0, has_seq: 1, v: 1.0 };
            let n = pl_observe(c, &bad, out.as_mut_ptr(), 8);
            assert_eq!(n, 1);
            assert_ne!(Verdict::from_bytes(&out[0].verdict).flags & F_OUT_OF_ORDER, 0);
            pl_free(c);
        }
    }
}
