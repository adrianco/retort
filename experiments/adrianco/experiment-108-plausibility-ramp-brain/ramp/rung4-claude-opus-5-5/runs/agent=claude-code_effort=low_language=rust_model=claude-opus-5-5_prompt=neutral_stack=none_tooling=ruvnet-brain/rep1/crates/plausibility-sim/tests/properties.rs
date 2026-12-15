//! Property tests (ADR 4 layer 3) for the invariants of SPEC.md §9, over
//! the edge-case-biased differential stream generator.
use plausibility_core::{confidence, Filter, RecordKind, Verdict, HAZARD_MASK, RESERVED_MASK, SUMMARISED, UNCHECKED};
use plausibility_sim::fuzz;
use plausibility_sim::jsonl::{run_ops, Op};
use plausibility_sim::prng::Rng;

#[test]
fn invariants_hold_on_random_streams() {
    let mut rng = Rng::new(0xC0FFEE);
    for _ in 0..3000 {
        let ops = fuzz::stream(&mut rng);
        let Op::Reset(cfg) = ops[0] else { panic!() };
        let mut f = Filter::new(cfg);
        let mut out = Vec::new();
        let mut samples = 0u64;
        for op in &ops[1..] {
            match op {
                Op::Sample { sample, .. } => {
                    samples += 1;
                    f.observe(sample, |r| out.push(*r))
                }
                Op::Tick(t) => f.tick(*t, |r| out.push(*r)),
                Op::Flush => f.flush(|r| out.push(*r)),
                Op::Cold { series, flags, valid_until_ns } => {
                    f.apply_cold(*series, *flags, *valid_until_ns);
                }
                Op::Reset(_) => unreachable!(),
            }
        }
        f.flush(|r| out.push(*r));
        // Accounting: every sample is in exactly one record, none dropped uncounted.
        let accounted: u64 = out.iter().filter(|r| r.kind != RecordKind::Missing).map(|r| r.count as u64).sum();
        assert_eq!(accounted, samples);
        for r in &out {
            let v = r.verdict;
            assert_eq!(v.flags & RESERVED_MASK, 0);
            assert_eq!(v.confidence, confidence(v.flags));
            assert_eq!(r.count, v.suppressed + 1);
            assert_eq!(Verdict::from_bytes(&v.to_bytes()), Some(v));
            // Suppression is always visible.
            if r.kind == RecordKind::Run || r.kind == RecordKind::Summary || r.count > 1 {
                assert!(v.flags & SUMMARISED != 0);
            }
            // Fail open: with no valid cold table, unchecked is always reported.
            if !cfg.cold_enabled {
                assert!(v.flags & UNCHECKED != 0);
            }
            // Pass action only when no hazard is flagged.
            if v.action == plausibility_core::Action::Pass {
                assert_eq!(v.flags & HAZARD_MASK, 0);
            }
            // Counts survive: summary sums are exact for finite integral inputs is covered by the corpus;
            // here min <= max whenever both are ordered numbers.
            if r.min.is_finite() && r.max.is_finite() {
                assert!(r.min <= r.max);
            }
        }
        assert!(f.series_count() <= cfg.max_series.max(1));
    }
}

#[test]
fn deterministic_replay() {
    let ops = fuzz::batch(77, 300);
    let (a, b) = (run_ops(&ops), run_ops(&ops));
    assert_eq!(a.len(), b.len());
    assert!(a.iter().zip(&b).all(|(x, y)| plausibility_sim::jsonl::records_equal(x, y)));
}
