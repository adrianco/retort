//! Control filter (ADR 13, R31 and R32).
//!
//! An MCP-style proxy in front of an agent's tools. Each `tools/call` is
//! mapped to an action in the controller's control contract
//! (`schemas/control-contract.schema.json`). The ten control-hazard checks of
//! DESIGN.md produce flag bits ([`hazard`]). The flags, plus the confidence of
//! the signals the controller read, are passed to a [`GateBackend`], whose
//! permit / defer / deny maps to allow / hold / deny.
//!
//! `mcp-gate` is an external system (ruVector ADR-067). It is not called from
//! here. [`GateBackend`] is the seam where it would plug in, and
//! [`InProcessGate`] is the in-crate implementation used by tests and by
//! default. Its receipts are unsigned FNV-1a digests, not the signed receipts
//! `mcp-gate` issues.
//!
//! Scope notes:
//! - The hot-path verdict and its observability flags live in
//!   `plausibility-core`. The control hazard bits here are a separate space.
//! - Evidence (signal readings, fired triggers, the controller's version) is
//!   supplied by the caller in `params.plausibility` of each request.

pub mod checks;
pub mod contract;
pub mod gate;
pub mod hazard;
pub mod proxy;
pub mod request;

pub use contract::{
    Action, Contract, ContractError, Controller, ExpectedEffect, Kind, LowConfidence, Op,
    Policy, Readiness, SignalRef, Trigger, Window,
};
pub use contract::Direction;
pub use gate::{Decision, GateBackend, GateDecision, GateRequest, GateResult, InProcessGate};
pub use proxy::{CallOutcome, EndOutcome, Proxy};
pub use request::{EffectObservation, Evidence, SignalReading};
