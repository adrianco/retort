//! The model system the simulator generates (ADR 12, DESIGN.md "Simulator"):
//! customer load, API, fraud gateway and payment service replicated across
//! zones a/b/c, an observability path (agent, gateway) and controllers
//! (autoscaler, AI SRE agent, operator).
//!
//! The topology is *declared* (the simulator generates exactly this graph),
//! which closes DESIGN.md open question 2 for v1 and is what the cold path
//! consumes as its dependency graph.
//!
//! Value generation is deterministic: a fixed signal list with fixed ids, an
//! integer triangular-wave load factor, and PRNG noise converted from integers
//! exactly once. Counters are exact monotonic ramps; gauges are load-scaled
//! base plus noise.

/// Replication zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    A,
    B,
    C,
}

impl Zone {
    pub fn suffix(self) -> &'static str {
        match self {
            Zone::A => "zone-a",
            Zone::B => "zone-b",
            Zone::C => "zone-c",
        }
    }
    pub const ALL: [Zone; 3] = [Zone::A, Zone::B, Zone::C];
}

/// A component of the model system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Component {
    Customer,
    Api,
    FraudGateway,
    PaymentService,
    Agent,
    Gateway,
    Autoscaler,
    AiSre,
    Operator,
}

impl Component {
    pub fn name(self) -> &'static str {
        match self {
            Component::Customer => "customer",
            Component::Api => "api",
            Component::FraudGateway => "fraud",
            Component::PaymentService => "payment",
            Component::Agent => "agent",
            Component::Gateway => "gateway",
            Component::Autoscaler => "autoscaler",
            Component::AiSre => "ai_sre",
            Component::Operator => "operator",
        }
    }
}

/// Whether a signal is a monotonic counter or a gauge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignalKind {
    Gauge,
    Counter,
}

/// One generated signal (a time series the hot path sees as a `series_id`).
#[derive(Debug, Clone)]
pub struct SignalSpec {
    pub id: u64,
    pub name: String,
    pub component: Component,
    pub zone: Option<Zone>,
    pub kind: SignalKind,
    pub expected_interval_ns: u64,
    pub base_value: f64,
    pub load_driven: bool,
    /// Counters ramp exactly; this is the per-sample increment.
    pub counter_rate: f64,
    /// Gauge noise sigma (gauges only).
    pub noise_sigma: f64,
}

impl SignalSpec {
    pub fn is_counter(&self) -> bool {
        self.kind == SignalKind::Counter
    }
}

/// Diurnal / load profile: an integer triangular wave, deterministic.
#[derive(Debug, Clone, Copy)]
pub struct LoadProfile {
    pub period_ns: i64,
    /// Scaled bounds of the load factor (value / SCALE).
    pub min_scaled: i64,
    pub max_scaled: i64,
    pub scale: i64,
}

impl Default for LoadProfile {
    fn default() -> Self {
        LoadProfile {
            period_ns: 30_000_000_000, // 30 s diurnal period
            min_scaled: 80,            // 0.8x
            max_scaled: 120,           // 1.2x
            scale: 100,
        }
    }
}

impl LoadProfile {
    /// Integer triangular wave in `[min_scaled, max_scaled]` at time `t`.
    /// Pure integer arithmetic so the stream is platform-independent.
    pub fn factor_scaled(&self, t: i64) -> i64 {
        if self.period_ns <= 0 || self.max_scaled <= self.min_scaled {
            return self.min_scaled.max(self.scale);
        }
        let p = t.rem_euclid(self.period_ns);
        let half = self.period_ns / 2;
        // triangle: rises 0..half, falls half..period
        let frac = if p < half { p } else { self.period_ns - p };
        self.min_scaled + (self.max_scaled - self.min_scaled) * frac / half
    }

    /// Load factor as an f64 (one exact conversion from the integer wave).
    pub fn factor(&self, t: i64) -> f64 {
        self.factor_scaled(t) as f64 / self.scale as f64
    }
}

const MS: u64 = 1_000_000;

