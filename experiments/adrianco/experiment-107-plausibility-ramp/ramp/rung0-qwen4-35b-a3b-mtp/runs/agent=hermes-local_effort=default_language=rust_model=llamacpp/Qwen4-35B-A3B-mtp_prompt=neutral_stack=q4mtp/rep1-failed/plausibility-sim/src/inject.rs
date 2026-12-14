//! Hazard injectors (ADR 12, DESIGN.md "Hazard injectors"): one per sensor
//! metric hazard, applied to a signal selector for an interval.
//!
//! Seven hazards are detectable by the hot path's deterministic stream checks
//! (missing, overflowed, corrupted, out_of_order, too_rapid, too_infrequent,
//! delayed). Three require the cold path / model (zeroed, version_mismatch,
//! drift); the simulator still injects and records them so the conformance set
//! is complete and the scorer reports the honest hot-path boundary.

use crate::model::SignalSpec;
use plausibility_core::{
    Sample, FLAG_COORDINATION, FLAG_CORRUPTED, FLAG_DEGRADATION, FLAG_DELAYED, FLAG_MISSING,
    FLAG_OUT_OF_ORDER, FLAG_OVERFLOWED, FLAG_TOO_INFREQUENT, FLAG_TOO_RAPID, FLAG_ZEROED,
};

/// The ten sensor-metric hazards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hazard {
    Missing,
    Zeroed,
    Overflowed,
    Corrupted,
    OutOfOrder,
    TooRapid,
    TooInfrequent,
    Delayed,
    VersionMismatch,
    Drift,
}

impl Hazard {
    pub const ALL: [Hazard; 10] = [
        Hazard::Missing,
        Hazard::Zeroed,
        Hazard::Overflowed,
        Hazard::Corrupted,
        Hazard::OutOfOrder,
        Hazard::TooRapid,
        Hazard::TooInfrequent,
        Hazard::Delayed,
        Hazard::VersionMismatch,
        Hazard::Drift,
    ];

    /// The verdict flag bit this hazard sets (SPEC.md §1.1).
    pub fn flag(self) -> u16 {
        match self {
            Hazard::Missing => FLAG_MISSING,
            Hazard::Zeroed => FLAG_ZEROED,
            Hazard::Overflowed => FLAG_OVERFLOWED,
            Hazard::Corrupted => FLAG_CORRUPTED,
            Hazard::OutOfOrder => FLAG_OUT_OF_ORDER,
            Hazard::TooRapid => FLAG_TOO_RAPID,
            Hazard::TooInfrequent => FLAG_TOO_INFREQUENT,
            Hazard::Delayed => FLAG_DELAYED,
            Hazard::VersionMismatch => FLAG_COORDINATION,
            Hazard::Drift => FLAG_DEGRADATION,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Hazard::Missing => "missing",
            Hazard::Zeroed => "zeroed",
            Hazard::Overflowed => "overflowed",
            Hazard::Corrupted => "corrupted",
            Hazard::OutOfOrder => "out_of_order",
            Hazard::TooRapid => "too_rapid",
            Hazard::TooInfrequent => "too_infrequent",
            Hazard::Delayed => "delayed",
            Hazard::VersionMismatch => "version_mismatch",
            Hazard::Drift => "drift",
        }
    }

    pub fn parse(s: &str) -> Option<Hazard> {
        Some(match s {
            "missing" => Hazard::Missing,
            "zeroed" => Hazard::Zeroed,
            "overflowed" => Hazard::Overflowed,
            "corrupted" => Hazard::Corrupted,
            "out_of_order" | "reorder" => Hazard::OutOfOrder,
            "too_rapid" | "burst" => Hazard::TooRapid,
            "too_infrequent" | "thin" => Hazard::TooInfrequent,
            "delayed" | "delay" => Hazard::Delayed,
            "version_mismatch" => Hazard::VersionMismatch,
            "drift" | "degradation" => Hazard::Drift,
            _ => return None,
        })
    }

    /// True if the hot path's deterministic checks can set this hazard's flag.
    pub fn hot_path_detectable(self) -> bool {
        matches!(
            self,
            Hazard::Missing
                | Hazard::Overflowed
                | Hazard::Corrupted
                | Hazard::OutOfOrder
                | Hazard::TooRapid
                | Hazard::TooInfrequent
                | Hazard::Delayed
        )
    }
}

/// How the `corrupted` injector corrupts a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CorruptKind {
    Nan,
    PosInf,
    NegInf,
}

impl CorruptKind {
    pub fn parse(s: &str) -> Option<CorruptKind> {
        Some(match s {
            "nan" => CorruptKind::Nan,
            "posinf" | "+inf" | "inf" => CorruptKind::PosInf,
            "neginf" | "-inf" => CorruptKind::NegInf,
            _ => return None,
        })
    }
    pub fn value(self) -> f64 {
        match self {
            CorruptKind::Nan => f64::NAN,
            CorruptKind::PosInf => f64::INFINITY,
            CorruptKind::NegInf => f64::NEG_INFINITY,
        }
    }
}

