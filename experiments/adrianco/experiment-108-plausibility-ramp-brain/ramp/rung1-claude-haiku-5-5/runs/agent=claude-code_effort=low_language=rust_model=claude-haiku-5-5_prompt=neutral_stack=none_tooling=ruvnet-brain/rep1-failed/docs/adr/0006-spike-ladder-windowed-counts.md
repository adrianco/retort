# 6. Spike ladder driven by windowed counts

Status: accepted · 10 December 2026

## Context

DESIGN.md proposes a per-series token bucket and a global budget as the trigger for the four-rung ladder (pass, deduplicate, summarise, sample). A token bucket needs fractional refill, which conflicts with ADR 5, and its state is harder to reason about in proofs.

## Decision

Each series counts arrivals in fixed windows (`window_ns`, default 1 s). The rung target is pass up to `budget`, dedup up to 4x, summarise up to 16x, sample beyond. Escalation is immediate within a window; de-escalation is at most one rung per window, so the ladder does not oscillate. A global window count against `global_budget` sets `TOO_RAPID` across all series.

Sampling keeps one in `sample_keep` by a per-series counter, and the next kept record reports how many were dropped, so suppression stays visible. Keyed sampling of related events (by trace id) is a Collector-level concern for logs and spans and is specified there.

## Consequences

The ladder is integer-only, deterministic and provable. Windows quantise reaction time to at most one window for de-escalation. Bursts shorter than a window but above budget are caught within the window. Flags of every summarised sample are OR-ed into its record, so summarisation never hides a hazard.
