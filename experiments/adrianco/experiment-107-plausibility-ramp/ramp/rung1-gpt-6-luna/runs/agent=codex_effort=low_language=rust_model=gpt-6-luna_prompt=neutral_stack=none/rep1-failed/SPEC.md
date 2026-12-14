# Plausibility version 1 implementation specification

The wire record is exactly 16 little-endian bytes: confidence `u8` at 0, action `u8` at 1, flags `u16` at 2, suppressed `u32` at 4, lag milliseconds `u32` at 8, format version `u8` at 12, ladder rung `u8` at 13, and threshold version `u16` at 14. Format version is 1; reserved flag bits 12–15 are zero.

Flag assignment: missing bit 0; zeroed bit 1; overflowed bit 2; corrupted bit 3; out of order bit 4; too rapid bit 5; infrequent bit 6; delayed bit 7; coordination bit 8; degradation bit 9; unchecked bit 10; summarised bit 11. Cold-path flags are zeroed, corrupted, coordination, and degradation. If cold results are absent or expired, set unchecked.

Actions are pass=0, annotate=1, dedup=2, summarise=3, sample=4. Confidence starts at 255 and subtracts 20 per set flag, saturating at zero. Lag is `max(arrival-event,0)` in whole milliseconds, saturating to `u32`.

Open defaults chosen here (ADR 5/6): window 1 second, per-series budget 100 samples/window, global budget 100,000, `sample_keep=16`, expected interval 10 seconds, max lag 5 seconds, unbounded value range and max step by default, threshold version 1. In the simulator the interval is 1 second, max lag 0.5 seconds and max step 100. A series is allocated once in the fixed capacity state table; when full it passes with unchecked. Time comparisons use signed integer nanoseconds and saturating arithmetic. Series windows use Euclidean division. Escalation is immediate and de-escalation is at most one rung at a window boundary. Sampling is deterministic per series.

The simulator seed is expanded with SplitMix64; scenario event times are integer nanoseconds and records are ordered by generation sequence. Scoring allows 3 expected intervals of grace, counts missing notifications as one record, and excludes derived injections from false-positive denominators. First release has one generated single-hazard run per hazard; cold-path hazards use an explicit synthetic cold result to exercise the common verdict path.