/// One hazard injection: a hazard applied to a set of series over an interval.
#[derive(Debug, Clone)]
pub struct Injection {
    pub hazard: Hazard,
    /// Target series ids (resolved from signal names at scenario load).
    pub signals: Vec<u64>,
    pub start_ns: i64,
    pub end_ns: i64,
    /// Derived injections (e.g. a backlog burst following a delay) are scored
    /// as false-positive exclusions, not detection targets (ADR 12).
    pub derived: bool,

    // --- injector parameters (used by the relevant hazard only) ---
    /// too_rapid: divide the interval by this (emit faster).
    pub burst_factor: u64,
    /// too_infrequent: multiply the interval by this (emit slower).
    pub thin_factor: u64,
    /// delayed: add this many × expected_interval to the arrival lag.
    pub delay_factor: u64,
    /// out_of_order: push event_time back by this many × expected_interval.
    pub time_gap_factor: u64,
    /// drift: value change per nanosecond past the injection start (scaled).
    pub drift_per_ns: f64,
    /// corrupted: which non-finite value to inject.
    pub corrupt: CorruptKind,
    /// overflowed: the reset/jump value (below the prior counter value).
    pub reset_to: f64,
    /// zeroed: the value to inject.
    pub zero_value: f64,
}

impl Injection {
    pub fn new(hazard: Hazard, signals: Vec<u64>, start_ns: i64, end_ns: i64) -> Injection {
        Injection {
            hazard,
            signals,
            start_ns,
            end_ns,
            derived: false,
            burst_factor: 1,
            thin_factor: 1,
            delay_factor: 0,
            time_gap_factor: 0,
            drift_per_ns: 0.0,
            corrupt: CorruptKind::Nan,
            reset_to: 0.0,
            zero_value: 0.0,
        }
    }

    pub fn targets(&self, series_id: u64) -> bool {
        self.signals.contains(&series_id)
    }

    pub fn active_at(&self, t: i64) -> bool {
        t >= self.start_ns && t < self.end_ns
    }
}

/// Collect the injections active for a series at time `t`, in a deterministic
/// order (by hazard discriminant, then start, then end).
pub fn active_injections<'a>(
    injections: &'a [Injection],
    series_id: u64,
    t: i64,
) -> Vec<&'a Injection> {
    let mut v: Vec<&Injection> = injections
        .iter()
        .filter(|inj| inj.targets(series_id) && inj.active_at(t))
        .collect();
    v.sort_by_key(|inj| (hazard_order(inj.hazard), inj.start_ns, inj.end_ns));
    v
}

fn hazard_order(h: Hazard) -> u8 {
    Hazard::ALL.iter().position(|x| *x == h).unwrap_or(0) as u8
}

/// Effective emission interval for a series at time `t`, after applying any
/// active too_rapid / too_infrequent injections (deterministic order).
pub fn effective_interval(spec: &SignalSpec, injections: &[Injection], t: i64) -> u64 {
    let base = spec.expected_interval_ns;
    let mut interval = base;
    for inj in active_injections(injections, spec.id, t) {
        match inj.hazard {
            Hazard::TooRapid => {
                let f = inj.burst_factor.max(1);
                interval = (interval / f).max(1);
            }
            Hazard::TooInfrequent => {
                let f = inj.thin_factor.max(1);
                interval = interval.saturating_mul(f);
            }
            _ => {}
        }
    }
    interval
}

