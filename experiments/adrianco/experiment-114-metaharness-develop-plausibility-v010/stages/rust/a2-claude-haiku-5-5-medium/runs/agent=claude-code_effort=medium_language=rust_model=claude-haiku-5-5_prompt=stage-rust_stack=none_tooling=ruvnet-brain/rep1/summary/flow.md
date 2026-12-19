# Flow

The dominant flow is one sample passing through the hot path and being routed by the spike ladder.

```mermaid
sequenceDiagram
    Caller->>filter.rs: observe(Sample)
    filter.rs->>filter.rs: advance(now) → fire due staleness deadlines (MISSING)
    filter.rs->>table.rs: lookup(series) → Resolved{eff, cfg, cold}
    table.rs-->>filter.rs: effective id + config + cold bits
    filter.rs->>filter.rs: lazy-retire prior state if series joined a cluster
    filter.rs->>filter.rs: run seven checks → flag bits
    filter.rs->>verdict.rs: confidence(flags) = 255 ⊖ Σ penalties
    verdict.rs-->>filter.rs: confidence u8
    filter.rs->>filter.rs: spike ladder (window counts) → rung 0..3
    alt rung 0 (pass)
        filter.rs-->>Sink: Sample record
    else rung 1 (dedup) / rung 2 (summarise)
        filter.rs->>sketch.rs: insert(value)
        filter.rs-->>Sink: Run / Summary record (count, suppressed, SUMMARISED, sketch)
    else rung 3 (sample)
        filter.rs-->>Sink: 1-in-sample_keep record, carry drops counted
    end
```

A call to `observe` first advances stream time, firing any staleness deadlines as MISSING verdicts. It resolves the series through the threshold table (mapping a clustered member to its representative and lazily retiring the member's own prior state), runs the seven integer-comparison hot-path checks to build the flag set, derives confidence by saturating subtraction of per-flag penalties, then advances the per-series spike ladder from windowed arrival counts. The rung selects the route: pass through as a Sample, accumulate into a Run or Summary aggregate (recording exact counts, a bit-keyed value sketch, OR-ed flags and a suppressed count), or keep 1-in-`sample_keep` while counting the dropped samples. State is bounded by a fixed `max_series` table; series beyond the cap fail open as UNCHECKED and are counted. No I/O or heap allocation occurs per sample.
