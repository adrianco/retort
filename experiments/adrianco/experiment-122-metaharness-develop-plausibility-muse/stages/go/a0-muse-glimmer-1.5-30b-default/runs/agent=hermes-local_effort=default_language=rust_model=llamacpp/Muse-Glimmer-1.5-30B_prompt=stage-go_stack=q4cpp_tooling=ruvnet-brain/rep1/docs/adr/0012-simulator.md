# 12. Simulator design

Status: accepted · 10 December 2026 · amended 16 December 2026 (incident scenarios: source and narrative notes)

## Context

The simulator produces testing, benchmarking and demo data, and the golden corpus. It must be deterministic from a seed across platforms and library upgrades, run faster than real time, and drive load high enough for every ladder rung.

## Decision

- Rust crate `plausibility-sim`, a discrete-event simulation over integer nanosecond time with a priority queue ordered by `(time, sequence)`.
- Its own PRNG (SplitMix64 seeding xoshiro256**) implemented in the crate, not the `rand` crate, so streams never change with a dependency upgrade. Noise distributions are derived from it with integer-safe code paths.
- Model system: customer load, API, fraud gateway, payment service, replicated across zones a, b, c, with an observability path (agent, gateway) and controllers (autoscaler, AI SRE agent, operator) that emit actions and declare control contracts. Diurnal load, retries and timeouts produce realistic correlated metrics, logs and traces.
- Each hazard has an injector applied to a signal selector for an interval. Every injection is written to the ground-truth log with its hazard, signals and interval.
- Scenarios are TOML files in `scenarios/`, naming seed, duration, load and injections.
- Outputs: the hot-path input stream (JSON Lines, ADR 4), OTLP over gRPC or file, ground truth (JSON Lines) and a score report.
- **Scoring:** a hazard injection counts as detected if a record for an affected signal carries the hazard's flag between injection start and injection end plus a grace period of 3 × the largest expected interval among the injection's series. Time to detect is first flag minus injection start.
  - A record accounts for `1 + suppressed` samples; a `missing` record counts as one.
  - A record's time is its arrival for `sample`, its first-to-last span for `run` and `summary`, and its deadline for `missing`.
  - The false-positive rate is flagged samples on series with no active injection (including its grace period) divided by all samples on such series.
  - Injections marked `derived` (for example the backlog burst that follows a delay) are scored as exclusions from the false-positive count, not as detection targets.
- **Topology (closes DESIGN.md open question 2 for version 1):** the simulator declares the topology it generates, which the cold path consumes as a declared dependency graph. Derivation from traces is a second source, compared against the declared graph in a scenario.

## Consequences

Golden corpus files are stable across machines and toolchain versions. The scorer's grace period and selector rules are part of the specification of detection, and changes to them are ADRs.

## Amendment, 16 December 2026: incident scenarios carry their source and a narrative

Scenarios rebuilt from public incident reports live in their own directory, outside the golden manifest. They gain two optional fields: `source_url`, the report they were written from, and `[[note]]` entries (`at_s`, `text`) that tie simulated time to what happened in the real incident. The simulator ignores both; the visualisation shows the notes as the replay reaches them and links the report (ADR 11). Some of the incident scenarios are kept as a held-out set: written and scored before any tuning change, so that tuning on the others can be checked against them.
