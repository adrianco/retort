# Interfaces

## HTTP routes

(none) — milestones 1–2 build no web surface (visualisation is milestone 4, out of scope this stage).

## CLI commands (`plausibility-sim`)

| Subcommand | Flags | Description |
|------------|-------|-------------|
| `run` | `--scenario <f.toml>` `[--out <dir>]` | Simulate one scenario, run the hot path, score it |
| `all` | `[--out <dir>]` | Run every `scenarios/*.toml`; exit 1 if any hot hazard undetected |
| `generate` | `--scenario <f>` `--out <dir>` | Write `input.jsonl` + `ground_truth.jsonl` only |
| `filter` | `<input.jsonl>` `[--out <file>]` | Reference hot path over a stream |
| `score` | `--truth <gt>` `--output <out>` | Score records against ground truth |
| `compare` | `<expected> <actual>` | Field-by-field conformance (f64 by bit pattern) |
| `corpus update` | `[--write]` | Rewrite `corpus/manifest.tsv` (and files) |
| `corpus verify` | | Regenerate twice, check hashes, compare records |

## Library API (`plausibility-core`)

- `Filter::new(table, max_series)` → `observe(&Sample, &mut Sink)`, `tick(now_ns, …)`, `flush(…)`, `register(id, cfg)`, `set_table(table)`, `stats()`, `rung_of(id)`.
- `Verdict` with `to_bytes()` / `from_bytes()` (16-byte LE wire record).
- `series_id(name) -> u64` (FNV-1a).

## Data schemas

- **Verdict wire record** (16 bytes LE): confidence u8, action u8, flags u16, suppressed u32, lag_ms u32, format_version u8, rung u8, threshold_version u16.
- **JSON Lines input**: `table`, `series`, `sample`, `tick`, `flush` objects; ids/seq as decimal strings; floats or `"NaN"`/`"+Inf"`/`"-Inf"`.
- **Ground truth JSONL**: injection, hazard, hazard_number, path, derived, series, series_names, start_ns, end_ns, grace_ns.
- **Scenario TOML**: name, seed, duration_s, tick_ms, base_rps, diurnal_period_s, `[[injection]]` list.
- **Corpus manifest TSV**: scenario, seed, 3× SHA-256, record counts, producer.
