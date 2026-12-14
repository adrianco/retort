# Implemented v1 rules

The wire record is 16 bytes little endian: confidence u8, action u8, flags u16,
suppressed u32, lag_ms u32, format_version u8 (1), rung u8, threshold_version
u16. Hazard bits 0 through 9 follow their numerical order in the design;
UNCHECKED is bit 10 and SUMMARISED bit 11. Reserved bits are zero. Confidence
starts at 255 and loses 32 per distinct hazard, saturating at zero; UNCHECKED
and SUMMARISED carry no penalty. Actions are pass=0, annotate=1, dedup=2,
summarise=3, sample=4. Rungs are pass=0, dedup=1, summarise=2, sample=3.

Default configuration: one-second windows, 100 samples per series and 100000
globally, 10-second stale deadline, 5-second infrequent threshold, one-second
lag threshold, finite values in [-1e100,1e100], maximum step 1e100, sampling
keep every 10th record, and 10000 series. A counter decrease is overflow;
non-finite or out-of-range values are corrupt. A finite absolute step greater
than max_step is corrupt. Event time or sequence decreasing is out of order.
Intervals exceeding the infrequent threshold are infrequent; lag is clamped to
zero and lag milliseconds to u32. Cold flags apply until their inclusive expiry;
otherwise UNCHECKED is set. Missing is emitted once per stale episode by tick.

Window counts reset when arrival time reaches the start plus window length.
The target rung is 0 through budget, 1 through 4*budget, 2 through 16*budget,
and 3 above; escalation is immediate and de-escalation is at most one per
window. Global excess also sets TOO_RAPID. Runs compare exact f64 bits. Buffered
runs and summaries are emitted on a change, transition, window boundary or
flush. Sample rung accumulates omitted samples and their flags and reports them
on the next kept sample or flush. All aggregation ORs flags and recalculates
confidence. A record accounts for 1 + suppressed inputs; missing records are
separate synthetic observations. If an aggregate would overflow u32 suppressed,
it is emitted before accepting another sample. Summary sums follow input order.
