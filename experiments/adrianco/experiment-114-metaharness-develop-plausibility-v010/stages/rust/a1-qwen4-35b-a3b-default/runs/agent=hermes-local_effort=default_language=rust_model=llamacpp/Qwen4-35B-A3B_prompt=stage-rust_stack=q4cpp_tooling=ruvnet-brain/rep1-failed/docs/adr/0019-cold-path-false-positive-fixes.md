# 19. Cold-path false positives: confirmation times, recovery steps, path steps

Status: accepted · 12 December 2026 · amended 16 and 17 December 2026 (canary resume, log-series lag floor, shorter path hold)

## Context

Running the cold path on the simulator's scenarios (zone failure, a noisy clean run with a clock correction, planned drains, slow leaks) showed false positives. Each was traced to one check, one series and one time. They had seven causes:

1. **Hazard 10, value metric: the drift's end looked like a drift.** When a value drift ends abruptly (the fault clears), the series steps back to agreement with its peers. Its baseline had been relearned while it disagreed, so the return reads as a drift the other way, alarming every few samples until the run ends.
2. **Peer activity judged at the wrong time.** The peer-relative value check judged whether peers were active at the series' *previous* sample time, which is undefined on a series' first sample; the answer then depended on how the "no previous sample" sentinel happened to be subtracted, and one extra observation could move a baseline's learning window enough to trigger cause 1.
3. **Hazard 10, interval metric on log series.** A log template's series reports when lines arrive, so its spacing follows the rate of what it logs. Error logs that stop after an outage read as interval drift.
4. **Hazard 10, lag after a clock step.** After a clock correction on one zone's agent, most series stepped and were relearned, but a series whose lag sigma was larger saw only a few sigma, too little to count as a step, and alarmed for the rest of the run.
5. **Flow (hazard 4) at a step in flow.** A counter's 10 s rate lags a sudden change that the throughput gauges show at once, so the triad disagrees for a few seconds at an outage's onset. Separately, a flow baseline learned while its triad's partners had stopped (a scale to zero) absorbed the counter's decaying rate; after the scale-out the measure disagreed with its own baseline.
6. **Coordination (hazard 9) at an outage's onset.** When payment fails in a zone, API latency there jumps tenfold in a second, before the colocated CPU, queue and throughput gauges (5 to 10 s intervals) have moved. For those seconds the series is the odd one out in a quiet neighbourhood.
7. **Hazard 10 value baselines after a drain.** A drain or scale to zero of one component also moves the load of the components it calls to the other zones, but only the drained component's value baselines were relearned, and `scale_to_zero` was not among the actions that relearn.

## Decision

1. **Value recovery is a step.** The value metric is relative to the series' peers, so agreement is 0. A value drift alarm that points from the baseline towards 0, with the reading nearer 0 than the baseline, is relearned as a step and not flagged.
2. **Peers are judged at the current sample's arrival**, not at the series' previous sample.
3. **No interval baseline for log series.** Their lag and hazard-rate baselines stay.
4. **Path steps.** A lag drift alarm is relearned as a step when at least `path_step_min` (3) other series on the same path (the zone's agent) recorded a lag step in the same direction within `path_step_window_ns` (60 s), or within `step_len + 4` of the series' own intervals if that is longer. A clock step or path change moves every series' lag at once, and most of them read it as a step.
5. **Flow confirmation and complete triads.** A flow disagreement is published only after it has lasted `flow_confirm_ns` (10 s, one rate window). A flow baseline learns only while every member of one of its triads is reporting.
6. **Coordination confirmation.** A value coordination finding is published only after the series has been the odd one out for `coord_confirm_ns` (10 s). Metadata coordination is unchanged.
7. **Control actions relearn downstream components.** `scale_to_zero` joins the actions that relearn value baselines, and for a component target the components it calls in its zone, directly or not, are relearned too.

No hot-path semantics change. Detection on every scenario must not fall.

## Consequences

- Time to detect a redundant-measure corruption rises by the confirmation time, from about 10 s to about 20 s.
- Without the metadata check, the value coordination check detects fewer injections in a zone-wide version rescale: those it loses were found in the first seconds of the rescale, the same onset transient that caused the zone-failure false positives. With the default checks, metadata still detects them.
- A degradation that drives a series from a disagreement with its peers back through agreement would be relearned at the crossing.
- A path degradation whose lag ramps fast enough that several series read it as steps has more of its lag alarms relearned. Canaries still detect a degraded path.

## Amendment, 16 December 2026: a canary's gap is reported once

A canary returning from a long outage must not report every sequence number it missed as a separate loss, which would re-arm its path hold and flag every series on the path for several more intervals after the data was back. A resume after a silence already reported, or after a gap longer than 3 intervals, counts its lost numbers as one outcome; the resume clears the silence's outcomes and ends the path hold the silence armed; and only a new failure (the newest outcome) arms or extends a path hold. `silent` must also fire for a canary that has never failed before.

## Amendment, 17 December 2026: log-series lag floor

The lag baseline of a log series gets a sigma floor of one agent flush period, 200 ms, instead of the metrics' 20 ms. A log line's lag includes where it fell in the flush window and how many lines queued with it, so a burst of lines moves lag by up to about a flush period with nothing wrong on the path. A degraded path moves it by seconds, still many sigma.

## Amendment, 17 December 2026: shorter path hold after recovery

A canary path's hold ends after `canary_path_failures` (3) consecutive clean deliveries, the number of failures that arms it, instead of a full window (6): about 15 s instead of 30 s at a 5 s canary interval.
