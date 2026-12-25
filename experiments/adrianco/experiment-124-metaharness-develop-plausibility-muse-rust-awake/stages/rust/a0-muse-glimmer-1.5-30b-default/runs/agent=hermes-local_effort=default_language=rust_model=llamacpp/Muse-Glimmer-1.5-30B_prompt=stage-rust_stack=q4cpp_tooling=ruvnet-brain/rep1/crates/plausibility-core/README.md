# plausibility-core

Milestone 2 hot path. Zero external dependencies (std only). Hot path uses
`observe_into` / `tick_into` / `flush_into` / `retire_into` writing into a
caller-supplied `Vec<Record>`; the `observe`/`tick`/`flush`/`retire` wrappers
allocate. `process_line` parses JSON Lines and dispatches sample/tick/publish,
returning `Err` (never panicking) on malformed input. `max_series == 0` means
every sample is UNCHECKED. `publish` replaces the table without clearing
series state. `flush_into` iterates slots in index order. `retire_into` uses
the raw series id (no rep lookup). Dropped rung-3 samples still update
`last_*`. No ZEROED/COORDINATION/DEGRADATION detection in the hot path; those
arrive only via `cold_flags`.

## Verdict wire format (ADR 0002)

16-byte LE record: confidence u8 @0, action u8 @1, flags u16 @2,
suppressed u32 @4, lag_ms u32 @8, format_version u8 @12 (=1), rung u8 @13,
threshold_version u16 @14. `Verdict::to_bytes` / `from_bytes`.

Flag bits: 0 MISSING=1, 1 ZEROED=2, 2 OVERFLOW=4, 3 CORRUPT=8,
4 OUT_OF_ORDER=16, 5 TOO_RAPID=32, 6 INFREQUENT=64, 7 DELAYED=128,
8 COORDINATION=256, 9 DEGRADATION=512, 10 UNCHECKED=1024,
11 SUMMARISED=2048; bits 12–15 reserved zero.

Penalties (confidence = 255 − sum, saturating at 0): MISSING 40, ZEROED 35,
OVERFLOW 35, CORRUPT 30, OUT_OF_ORDER 25, TOO_RAPID 20, INFREQUENT 25,
DELAYED 20, COORDINATION 30, DEGRADATION 35, UNCHECKED 0, SUMMARISED 0.

Actions (u8 / JSON string): 0 pass, 1 annotate, 2 dedup, 3 summarise, 4 sample.

## Threshold defaults (Config, all JSON fields optional)

min_value −inf (null = unbounded), max_value +inf (null = unbounded),
is_counter false, max_step +inf (null = +inf), expected_interval_ns 1_000_000_000,
infrequent_factor 3, lag_min_ms 200, lag_tolerance_ms 100, lag_ewma_shift 3,
window_ns 1_000_000_000, budget 10, global_budget 10_000, sample_keep 4,
staleness_factor 3, cold_flags 0, cold_valid_until_ns 0 (no expiry).
`cold_flags` are masked to bits 0..=9 and only apply when the table's
`cold_enabled` is true. Rung ladder: count ≤ budget → 0; ≤ 4·budget → 1;
≤ 16·budget → 2; else 3 (budget 0 treated as 1).

## Table JSON

`{"version":u16,"cold_enabled":bool,"defaults":{Config},"per_series":
[{"series":"<dec str>","config":{Config}},...],"clusters":{"<dec str>":u32,...}}`
Cluster rep = minimum series id in the cluster; unmapped series map to itself.
Series ids are always decimal strings (may exceed 2^53).

## Record JSON (one per line)

`{"series":"<dec str>","event_ns":i64,"arrival_ns":i64,"action":"pass|annotate|dedup|summarise|sample","confidence":u8,"flags":u16,"suppressed":u32,"lag_ms":u32,"rung":u8,"threshold_version":u16`
plus exactly one of: `"value": number|"NaN"|"+Inf"|"-Inf"` (sample/dedup;
missing uses `"value":null`), `"run":{"count":u32,"first_event_ns":i64,"last_event_ns":i64}`
(dedup, alongside `"value"`), or `"summary":{"count":u32,"sum":number,"min":number,"max":number,"last":number,"sketch":[u32,...]}`
(summarise only, no `"value"`). Finite f64 uses Rust Display; NaN/Inf are
strings. Sketch is a fixed 2048-bucket array: NaN→2, Inf→3, zero→0,
negative→1, else `((exp*8) + top-3-mantissa) % 2048`.

## Input lines

Sample: `{"type":"sample","series":"<dec>","event_ns":i64,"arrival_ns":i64,"seq":u64|null,"value":number|"NaN"|"+Inf"|"-Inf","version":u32|null}`.
Tick: `{"type":"tick","now_ns":i64}`. Publish: `{"type":"publish","table":{...}}`.
