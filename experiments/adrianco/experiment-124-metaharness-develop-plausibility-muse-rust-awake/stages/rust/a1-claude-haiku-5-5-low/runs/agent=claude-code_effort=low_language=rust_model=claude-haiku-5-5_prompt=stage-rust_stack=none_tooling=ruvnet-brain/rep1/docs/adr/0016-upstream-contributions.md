# 16. Contributing to ruVector

Status: accepted · 10 December 2026

## Context

DESIGN.md lists gaps in ruVector that are useful beyond this project. ruVector's README asks that capability claims come with an implementation and reproducible evidence.

## Decision

- Contributions are developed in a fork of `ruvnet/ruvector`, one branch per contribution, based on the pinned commit and rebased before submission.
- Each is opened as a draft PR only after confirmation for that PR, with simulator evidence (scenario, seed, scores) in the description.
- Candidates, in order: CUSUM drift detection extracted to a shared crate; mergeable quantile sketch and windowed summaries; online log template mining (Drain); telemetry embedders implementing `EmbeddingProvider`; telemetry modalities for `ruvector-perception`; control contract and STPA hazard reasons in `cognitum-gate-kernel` and `mcp-gate`; OTLP ingestion for `ruvector-server`; C ABI and Go bindings; the simulator as a benchmark example.
- Until merged, `plausibility-memory` depends on the fork branch, pinned by commit.

## Consequences

Work useful to others lands where others can use it. Upstream review may change interfaces; the traits in ADR 10 absorb that.
