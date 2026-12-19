# 17. Basic simulation page: one filter, ten hazards, visible state

Status: accepted · 12 December 2026 · amended 13 December 2026 (case 10 is a delivery slowdown)

## Context

The simulator (ADR 12) models a multi-zone system with controllers, retries and load shedding, and the visualizer (ADR 11) draws all of it. That makes it good for scoring and demos, but too much for seeing what the filter does with one bad sample, or why the cold path reached a verdict. Nothing at present shows the internal state of the ruVector components while they work.

The existing simulator and visualizer stay as they are. This ADR adds a second, minimal setup beside them.

## Decision

**Scope.** One filter: a single closed loop (the production loop in `plausibility-memory` that owns one hot-path filter and one cold path). Each of the ten sensor-metric hazards can be generated on its own, plus a clean baseline and two compound cases: a metric stuck after a relabel, and a planned drain. The run shows, at every step, the samples going in, the records coming out, and the state behind them.

**Real code only.** Input is fed through the closed loop's step as stream records (the ADR 4 stream format), so the hot/cold sequence, micro-batch boundaries and table publication are the production ones. There is no reimplementation of any check, and no mock behind any of the cold path's traits: the ruVector-backed implementations (topology, coherence, absence, clustering, and the `Drift` CUSUM of ADR 10) are the ones in use.

**Form: a web page.** What the user sees is one web page, not a terminal. The real code runs in Rust and the page displays what it recorded (see "How the page runs the real code").

**Packaging.** A new crate, `crates/plausibility-basic`, with one binary that generates the page's data. It depends on `plausibility-core` and `plausibility-memory`, **not** on `plausibility-sim`, so it brings in none of the model system, zones, PRNG or scorer. The cases are plain Rust functions that return a list of input records, one function per hazard, readable in one file.

**Topology and context.** Seven hazards need only the subject signal. Hazards 2, 4 and 9 cannot be detected without relationships, so every case declares the same smallest topology that the real checks can judge. It is passed to the closed loop as a hand-written list of truth records holding only what the cold path's context reads: series, edges, attributes (versions and labels), deploy events and control actions. There are no injection records, which the cold path ignores anyway (ADR 12, "Topology").

- `up.load_rps{a}` calls `svc.a`, which calls `down.throughput_rps{a}`.
- `svc.a` has the subject, `svc.throughput_rps{a}`: every fault is injected here.
- `svc.requests_total{a}`, the subject's request counter, is the redundant measure: the hazard 4 triad is request rate, throughput and the caller's load.
- `svc.latency_ms{a}` is a colocated gauge.
- `svc.throughput_rps` in zones b and c are the subject's peers (hazard 9, and hazard 10's value drift, compare a series with its peers).
- `canary.value{a}` is a synthetic canary with a known value on zone a's agent (hazard 10).
- Case 11 adds the subject's data under its new label set.

Eight series, nine in case 11. The neighbours run clean in every case. The hot-path cases show them only as context.

**Cases.** Values are scripted, not random: one sample per second per series. Noise is an integer hash of (second, series), such as SplitMix64, not a short repeating pattern: a pattern that repeats every few seconds makes readings equal their predecessors, which real rates do not do and which hides a stuck value. Same input, same output, on every machine.

| # | Hazard | Script on the subject (or as noted) |
| --- | --- | --- |
| 0 | Clean | All series steady; expect no flags |
| 1 | Missing updates | Stop sending; ticks carry time past the deadline |
| 2 | Zeroed | Value goes to 0 while upstream and downstream stay non-zero |
| 3 | Overflowed | Counter wraps past its type bound, then a sign flip |
| 4 | Corrupted | One out-of-bounds value, then an in-bounds value that disagrees with the redundant measure |
| 5 | Out of order | Sequence number and event time step backwards |
| 6 | Updates too rapid | A burst over the per-series token bucket, enough to move up the ladder |
| 7 | Updates infrequent | Interval stretched while the value keeps changing quickly |
| 8 | Updates delayed | Event-to-arrival lag rises over the per-hop baseline |
| 9 | Coordination problems | The subject's own unit, schema and agent version change (zone a's agent upgraded, reporting per minute) |
| 10 | Degradation over time | Learned baseline, then delivery slows gradually: the subject's delivery lag grows by 2 ms a second from 300 to 720 s, from about 45 ms to about 0.9 s |
| 10b | Degradation: canary | The canary's values go off its published contract |
| 11 | Stuck after relabel | A relabel changes the subject's labels. The live data moves to a new series, and the old series keeps reporting its last value at its normal interval |
| 12 | Planned drain | A declared `shift_traffic` takes the subject and downstream to zero while upstream keeps its traffic, then a `restore_traffic` brings them back |

Case 10 is a degradation of the telemetry path, not a value drift: a value that slowly diverges is mostly a property of the measured system and overlaps the corruption cases. No sample in it is late enough for the hot path's delayed check, and the smoothed lag follows the ramp, so the hot path should not flag it; the cold path's lag drift tracker should. The ramp is kept below 1 s of total change per sample interval, so that the return to normal lag at 720 s does not let one sample overtake its predecessor.

**Cases 11 and 12** combine hazards, so each case names the flags it expects and the summary line reports what the current code actually does. A miss or a false flag here is a finding to record, not a reason to change the case.

