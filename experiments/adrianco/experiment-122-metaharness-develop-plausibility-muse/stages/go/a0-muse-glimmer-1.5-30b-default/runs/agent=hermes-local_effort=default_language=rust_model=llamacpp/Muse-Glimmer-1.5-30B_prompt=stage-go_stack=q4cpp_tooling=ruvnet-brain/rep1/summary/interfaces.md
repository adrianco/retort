# Interfaces

## HTTP routes

(none) — this is a stream/library/CLI system, not an HTTP service.

## CLI commands

`plausibility-sim` (crates/plausibility-sim/src/main.rs):

| Command | Flags | Description |
|---------|-------|-------------|
| `run <scenario.toml>` | `--out DIR` | Generate stream + truth, run the reference core, score; `--out` writes input.jsonl, truth.jsonl, output.jsonl, score.txt. Exit 1 if any expectation fails. |
| `scenarios` | `--dir scenarios` | Run every `*.toml` in DIR, check each outcome against its expectation. Exit 1 on any miss. |
| `score <truth.jsonl> <output.jsonl>` | `--name NAME` | Score an existing recorded run. |
| `corpus update` | `--scenarios DIR`, `--dir corpus` | Regenerate the golden corpus files and SHA-256 manifest. |
| `corpus verify` | `--scenarios DIR`, `--dir corpus` | Regenerate and check every corpus row against the manifest. |

## Library API (hot path — Rust `plausibility-core` / Go `go/core`)

- `Filter::new(table, max_series)` / `core.New(table, maxSeries)` — one filter per pipeline.
- `observe(sample, sink)` — judge one sample, emit records into the sink.
- `tick(now_ns, sink)` — advance stream time; fire MISSING for series past their deadline.
- `retire(series, sink)` — flush and free a series' state (no MISSING).
- `flush(sink)` — emit all pending runs/summaries/dropped tails at end of stream.
- `install_table(table)` — publish a new threshold table for subsequent samples.
- `stats()`, `active_series()`, `table_version()` — introspection.
- `Sink` is `FnMut(&Record)` (Rust) / `func(Record)` (Go).

## Codec API (`plausibility-stream` / `go/stream`)

`format_item`/`parse_item`, `format_record`/`parse_record`, `apply`, `run_lines` — JSON-lines (ADR 4). Integers above 2^53 are decimal strings; NaN/Inf are `"NaN"`/`"+Inf"`/`"-Inf"`; floats use shortest round-trip form. The Go side re-implements serde_json's non-correctly-rounded float parse (`parseSerdeF64`) to stay byte-identical with the Rust reference.

## OpenTelemetry Collector processor (`go/processor`)

- Component type `plausibility`, via `NewFactory()` with `WithMetrics` and `WithLogs` (StabilityLevelAlpha).
- Config keys: `max_series` (default 100000, must be >= 1), `table_version` (uint16), `table_file` (path to a JSON-lines file whose first non-comment line is a `table` item).
- `ConsumeMetrics` handles Gauge, Sum, Histogram and ExponentialHistogram data points; `ConsumeLogs` handles log records. Series identity is an FNV-1a hash of metric name + sorted attributes (logs: scope name + resource + log attributes, skipping `plausibility.*`).
- Suppressed points are removed; kept/aggregated points and MISSING records are stamped with `plausibility.*` attributes: `confidence`, `flags`, `action`, `suppressed`, `lag_ms`, `rung`, `threshold_version`, `record`, `series`, plus `count`/`sum`/`min`/`max` for run/summary records. On panic the batch is passed through stamped UNCHECKED (confidence 223).

## Data schemas

### Stream input line types (`type`)
`table`, `sample` (series, seq, event_ns, arrival_ns, value), `tick` (now_ns), `retire` (series), `flush`.

### Output record line
`record` (sample|run|summary|dropped|missing), series, first/last_seq, first/last_event_ns, first/last_arrival_ns, value, count, sum, min, max, sketch (`[[key,count],...]`), and verdict fields confidence, action, flags, suppressed, lag_ms, format_version, rung, threshold_version.

### Verdict (16 bytes, little-endian, format version 1)
`[0]` confidence u8, `[1]` action u8, `[2..4]` flags u16, `[4..8]` suppressed u32, `[8..12]` lag_ms u32, `[12]` format_version u8, `[13]` rung u8, `[14..16]` threshold_version u16.

Flag bits: MISSING(0), ZEROED(1), OVERFLOW(2), CORRUPT(3), OUT_OF_ORDER(4), TOO_RAPID(5), INFREQUENT(6), DELAYED(7), COORDINATION(8), DEGRADATION(9), UNCHECKED(10), SUMMARISED(11); bits 12-15 reserved. Penalty table (subtracted from 255, saturating): `[255,150,150,150,60,40,60,80,100,100,32,0]`.

### Threshold table
`Params` (window_ns, global_budget, sample_keep, missing_factor, infrequent_factor, delayed_factor, lag_margin_ns, warmup, infreq_relearn) + per-series/class/default `SeriesConfig` (expected_interval_ns, lo, hi, type_min, type_max, monotonic, max_step, budget), plus cluster map and cold-path flags/validity. Immutable and validated at build.
