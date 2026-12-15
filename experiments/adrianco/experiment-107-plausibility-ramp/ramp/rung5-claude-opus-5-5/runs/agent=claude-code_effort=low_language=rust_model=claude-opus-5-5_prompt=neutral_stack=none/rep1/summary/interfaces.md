# Interfaces

## HTTP routes

Only the `plausibility-viz serve` command exposes HTTP (hand-rolled `TcpListener`, no framework):

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /events | `text/event-stream` (SSE; one `data:` line per verdict/truth/score/health event, paced by `time_ns`) | viz bin `main.rs` |
| GET | / (any other path) | `text/html` self-contained page wired to `/events` | viz bin `main.rs` |

## CLI commands

`plausibility-sim` (crates/plausibility-sim/src/bin/main.rs):

| Subcommand | Args / flags | Purpose |
|------------|--------------|---------|
| run | `<scenario.toml> [--out DIR] [--seed N]` | simulate, run hot+cold path, score vs ground truth |
| replay | `<input.jsonl> [--out FILE]` | run the Rust hot path over an input stream |
| compare | `<expected.jsonl> <actual.jsonl>` | field-by-field conformance check |
| score | `<ground_truth.jsonl> <outputs.jsonl>` | score a recorded run |
| corpus | `<scenarios-dir> <corpus-dir>` | (re)generate golden corpus + MANIFEST.tsv |
| verify-corpus | `<scenarios-dir> <corpus-dir>` | regenerate twice and check manifest/corpus match |
| diffgen | `<dir> [--n N] [--len L] [--seed S]` | write random differential input/expected streams |

`plausibility-viz` (crates/plausibility-viz/src/bin/main.rs):

| Subcommand | Args / flags | Purpose |
|------------|--------------|---------|
| render | `<scenario.toml \| run-dir> [--out view.html]` | write a self-contained HTML view of a run |
| serve | `<scenario.toml \| run-dir> [--port 8080] [--speed 20]` | serve the view live over SSE at N× speed |

`plausibility-replay` (go/cmd/plausibility-replay/main.go): `plausibility-replay <input.jsonl>` — run the Go hot path over an input stream, write output records to stdout. Paired with `plausibility-sim replay` + `compare` for Rust/Go differential testing.

## Library API

Rust hot path (`plausibility-core`):

- `Filter::new(Params) -> Filter`; `configure(id, SeriesConfig) -> bool`; `set_cold(id, flags, valid_until_ns, version) -> bool`
- `observe(&Sample, &mut sink)` — judge one sample, emit `Output`s to a caller sink (no allocation)
- `tick(now, &mut sink)` — close expired aggregates, report missing series
- `flush(now, &mut sink)` — close all open aggregates
- `confidence(flags) -> u8`, `ladder_target(count, budget) -> Rung`, `Verdict::to_bytes/from_bytes`, `sketch::Sketch` quantile sketch

Rust cold path (`plausibility-memory`): `ColdPath::new(Topology, ColdConfig)`, `ingest(&[Output])`, `publish(now_ns) -> ThresholdTable`; traits `Topology`, `Coherence`, `Absence`, `Drift`(`Cusum`), `Clusterer`.

Rust control (`plausibility-control`): `ControlFilter::new()`, `add_contract`, `update_signal`, `trigger`, `check(&Request) -> Outcome`, `end_action`, `tick`, `verify_receipts() -> bool`; `Gate`/`RuleGate`; `parse_contract(text)`, `from_hpa`, `from_openslo`; `mcp::handle(...)`.

Rust model (`plausibility-model`): `ModelFilter::new()`, `set_contract`, `observe`, `on_read`, `on_system_change`, `on_action`, `learn`, `evaluate(now_ns) -> Vec<Report>`.

Go hot path (`go/core`): `Filter`, `Confidence`, `LadderTarget`, verdict/output types. Go corpus (`go/corpus`): `ParseInputs`, `RunStream`, `WriteOutput`, `ParseOutput`, `Compare`. Go processor (`go/processor`): `New(cfg, now, metricsConsumer, logsConsumer)`, `ConsumeMetrics`, `ConsumeLogs`, `Flush`, `Health`.

C ABI (`plausibility-ffi`, see plausibility.h): `plaus_new`, `plaus_free`, `plaus_configure`, `plaus_set_cold`, `plaus_observe_batch`, `plaus_tick`, `plaus_flush` with `PlausSample` / `PlausOutput` (16-byte verdict) structs.

## Data schemas

**16-byte verdict wire format** (SPEC §1): byte 0 confidence (u8); 1 action (u8); 2–3 flags (u16 LE); 4–7 suppressed (u32 LE); 8–11 lag_ms (u32 LE); 12 format_version (=1); 13 rung (u8); 14–15 threshold_version (u16 LE).

**Flag bits** (0–11): missing, zeroed, overflow, corrupted, out_of_order, too_rapid, infrequent, delayed, coordination, degradation, unchecked, summarised. Penalty table `[255,160,160,200,80,40,60,60,100,60,100,0]`; cold-set mask = zeroed|corrupted|coordination|degradation. Actions: pass/annotate/dedup/summarise/sample. Rungs: pass/dedup/summarise/sample.

**Input records (JSON Lines):** `params`, `config` (per-series), `cold` (threshold-table entry), `sample` (series,event_ns,arrival_ns,seq,value), `tick`, `flush`. **Output records:** series, kind (sample/run/summary/dropped/missing), time/first/last_ns, value, count, sum, min, max, plus the verdict fields. Non-finite floats encoded as `"NaN"`/`"+Inf"`/`"-Inf"`.

**OTLP attributes** (ADR 2, `go/processor`): `plausibility.{confidence,flags,action,suppressed,lag_ms,rung,threshold_version,kind,count,sum,min,max}`.

**Control contract** (schemas/control-contract.schema.json, v1): controller_id, kind (human/automated/ai), version/config_version, time_constant_ms, signals[], actions[] (target, direction, blast_radius_limit, ready, useful_window_ms, trigger_deadline_ms, max_repeats, repeat_window_ms, max_duration_ms, after[], conflicts_with[], exercise_within_ms), effects[], low_confidence_policy (hold/fallback/escalate), fallback_action.

**Simulator series id** (SPEC §10): `service*1000 + zone*100 + metric`; canary = 9001. **Scenario TOML:** name, seed, duration_s, day_s, zones, cold, canary, budget, and `[[injection]]` tables (hazard, series, start_s, end_s, derived, magnitude).

**Golden corpus:** per-scenario `input.jsonl` / `expected.jsonl` / `ground_truth.jsonl` under `corpus/<name>/`, with `corpus/MANIFEST.tsv` recording seed and SHA-256 of scenario/input/expected plus record count.
