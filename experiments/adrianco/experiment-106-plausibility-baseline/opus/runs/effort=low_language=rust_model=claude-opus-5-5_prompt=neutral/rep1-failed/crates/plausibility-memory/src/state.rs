//! State memory (ADR 14 item 3): windows of multi-signal state embedded with
//! a deterministic feature embedder (per-signal normalised quantiles and
//! hazard counts) and compared with labelled healthy and incident states by
//! nearest neighbour, with recency weighting standing in for
//! `ruvector-temporal-coherence`.

use plausibility_core::{Record, RecordKind, HAZARD_MASK};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Label {
    Healthy,
    Incident(String),
}

/// Embed a window of records for a fixed list of series: for each series
/// [p10, p50, p90 of values divided by the series reference scale, hazard fraction].
pub fn embed_window(records: &[Record], series: &[u64], scales: &[f64]) -> Vec<f64> {
    let mut out = Vec::with_capacity(series.len() * 4);
    for (k, id) in series.iter().enumerate() {
        let mut vals: Vec<f64> = records
            .iter()
            .filter(|r| r.series == *id && r.kind != RecordKind::Missing && r.last.is_finite())
            .map(|r| r.last)
            .collect();
        let n_all = records.iter().filter(|r| r.series == *id).count().max(1);
        let n_haz = records.iter().filter(|r| r.series == *id && r.verdict.flags & HAZARD_MASK != 0).count();
        vals.sort_by(|a, b| a.total_cmp(b));
        let maxabs = scales.get(k).copied().unwrap_or(1.0).abs().max(1e-9);
        let q = |p: usize| if vals.is_empty() { 0.0 } else { vals[(vals.len() - 1) * p / 100] / maxabs };
        out.extend([q(10), q(50), q(90), n_haz as f64 / n_all as f64]);
    }
    out
}

pub struct StateMemory {
    entries: Vec<(Vec<f64>, Label, u64)>,
    /// Recency half-life in insertion steps.
    pub half_life: u64,
    clock: u64,
}

impl StateMemory {
    pub fn new(half_life: u64) -> Self {
        StateMemory { entries: vec![], half_life: half_life.max(1), clock: 0 }
    }

    pub fn remember(&mut self, v: Vec<f64>, label: Label) {
        self.clock += 1;
        self.entries.push((v, label, self.clock));
    }

    /// Nearest labelled state, by Euclidean distance inflated for old entries.
    pub fn nearest(&self, v: &[f64]) -> Option<(&Label, f64)> {
        self.entries
            .iter()
            .map(|(e, l, t)| {
                let d = e.iter().zip(v).map(|(a, b)| (a - b) * (a - b)).sum::<f64>().sqrt();
                let age = (self.clock - t) as f64 / self.half_life as f64;
                (l, d * (1.0 + age * 0.1))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plausibility_core::*;

    fn rec(series: u64, v: f64, flags: u16) -> Record {
        let mut f = Filter::new(4, Table::default());
        let mut out = None;
        f.observe(&Sample { series, event_ns: 0, arrival_ns: 0, seq: None, value: v }, &mut |r| out = Some(*r));
        let mut r = out.unwrap();
        r.verdict.flags = flags;
        r
    }

    #[test]
    fn recalls_closest_labelled_state() {
        let healthy: Vec<_> = (0..10).map(|i| rec(1, 100.0 + i as f64, 0)).chain((0..10).map(|_| rec(2, 50.0, 0))).collect();
        let incident: Vec<_> = (0..10).map(|_| rec(1, 0.0, ZEROED)).chain((0..10).map(|_| rec(2, 50.0, 0))).collect();
        let mut m = StateMemory::new(100);
        m.remember(embed_window(&healthy, &[1, 2], &[100.0, 100.0]), Label::Healthy);
        m.remember(embed_window(&incident, &[1, 2], &[100.0, 100.0]), Label::Incident("zone-failure".into()));
        let probe: Vec<_> = (0..10).map(|_| rec(1, 1.0, ZEROED)).chain((0..10).map(|_| rec(2, 49.0, 0))).collect();
        let (l, _) = m.nearest(&embed_window(&probe, &[1, 2], &[100.0, 100.0])).unwrap();
        assert_eq!(*l, Label::Incident("zone-failure".into()));
    }
}
