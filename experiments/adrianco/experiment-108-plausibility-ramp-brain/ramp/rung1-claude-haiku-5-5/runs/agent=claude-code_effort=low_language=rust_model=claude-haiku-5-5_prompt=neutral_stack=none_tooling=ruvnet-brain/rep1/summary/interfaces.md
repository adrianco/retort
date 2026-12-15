# Interfaces

## HTTP routes

(none) — no HTTP server crate (`plausibility-viz`, R27) is present in this run.

## CLI commands

`plausibility-sim` (`plausibility-sim/src/main.rs`):

| Command | Args | Description |
|---------|------|-------------|
| `list` | — | List the 11 scenarios (10 single-hazard + `clean`) |
| `score` | `[NAME]` | Print scoreboard for one scenario or all |
| `corpus` | `DIR` | Write `input.jsonl`/`expected.jsonl`/`ground_truth.jsonl` per scenario |
| `truth` | `NAME` | Print the ground-truth JSONL for a scenario |
| `stream` | `NAME` | Print the input stream as JSON Lines |

## Library API

### Rust `plausibility-core`

| Symbol | Signature | Role |
|--------|-----------|------|
| `Filter::new` | `(Config) -> Filter` | Allocate series table once |
| `Filter::observe` | `(&mut self, &Sample) -> Option<Record>` | Judge one sample; `None` = absorbed by ladder |
| `Filter::tick` | `(&mut self, now_ns: i64, out: &mut Vec<Record>)` | Emit MISSING + flush windowed aggregates |
| `confidence_for` | `(u16) -> u8` | 255 minus saturating penalty sum |
| `Verdict::to_bytes` / `from_bytes` | `[u8;16]` round-trip | 16-byte LE wire format |

### Rust `plausibility-memory` (cold path)

`MemoryService::{new, submit, run, table_handle, dropped_batches}`; `BatchRing`; `cold_outcome(Option<&ThresholdTable>, series, now_ns) -> ColdOutcome`; traits `Topology`, `Coherence`, `Drift`; `Cusum`.

### C ABI `plausibility-ffi`

`plz_filter_new(max_series: u64) -> *mut PlzFilter`; `plz_filter_free`; `plz_observe_batch(f, *const PlzSample, n, *mut PlzRecord, out_cap) -> i64`; `plz_tick(f, now_ns, out, out_cap) -> i64`; `plz_unchecked_samples`; `plz_verdict_size() -> 16`. Status codes `PLZ_OK=0`, `PLZ_ERR_NULL=-1`, `PLZ_ERR_CAPACITY=-2`, `PLZ_ERR_PANIC=-3`.

### Go `plausibility/core`

`New(Config) *Filter`; `(*Filter).Observe(Sample) (Record, bool)`; `(*Filter).Tick(nowNs int64, out []Record) []Record`; `ConfidenceFor(uint16) uint8`; `Verdict.Bytes() [16]byte`; `DefaultConfig()`.

## OTLP processor attributes

`go/processor/processor.go` attaches to data points / a synthetic `plausibility.verdict` gauge:

`plausibility.confidence`, `plausibility.flags`, `plausibility.action`, `plausibility.suppressed`, `plausibility.lag_ms`, `plausibility.rung`, `plausibility.threshold_version`, `plausibility.series_key`. Factory `NewFactory()` registers a metrics processor; panics in `judge` fail open to `UNCHECKED`.

## Data schemas

### 16-byte verdict (ADR 2, little-endian)

| Offset | Field | Type |
|--------|-------|------|
| 0 | confidence | u8 |
| 1 | action | u8 (0 PASS, 1 DEDUP, 2 SUMMARISE, 3 SAMPLE) |
| 2–3 | flags | u16 |
| 4–7 | suppressed | u32 |
| 8–11 | lag_ms | u32 |
| 12 | format_version | u8 (=1) |
| 13 | rung | u8 |
| 14–15 | threshold_version | u16 |

### Flag bits (SPEC.md §3; identical in Rust `flag` module and Go constants)

bit 0 MISSING, 1 ZEROED, 2 OVERFLOWED, 3 CORRUPTED, 4 OUT_OF_ORDER, 5 TOO_RAPID, 6 TOO_INFREQUENT, 7 DELAYED, 8 COORDINATION, 9 DEGRADATION, 10 UNCHECKED, 11 SUMMARISED; bits 12–15 reserved zero. Confidence penalty table: `[200,200,150,150,60,60,40,40,80,60,127,0]`.

### JSON Lines corpus (ADR 4)

- Input records: `{"op":"sample","series":"<decimal>","kind":"gauge|counter","value":<num|"NaN"|"+Inf"|"-Inf">,"event_ns":...,"arrival_ns":...,"seq":<n|null>}` and `{"op":"tick","now_ns":...}`.
- Expected records: series, action, flags, confidence, suppressed, lag_ms, rung, threshold_version, count, sum, min, max, last, first_ns, last_ns.
- Ground truth: `{"scenario","hazard","name","signal","start_ns","end_ns"}`.

### Threshold table (cold path)

`ThresholdTable { version: u16, cold_flags: HashMap<u64,u16>, cold_valid_until_ns: i64 }`; cold mask = ZEROED | COORDINATION | DEGRADATION | CORRUPTED.

### Control contract

JSON Schema at `schemas/control-contract.schema.json` (ADR 13) — present as a schema file; no control-filter crate implements it in this run.
