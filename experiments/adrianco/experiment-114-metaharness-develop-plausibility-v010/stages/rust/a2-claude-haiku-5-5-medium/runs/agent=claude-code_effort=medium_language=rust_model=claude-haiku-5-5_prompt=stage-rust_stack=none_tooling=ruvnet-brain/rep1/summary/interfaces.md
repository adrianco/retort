# Interfaces

## HTTP routes

(none) — this stage builds the Rust hot path, simulator and golden corpus only. The visualisation server (ADR 11) is deferred to a later stage.

## CLI commands

`plausibility-sim` (binary in `plausibility-sim`):

| Command | Purpose |
|---------|---------|
| `gen <scenario.toml> [--out DIR]` | Write `input.jsonl`, `truth.jsonl`, `telemetry.jsonl` for one scenario |
| `run <scenario.toml> [--out DIR]` | Run the reference hot path, write `expected.jsonl` |
| `score <scenario.toml> [--json]` | Generate, run and score one scenario (markdown or JSON) |
| `score-all` | Score every scenario in `scenarios/` |
| `corpus update` | Regenerate `corpus/` and the sha256 manifest |
| `corpus verify` | Regenerate, compare hashes, re-run the reference core |

## Library API (`plausibility-core`)

- `Filter::new(EngineConfig) -> Result<Filter, ConfigError>` — construct; all state pre-allocated.
- `Filter::observe(&Sample, &mut impl Sink)` — process one sample, emit record(s).
- `Filter::tick(now_ns, &mut impl Sink)` — advance stream time, fire staleness (MISSING) verdicts.
- `Filter::install_table(TableSpec) -> Result<(), TableError>` — atomic versioned table swap.
- `Filter::flush` / `retire` — end-of-stream / explicit series teardown.
- `Verdict::to_bytes()/from_bytes()` — 16-byte little-endian wire codec.
- `Sketch` — mergeable fixed-capacity quantile sketch.

## Data schemas

- **Verdict (16 bytes, LE):** confidence u8, action u8, flags u16, suppressed u32, lag_ms u32, format_version u8, rung u8, threshold_version u16.
- **Flags (u16):** bits 0-9 = hazards 1-10 (MISSING, ZEROED, OVERFLOW, CORRUPT, OUT_OF_ORDER, TOO_RAPID, INFREQUENT, DELAYED, COORDINATION, DEGRADATION), bit 10 = UNCHECKED, bit 11 = SUMMARISED; bits 12-15 reserved (zero in v1).
- **Input stream (`input.jsonl`, ADR 4):** JSON Lines; values are JSON numbers or `"NaN"`/`"+Inf"`/`"-Inf"`; series ids above 2^53 are decimal strings.
- **Ground truth (`truth.jsonl`):** one `injection` object per hazard with series, interval, expected interval.
- **Telemetry (`telemetry.jsonl`):** a leading `topology` declaration, then `span` and `log` records (not read by the hot path).
