//! Control filter (ADR 13): checks a proposed action against the declared contract and the
//! confidence of the signals the controller read, and returns allow / hold / deny with flags and a receipt.
//! `mcp-gate` is not linked in this build; `decide` is the in-process equivalent.
use crate::contract::{Contract, Policy};
use std::collections::BTreeMap;

pub mod cflags {
    pub const UNDECLARED: u16 = 1 << 0; // action not in the contract
    pub const BLAST_RADIUS: u16 = 1 << 1;
    pub const TOO_RAPID: u16 = 1 << 2; // repeats exceeded within the window
    pub const CONFLICT: u16 = 1 << 3; // conflicting action recently allowed
    pub const LOW_CONFIDENCE: u16 = 1 << 4;
    pub const NOT_READY: u16 = 1 << 5;
    pub const STALE_CONTRACT: u16 = 1 << 6;
}

#[derive(Clone, Debug, PartialEq)]
pub enum Decision {
    Allow,
    Hold,
    Deny,
    /// Substitute the fallback action named by the contract.
    Fallback(String),
}

#[derive(Clone, Debug)]
pub struct ActionRequest {
    pub action: String,
    pub targets: u32,
    pub t: i64,
    /// Confidence (0..=255) of each signal the controller read for this decision.
    pub signal_confidence: Vec<(String, u8)>,
    pub contract_version: String,
    pub ready: bool,
}

#[derive(Clone, Debug)]
pub struct Outcome {
    pub decision: Decision,
    pub flags: u16,
    pub receipt: u64,
}

pub struct ControlFilter {
    contract: Contract,
    allowed: BTreeMap<String, Vec<i64>>,
}

fn fnv(parts: &[&str]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for p in parts {
        for b in p.bytes().chain([0u8]) {
            h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01B3);
        }
    }
    h
}

impl ControlFilter {
    pub fn new(contract: Contract) -> ControlFilter {
        ControlFilter { contract, allowed: BTreeMap::new() }
    }

    pub fn decide(&mut self, req: &ActionRequest) -> Outcome {
        let mut fl = 0u16;
        let mut deny = false;
        let mut hold = false;
        let c = &self.contract;
        match c.actions.iter().find(|a| a.name == req.action) {
            None => {
                fl |= cflags::UNDECLARED;
                deny = true;
            }
            Some(a) => {
                if req.targets > a.blast_radius {
                    fl |= cflags::BLAST_RADIUS;
                    deny = true;
                }
                let recent = self.allowed.get(&a.name).map_or(0, |v| v.iter().filter(|t| req.t - **t < a.window_ns).count());
                if recent as u32 >= a.max_repeats {
                    fl |= cflags::TOO_RAPID;
                    hold = true;
                }
                for other in &a.conflicts {
                    if let Some(v) = self.allowed.get(other) {
                        if v.iter().any(|t| req.t - *t < a.window_ns) {
                            fl |= cflags::CONFLICT;
                            deny = true;
                        }
                    }
                }
                if !req.ready && a.readiness_signal.is_some() {
                    fl |= cflags::NOT_READY;
                    hold = true;
                }
            }
        }
        if req.contract_version != c.controller_version {
            fl |= cflags::STALE_CONTRACT;
            hold = true;
        }
        let low = c.reads.iter().any(|r| {
            req.signal_confidence.iter().find(|(n, _)| n == &r.name).map_or(true, |(_, conf)| *conf < r.min_confidence)
        });
        if low {
            fl |= cflags::LOW_CONFIDENCE;
        }
        let decision = if deny {
            Decision::Deny
        } else if low {
            match &c.policy {
                Policy::Hold => Decision::Hold,
                Policy::Escalate => Decision::Deny,
                Policy::Fallback(f) => Decision::Fallback(f.clone()),
            }
        } else if hold {
            Decision::Hold
        } else {
            Decision::Allow
        };
        if decision == Decision::Allow {
            self.allowed.entry(req.action.clone()).or_default().push(req.t);
        }
        let receipt = fnv(&[&c.controller, &req.action, &req.t.to_string(), &fl.to_string(), &format!("{:?}", decision)]);
        Outcome { decision, flags: fl, receipt }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::{parse, EXAMPLE};

    fn req(action: &str, t: i64, conf: u8) -> ActionRequest {
        ActionRequest { action: action.into(), targets: 1, t, signal_confidence: vec![("payment.latency_ms".into(), conf)], contract_version: "3.1".into(), ready: true }
    }
    fn f() -> ControlFilter {
        ControlFilter::new(parse(EXAMPLE).unwrap())
    }

    #[test]
    fn allows_a_good_action() {
        let o = f().decide(&req("scale_up", 0, 250));
        assert_eq!((o.decision, o.flags), (Decision::Allow, 0));
    }
    #[test]
    fn denies_undeclared_and_oversized() {
        let mut ff = f();
        assert_eq!(ff.decide(&req("format_disk", 0, 250)).flags & cflags::UNDECLARED, cflags::UNDECLARED);
        let mut r = req("scale_up", 0, 250);
        r.targets = 9;
        assert_eq!(ff.decide(&r).decision, Decision::Deny);
    }
    #[test]
    fn repeats_hold_and_conflicts_deny() {
        let mut ff = f();
        const S: i64 = 1_000_000_000;
        assert_eq!(ff.decide(&req("scale_up", 0, 250)).decision, Decision::Allow);
        assert_eq!(ff.decide(&req("scale_up", S, 250)).decision, Decision::Allow);
        let o = ff.decide(&req("scale_up", 2 * S, 250));
        assert_eq!((o.decision, o.flags & cflags::TOO_RAPID), (Decision::Hold, cflags::TOO_RAPID));
        let o = ff.decide(&req("scale_down", 3 * S, 250));
        assert_eq!((o.decision, o.flags & cflags::CONFLICT), (Decision::Deny, cflags::CONFLICT));
        // outside the window it is fine again
        assert_eq!(ff.decide(&req("scale_down", 100 * S, 250)).decision, Decision::Allow);
    }
    #[test]
    fn low_confidence_follows_declared_policy() {
        let o = f().decide(&req("scale_up", 0, 10));
        assert_eq!(o.decision, Decision::Fallback("restart".into()));
        assert_ne!(o.flags & cflags::LOW_CONFIDENCE, 0);
        let mut missing = req("scale_up", 0, 250);
        missing.signal_confidence.clear();
        assert_ne!(f().decide(&missing).flags & cflags::LOW_CONFIDENCE, 0, "an unread signal is not confident");
        let hold = parse(&EXAMPLE.replace("\"mode\": \"fallback\", \"fallback_action\": \"restart\"", "\"mode\": \"hold\"")).unwrap();
        assert_eq!(ControlFilter::new(hold).decide(&req("scale_up", 0, 10)).decision, Decision::Hold);
    }
    #[test]
    fn stale_contract_version_holds_and_receipt_is_deterministic() {
        let mut r = req("scale_up", 5, 250);
        r.contract_version = "2.0".into();
        let a = f().decide(&r);
        assert_eq!(a.decision, Decision::Hold);
        assert_eq!(a.receipt, f().decide(&r).receipt);
    }
}
