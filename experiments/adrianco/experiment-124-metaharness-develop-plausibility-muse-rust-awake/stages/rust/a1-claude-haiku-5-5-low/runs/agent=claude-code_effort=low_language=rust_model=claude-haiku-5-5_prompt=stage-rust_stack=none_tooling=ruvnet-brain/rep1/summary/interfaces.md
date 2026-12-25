# Interfaces

## Library API — `plausibility-core`

| Symbol | Signature (shape) | Purpose |
|--------|-------------------|---------|
| `Filter::new` | `(max_series: usize, table: ThresholdTable) -> Filter` | Construct a bounded hot-path filter |
| `Filter::observe` / `observe_into` | `(&Sample) -> Vec<Record>` / `(&Sample, &mut Vec<Record>)` | Per-sample hot path (allocation-free `_into` form) |
| `Filter::tick` / `tick_into` | `(now_ns: i64)` | Time-driven staleness / MISSING emission |
| `Filter::flush` / `retire` | `()` / `(series: u64)` | Flush pending dedup/summary; retire a series |
| `Filter::publish` | `(ThresholdTable)` | Atomic threshold-table swap |
| `Filter::process_line` | `(&str, &mut Vec<Record>) -> Result<usize,String>` | Dispatch a JSON-Lines `sample`/`tick`/`publish` |
| `Verdict::to_bytes` / `from_bytes` | `-> [u8;16]` / `(&[u8;16]) -> Option<Verdict>` | 16-byte LE wire encode/decode |

## CLI — `plausibility-sim`

| Subcommand | Args | Effect |
|-----------|------|--------|
| `gen <scenario> <out>` | scenario name or `.toml` path | Simulate one scenario, write the 5 outputs |
| `gen-all <scenarios_dir> <out> [seed] [dur]` | | Regenerate every scenario + SHA-256 manifest |
| `verify <corpus> <scenarios>` | | Re-simulate from pinned files, check hashes/counts/detections |
| `score <scenario> <out>` | | Print the ADR-12 score JSON |

(Subcommands inferred from `main.rs`; see README for exact invocation.)

## Data schemas

- **Verdict** (16 bytes LE): confidence u8, action u8, flags u16, suppressed u32, lag_ms u32, format_version u8(=1), rung u8, threshold_version u16.
- **Flag bits** (0–9 hazards, 10 UNCHECKED, 11 SUMMARISED, 12–15 reserved=0): MISSING, ZEROED, OVERFLOW, CORRUPT, OUT_OF_ORDER, TOO_RAPID, INFREQUENT, DELAYED, COORDINATION, DEGRADATION.
- **Input JSONL**: `{"type":"sample","series":"<dec>","event_ns","arrival_ns","seq","value","version"}`, `{"type":"tick","now_ns"}`, `{"type":"publish","table":{…}}`. Values may be JSON numbers or `"NaN"/"+Inf"/"-Inf"`; series ids are decimal strings (ADR 4).
- **Output record JSONL**: series/event_ns/arrival_ns/action/confidence/flags/suppressed/lag_ms/rung/threshold_version + one of `value` (sample/missing), `run` (dedup), `summary` (summarise, with exponent/mantissa `sketch`).
- **Threshold table JSON**: version, cold_enabled, defaults, per_series[], clusters{}.
- **Ground truth JSONL**: hazard, flag, series, start_ns, end_ns, path, derived.
- **Scenario TOML**: name, description, seed, duration_s, `[load]` (base_rps, start_hour, profile_permille), `[[injections]]` (hazard, series, start_s, end_s, params).
