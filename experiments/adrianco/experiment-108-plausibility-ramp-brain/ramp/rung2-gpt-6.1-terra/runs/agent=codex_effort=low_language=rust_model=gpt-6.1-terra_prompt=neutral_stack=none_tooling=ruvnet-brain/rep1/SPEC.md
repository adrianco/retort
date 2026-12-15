# Plausibility working specification, version 1

The 16-byte wire record is little endian: confidence u8, action u8, flags u16,
suppressed u32, lag_ms u32, format_version u8 (1), rung u8, threshold_version
u16. Bits 0 through 9 correspond to hazards 1 through 10, bit 10 is unchecked,
bit 11 summarised, and bits 12–15 are zero. Actions are pass=0, annotate=1,
dedup=2, summarise=3, sample=4. Confidence starts at 255 and is reduced by 32
for each hazard bit; unchecked and summarised do not change confidence.

Default thresholds: expected interval 1 s, staleness 3 s, delayed 500 ms,
window 1 s, per-series budget 100, global budget 10000, sample keep 16,
finite value bounds [-1e12, 1e12], max step 1e12. Times are signed
nanoseconds; negative event-to-arrival lag is clamped to zero. A non-finite
value or value outside bounds is corrupt; a counter decreasing is overflow;
a finite step larger than max_step is corrupt. Event timestamps or sequence
numbers strictly below the previous high water mark are out of order. Arrival
interval greater than twice the expected interval is infrequent. No prior
sample means no interval, step, order, or counter comparison. High water
marks never move backwards. Each series has one missing notification per
stale episode, at last arrival plus staleness; the next arrival re-arms it.

Fixed-window counts escalate immediately at budget, 4x budget and 16x budget;
at a new window the previous rung falls by at most one before new escalation.
Global excess sets too-rapid. Cold checks are unchecked unless explicitly
supplied with a validity deadline at or after arrival. The core observe call returns a verdict for each input. The separate bounded Ladder output stage can group equal-value runs, aggregate summaries, and group sample_keep inputs at rung 3; callers must flush it at shutdown. Its summaries use 32 buckets derived from floating-point bits. This stage does not yet enforce window boundaries and is not wired into the simulator, so it is not a complete implementation of ADR 6.
