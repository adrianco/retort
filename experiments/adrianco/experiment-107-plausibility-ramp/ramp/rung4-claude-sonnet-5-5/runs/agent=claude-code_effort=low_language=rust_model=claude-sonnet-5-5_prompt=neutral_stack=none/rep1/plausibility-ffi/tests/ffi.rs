use plausibility_core::{Config, Core, Sample, Verdict};
use plausibility_ffi::*;

#[test]
fn batch_matches_direct_core() {
    let n = 500usize;
    let samples: Vec<PlSample> = (0..n)
        .map(|i| PlSample { series: (i % 7) as u64, t: i as i64 * 100_000_000, a: i as i64 * 100_000_000 + 1000, seq: 0, has_seq: 0, counter: 0, value: (i % 13) as f64 })
        .collect();
    let mut direct = Core::new(Config { max_series: 64, ..Config::default() });
    let mut want: Vec<[u8; 16]> = vec![];
    for s in &samples {
        direct.observe(&Sample { series: s.series, t: s.t, a: s.a, seq: None, value: s.value, counter: false }, |r| want.push(r.verdict.to_bytes()));
    }
    let c = pl_core_new(64);
    assert!(!c.is_null());
    let mut out = vec![PlRecord::default(); 4096];
    let got = unsafe { pl_observe_batch(c, samples.as_ptr(), n, out.as_mut_ptr(), out.len()) };
    assert_eq!(got as usize, want.len());
    for (i, w) in want.iter().enumerate() {
        assert_eq!(&out[i].verdict, w);
    }
    let v = Verdict::from_bytes(&out[0].verdict);
    assert_eq!(v.format_version, 1);
    assert_eq!(pl_verdict_size(), 16);
    let t = unsafe { pl_tick(c, 1_000_000_000_000, out.as_mut_ptr(), out.len()) };
    assert!(t >= 0);
    unsafe { pl_core_free(c) };
}

#[test]
fn null_is_error() {
    let mut r = PlRecord::default();
    assert_eq!(unsafe { pl_observe(std::ptr::null_mut(), std::ptr::null(), &mut r, 1) }, -1);
}
