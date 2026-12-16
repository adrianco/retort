# Interfaces

## HTTP routes

(none) — this is a stream/telemetry hot path, not a web service.

## CLI commands

### `plausibility-sim` (Rust, `crates/plausibility-sim`)

| Subcommand | Flags | Description |
|------------|-------|-------------|
| `run` | `--scenario <file.toml>` `[--out <dir>]` | Simulate one scenario, run the hot path, score it |
| `all` | `[--out <dir>]` | Run every `scenarios/*.toml`; exit nonzero if a hot hazard is undetected |
| `generate` | `--scenario <file.toml>` `--out <dir>` | Emit `input.jsonl` + `ground_truth.jsonl` |
| `filter` | `<input.jsonl>` `[--out <file>]` | Reference hot path over a JSONL stream |
| `score` | `--truth <gt.jsonl>` `--output <out.jsonl>` | Score an output stream against ground truth |
| `compare` | `<expected.jsonl> <actual.jsonl>` | Field-by-field record conformance check |
| `corpus update` | `[--write]` | Rewrite `corpus/manifest.tsv` |
| `corpus verify` | | Regenerate and check the golden corpus |
| global | `--root <dir>` | Repository root (default `.`) |

### `plausibility-filter` (Go, `go/core/cmd/plausibility-filter`)

| Usage | Description |
|-------|-------------|
| `plausibility-filter <input.jsonl> [--out <file>]` | Go hot path over a JSONL stream, output byte-compatible with `plausibility-sim filter` for `compare` |

## Library API

### Rust `plausibility-core`
- `series_id(name: &str) -> u64` — 64-bit FNV-1a series id
- `Filter::new(table, max_series)`, `.observe(&Sample, &mut Sink)`, `.tick(now_ns, &mut Sink)`, `.flush(&mut Sink)`, `.register(id, cfg)`, `.set_table()`, `.stats()`, `.rung_of()`, `.contains()`
- `Verdict::to_bytes() -> [u8;16]`, `Verdict::from_bytes(&[u8;16]) -> Result<Verdict, DecodeError>`
- `confidence(flags, &penalties) -> u8`
- `Sink` trait (blanket impl for `FnMut(&Record)`)

### Go `plausibility` (go/core)
- `SeriesID(name string) uint64`
- `NewFilter(table, maxSeries)`, `.Observe(*Sample, Sink)`, `.Tick(nowNs, Sink)`, `.Flush(Sink)`, `.Register()`, `.SetTable()`, `.Stats()`, `.RungOf()`, `.Tracked()`
- `Verdict.Encode() [16]byte`, `DecodeVerdict([16]byte) (Verdict, error)`
- `Sink` = `func(r *Record)`

### Go `processor` (OTel Collector)
- `NewFactory() processor.Factory` with component type `"plausibility"`, metrics-processor stability Development

## Data schema

### 16-byte verdict wire record (little-endian; SPEC.md section 2)

| Offset | Size | Field |
|--------|------|-------|
| 0 | 1 | confidence (u8) |
| 1 | 1 | action (0=pass,1=annotate,2=dedup,3=summarise,4=sample) |
| 2 | 2 | flags (u16) |
| 4 | 4 | suppressed (u32) |
| 8 | 4 | lag_ms (u32) |
| 12 | 1 | format_version (=1) |
| 13 | 1 | rung (0=pass,1=dedup,2=summarise,3=sample) |
| 14 | 2 | threshold_version (u16) |

### Flag bits (hazards 1–10 plus two status bits)

bit 0 missing, 1 zeroed, 2 overflowed, 3 corrupted, 4 out_of_order, 5 too_rapid, 6 infrequent, 7 delayed, 8 coordination, 9 degradation, 10 unchecked, 11 summarised. `HAZARD_MASK = 0x03FF`; bits 12–15 reserved (must be zero in version 1). Default penalties: `[255,128,192,192,96,32,64,64,64,64,32,0]`.

### JSON Lines stream (SPEC.md section 7)
- Input lines are one of: `table` (threshold table), `series` (per-series config), `sample` (series/event_ns/arrival_ns/optional seq/value). (`tick` advancement handled by the runner.)
- Output records: kind ∈ {sample, run, summary, missing}, carrying series id, timestamps, value, count, sum/min/max, a 16-slot sketch, and the decoded verdict.

### OTLP output attributes (processor)
`plausibility.confidence`, `.flags`, `.action`, `.suppressed`, `.lag_ms`, `.rung`, `.threshold_version` attached to each number data point.

### TOML scenarios (`scenarios/*.toml`)
11 single-hazard scenarios `00-clean` through `10-degradation`, each declaring injections mapped to hazards.