- *Stuck after relabel.* This is a stuck-at fault. Like hazard 2 it is a value that stops tracking its neighbours, except the value is the last good one, not zero. It arrives on time and in bounds, so no hot-path check fires. Expected: `COORDINATION` from the relabel, because the subject's label attributes now differ from the series it relates to; `DEGRADATION` soon after the freeze; and the relabelled series is seen as a new series with no history.
- *Stuck-at check.* The cold path gets a check for it: a gauge that normally varies, reporting exactly the same non-zero value for `stuck_run` (10) readings while a related series keeps moving, gets `DEGRADATION`, and also `COORDINATION` if the run began within 10 s of a change to the series' own attributes. It must not change detection or false positives on the simulator's scenarios.
- *Planned drain.* The drain is announced, so the correct result is **no unexplained flag**: the zeros are expected, and baselines are learned again on restore. Drains get expected-zero windows in ADR 18. A variant with no `restore_traffic` is the forgotten drain, which should be reported as overdue.

**State inspection.** Add read-only snapshot methods, compiled only with a new `inspect` cargo feature:

- Hot-path filter: per-series state (last value, last sequence and event time, staleness deadline, token bucket level, lag baseline, ladder rung) and its statistics.
- Cold path and the trait implementations behind it:
  - topology nodes and edges;
  - energy per edge from each coherence engine;
  - per-series absence expectations and the last gap verdict;
  - cluster count and assignments;
  - CUSUM statistics and baselines per series;
  - the last published threshold table and its version.
- Closed loop: accessors for the above, plus the next micro-batch boundary.

Snapshots are taken only between steps and allocate freely. With the feature off, the hot path compiles to what it is without it, so the latency targets, zero-allocation tests and verification of ADR 9 are unaffected. If a ruVector crate exposes no read access to the state we want to show, the adapter keeps its own copy of the inputs it passed in.

**How the page runs the real code.** `plausibility-basic` runs every case through the closed loop and writes one trace per case: for each step, the inputs, the output records and the `inspect` snapshots. The page loads a trace and replays it. Every value on screen is therefore one the production code computed. The page computes nothing itself apart from layout and the differences between consecutive snapshots. A schema in `schemas/` describes the trace format, and a manifest lists the cases with their expected flags.

- **Trace format.** Snapshots are flattened to leaves; each path is listed once in `keys`, and each step stores `set` (`[key, value, ...]`) and `del` against the previous step, so snapshots are not stored whole. Times are seconds at millisecond precision and floats keep six significant digits, which keeps the traces small and stable against last-bit differences in platform maths. The page replays from the start with checkpoints.

A live mode (sending steps over a WebSocket as the loop runs them, as the visualizer does) is a later addition. It would use the same trace format, so the page doesn't change.

**The page.** A single file with plain JavaScript and SVG, no framework and no build step, kept separate from `viz/`. It works opened from disk with a local static server.

- **Case picker:** the fourteen cases. Each shows a one-line description of the fault and the flags it expects.
- **Controls:** play, pause, step forward and back, speed, and a scrubber over the timeline, one step per second. The scrubber marks where the fault starts and ends, where flags first appear, and the micro-batch boundaries.
- **Topology:** the series as nodes, with edges for calls, redundant measures, peers and the canary. Each node is coloured by confidence and labelled with its active flags. The edge colour shows the coherence energy, so a contradiction is visible where it occurs.
- **Signals:** a small chart per series of value against time, with flagged samples marked. The subject's chart also shows arrival time against event time, so lag, gaps and reordering can be seen.
- **Verdicts:** the output records of the current step, with confidence and every flag, and whether each came from the hot path or arrived later from the cold path.
- **State panels:** one for the hot path (per-series state, token bucket, ladder rung, statistics), then one for each cold-path component: topology, coherence, absence, clusters and drift, plus the last published threshold table. Fields that changed in the step are highlighted.
- **Outcome:** the expected flags against the flags actually raised, the time to first flag, and the path that raised it. Misses and false flags are stated in words, not only coloured.
- **Compare:** two cases side by side on one timeline, mainly for zeroed against stuck after relabel, showing the coherence edge energies and the absence score; and for case 10, the lag tracker beside the value tracker.

Colour is never the only carrier of meaning.

**Tests.** The traces are committed. CI regenerates them and fails on any difference (`plausibility-basic --check`), so the cases are documentation and regression tests at once, and a change in behaviour shows up as a reviewed diff to a trace. A further test runs the same input through the production loop and asserts identical output records, so `inspect` snapshots cannot disturb the loop and the basic run cannot drift from it. Further tests check that replayed patches rebuild the snapshots, that runs are deterministic, and that every case behaves as its manifest expects.

## Alternatives considered

- **A small scenario file for the existing simulator.** It would still bring in the model system, zones, noise and scorer, which is what makes the current setup hard to follow.
- **Extending the visualizer.** It is already the most complex part. The basic setup should be readable without it.
- **Debug logging in the cold path.** Unstructured, mixed with production code, and it can't be compared in CI.
- **A command-line step table.** A page shows the topology, the timing and the changing state together, which a table cannot; the traces keep everything a table would have given.
- **Running the real code in the browser as WebAssembly.** This would allow live, editable cases with no server, but the cold path's ruVector dependencies have not been shown to build for `wasm32`. Recorded traces give the same view now. WebAssembly can replace the traces later without changing the page.

## Consequences

- There is a second way to drive the filter, small enough to read in one sitting and to use when explaining a verdict.
- The `inspect` feature adds API surface on the filter, the cold path and the ruVector adapters. It is a debugging interface, not a stable one, and the committed traces will change when internals change.
- Cold-path verdicts arrive at the next micro-batch boundary, after the hot-path record for the same sample. The page shows that delay openly on the timeline.
- Replaying recorded traces means the page can't run a case it has no trace for. Editing a case means regenerating its trace, until a live mode or WebAssembly exists.
