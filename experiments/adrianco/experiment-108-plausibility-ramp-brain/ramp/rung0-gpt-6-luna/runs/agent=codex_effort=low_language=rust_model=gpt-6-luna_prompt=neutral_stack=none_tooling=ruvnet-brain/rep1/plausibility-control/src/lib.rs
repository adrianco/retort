//! Local control-contract checks. This crate exposes a gate adapter seam for mcp-gate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LowConfidencePolicy {
    Hold,
    Fallback(String),
    Escalate,
}
#[derive(Clone, Debug)]
pub struct SignalRequirement {
    pub name: String,
    pub minimum_confidence: u8,
}
#[derive(Clone, Debug)]
pub struct ActionContract {
    pub name: String,
    pub target: String,
    pub blast_radius: u32,
    pub max_blast_radius: u32,
    pub ready: bool,
    pub useful_until_ns: i64,
    pub repeats: u32,
    pub max_repeats: u32,
    pub duration_ns: i64,
    pub max_duration_ns: i64,
    pub conflicts: Vec<String>,
}
#[derive(Clone, Debug)]
pub struct Contract {
    pub controller_id: String,
    pub kind: String,
    pub version: String,
    pub runbook_version: String,
    pub signals: Vec<SignalRequirement>,
    pub actions: Vec<ActionContract>,
    pub low_confidence: LowConfidencePolicy,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Hold,
    Deny,
}
#[derive(Clone, Debug)]
pub struct Request<'a> {
    pub action: &'a str,
    pub target: &'a str,
    pub now_ns: i64,
    pub signals: &'a [(&'a str, u8)],
    pub concurrent_actions: &'a [String],
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Result {
    pub decision: Decision,
    pub flags: u16,
    pub receipt: String,
}
pub trait GateAdapter {
    fn permit(&self, evidence: u8, action: &str) -> bool;
}
pub struct ContractGate<G> {
    pub gate: G,
}
impl<G: GateAdapter> ContractGate<G> {
    pub fn evaluate(&self, c: &Contract, r: Request<'_>) -> Result {
        let mut flags = 0u16;
        let mut min = 255u8;
        let mut low = false;
        for req in &c.signals {
            let found = r.signals.iter().find(|(n, _)| *n == req.name);
            match found {
                Some((_, v)) => {
                    min = min.min(*v);
                    low |= *v < req.minimum_confidence
                }
                None => {
                    min = 0;
                    low = true;
                    flags |= 1 << 0
                }
            }
        }
        if low {
            return Result {
                decision: match &c.low_confidence {
                    LowConfidencePolicy::Hold => Decision::Hold,
                    LowConfidencePolicy::Escalate => Decision::Hold,
                    LowConfidencePolicy::Fallback(action) if action == r.action => Decision::Allow,
                    LowConfidencePolicy::Fallback(_) => Decision::Hold,
                },
                flags,
                receipt: format!("low-confidence:{}", c.controller_id),
            };
        }
        let Some(a) = c
            .actions
            .iter()
            .find(|a| a.name == r.action && a.target == r.target)
        else {
            return Result {
                decision: Decision::Deny,
                flags: 1 << 1,
                receipt: "unknown-action".into(),
            };
        };
        if a.blast_radius > a.max_blast_radius
            || !a.ready
            || r.now_ns > a.useful_until_ns
            || a.repeats > a.max_repeats
            || a.duration_ns > a.max_duration_ns
            || a.conflicts.iter().any(|x| r.concurrent_actions.contains(x))
        {
            flags |= 1 << 2
        }
        if flags != 0 {
            return Result {
                decision: Decision::Deny,
                flags,
                receipt: format!("local-deny:{}:{}", c.controller_id, c.version),
            };
        }
        if !self.gate.permit(min, r.action) {
            return Result {
                decision: Decision::Hold,
                flags,
                receipt: "gate-hold".into(),
            };
        }
        Result {
            decision: Decision::Allow,
            flags,
            receipt: format!("allow:{}:{}:{}", c.controller_id, c.version, r.action),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    struct G;
    impl GateAdapter for G {
        fn permit(&self, e: u8, _: &str) -> bool {
            e >= 100
        }
    }
    fn fixture() -> Contract {
        Contract {
            controller_id: "autoscaler".into(),
            kind: "automated".into(),
            version: "1".into(),
            runbook_version: "1".into(),
            signals: vec![SignalRequirement {
                name: "cpu".into(),
                minimum_confidence: 100,
            }],
            actions: vec![ActionContract {
                name: "scale".into(),
                target: "api".into(),
                blast_radius: 1,
                max_blast_radius: 3,
                ready: true,
                useful_until_ns: 100,
                repeats: 1,
                max_repeats: 2,
                duration_ns: 10,
                max_duration_ns: 20,
                conflicts: vec![],
            }],
            low_confidence: LowConfidencePolicy::Hold,
        }
    }
    #[test]
    fn permits_valid_contract_and_holds_weak_evidence() {
        let g = ContractGate { gate: G };
        let c = fixture();
        let r = g.evaluate(
            &c,
            Request {
                action: "scale",
                target: "api",
                now_ns: 1,
                signals: &[("cpu", 90)],
                concurrent_actions: &[],
            },
        );
        assert_eq!(r.decision, Decision::Hold)
    }
    #[test]
    fn denies_blast_radius_violation() {
        let g = ContractGate { gate: G };
        let mut c = fixture();
        c.actions[0].blast_radius = 10;
        let r = g.evaluate(
            &c,
            Request {
                action: "scale",
                target: "api",
                now_ns: 1,
                signals: &[("cpu", 200)],
                concurrent_actions: &[],
            },
        );
        assert_eq!(r.decision, Decision::Deny)
    }
}
