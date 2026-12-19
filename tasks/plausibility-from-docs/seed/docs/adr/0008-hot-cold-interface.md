# 8. Hot and cold path interface

Status: accepted · 10 December 2026 · amended 12 December 2026 (gRPC interface)

## Context

The cold path (topology, cross-signal checks, clustering, baselines) is slow and depends on ruVector; the hot path must never wait for it. DESIGN.md leaves open where the filter runs (each host or a central gateway) given that cross-signal checks need a view across hosts.

## Decision

- **Downstream:** the hot path copies micro-batches of output records into a bounded lock-free ring; when full, the oldest batch is dropped and counted. A batch exporter sends them to the cold-path service (`plausibility-memory`) over gRPC, or in-process for the Rust demo.
- **Upstream:** the cold path publishes an immutable threshold table (per-series config, `cold_flags`, `cold_valid_until_ns`, cluster ids) with a version. The hot path reads it through an atomic pointer swap; old tables are reclaimed after a grace period (epoch-based in Rust, GC in Go).
- **Expiry:** cold flags carry a validity deadline in stream time. Past it, the hot path sets `UNCHECKED` (ADR 7).
- **Placement (closes DESIGN.md open question 1):** the hot path runs in every Collector, agent or gateway. The cold path is a single service per cluster consulted by the gateway tier, which is the only tier with a cross-host view. Agents run the hot path with cold checks disabled; their records are re-judged at the gateway.

## Consequences

The hot path never blocks on I/O, and replay needs only the input and the sequence of table versions. Cold-path results reach verdicts with a delay of one micro-batch plus publication; the time-to-detect scores measure it.

## Amendment, 12 December 2026: the gRPC interface

The Collector processor reaches the cold path over gRPC.

- **Service.** One unary call, `Batch`, takes micro-batches and returns the newest threshold table published at their boundaries. Unary rather than streaming, so that a client never holds a stream open across cold-path restarts.
- **Encoding.** Records and tables travel as the ADR 4 JSON lines inside protobuf `bytes` fields, so both sides reuse the conformance-checked codecs instead of a second schema. Generated code is checked in, so builds need no `protoc`.
- **Server.** A Rust binary behind a feature of the cold-path crate. Each micro-batch takes the same path as the in-process loop.
- **Client.** In the Go processor, off by default. Copies are taken under the filter lock and calls are made on a sender goroutine, so the hot path never blocks on I/O.
  - The ring is bounded: the oldest batch is dropped and counted.
  - Tables are installed through the core's versioned publish.
  - Fail-open: errors are counted, the last table stays in force, and `UNCHECKED` follows once cold validity lapses.
- **Batching.** Batches close in stream time, not wall time. For a live Collector the two are the same; in exact replay this keeps the cold path's view deterministic. A table reaches the hot path one micro-batch later than in-process.
- **Pipelines.** The metrics and logs pipelines each have their own client and table; the request names its pipeline and the server keeps one cold path per pipeline. For each new log series the client sends its series and log context, so the cold path can check the series and cluster its template (ADR 20).
- **Drain gauges.** Each reply carries the cold path's drain state (ADR 18); the metrics processor appends it to its output as OTLP gauges named `plausibility_drain_active` and `plausibility_drain_overdue` (attributes `component`, `zone`), the names the ADR 18 absent rules query.

Over gRPC and in-process, the cold path must flag the same records on the same replay.
