# Flow

```mermaid
sequenceDiagram
    participant Caller
    participant Filter as Filter::observe
    participant Table
    participant Judge as judge()
    participant Ladder as spike ladder
    participant Sink
    Caller->>Filter: observe(sample)
    Filter->>Table: rep_of(series), config_for(e)
    Table-->>Filter: effective id + SeriesConfig
    Filter->>Filter: staleness check (fire MISSING if deadline passed)
    Filter->>Filter: slot lookup / create (or over-cap → UNCHECKED pass)
    Filter->>Judge: bounds/overflow/order/interval/lag checks
    Judge-->>Filter: hazard flags + in_order
    Filter->>Filter: global + per-series window counts → TOO_RAPID
    Filter->>Table: cold_valid_at? → OR cold flags else UNCHECKED
    Filter->>Ladder: rung_for(win_count, budget)
    alt rung 0
        Ladder->>Sink: Sample record (PASS/ANNOTATE)
    else rung 1 (dedup)
        Ladder->>Ladder: accumulate Run (identical values)
    else rung 2 (summarise)
        Ladder->>Ladder: accumulate Summary + sketch
    else rung 3 (sample)
        Ladder->>Sink: keep 1-in-N, carry dropped count
    end
```

The dominant flow is a single `Filter::observe(sample)` call. The filter resolves the sample's effective series through the threshold table's cluster representative map, fires a MISSING record if the previous deadline lapsed, then finds or creates a bounded per-series slot (series beyond `max_series` pass through with `UNCHECKED` and a counter bump — fail-open, ADR 7). `judge()` runs the hot-path checks (bounds/`CORRUPT`, type-range/`OVERFLOW`, `OUT_OF_ORDER`, interval/`INFREQUENT`, lag/`DELAYED`) using only integer arithmetic and EWMA power-of-two shifts, the only float ops being the `max_step` comparison and the summary sum. Per-series and global arrival windows set `TOO_RAPID`; cold-path hazards (2, 9, 10 and the cross-signal part of 4) are OR-ed in only while a cold result is valid, else `UNCHECKED`. The spike ladder then decides how the sample is reported — passed, deduplicated, summarised with a bounded sketch, or sampled 1-in-N with the dropped count preserved — so every suppressed sample stays accounted for. `tick(now_ns)` drains a min-heap of deadlines to emit MISSING for silent series without a sample arriving. Notable: no I/O or allocation on the steady-state path (a counting-allocator test enforces it); not `Sync` by design (the caller serialises and the cold path swaps tables via an atomic `Arc`).
