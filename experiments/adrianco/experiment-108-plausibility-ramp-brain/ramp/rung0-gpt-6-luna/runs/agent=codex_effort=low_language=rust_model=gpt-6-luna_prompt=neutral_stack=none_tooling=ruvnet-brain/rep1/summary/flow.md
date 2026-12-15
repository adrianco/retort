# Flow

```mermaid
sequenceDiagram
    participant Caller
    participant Core as Core.observe(Sample)
    participant Series as per-series slot
    Caller->>Core: observe(Sample{series_id, event/arrival_ns, sequence, value, is_counter})
    Core->>Core: compute window = arrival / window_ns; roll global_count
    Core->>Series: get(series_id) (linear scan; allocate free slot)
    alt no free slot (max_series reached)
        Core-->>Caller: Verdict{flags=UNCHECKED, confidence=0}
    else slot found
        Core->>Core: lag = arrival-event; CORRUPTED if arrival<event; DELAYED if lag>max_lag
        Core->>Series: compare vs last: OUT_OF_ORDER / OVERFLOWED / MISSING / INFREQUENT / UNCHECKED(zeroing)
        Core->>Core: TOO_RAPID if global_count>global_budget
        Core->>Series: roll window (rung decays one step), count++, raise rung to spike-ladder target
        Core->>Core: action/suppressed from rung; confidence = 255 - Σ penalties
        Core->>Series: store last event/arrival/seq/value
        Core-->>Caller: Verdict{confidence, action, flags, suppressed, lag_ms, rung, versions}
    end
```

A `Core::observe` call places the sample in its arrival-time window (resetting the global per-window counter on window change), then finds or allocates the series slot by linear scan over a fixed `Vec<Series>` of `max_series`. When no free slot remains the core fails open, returning a confidence-0 `UNCHECKED` verdict and bumping `cardinality_overflow`. For a known series it runs the seven hot-path checks against the stored last-sample state — lag/delayed, future-timestamp corruption, out-of-order (event or sequence regression), counter wrap (overflowed), staleness (missing), infrequent (gap > 4 windows), and a value-to-zero transition flagged `UNCHECKED` (true zeroing is deferred to the cold path) — plus a global `TOO_RAPID` budget check. It then advances the spike ladder: a new window decays the rung by one step, the count increments, and the rung is raised to whichever of Pass/Deduplicate/Summarise/Sample the count crosses (budget, 4×, 16×), which fixes the `action` and `suppressed` count. Confidence is 255 minus the saturating sum of per-flag penalties. `tick(now_ns)` separately scans all series and emits one `MISSING` annotate record per series whose last arrival is older than `stale_after_ns`.

Deviations from common patterns worth noting:
- Series lookup is an O(n) linear scan over the whole fixed array on every sample (no hash index), and slots are never freed.
- In the Rust core the Sample-rung drop case (`sample_count % sample_keep != 0`) returns early and does NOT update the stored last-sample state, whereas the Go port updates state unconditionally after the switch — a behavioural difference in the sampled-drop path that the shared corpus/conformance tests do not exercise.
- The simulator targets hot-path-detectable hazards; `coordination`/`degradation` (cold-path only) and `zeroed` are scored via injected/`UNCHECKED` flags rather than genuine hot-path detection, matching SPEC.md's stated boundary.
- No input validation of CLI args beyond hazard-name lookup; no error handling for malformed samples (relies on `f64` finiteness checks only).
