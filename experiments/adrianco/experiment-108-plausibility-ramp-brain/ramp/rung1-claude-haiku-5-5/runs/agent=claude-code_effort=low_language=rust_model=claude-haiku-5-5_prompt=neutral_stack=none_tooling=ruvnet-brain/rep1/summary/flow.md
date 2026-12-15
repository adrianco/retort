# Flow

The most representative path is a single sample entering the hot-path `Filter::observe` and leaving as a judged `Record`.

```mermaid
sequenceDiagram
    participant Caller
    participant Filter as Filter::observe (lib.rs)
    participant Table as series table (slots)
    Caller->>Filter: observe(Sample{series,value,event_ns,arrival_ns,seq})
    Filter->>Table: find_or_insert(series)
    alt table full (> max_series)
        Table-->>Filter: None
        Filter-->>Caller: Some(Record) flags=UNCHECKED, unchecked_samples++
    else slot found
        Table-->>Filter: SeriesState
        Filter->>Filter: global budget -> TOO_RAPID?
        Filter->>Filter: gap checks -> MISSING / TOO_INFREQUENT
        Filter->>Filter: seq/event -> OUT_OF_ORDER
        Filter->>Filter: lag > max_lag -> DELAYED
        Filter->>Filter: bounds/counter-reset -> OVERFLOWED; NaN/step -> CORRUPTED
        Filter->>Filter: window count -> rung (PASS/DEDUP/SUMMARISE/SAMPLE)
        Filter->>Filter: confidence_for(flags) = 255 - penalties (saturating)
        alt emit now
            Filter-->>Caller: Some(Record{verdict,count,sum,min,max,last,...})
        else absorbed by ladder
            Filter-->>Caller: None (counted in a later record's suppressed)
        end
    end
```

A sample is routed to its series slot in a fixed-capacity open-addressed table keyed by a splitmix64 mix of the series id; if the table is full the sample passes through flagged `UNCHECKED` and a counter increments (fail-open, ADR 7). For an admitted sample the filter runs the seven hot-path checks using integer nanosecond arithmetic for time/rates/windows — floats are only compared (bounds, counter reset, max-step) — ORs the resulting hazard bits into `flags`, derives `confidence` by saturating subtraction of a per-bit penalty table, and selects a spike-ladder rung from the per-series windowed arrival count (budget → DEDUP at 4x → SUMMARISE at 16x → SAMPLE beyond). Depending on the rung the record is either returned immediately or folded into a pending aggregate and reported later, so every input is accounted for exactly once via `count` and `suppressed`. Staleness (hazard 1) is emitted separately by `tick`, which walks the table in deterministic slot order and pushes a `MISSING` record once per gap. Cold hazards (2, 4-cross, 9, 10) are never decided here: when a cold result is required but absent or expired the sample is marked `UNCHECKED`; they are decided out-of-band by `plausibility-memory`, which drains a bounded ring of hot-path records and publishes a versioned threshold table. The Go port mirrors this logic field-for-field (verified against the golden corpus, floats compared by bit pattern), and the OTel processor drives the Go `Filter` once per metrics batch, annotating points with `plausibility.*` attributes. Notable: no I/O in the hot path; one record emitted per `observe` call at most; cold hazards fail to `UNCHECKED` rather than silently passing.
