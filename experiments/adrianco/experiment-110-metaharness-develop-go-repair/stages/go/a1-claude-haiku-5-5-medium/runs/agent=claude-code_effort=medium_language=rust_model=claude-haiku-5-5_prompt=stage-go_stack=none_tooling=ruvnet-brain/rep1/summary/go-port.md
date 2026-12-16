# Go port (`go/`) — the focus of this stage

The `stage-go` prompt in this run targets the native Go port (milestone 3). Two Go
modules: `plausibility/core` (the hot path, stdlib-only, no cgo) and
`plausibility/processor` (the OTel Collector processor). `go.mod` for core requires Go
1.22; the processor requires Go 1.26 for the Collector dependencies.

## `go/core` — native hot-path port (module `plausibility/core`)

A rule-for-rule port of `crates/plausibility-core`: same flag bits, same 16-byte
verdict, same integer arithmetic, same spike ladder, same record order. Two internal
structures differ without changing output (README note): the staleness timer is a
binary **min-heap keyed by (deadline, series id)** rather than a timer wheel, and the
series index is a Go **map** rather than open addressing.

| file | lines | contents |
| --- | --- | --- |
| `filter.go` | 713 | `Filter`: `Observe`, `Tick`, `Flush`; `seriesState`, aggregates, deadline min-heap, bounded state, fail-open over-cap path |
| `jsonl.go` | 578 | JSONL input parse (`ParseInput`), record emit (`AppendRecordJSON`), `Replay` |
| `verdict.go` | 168 | flag constants, `Verdict` 16-byte encode/decode, `Confidence`, `Action`/`Rung` |
| `table.go` | 115 | `ThresholdTable`, `SeriesConfig`, defaults, budget derivation |
| `sketch.go` | 93 | 16-slot bit-indexed sketch (`SketchKey`, `Add`, `Equal`) |
| `arith.go` | 77 | saturating i64 arithmetic + floor division mirroring Rust `saturating_*` / `div_euclid` |
| `compare.go` | 64 | field-by-field record comparison (floats by bit pattern) |
| `core_test.go` | 492 | unit + property tests mirroring the Rust suite |
| `corpus_test.go` | 124 | golden-corpus test vs `expected.jsonl` (skips a scenario when its files are absent) |

`cmd/plausibility-go/main.go` (64) is a CLI mirroring `plausibility-sim filter`: it
reads a JSONL input stream and writes output records in the same format, so
`plausibility-sim compare` can check conformance.

`Filter.Observe` (filter.go:452) is the heart: global-window counting → series lookup
(fail open past the cap) → lag/skew → order → value (NaN/Inf/bounds/counter-wrap/step)
→ interval → window+ladder → state update → staleness arm → emit by rung. `Emit` is a
callback (`func(*Record)`); records are valid only during the call.

## `go/processor/plausibilityprocessor` — OTel Collector processor

Registers the `plausibility` metrics processor (stability: Development). It judges every
numeric gauge and sum data point with the Go hot path and re-emits the filter's output
as OTLP **gauge** data points (even for monotonic sums — the monotonic flag only selects
counter rules), carrying the verdict in attributes: `plausibility.{kind, confidence,
flags, action, suppressed, lag_ms, rung, threshold_version, count}` plus
`.{sum,min,max}` on runs/summaries. Other metric types pass through unchanged.

| file | lines | contents |
| --- | --- | --- |
| `processor.go` | 351 | `hotProcessor`: `consume`, `shutdown`, per-batch emit, group/template tracking, fail-open panic recovery |
| `processor_test.go` | 344 | processor tests incl. the three fail-open panic paths |
| `config.go` | 75 | `Config` (`max_series`, `window`, `expected_interval`, `max_lag`, `sample_keep`, `global_budget`) + validation |
| `factory.go` | 35 | `NewFactory` / `createMetrics` registration |

Design points:
- The filter is single-threaded by design, guarded by a `sync.Mutex`; `observe`/`tick`
  are stored as fields so tests can inject a panic.
- Series id = 64-bit FNV-1a of `resource\0scope\0metric\0datapoint-attrs`. Monotonic
  sums auto-register as counters. Points the ladder suppresses are not forwarded
  individually — a run/summary is one point emitted when the filter closes it; a
  missing-series point appears when the series is overdue. `shutdown` flushes pending
  aggregates. `Σ(1 + suppressed)` over output equals input count.
- **Fail open (R25):** a panicking filter forwards the point unchanged with `UNCHECKED`
  (confidence 223, action `pass`); a panic in the tick-driven close is recovered and
  the batch still returned. Covered by `TestPanickingFilterPassesUnchecked`,
  `TestPanicAfterEmitIsNotDuplicated`, `TestTickPanicDoesNotFailConsume`.

Default config matches SPEC.md section 4: `max_series` 1024, window 1 s,
expected_interval 10 s, max_lag 2 s, sample_keep 10, global_budget 100 000.
