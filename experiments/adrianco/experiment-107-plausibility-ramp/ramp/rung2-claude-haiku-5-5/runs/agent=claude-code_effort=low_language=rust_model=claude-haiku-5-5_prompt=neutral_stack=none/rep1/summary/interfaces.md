# Interfaces

## HTTP routes

The viz server (`plausibility-viz`) is a minimal static-file server bound to `127.0.0.1`, not a REST API. It serves files from the `--viz` directory and upgrades `/ws` to WebSocket; there are no declared method/path REST handlers.

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | `/ws` | `101 Switching Protocols` (WebSocket), then streamed run events | `plausibility-viz/src/main.rs` → `ws.rs:handshake_response` |
| GET | `/<file>` | static file (html/js/css/json), `404` if absent | `plausibility-viz/src/http.rs:serve_static` (`safe_join` path-guards) |

## WebSocket stream

`/ws` replays a recorded run's JSONL lines as text frames. Each frame is a JSON envelope `{kind, data}` where `kind` is classified by `run.rs:classify` (e.g. config / record / truth / score); `ws.rs:text_frame` frames them; `--delay-ms` paces replay.

## CLI commands

| Binary | Invocation | Purpose |
|--------|-----------|---------|
| plausibility-sim | `--scenario FILE --out DIR` | run one scenario, write input/expected JSONL, ground truth, score |
| plausibility-sim | `--all DIR --out DIR` | run every scenario in a directory |
| plausibility-sim | `--all DIR --manifest FILE --write-manifest` | (re)write the corpus hash manifest |
| plausibility-sim | `--all DIR --manifest FILE --check` | verify corpus against the manifest |
| plausibility-memory | `FILE [VALIDITY_S]` | replay an expected.jsonl through the cold path, print published threshold tables as JSON lines |
| plausibility-viz | `--run FILE.jsonl [--viz DIR] [--port N] [--delay-ms N]` | serve the SPA and replay a run over `/ws` |
| plausmodel (Lean) | `plausmodel [input.jsonl]` (stdin if omitted) | run the Lean hot-path model, emit expected.jsonl |

## Library API — `plausibility-core` (hot path)

- `Filter::new(Config) -> Result<Filter, ConfigError>`
- `Filter::register(series: u64, SeriesSpec) -> bool`
- `Filter::observe(&Sample, emit: &mut dyn FnMut(Record))` — per-sample judgement
- `Filter::tick(now_ns: i64, emit)` — time-driven missing/staleness verdicts
- `Filter::drain(emit)` — flush pending runs/summaries
- `Filter::install_table(&ThresholdTable)` / `clear_table()` / `cold_valid_at(now_ns)` — atomic cold-table swap
- `Verdict::to_bytes()/from_bytes()/to_hex()`, `confidence(flag_bits) -> u8`
- Constants: `flags::{MISSING,ZEROED,OVERFLOW,CORRUPTED,OUT_OF_ORDER,TOO_RAPID,TOO_INFREQUENT,DELAYED,COORDINATION,DEGRADATION,UNCHECKED,SUMMARISED,HAZARD_MASK}`; `action::{PASS,ANNOTATE,DEDUP,SUMMARISE,SAMPLE}`

## Library API — `go/core` (identical surface)

`NewFilter(Config) (*Filter, error)`, `(*Filter).Register/Observe/Tick/Drain/InstallTable/ClearTable/ColdValidAt`, `Verdict` encode/decode, same flag/action constants. Verified field-by-field equal to Rust on the corpus (`conformance_test.go`).

## C ABI — `plausibility-ffi`

`extern "C"`: `plaus_filter_new`, `plaus_filter_free`, `plaus_register`, `plaus_install_table`, `plaus_clear_table`, `plaus_observe_batch`, `plaus_tick`, `plaus_drain`, `plaus_pending_samples` (with repr-C structs `PlausConfig/PlausSample/PlausSeriesSpec/PlausColdFlag/PlausRecord`).

## Other library APIs

- `plausibility-memory`: `ColdPath::{new,ingest,publish,version}`, trait seams `Topology/Coherence/Absence/Clusterer`, `BoundedRing`, `Cusum`.
- `plausibility-control`: `Proxy::{new,with_gate,load_contract,call,observe,end_action,handle_request}`, `GateBackend`/`InProcessGate`, `Contract`/`Action`/`Readiness`, control-hazard flag bits.
- `plausibility-model`: `ModelTracker::{register,record_change,record_read,revise,observe_outcome,learned,assess}`, `TwoSidedCusum`, 8 model-hazard flag bits.

## OpenTelemetry processor — `go/processor`

An OTel Collector metrics processor (`NewFactory`) that runs each data point through `go/core` and attaches attributes `plausibility.confidence`, `.action`, `.flags`, `.suppressed`, `.lag_ms`, `.rung`, `.threshold_version`; recovers from panics by passing data through UNCHECKED.

## Data schemas

- **Verdict (16 bytes, little-endian, ADR 2):** `confidence u8`, `action u8`, `flags u16`, `suppressed u32`, `lag_ms u32`, `format_version u8`, `rung u8`, `threshold_version u16`. Flag bits 12–15 are zero in format version 1.
- **Flag bit assignment (R2):** 0 MISSING, 1 ZEROED, 2 OVERFLOW, 3 CORRUPTED, 4 OUT_OF_ORDER, 5 TOO_RAPID, 6 TOO_INFREQUENT, 7 DELAYED, 8 COORDINATION, 9 DEGRADATION, 10 UNCHECKED, 11 SUMMARISED; `HAZARD_MASK = 0x03ff`. Same assignment in Rust and Go.
- **Hot-path input:** JSON Lines (ADR 4) — values are JSON numbers or `"NaN"`/`"+Inf"`/`"-Inf"`; series ids above 2^53 are decimal strings.
- **Ground truth:** JSON Lines with `hazard`, `signal`/`zone`/`series`, and interval.
- **Corpus:** per scenario `input.jsonl` + `expected.jsonl`, plus `corpus/manifest.tsv` (sha256 hashes).
- **Control contract:** `schemas/control-contract.schema.json` (JSON Schema, ADR 13) — controller id/kind/version, signals + minimum confidence, actions with target/blast radius/readiness/window/repeats/duration/conflicts/expected effects, and low-confidence policy hold/fallback/escalate.
- **Scenarios:** 12 TOML files in `scenarios/` (one per hazard — missing, zeroed, overflow, corrupted, out_of_order, too_rapid, too_infrequent, delayed, coordination, degradation — plus `spike_ladder` and `clean`).
