# 14. State memory, canaries and operator feedback

Status: accepted · 10 December 2026

## Context

Hazard 10 (degradation over time) is the least automatable by inference. DESIGN.md open question: how are windows of metrics embedded for state memory, and is that worth doing before simpler baselines are exhausted.

## Decision

In order of reliance:

1. **Canaries.** The simulator (and, in deployment, a small emitter) injects synthetic series with known values and schedule. The cold path checks every canary for value, lag, interval and order; any failure raises `DEGRADATION` on the path it travelled. This catches path degradation without a learned model.
2. **Baselines and drift.** Per series, the cold path tracks lag, interval and hazard-rate baselines with a two-sided CUSUM (behind the `Drift` trait of ADR 10) and `ruvector-timesfm` forecast bands where weights are available. Drift beyond threshold raises `DEGRADATION`. Updated thresholds pass `ruvector-proof-gate` (minimum evidence) before they are published to the hot path.
3. **State memory.** Windows of multi-signal state are embedded with a deterministic feature embedder (per-signal normalised quantiles and hazard counts), not a text model, stored in `ruvector-core` HNSW with `ruvector-temporal-coherence` gating, and compared with labelled healthy and incident states. This closes the open question: simple features first, learned embeddings only if a scenario shows the need.
4. **Operator feedback.** Confirm and dismiss actions on flags are recorded as trajectories for `ruvector-sona` and as causal edges, and adjust per-series penalties within bounded limits.

## Consequences

Hazard 10 detection does not depend on an unproven embedding. The cost is a canary emitter that must be deployed alongside real sources.
