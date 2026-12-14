# Flow

The dominant path is the hot-path `observe` call: a single sample enters `plausibility-core::Filter` and leaves as one or more `Record`s carrying a 16-byte `Verdict`. This is the surface every other component feeds or mirrors.

```mermaid
sequenceDiagram
    participant Caller as Caller (sim / FFI / OTel)
    participant Filter as core::Filter.observe
    participant Table as series table
    participant Check as check() (7 checks)
    participant Ladder as spike ladder
    participant Emit as emit(Record)

    Caller->>Filter: observe(Sample{series, arrival_ns, value, seq})
    Filter->>Table: find_or_insert(series)
    alt table full (beyond max_series)
        Table-->>Filter: miss
        Filter->>Emit: Record{UNCHECKED, action=PASS}  %% fail-open, counted
    else slot found
        Filter->>Filter: roll global + series window (integer ns)
        Filter->>Check: check(spec, state, sample)
        Check-->>Filter: check_flags, lag
        opt spec.cold
            Filter->>Filter: cold table valid? OR cold_flags : set UNCHECKED
        end
        Filter->>Ladder: rung_target(window_count, budget)
        Ladder-->>Filter: rung (pass / dedup / summarise / sample)
        Filter->>Filter: confidence = 255 - Σ penalties (saturating)
        Filter->>Emit: Record + Verdict (pass-through, or pending run/summary)
    end
```

A sample carries `(series, event_ns, arrival_ns, seq, value)`. `observe` looks the series up in a fixed-capacity table; a series beyond `max_series` is passed UNCHECKED and counted (bounded state, fail-open — R18). Otherwise the global and per-series 1 s windows are rolled using integer-nanosecond arithmetic, then `check()` runs the seven stream checks (missing is time-driven via `tick`, plus overflow, bounds/corrupted, out-of-order, too-rapid, too-infrequent, delayed), OR-ing a flag bit per detected hazard. For `cold` series the installed threshold table's `cold_flags` are OR-ed in when still valid, otherwise UNCHECKED is set (cold hazards are never silently passed — R19). The spike ladder chooses a rung from the windowed arrival count (pass up to budget, dedup to 4×, summarise to 16×, sample beyond), and a global window count against `global_budget` sets TOO_RAPID. Confidence starts at 255 and penalties for flagged hazards are subtracted with saturating integer subtraction (R14). The resulting `Record` is emitted immediately for a pass, or merged into a pending run/summary (exact `count` + `suppressed`, flags OR-ed, SUMMARISED set) that is flushed on window roll or `drain`.

Notable, factual deviations from a plain pipeline: arithmetic on times/counts/windows is integer-only (EWMAs use power-of-two shifts) and the only float operations on values are the `max_step` subtraction and the summary sum (R12); there is no per-sample allocation and `plausibility-core` has an empty `[dependencies]` section (R10); `observe` does no I/O — callers pass a sample and an `emit` closure (R11). Missing-update detection does not happen inside `observe` but in `tick(now_ns, emit)`, which emits missing markers when no sample arrives. The Go port (`go/core`) and the Lean model (`spec/lean`) re-implement this same flow and are checked to produce byte/field-identical records on the shared golden corpus (R21, R24, R34).