/// Apply the value-level injectors to a base sample. Returns None if the sample
/// is dropped (missing). Injectors are applied in deterministic hazard order.
///
/// `arrival_ns` is the un-delayed arrival; the delayed injector may push it.
pub fn transform_sample(
    spec: &SignalSpec,
    injections: &[Injection],
    t: i64,
    base: Sample,
) -> Option<Sample> {
    let mut s = base;
    let mut dropped = false;
    for inj in active_injections(injections, spec.id, t) {
        if dropped {
            break;
        }
        match inj.hazard {
            Hazard::Missing => {
                dropped = true;
            }
            Hazard::Zeroed => {
                s.value = inj.zero_value;
            }
            Hazard::Overflowed => {
                s.value = inj.reset_to;
            }
            Hazard::Corrupted => {
                s.value = inj.corrupt.value();
            }
            Hazard::OutOfOrder => {
                let gap = inj
                    .time_gap_factor
                    .saturating_mul(spec.expected_interval_ns);
                s.event_time_ns = s.event_time_ns.saturating_sub(gap as i64);
            }
            Hazard::Delayed => {
                let d = (inj.delay_factor.saturating_mul(spec.expected_interval_ns)) as i64;
                s.arrival_time_ns = s.arrival_time_ns.saturating_add(d);
            }
            Hazard::Drift => {
                let past = (t - inj.start_ns).max(0) as f64;
                s.value = s.value + inj.drift_per_ns * past;
            }
            // VersionMismatch and the rate hazards do not alter the value.
            Hazard::VersionMismatch | Hazard::TooRapid | Hazard::TooInfrequent => {}
        }
    }
    if dropped {
        None
    } else {
        Some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::model_system;

    fn spec(name: &str) -> SignalSpec {
        model_system().into_iter().find(|s| s.name == name).unwrap()
    }

    #[test]
    fn hazard_flags_match_spec() {
        assert_eq!(Hazard::Missing.flag(), plausibility_core::FLAG_MISSING);
        assert_eq!(Hazard::Zeroed.flag(), plausibility_core::FLAG_ZEROED);
        assert_eq!(Hazard::Drift.flag(), plausibility_core::FLAG_DEGRADATION);
        assert_eq!(
            Hazard::VersionMismatch.flag(),
            plausibility_core::FLAG_COORDINATION
        );
    }

    #[test]
    fn seven_hot_path_detectable() {
        let n = Hazard::ALL
            .iter()
            .filter(|h| h.hot_path_detectable())
            .count();
        assert_eq!(n, 7);
    }

    #[test]
    fn parse_roundtrips() {
        for h in Hazard::ALL {
            assert_eq!(Hazard::parse(h.name()), Some(h));
        }
        assert_eq!(Hazard::parse("nonsense"), None);
    }

    #[test]
    fn missing_drops() {
        let sp = spec("api.latency.zone-a");
        let inj = Injection::new(Hazard::Missing, vec![sp.id], 0, 1000);
        let arr = [inj.clone()];
        let base = Sample {
            series_id: sp.id,
            event_time_ns: 100,
            arrival_time_ns: 100,
            value: 5.0,
            seq: None,
        };
        assert!(transform_sample(&sp, &arr, 100, base).is_none());
        // outside the interval, not dropped
        assert!(transform_sample(&sp, &arr, 2000, base).is_some());
    }

    #[test]
    fn zeroed_and_corrupted() {
        let sp = spec("api.latency.zone-a");
        let base = Sample {
            series_id: sp.id,
            event_time_ns: 100,
            arrival_time_ns: 100,
            value: 5.0,
            seq: None,
        };
        let z = Injection::new(Hazard::Zeroed, vec![sp.id], 0, 1000);
        assert_eq!(transform_sample(&sp, &[z], 100, base).unwrap().value, 0.0);
        let mut c = Injection::new(Hazard::Corrupted, vec![sp.id], 0, 1000);
        c.corrupt = CorruptKind::Nan;
        assert!(transform_sample(&sp, &[c], 100, base)
            .unwrap()
            .value
            .is_nan());
    }

    #[test]
    fn rate_injectors_change_interval() {
        let sp = spec("api.requests.zone-a"); // 100ms
        assert_eq!(effective_interval(&sp, &[], 0), 100_000_000);
        let mut b = Injection::new(Hazard::TooRapid, vec![sp.id], 0, 1000);
        b.burst_factor = 10;
        assert_eq!(effective_interval(&sp, &[b], 100), 10_000_000);
        let mut t = Injection::new(Hazard::TooInfrequent, vec![sp.id], 0, 1000);
        t.thin_factor = 10;
        assert_eq!(effective_interval(&sp, &[t], 100), 1_000_000_000);
    }

    #[test]
    fn delayed_pushes_arrival() {
        let sp = spec("api.latency.zone-a"); // 100ms expected
        let mut d = Injection::new(Hazard::Delayed, vec![sp.id], 0, 1000);
        d.delay_factor = 4;
        let base = Sample {
            series_id: sp.id,
            event_time_ns: 100,
            arrival_time_ns: 100,
            value: 5.0,
            seq: None,
        };
        let out = transform_sample(&sp, &[d], 100, base).unwrap();
        // +4 * 100ms = +400ms
        assert_eq!(out.arrival_time_ns, 100 + 400_000_000);
    }

    #[test]
    fn active_order_is_deterministic() {
        let sp = spec("api.latency.zone-a");
        let i1 = Injection::new(Hazard::Drift, vec![sp.id], 0, 1000);
        let i2 = Injection::new(Hazard::Missing, vec![sp.id], 0, 1000);
        let arr1 = [i1.clone(), i2.clone()];
        let arr2 = [i2.clone(), i1.clone()];
        let a = active_injections(&arr1, sp.id, 100);
        let b = active_injections(&arr2, sp.id, 100);
        assert_eq!(
            a.iter().map(|x| x.hazard).collect::<Vec<_>>(),
            b.iter().map(|x| x.hazard).collect::<Vec<_>>()
        );
    }
}
