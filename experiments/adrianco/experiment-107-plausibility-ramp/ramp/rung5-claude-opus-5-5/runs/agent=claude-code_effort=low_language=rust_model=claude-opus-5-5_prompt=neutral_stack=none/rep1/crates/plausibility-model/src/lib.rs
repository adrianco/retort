//! Model filter (ADR 15). Watches proxies for a controller's process model:
//! expected effect versus observed, input confidence, and version/update
//! timing. Emits the eight model-hazard flags per controller.
use plausibility_control::{Contract, Direction};
use plausibility_memory::{Cusum, Drift};
use std::collections::BTreeMap;

pub mod mflags {
    pub const MISMATCH: u16 = 1 << 0;
    pub const MISSING_INPUTS: u16 = 1 << 1;
    pub const MISSING_UPDATES: u16 = 1 << 2;
    pub const TOO_RAPID: u16 = 1 << 3;
    pub const INFREQUENT: u16 = 1 << 4;
    pub const DELAYED: u16 = 1 << 5;
    pub const COORDINATION: u16 = 1 << 6;
    pub const DEGRADATION: u16 = 1 << 7;
    pub const NAMES: [&str; 8] = ["model_mismatch", "missing_inputs", "missing_updates", "too_rapid", "infrequent", "delayed", "coordination", "degradation"];
}

/// Confidence below which a sample is excluded from effect tracking.
pub const MIN_CONFIDENCE: u8 = 128;
/// System changes since the last contract revision that make it "infrequent".
pub const INFREQUENT_CHANGES: usize = 5;

#[derive(Clone, Debug)]
struct Pending { controller: String, action: String, signal: String, direction: Direction, magnitude: f64, baseline: f64, deadline_ns: i64, learned: bool }

#[derive(Clone, Debug, Default)]
struct Ctl { contract_versions: Vec<(i64, String)>, last_read_ns: Option<i64>, error: Option<Cusum>, mismatches: u32, evaluated: u32 }

#[derive(Clone, Debug, PartialEq)]
pub struct Report { pub controller: String, pub flags: u16, pub confidence: u8, pub detail: Vec<String> }

#[derive(Default)]
pub struct ModelFilter {
    pub contracts: BTreeMap<String, Contract>,
    signals: BTreeMap<String, (f64, u8, i64)>,
    pending: Vec<Pending>,
    ctl: BTreeMap<String, Ctl>,
    system_changes: Vec<i64>,
    learned: BTreeMap<(String, String), (f64, u32)>, // (action, signal) -> (mean delta, n)
    targets: BTreeMap<String, Vec<String>>, // target -> controllers acting on it
}

impl ModelFilter {
    pub fn new() -> Self { Self::default() }

    pub fn set_contract(&mut self, c: Contract, now_ns: i64) {
        let e = self.ctl.entry(c.controller_id.clone()).or_default();
        let ver = format!("{}/{}", c.version, c.config_version);
        if e.contract_versions.last().map(|v| v.1 != ver).unwrap_or(true) { e.contract_versions.push((now_ns, ver)); }
        self.contracts.insert(c.controller_id.clone(), c);
    }

    /// A verdict-weighted sample of a signal (low-confidence samples excluded from values).
    pub fn observe(&mut self, signal: &str, value: f64, confidence: u8, t: i64) {
        match self.signals.get_mut(signal) {
            Some(s) => { s.1 = confidence; if confidence >= MIN_CONFIDENCE && value.is_finite() { s.0 = value; s.2 = t; } }
            None => { self.signals.insert(signal.into(), (if confidence >= MIN_CONFIDENCE { value } else { f64::NAN }, confidence, t)); }
        }
    }

    /// The controller read its inputs; `sample_ns` is the newest sample it saw.
    pub fn on_read(&mut self, controller: &str, sample_ns: i64) { self.ctl.entry(controller.into()).or_default().last_read_ns = Some(sample_ns); }

    /// A deploy or topology change in the controlled system.
    pub fn on_system_change(&mut self, now_ns: i64) { self.system_changes.push(now_ns); }

    /// The control filter allowed an action: register its expected effects.
    pub fn on_action(&mut self, controller: &str, action: &str, target: &str, now_ns: i64) {
        let tl = self.targets.entry(target.into()).or_default();
        if !tl.iter().any(|c| c == controller) { tl.push(controller.into()); }
        let Some(c) = self.contracts.get(controller) else { return };
        let mut effects: Vec<(String, Direction, f64, i64, bool)> = c.effects.iter().filter(|e| e.action == action).map(|e| (e.signal.clone(), e.direction, e.magnitude, e.deadline_ms, e.learned)).collect();
        if effects.is_empty() {
            // Learned expectation from past action/outcome pairs (sona role).
            for ((a, sig), (mean, n)) in &self.learned {
                if a == action && *n >= 3 { effects.push((sig.clone(), if *mean >= 0.0 { Direction::Up } else { Direction::Down }, mean.abs(), c.time_constant_ms, true)); }
            }
        }
        for (signal, direction, magnitude, deadline_ms, learned) in effects {
            if let Some(&(b, conf, _)) = self.signals.get(&signal) {
                if conf >= MIN_CONFIDENCE && b.is_finite() {
                    self.pending.push(Pending { controller: controller.into(), action: action.into(), signal, direction, magnitude, baseline: b, deadline_ns: now_ns + deadline_ms * 1_000_000, learned });
                }
            }
        }
    }

