# Interfaces

## Library API — `plausibility/core` (Go)

| Symbol | Signature (shape) | Purpose |
|--------|-------------------|---------|
| `NewFilter` | `NewFilter(table ThresholdTable, maxSeries int) *Filter` | Construct the bounded hot-path filter |
| `Filter.Observe` | `Observe(Sample, emit func(*Record))` | Judge one sample, emit verdict record(s) |
| `Filter.Tick` | `Tick(nowNs int64, emit func(*Record))` | Time-driven staleness pass (missing-update verdicts) |
| `Filter.Flush` | `Flush(emit func(*Record))` | Close pending aggregates |
| `Filter.Register` / `Contains` / `Table` | — | Per-series config registration and lookup |
| `ParseInput` / `ParseRecord` / `Replay` | — | JSONL stream reader + replay over the filter |
| `CompareRecords` / `RecordDiff` | — | Field-by-field conformance vs. expected records |

## CLI — `plausibility-go` (Go)

| Command | Flags | Purpose |
|---------|-------|---------|
| `filter <input.jsonl>` | `--out <file>` | Run the Go hot path over a JSONL stream, same output format as `plausibility-sim filter` |

## OpenTelemetry Collector processor — `plausibility` (metrics)

Judges every numeric gauge and sum data point; emits verdict as OTLP data-point attributes. Other metric types pass through unchanged. `shutdown` flushes pending aggregates.

| Attribute | Type | Meaning |
|-----------|------|---------|
| `plausibility.kind` | string | sample / run / summary / missing |
| `plausibility.confidence` | int | 0–255 |
| `plausibility.flags` | int | hazard bits (SPEC.md §1) |
| `plausibility.action` | string | pass/annotate/dedup/summarise/sample |
| `plausibility.suppressed` | int | samples this point stands for |
| `plausibility.lag_ms` | int | event-to-arrival lag |
| `plausibility.rung` | string | ladder rung |
| `plausibility.threshold_version` | int | threshold table version |
| `plausibility.count` | int | values aggregated |
| `plausibility.sum`/`.min`/`.max` | double | runs & summaries only |

Config keys (all optional): `max_series`, `window`, `expected_interval`, `max_lag`, `sample_keep`, `global_budget`.

## CLI — `plausibility-sim` (Rust, seed)

| Subcommand | Purpose |
|------------|---------|
| `run` / `all` | Simulate a scenario, run the hot path, score vs ground truth |
| `generate` | Input + ground truth only |
| `filter` | Reference hot path over a stream |
| `score` | Score output vs ground truth |
| `compare` | Field-by-field conformance of two record files |
| `corpus update [--write]` / `corpus verify` | Regenerate / verify the golden corpus manifest |

## Data schema

16-byte little-endian verdict (ADR 2): confidence u8, action u8, flags u16, suppressed u32, lag_ms u32, format_version u8, rung u8, threshold_version u16. Hot-path I/O is JSON Lines (ADR 4): values are JSON numbers or `"NaN"`/`"+Inf"`/`"-Inf"`; series ids above 2^53 are decimal strings.
