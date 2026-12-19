# 2. Verdict wire format

Status: accepted · 10 December 2026

## Context

Controllers need a confidence value and per-hazard reasons on every sample, in a form that existing backends store without changes. The self-validating sensor (SEVA) model pairs a value with an uncertainty and a status. The record must be small enough to attach to every sample, and fixed-size so the hot path does not allocate.

## Decision

A 16-byte little-endian record: `confidence u8`, `action u8`, `flags u16`, `suppressed u32`, `lag_ms u32`, `format_version u8`, `rung u8`, `threshold_version u16`. Each of the ten hazards, `UNCHECKED` and `SUMMARISED` has its own flag bit, which leaves bits 12 to 15 spare; the bit assignment is fixed by the hot-path specification and is identical in every implementation.

DESIGN.md's 4-byte `reserved` field is used for the format version, the ladder rung and the threshold-table version. The threshold version is what makes deterministic replay possible: a verdict can be reproduced from the input and the table version in force.

In OTLP the verdict travels as data-point or log-record attributes: `plausibility.confidence` (int), `plausibility.flags` (int), `plausibility.action` (string), `plausibility.suppressed` (int), `plausibility.lag_ms` (int), `plausibility.rung` (string), `plausibility.threshold_version` (int). Records that stand for more than one sample (runs and summaries) are emitted as data points with the summary values and the same attributes.

Flag bits 12 to 15 are reserved and MUST be zero in format version 1.

## Consequences

Any OTLP backend stores verdicts unchanged and dashboards can filter on them. Adding a hazard beyond 4 spare bits needs format version 2. Confidence is uncalibrated in version 1 (fixed penalty table); calibration changes the table, not the format.