/// Build the fixed model system. Ids are assigned 1..N in this exact order, so
/// they are stable across runs and platforms.
pub fn model_system() -> Vec<SignalSpec> {
    let mut out = Vec::new();
    let mut next_id = 1u64;
    let mut push = |out: &mut Vec<SignalSpec>,
                    name: &str,
                    component: Component,
                    zone: Option<Zone>,
                    kind: SignalKind,
                    interval_ms: u64,
                    base: f64,
                    load_driven: bool,
                    rate: f64,
                    sigma: f64| {
        out.push(SignalSpec {
            id: next_id,
            name: name.to_string(),
            component,
            zone,
            kind,
            expected_interval_ns: interval_ms * MS,
            base_value: base,
            load_driven,
            counter_rate: rate,
            noise_sigma: sigma,
        });
        next_id += 1;
    };

    // Customer load (the driver signal).
    push(
        &mut out,
        "customer.load",
        Component::Customer,
        None,
        SignalKind::Gauge,
        1000,
        100.0,
        false,
        0.0,
        2.0,
    );

    // Per-zone service signals.
    for z in Zone::ALL {
        let zs = z.suffix();
        // API: requests (counter), latency (gauge), errors (counter)
        push(
            &mut out,
            &format!("api.requests.{zs}"),
            Component::Api,
            Some(z),
            SignalKind::Counter,
            100,
            0.0,
            true,
            50.0,
            0.0,
        );
        push(
            &mut out,
            &format!("api.latency.{zs}"),
            Component::Api,
            Some(z),
            SignalKind::Gauge,
            100,
            25.0,
            true,
            0.0,
            1.5,
        );
        push(
            &mut out,
            &format!("api.errors.{zs}"),
            Component::Api,
            Some(z),
            SignalKind::Counter,
            1000,
            0.0,
            true,
            1.0,
            0.0,
        );
        // Fraud gateway: decisions (counter), latency (gauge)
        push(
            &mut out,
            &format!("fraud.decisions.{zs}"),
            Component::FraudGateway,
            Some(z),
            SignalKind::Counter,
            200,
            0.0,
            true,
            20.0,
            0.0,
        );
        push(
            &mut out,
            &format!("fraud.latency.{zs}"),
            Component::FraudGateway,
            Some(z),
            SignalKind::Gauge,
            200,
            40.0,
            true,
            0.0,
            2.0,
        );
        // Payment service: transactions (counter), latency (gauge)
        push(
            &mut out,
            &format!("payment.transactions.{zs}"),
            Component::PaymentService,
            Some(z),
            SignalKind::Counter,
            250,
            0.0,
            true,
            15.0,
            0.0,
        );
        push(
            &mut out,
            &format!("payment.latency.{zs}"),
            Component::PaymentService,
            Some(z),
            SignalKind::Gauge,
            250,
            60.0,
            true,
            0.0,
            3.0,
        );
        // Observability path: agent heartbeat, gateway queue depth
        push(
            &mut out,
            &format!("agent.heartbeat.{zs}"),
            Component::Agent,
            Some(z),
            SignalKind::Gauge,
            1000,
            1.0,
            false,
            0.0,
            0.0,
        );
        push(
            &mut out,
            &format!("gateway.queue.{zs}"),
            Component::Gateway,
            Some(z),
            SignalKind::Gauge,
            500,
            5.0,
            true,
            0.0,
            1.0,
        );
    }

    // Controllers (emit actions; carry control contracts in later milestones).
    push(
        &mut out,
        "autoscaler.scale.actions",
        Component::Autoscaler,
        None,
        SignalKind::Counter,
        5000,
        0.0,
        false,
        1.0,
        0.0,
    );
    push(
        &mut out,
        "ai_sre.recommendations",
        Component::AiSre,
        None,
        SignalKind::Counter,
        5000,
        0.0,
        false,
        1.0,
        0.0,
    );
    push(
        &mut out,
        "operator.interventions",
        Component::Operator,
        None,
        SignalKind::Counter,
        10_000,
        0.0,
        false,
        1.0,
        0.0,
    );

    out
}

/// Look up a signal by name.
pub fn find_signal<'a>(specs: &'a [SignalSpec], name: &str) -> Option<&'a SignalSpec> {
    specs.iter().find(|s| s.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_system_is_stable() {
        let a = model_system();
        let b = model_system();
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(b.iter()) {
            assert_eq!(x.id, y.id);
            assert_eq!(x.name, y.name);
        }
        // ids are 1..N
        for (i, s) in a.iter().enumerate() {
            assert_eq!(s.id, i as u64 + 1);
        }
    }

    #[test]
    fn names_are_unique() {
        let specs = model_system();
        let mut names: Vec<_> = specs.iter().map(|s| s.name.as_str()).collect();
        let n = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), n);
    }

    #[test]
    fn expected_names_exist() {
        let specs = model_system();
        for name in [
            "customer.load",
            "api.requests.zone-a",
            "api.latency.zone-b",
            "payment.transactions.zone-c",
            "agent.heartbeat.zone-a",
            "autoscaler.scale.actions",
        ] {
            assert!(find_signal(&specs, name).is_some(), "missing {name}");
        }
    }

    #[test]
    fn load_factor_is_bounded_and_deterministic() {
        let lp = LoadProfile::default();
        for t in [
            0,
            1,
            7,
            1000,
            15_000_000_000,
            30_000_000_000,
            45_000_000_000,
        ] {
            let f = lp.factor(t);
            assert!((0.8..=1.21).contains(&f), "t={t} f={f}");
            assert_eq!(f, lp.factor(t));
        }
        // triangular wave peaks at half period
        assert!((lp.factor(15_000_000_000) - 1.2).abs() < 1e-9);
        assert!((lp.factor(0) - 0.8).abs() < 1e-9);
    }

    #[test]
    fn counters_vs_gauges() {
        let specs = model_system();
        let api_req = find_signal(&specs, "api.requests.zone-a").unwrap();
        assert!(api_req.is_counter());
        let api_lat = find_signal(&specs, "api.latency.zone-a").unwrap();
        assert!(!api_lat.is_counter());
        assert!(api_lat.load_driven);
        let hb = find_signal(&specs, "agent.heartbeat.zone-a").unwrap();
        assert!(!hb.load_driven);
    }
}
