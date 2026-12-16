# 8. Hot and cold path interface

Status: accepted · 10 December 2026

## Context

The cold path (topology, cross-signal checks, clustering, baselines) is slow and depends on ruVector; the hot path must never wait for it. DESIGN.md leaves open where the filter runs (each host or a central gateway) given that cross-signal checks need a view across hosts.

## Decision

- **Downstream:** the hot path copies micro-batches of output records into a bounded lock-free ring; when full, the oldest batch is dropped and counted. A batch exporter sends them to the cold-path service (`plausibility-memory`) over gRPC, or in-process for the Rust demo.
- **Upstream:** the cold path publishes an immutable threshold table (per-series config, `cold_flags`, `cold_valid_until_ns`, cluster ids) with a version. The hot path reads it through an atomic pointer swap; old tables are reclaimed after a grace period (epoch-based in Rust, GC in Go).
- **Expiry:** cold flags carry a validity deadline in stream time. Past it, the hot path sets `UNCHECKED` (ADR 7).
- **Placement (closes DESIGN.md open question 1):** the hot path runs in every Collector, agent or gateway. The cold path is a single service per cluster consulted by the gateway tier, which is the only tier with a cross-host view. Agents run the hot path with cold checks disabled; their records are re-judged at the gateway.

## Consequences

The hot path never blocks on I/O, and replay needs only the input and the sequence of table versions. Cold-path results reach verdicts with a delay of one micro-batch plus publication; the time-to-detect scores measure it.
