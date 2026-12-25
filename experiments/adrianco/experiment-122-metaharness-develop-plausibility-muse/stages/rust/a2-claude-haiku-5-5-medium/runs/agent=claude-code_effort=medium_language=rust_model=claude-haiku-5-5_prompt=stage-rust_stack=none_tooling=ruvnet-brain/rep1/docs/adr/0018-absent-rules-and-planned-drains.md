# 18. Absent rules for declared signals, and planned drains

Status: accepted · 12 December 2026 · amended 12 December 2026 (hot-path step check during a drain)

## Context

The hot path flags `MISSING` for a series that was reporting and stopped. It cannot flag a series it has never seen: it holds no state before the first sample (ADR 7), and adding expected-series state would change the hot-path spec and the verdict wire format (ADR 2). Prometheus `absent()` covers that case, but each expected series has to be named in a rule, and `absent()` returns only the labels of its selector's equality matchers. The control contracts (ADR 13) already name the signals each controller reads, and the declared topology (the truth file's `series` records, ADR 12) names their zones.

Separately, a planned drain to zero had no announcement path. Deploys and restarts raise the staleness factor and get their gaps explained. A drain did not:

- a single-service drain whose upstream still carries traffic matched the `ZEROED` rule;
- traffic moved between zones made flow measures disagree (`CORRUPT`) until baselines relearned;
- a component scaled to zero raised `MISSING`, then `INFREQUENT` once it came back.

A drain that is never restored was invisible. Finally, the Collector processor did not mark a `MISSING` series stale, so behind the Prometheus pull exporter the last value stayed exposed until `metric_expiration` (5 minutes) and `absent()` waited that long.

## Decision

1. **Rules are generated, not hand-written.** `plausibility-control rules` reads the contracts and the topology and writes a Prometheus rules file. The rules are `PlausibilitySignalAbsent` (one per contracted signal and zone), `PlausibilityCanaryAbsent` (one per zone's canary), `PlausibilityFilterDown`, `PlausibilityDrainOverdue` and `PlausibilityDrainTooLong`.
   - Every selector carries `zone` as an equality matcher. The drain gauge is matched `on(zone)`, with `component` fixed by an equality matcher.
   - Metric names are matched by regular expression (dots as underscores, plus an optional unit suffix), because the exporter may append one.
   - The generator lives in `plausibility-control`, the crate that owns contracts. A check script fails if the committed rules file differs from what the generator produces.
2. **A declared drain opens an expected-zero window in the cold path.** It is fed only by control-action truth records through the cold path's context, so a simulation can drive it with hand-written truth records. Inside the window, plus a settling time after it:
   - the cold flags a drain causes (`ZEROED`, `COORDINATION`, flow `CORRUPT`) are not published;
   - each is written to an explanations log as `explained`, with `cause_action`;
   - a `MISSING` gap of a drained series is explained the same way;
   - a component scaled to zero has its staleness tolerance raised up to the declared deadline;
   - zero counts read while drained are discarded at the restore.

   The drain explains flags rather than suppressing checks. Checks keep running and baselines are not reset. The hot path's semantics are untouched.
3. **The drain gauge is a cold-path metric.** `plausibility_drain_active{component,zone}` and `plausibility_drain_overdue{component,zone}` are exposed by the cold path (Prometheus text format). A whole-zone drain sets the gauge of every component in the zone.
4. **A forgotten drain is an absence.** Each window runs an absence monitor (`ruvector-perception`) for the sequence `drain -> restore`. Its deadline is `params.deadline_s`, defaulting to the contracts' 7200 s `shift_traffic` `max_duration_s`. When the restore is overdue, the overdue gauge goes to 1, a `drain`/`overdue` record is written to the explanations log, and the generated rule alerts.
5. **The processor emits staleness markers on `MISSING`** (`stale_markers`, default on). For each verdict-attribute combination recently exported in place (up to 4), it writes a `NoRecordedValue` point on the original metric with the same resource, scope and attributes. The Prometheus exporter then drops the series at once.
6. **The simulator can script drains** (`[[drain]]`: whole zone or one service, optional `scale_to_zero`, optional restore and deadline).
   - A drained service's upstream sends its traffic to the same service in the other zones, one step later.
   - A planned drain pauses scale-in of what it drains.
   - A component scaled to zero stops reporting 15 s after the announcement and is retired.
   - Without `[[drain]]` the simulator's output is byte-identical (the golden corpus passes).
7. **The zeroed-neighbour rule takes neighbours from the same zone**, not other zones, because a zone whose traffic was shifted away reads zero everywhere, rightly.

## Consequences

- Never-seen signals are caught outside the hot path, with no spec change. The cost is a rules file to regenerate when contracts or topology change, which the check script enforces.
- Planned drains should raise no unexplained `ZEROED`, `COORDINATION` or `MISSING`. A declared `shift_traffic` from an automated controller (such as the AI SRE in the zone-failure scenarios) is a declared drain too.
- During a drain, and for about 200 s after its open and its restore (a flow relearn plus two rate windows), cold `CORRUPT` is not raised on the other zones' series. A real redundant-measure corruption that starts then is missed. `ZEROED` and `COORDINATION` on the drained target are not raised until 30 s after the restore.
- A drain that is declared but not carried out (the service keeps serving) hides real cold flags on its target until its deadline. The overdue alert then fires.
- Only in-place points get staleness markers. Synthesized run and summary points still expire with `metric_expiration`.

## Amendment, 12 December 2026

A drain also trips the hot path: the step from normal traffic to zero, and back, exceeds the series' absolute `max_step`, so each drained series would get two hot `CORRUPT` records that no cold-path window can explain. While a declared drain explains a series, the cold path publishes `max_step = +inf` for it in the threshold table, lifting only the step check; range bounds stay.
