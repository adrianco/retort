//! Sketch tests: bucketing against hand-computed values, quantile accuracy (ADR 5), merge,
//! saturation and edge cases (SPEC.md section 5.3).

use plausibility_core::Sketch;

#[test]
fn bucket_of_matches_the_hand_computed_mapping() {
    // Bucket = (biased exponent - 1014) * 32 + top 5 mantissa bits.
    assert_eq!(Sketch::bucket_of(1.0), Some(288)); // (1023 - 1014) * 32 + 0
    assert_eq!(Sketch::bucket_of(2.0), Some(320));
    assert_eq!(Sketch::bucket_of(0.5), Some(256));
    assert_eq!(Sketch::bucket_of(1.5), Some(304)); // mantissa top bits 10000b = 16
    assert_eq!(Sketch::bucket_of(0.0), Some(0));
    assert_eq!(Sketch::bucket_of(-0.0), Some(0));
    assert_eq!(Sketch::bucket_of(1e-300), Some(0)); // below the window: clamped low
    assert_eq!(Sketch::bucket_of(f64::MAX), Some(1023)); // above the window: clamped high
    assert_eq!(Sketch::bucket_of(-1.0), Some(288)); // magnitude only: the sign is ignored
    assert_eq!(Sketch::bucket_of(f64::NAN), None);
    assert_eq!(Sketch::bucket_of(f64::INFINITY), None);
    assert_eq!(Sketch::bucket_of(f64::NEG_INFINITY), None);
}

#[test]
fn bucket_value_is_the_bucket_lower_bound() {
    let s = Sketch::ZERO;
    assert_eq!(s.bucket_value(0), 0.0);
    assert_eq!(s.bucket_value(288), 1.0);
    assert_eq!(s.bucket_value(304), 1.5);
    assert_eq!(s.bucket_value(320), 2.0);
    // The top bucket's lower bound underestimates the magnitudes it clamps.
    assert_eq!(s.bucket_value(1023), 8257536.0);
}

#[test]
fn quantiles_are_within_five_percent_of_the_true_quantiles() {
    let mut s = Sketch::ZERO;
    let mut values: Vec<f64> = Vec::new();
    let mut v = 1.0f64;
    while v <= 200.0 + 1e-9 {
        s.add(v);
        values.push(v);
        v += 0.25;
    }
    values.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = values.len();
    for q in [0.05f64, 0.25, 0.5, 0.75, 0.95] {
        // True quantile with linear interpolation.
        let pos = q * (n as f64 - 1.0);
        let lo = pos.floor() as usize;
        let hi = pos.ceil() as usize;
        let frac = pos - lo as f64;
        let true_q = values[lo] * (1.0 - frac) + values[hi] * frac;
        let est = s.quantile(q).expect("a quantile estimate");
        let rel = (est - true_q).abs() / true_q;
        assert!(
            rel <= 0.05,
            "q = {q}: estimate {est} vs true {true_q} (relative error {rel:.3})"
        );
    }
}

#[test]
fn total_counts_only_finite_values_and_merge_is_elementwise() {
    let mut a = Sketch::ZERO;
    for v in [1.0, -2.0, 0.0, -0.0, 1e300, f64::MAX] {
        a.add(v);
    }
    a.add(f64::NAN);
    a.add(f64::INFINITY);
    a.add(f64::NEG_INFINITY);
    assert_eq!(a.total(), 6);
    assert!(!a.is_empty());

    let mut b = Sketch::ZERO;
    assert!(b.is_empty());
    b.add(1.0);
    b.add(3.0);
    b.add(3.0);
    b.add(3.0);
    a.merge(&b);
    assert_eq!(a.total(), 10);
    assert_eq!(
        a.counts[Sketch::bucket_of(1.0).unwrap() as usize],
        2,
        "elementwise sum"
    );
    assert_eq!(a.counts[Sketch::bucket_of(3.0).unwrap() as usize], 3);
}

#[test]
fn counts_saturate() {
    let mut s = Sketch::ZERO;
    let i = Sketch::bucket_of(10.0).unwrap() as usize;
    s.counts[i] = u32::MAX - 1;
    s.add(10.0);
    assert_eq!(s.counts[i], u32::MAX);
    s.add(10.0);
    assert_eq!(s.counts[i], u32::MAX, "add saturates");
    let mut other = Sketch::ZERO;
    other.counts[i] = 1;
    s.merge(&other);
    assert_eq!(s.counts[i], u32::MAX, "merge saturates");
}

#[test]
fn quantile_edge_cases() {
    let empty = Sketch::ZERO;
    assert_eq!(empty.quantile(0.5), None, "empty sketch");
    let mut s = Sketch::ZERO;
    assert_eq!(s.quantile(-0.1), None);
    assert_eq!(s.quantile(1.1), None);
    s.add(5.0);
    let b = Sketch::bucket_of(5.0).unwrap() as usize;
    // q = 0 gives the lowest occupied bucket's value; q = 1 the highest.
    assert_eq!(s.quantile(0.0), Some(s.bucket_value(b)));
    assert_eq!(s.quantile(0.5), Some(s.bucket_value(b)));
    assert_eq!(s.quantile(1.0), Some(s.bucket_value(b)));
}
