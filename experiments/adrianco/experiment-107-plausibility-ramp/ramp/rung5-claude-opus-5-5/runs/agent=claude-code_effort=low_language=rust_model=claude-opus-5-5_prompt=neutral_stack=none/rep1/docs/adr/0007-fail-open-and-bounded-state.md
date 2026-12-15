# 7. Fail open, bounded state

Status: accepted · 10 December 2026

## Context

The filter sits in the observability path. If it blocks or loses data during an incident it causes the hazards it exists to catch, and it must not fail together with the system it watches.

## Decision

- Series state is a fixed-capacity table sized at construction (`max_series`). Beyond the cap, new series pass with `UNCHECKED` and a counter records them.
- The Collector processor recovers from any panic in the core and passes affected data with `UNCHECKED`.
- If the cold path is unreachable or its results expire, hazards 2, 4, 9 and 10 are reported as `UNCHECKED`, never as passed.
- Under overload the ladder reduces output; it never drops a sample without counting it.
- The filter emits its own heartbeat, lag, cardinality and suppression counts as metrics, and verifies canary signals (ADR 14).

## Consequences

Telemetry always flows. Consumers must treat `UNCHECKED` as "unknown", not "fine"; the visualiser and Grafana dashboard show it distinctly.
