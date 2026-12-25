# Interfaces

## HTTP routes

(none) — this stage builds a library hot path and an offline simulator, no server.

## CLI commands (`plausibility-sim`)

| Command | Arguments | Purpose |
|---------|-----------|---------|
| `run` | `<scenario.toml> --out <dir>` | Generate a scenario's input stream + ground truth, run the reference core, write `input.jsonl`/`truth.jsonl`/`output.jsonl` and a score report |
| `scenarios` | (none) | Run every scenario in `scenarios/` and assert each meets its detect/miss expectation |
| `score` | `<truth.jsonl> <output.jsonl>` | Score an existing run (detection rate, FP rate, time-to-detect) |
| `corpus verify` | (none) | Regenerate every scenario in memory and compare hashes to `corpus/manifest.tsv` |
| `corpus update` | (none) | Rewrite `corpus/<scenario>/*.jsonl` and the manifest |

## Library API

**`plausibility-core`**
- `Filter::new(table: Arc<Table>, max_series) -> Filter`
- `Filter::observe(&mut self, &Sample, &mut impl Sink)` — judge one sample, emit records
- `Filter::tick(&mut self, now_ns, &mut impl Sink)` — fire MISSING for lapsed deadlines
- `Filter::retire(series, sink)`, `Filter::flush(sink)`, `Filter::install_table(Arc<Table>)`, `Filter::stats() -> Stats`
- `Verdict { confidence:u8, action:u8, flags:u16, suppressed:u32, lag_ms:u32, format_version:u8, rung:u8, threshold_version:u16 }` with `to_bytes()/from_bytes()` (16 bytes, LE)
- `TableBuilder` → `Table` (validated, immutable, versioned; `clusters`, `cold_flags`, `cold_valid_until_ns`)

**`plausibility-stream`**
- `format_item/parse_item(StreamItem)`, `format_record/parse_record`, `apply()`, `run_lines()`

## Data schemas / wire formats

- **Verdict** — fixed 16-byte little-endian record (ADR 2). Flag bits 0–9 = the ten hazards, bit 10 = UNCHECKED, bit 11 = SUMMARISED, bits 12–15 reserved (zero in v1).
- **Input stream** (JSON Lines, ADR 4) — line types `table`, `sample`, `tick`, `retire`, `flush`; values are JSON numbers or `"NaN"`/`"+Inf"`/`"-Inf"`; integer ids > 2^53 are decimal strings.
- **Output records** — `record` kinds `sample`/`run`/`summary`/`dropped`/`missing` with verdict fields plus count/sum/min/max/sketch (sorted keys for cross-language byte stability).
- **Ground truth** (JSON Lines, ADR 12) — `{scenario, hazard, hazard_number, signal, series, start_ns, end_ns, grace_ns, flag, hot_checkable, expect_detect, derived}`.
- **Corpus manifest** (`manifest.tsv`) — per scenario: seed and SHA-256 of scenario/input/truth/expected plus record counts.
- **Topology** — 3 zones × 6 signals (load, throughput, request counter, latency, downstream throughput, canary); series ids `z*100 + sig`.
