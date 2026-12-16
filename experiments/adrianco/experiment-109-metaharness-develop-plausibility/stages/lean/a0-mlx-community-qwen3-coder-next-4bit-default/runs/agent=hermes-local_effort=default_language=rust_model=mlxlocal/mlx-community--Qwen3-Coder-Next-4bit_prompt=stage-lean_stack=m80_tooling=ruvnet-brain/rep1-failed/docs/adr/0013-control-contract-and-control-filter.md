# 13. Control contract and control filter

Status: accepted · 10 December 2026

## Context

The control filter checks STPA's control-action hazards where actions pass through a choke point. It needs each controller's declared intent, which no existing standard captures. ruVector's coherence gate (`cognitum-gate-kernel`) and `mcp-gate` (ruVector ADR-067, accepted and implemented) already decide permit, defer or deny with signed receipts.

## Decision

- **Contract:** JSON Schema at `schemas/control-contract.schema.json`, versioned. Fields: controller id and kind (human, automated, AI), version and the version of its runbook, configuration or prompt; signals read (with minimum confidence); actions (name, target selector, blast-radius limit, readiness precondition, useful window, maximum repeats and duration, conflicting actions); expected effect per action (signal, direction, magnitude, deadline); low-confidence policy (`hold`, `fallback`, `escalate`) with a fallback action. This closes DESIGN.md's open question on what a controller does with low confidence: the controller declares it, and the filter enforces it.
- **Filter:** `plausibility-control`, a Rust service that wraps `mcp-gate` as an MCP proxy in front of an agent's tools. Each tool call is mapped to a contract action; the ten control-hazard checks produce flags; the flags and the confidence of the signals the controller read become evidence for the gate; the gate's decision (permit, defer, deny mapped to allow, hold, deny) and a receipt are returned with the flags.
- **Derived contracts:** importers for a Kubernetes HorizontalPodAutoscaler spec and an OpenSLO document produce contracts, so hand-written ones are the exception.
- **In-process gate in Go:** measured, not assumed. `cognitum-gate-kernel` compiled to WASM is run under `wazero` in a Go benchmark; the latency result is recorded here.

## Consequences

The contract is the main new specification and the main adoption risk. Other choke points (Kubernetes admission, CDEvents) reuse the same contract and checks behind a different adapter.
