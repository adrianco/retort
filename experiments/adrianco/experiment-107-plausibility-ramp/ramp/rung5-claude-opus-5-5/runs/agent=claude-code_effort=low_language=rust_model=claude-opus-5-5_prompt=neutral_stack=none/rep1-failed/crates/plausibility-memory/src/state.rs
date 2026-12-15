//! State memory (ADR 14 §3) and operator feedback (§4).
use std::collections::BTreeMap;

/// Deterministic feature embedding of a window: per-signal normalised
/// quantiles (p10, p50, p90 relative to p50 baseline) and hazard counts.
pub fn embed_window(signals: &[(Vec<f64>, u32)]) -> Vec<f32> {
    let mut out = Vec::with_capacity(signals.len() * 4);
    for (vals, hazards) in signals {
        let mut v: Vec<f64> = vals.iter().copied().filter(|x| x.is_finite()).collect();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let q = |p: f64| if v.is_empty() { 0.0 } else { v[((v.len() - 1) as f64 * p) as usize] };
        let scale = q(0.5).abs().max(1e-9);
        out.extend([(q(0.1) / scale) as f32, 1.0, (q(0.9) / scale) as f32, *hazards as f32]);
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub enum Label { Healthy, Incident(String) }

/// Labelled states with nearest-neighbour recall (`ruvector-core` role) and
/// recency gating (`ruvector-temporal-coherence` role: older states weigh less).
#[derive(Default)]
pub struct StateMemory { states: Vec<(Vec<f32>, Label, i64)>, pub half_life_ns: i64 }

impl StateMemory {
    pub fn new(half_life_ns: i64) -> Self { StateMemory { states: vec![], half_life_ns } }
    pub fn remember(&mut self, v: Vec<f32>, l: Label, t: i64) { self.states.push((v, l, t)); }
    /// Closest state by recency-weighted Euclidean distance.
    pub fn recall(&self, v: &[f32], now: i64) -> Option<(&Label, f32)> {
        self.states.iter().filter(|s| s.0.len() == v.len()).map(|(s, l, t)| {
            let d: f32 = s.iter().zip(v).map(|(a, b)| (a - b) * (a - b)).sum::<f32>().sqrt();
            let age = (now - t).max(0) as f64 / self.half_life_ns.max(1) as f64;
            (l, d * (1.0 + age as f32 * 0.1))
        }).min_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
    }
}

/// Operator feedback: dismissals suppress a flag for a series after enough
/// evidence (proof-gate role: minimum evidence before changing behaviour),
/// within bounded limits; confirmations re-enable it.
#[derive(Default, Clone, Debug)]
pub struct Feedback { dismiss: BTreeMap<(u64, u16), u32>, pub min_evidence: u32 }

impl Feedback {
    pub fn record(&mut self, series: u64, flag: u16, confirmed: bool) {
        let e = self.dismiss.entry((series, flag)).or_default();
        if confirmed { *e = 0; } else { *e = (*e + 1).min(1000); }
    }
    pub fn apply(&self, series: u64, flags: u16) -> u16 {
        let need = self.min_evidence.max(3);
        let mut f = flags;
        for (&(s, fl), &n) in &self.dismiss { if s == series && n >= need { f &= !fl; } }
        f
    }
}