    /// Record an observed outcome to learn an undeclared effect.
    pub fn learn(&mut self, action: &str, signal: &str, delta: f64) {
        let e = self.learned.entry((action.into(), signal.into())).or_insert((0.0, 0));
        e.1 += 1;
        e.0 += (delta - e.0) / e.1 as f64;
    }

    /// Evaluate all controllers at `now_ns`.
    pub fn evaluate(&mut self, now_ns: i64) -> Vec<Report> {
        use mflags::*;
        let mut flags: BTreeMap<String, (u16, Vec<String>, bool)> = self.contracts.keys().map(|k| (k.clone(), (0u16, vec![], false))).collect();
        // Expected effect versus observed.
        let (due, rest): (Vec<Pending>, Vec<Pending>) = self.pending.drain(..).partition(|p| now_ns >= p.deadline_ns);
        self.pending = rest;
        for p in due {
            let Some(&(v, _, _)) = self.signals.get(&p.signal) else { continue };
            let observed = v - p.baseline;
            let expected = match p.direction { Direction::Up => p.magnitude, Direction::Down => -p.magnitude, Direction::None => 0.0 };
            let ok = match p.direction { Direction::Up => observed >= 0.5 * p.magnitude, Direction::Down => -observed >= 0.5 * p.magnitude, Direction::None => true };
            let err = (observed - expected).abs() / p.magnitude.max(1.0);
            let c = self.ctl.entry(p.controller.clone()).or_default();
            c.evaluated += 1;
            c.error.get_or_insert_with(|| Cusum::new(0.5, 2.0, 0)).update(err);
            let e = flags.entry(p.controller.clone()).or_default();
            if !ok {
                c.mismatches += 1;
                e.0 |= MISMATCH;
                e.1.push(format!("{} expected {} {:.1} on {}, observed {:+.1}", p.action, if expected < 0.0 { "down" } else { "up" }, p.magnitude, p.signal, observed));
                e.2 |= p.learned;
            }
        }
        for (id, c) in &self.contracts {
            let st = self.ctl.entry(id.clone()).or_default();
            let e = flags.get_mut(id).unwrap();
            if st.error.as_ref().map(|x| x.alarm()).unwrap_or(false) { e.0 |= DEGRADATION; e.1.push("prediction error trending up".into()); }
            for s in &c.signals {
                if self.signals.get(&s.series).map(|x| x.1 < s.min_confidence).unwrap_or(true) { e.0 |= MISSING_INPUTS; e.1.push(format!("input {} absent or low confidence", s.series)); }
            }
            let last_rev = st.contract_versions.last().map(|v| v.0).unwrap_or(i64::MIN);
            let tc = c.time_constant_ms * 1_000_000;
            let since: Vec<&i64> = self.system_changes.iter().filter(|&&t| t > last_rev).collect();
            if since.iter().any(|&&t| now_ns - t > tc) { e.0 |= MISSING_UPDATES; e.1.push("system changed and the model did not".into()); }
            if since.len() >= INFREQUENT_CHANGES { e.0 |= INFREQUENT; e.1.push(format!("{} system changes since last revision", since.len())); }
            let min_deadline = c.effects.iter().map(|x| x.deadline_ms).min().unwrap_or(c.time_constant_ms) * 1_000_000;
            if st.contract_versions.windows(2).any(|w| w[1].0 - w[0].0 < min_deadline) { e.0 |= TOO_RAPID; e.1.push("configuration changing faster than its effects can be seen".into()); }
            if let Some(r) = st.last_read_ns { if now_ns - r > tc { e.0 |= DELAYED; e.1.push("controller's view lags the system".into()); } }
        }
        for ctls in self.targets.values() {
            let vers: Vec<(&String, String)> = ctls.iter().filter_map(|c| self.contracts.get(c).map(|k| (c, k.version.clone()))).collect();
            if vers.iter().any(|v| v.1 != vers[0].1) {
                for (c, _) in &vers { if let Some(e) = flags.get_mut(*c) { e.0 |= COORDINATION; e.1.push("controllers of one target hold different versions".into()); } }
            }
        }
        let mut out = vec![];
        for (k, (f, d, learned)) in flags {
            let conf = (255u32.saturating_sub(50 * f.count_ones())) as u8;
            out.push(Report { controller: k, flags: f, confidence: if learned { conf / 2 } else { conf }, detail: d });
        }
        out
    }
}

#[cfg(test)]
mod tests;
