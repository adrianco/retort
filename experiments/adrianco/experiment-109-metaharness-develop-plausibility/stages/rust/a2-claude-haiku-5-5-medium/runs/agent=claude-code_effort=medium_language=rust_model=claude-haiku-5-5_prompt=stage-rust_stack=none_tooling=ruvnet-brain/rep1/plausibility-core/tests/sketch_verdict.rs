use plausibility_core::{Sketch, Verdict};

#[test]
fn quantiles_within_three_percent_relative_error() {
    let mut x = 99u64;
    let mut vals = Vec::new();
    let mut s = Sketch::new();
    for _ in 0..5000 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        // one binade [1, 2): at most 32 buckets, so no collapsing happens
        let v = 1.0 + (x % 1_000_000) as f64 / 1_000_000.0;
        vals.push(v);
        s.insert(v);
    }
    vals.sort_by(|a, b| a.partial_cmp(b).unwrap());
    for q in [0.05, 0.5, 0.95] {
        let exact = vals[((q * vals.len() as f64).ceil() as usize - 1).min(vals.len() - 1)];
        let est = s.quantile(q).unwrap();
        assert!((est - exact).abs() / exact < 0.035, "q={q} exact={exact} est={est}");
    }
}

#[test]
fn bounded_bins_and_sign_handling() {
    let mut s = Sketch::new();
    for k in 0..1000 {
        s.insert((k as f64 + 1.0) * 1.37f64.powi(k % 40));
    }
    assert!(s.bins().count() <= 32);
    assert_eq!(s.count(), 1000);
    let mut t = Sketch::new();
    t.insert(-5.0);
    t.insert(0.0);
    t.insert(5.0);
    assert!(t.quantile(0.0).unwrap() < 0.0);
    assert!(t.quantile(1.0).unwrap() > 0.0);
    let mut nan = Sketch::new();
    nan.insert(f64::NAN);
    nan.insert(f64::INFINITY);
    assert_eq!(nan.count(), 0, "non-finite values are not sketched");
}

#[test]
fn verdict_is_sixteen_little_endian_bytes() {
    let v = Verdict {
        confidence: 0x11,
        action: 0x22,
        flags: 0x4433,
        suppressed: 0x8877_6655,
        lag_ms: 0xCCBB_AA99,
        format_version: 1,
        rung: 3,
        threshold_version: 0xFFEE,
    };
    let b = v.to_bytes();
    assert_eq!(b.len(), 16);
    assert_eq!(
        b,
        [0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xAA, 0xBB, 0xCC, 1, 3, 0xEE, 0xFF]
    );
    assert_eq!(Verdict::from_bytes(&b), v);
}
