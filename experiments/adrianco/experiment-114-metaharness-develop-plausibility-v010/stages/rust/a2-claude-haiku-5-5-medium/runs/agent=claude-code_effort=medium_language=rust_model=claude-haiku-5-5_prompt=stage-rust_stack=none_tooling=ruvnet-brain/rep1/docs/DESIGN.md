# Plausibility filter for observability data: initial design

Dec 9, 2026 · Adrian Cockcroft

## Summary

The plausibility filter is a low-latency library that sits in the telemetry path and attaches a confidence verdict to every sample, so that controllers (automated, AI and human) can refuse to act on data that does not make sense. It automates the ten sensor-metric hazards from STPA: seven with deterministic stream checks, three with cross-signal and learned checks.

The first target is the OpenTelemetry Collector, so the hot path ships as a native Go processor, verified against a Rust reference implementation by a shared test corpus. ruVector is used off the hot path, for the topology graph, similarity-based deduplication of alert floods, and a memory of known system states. When traffic spikes, the filter degrades in steps (pass, deduplicate, summarise, sample) and always reports what it suppressed.

No existing project does this whole job. Deduplication and throttling exist in today's telemetry pipelines, and schema conformance checking exists in OpenTelemetry Weaver, but none of them scores whether the data is believable or passes a confidence value to the control loop. The closest prior art is the self-validating sensor from process control, which has not been carried over to software telemetry.

The observability filter is the first of three. The same verdict format and the same ruVector graph extend to a model filter and a control filter, covering STPA's model-problem and control-action checklists. Those two have far less standard data to work from, so they start from a declared control contract per controller.

ruVector already holds more of this than its README shows: a forecast-band anomaly detector, a coherence engine, a permit-or-deny gate for agent actions, and a perception pipeline close to the filter's own pattern. The design reuses those. Gaps that are useful beyond this project are proposed as contributions to ruVector, not built privately.

## Problem and goals

Controllers act on feedback, and STPA treats inadequate or missing feedback as a cause of unsafe control actions ([STPA Handbook](https://www.flighttestsafety.org/images/STPA_Handbook.pdf), Leveson and Thomas, 2018). In the resilience deck this appears as ten sensor-metric hazards on the observe path: missing updates, zeroed, overflowed, corrupted, out of order, updates too rapid, updates infrequent, updates delayed, coordination problems, and degradation over time.

Today these are found by people, usually during an incident. As AI controllers and AI SRE agents take over the control loop, they will act on whatever the telemetry says, faster than a person can notice it is wrong.

**Goals**

- Detect all ten hazards automatically, per signal, in the telemetry path.
- Add no more than about one microsecond per sample on the hot path, with no I/O and no allocation.
- Emit a verdict that controllers can use as a guardrail: a confidence value and a flag per hazard.
- Shed load during traffic spikes without creating the hazards the filter exists to catch.
- Keep the hot path small and deterministic enough to port to Go and other languages.

**Non-goals**

- Not an anomaly detector for the business system. It judges whether the data is believable, not whether the system is healthy.
- Not a telemetry pipeline, storage engine or alerting product.
- Not a schema linter. Naming and attribute conformance is left to existing tools.

## Does this already exist

Parts of it exist; the whole does not. A search on 9 December 2026 found five families of prior art, each covering one slice.

| Prior art | What it covers | What it leaves out |
| --- | --- | --- |
| [Self-validating (SEVA) sensors](https://eng.ox.ac.uk/airg/research/others/sensor-fusion), Henry and Clarke, 1993 | Each measurement carries a validated value, an uncertainty and a status; redundant measurements are consistency-checked and fused | Built for process-control instruments, not software telemetry |
| [OpenTelemetry Weaver live-check](https://opentelemetry.io/blog/2025/otel-weaver/) | Compares live telemetry against a semantic-convention registry: names, types, required attributes | Conformance only; says nothing about timing, values or cross-signal agreement |
| [Instrumentation Score](https://www.apmdigest.com/instrumentation-score-quantifying-telemetry-quality) | A rule-based 0 to 100 score for the quality of OTLP instrumentation | Scores instrumentation practice over time, not each sample in the path |
| [OTel Collector log deduplication processor](https://opentelemetry.io/blog/2026/log-deduplication-processor/) | Collapses identical logs in a window into one record with a count | Exact matches only; logs only; alpha stability |
| [Vector transforms](https://vector.dev/docs/reference/configuration/transforms/dedupe/) (dedupe, reduce, aggregate, throttle, sample) | Volume control in a Rust pipeline | Independent transforms with no notion of plausibility or of reporting what was shed |

Two neighbouring fields are also relevant but aimed elsewhere. Data observability tools check freshness, volume and schema drift for warehouse tables, in batch. Prometheus handles two of the ten hazards inside its own store, with [staleness markers](https://www.robustperception.io/staleness-and-promql) and an out-of-order ingestion window, but does not expose a per-sample judgement to consumers.

**The gap.** Nothing found combines (1) all ten hazards, (2) a per-sample verdict delivered in the telemetry path, (3) cross-signal consistency, and (4) load shedding that preserves the evidence plausibility needs. SEVA is the closest conceptual match: its validated value, uncertainty and status map directly onto the verdict proposed here. No search surfaced a design document or project applying STPA's sensor hazards to observability data this way; a commercial product doing so privately cannot be ruled out.

## Architecture

The filter has two paths: a synchronous hot path that judges every sample from local state, and an asynchronous cold path that does the expensive reasoning and feeds results back.

**Hot path.** One call per sample: `observe(sample) -> Verdict`. It is a pure state machine with no I/O, no allocation and no dependencies.

- State per series is a small fixed struct: last event time, last arrival time, last sequence, rate estimate, value bounds, staleness deadline, run-length counter.
- Series state lives in a sharded map keyed by a 64-bit series id, with a hard cap on cardinality.
- A timer wheel fires staleness checks, so a missing update is detected without a sample arriving.
- Thresholds and baselines are read through an atomic pointer that the cold path swaps. The hot path never waits.

**Cold path.** Runs on micro-batches of samples and verdicts copied off the hot path.

- Cross-signal consistency over a topology graph: conservation (requests in is about requests out plus errors), redundancy (two independent counts of the same thing), physical bounds.
- Similarity clustering of novel error and alert templates.
- State memory: embeds windows of multi-signal state and compares them with known healthy and incident states.
- Publishes updated thresholds, per-series confidence adjustments and cluster ids back to the hot path.

**Verdict.** A fixed 16-byte record attached to each sample or summary:

| Field | Size | Meaning |
| --- | --- | --- |
| confidence | 1 byte | 0 to 255, how far the sample should be trusted |
| flags | 2 bytes | One bit per hazard, plus `unchecked` and `summarised` |
| action | 1 byte | pass, annotate, dedup, summarise, sample |
| suppressed | 4 bytes | Count of samples this record stands for beyond itself |
| lag_ms | 4 bytes | Event-to-arrival delay |
| reserved | 4 bytes | Versioning and future use |

The verdict mirrors the SEVA model: a value, an uncertainty and a status travel together. In OTLP it is carried as attributes on the data point or log record, so existing backends pass it through untouched.

## Hazard coverage

Seven of the ten hazards are decided on the hot path from a signal's own metadata; three need the cold path.

| # | Hazard | Detection | Path | Automation |
| --- | --- | --- | --- | --- |
| 1 | Missing updates | Staleness deadline per series, fired by the timer wheel | Hot | Full |
| 2 | Zeroed | Zero while upstream and downstream neighbours are non-zero | Cold | Full, given topology |
| 3 | Overflowed | Range and type bounds, sign flips, counter-reset detection | Hot | Full |
| 4 | Corrupted | Bounds first, then disagreement with a redundant measure | Hot + cold | Most cases |
| 5 | Out of order | Sequence number, or event time behind the last seen | Hot | Full |
| 6 | Updates too rapid | Arrival rate against the series and global budget | Hot | Full |
| 7 | Updates infrequent | Sample interval against the rate at which the value changes | Hot | Full |
| 8 | Updates delayed | Event-to-arrival lag against a per-hop baseline | Hot | Full |
| 9 | Coordination problems | Agent, schema and unit versions compared across the graph | Cold | Most cases |
| 10 | Degradation over time | Trend in hazards 1 to 9, drift from learned baselines, synthetic canaries | Cold | Partial |

Hazards 2, 4 and 9 depend on knowing how signals relate. That topology has to come from somewhere: service maps derived from traces, declared dependencies, or learned co-movement. Its accuracy bounds the accuracy of those three checks, and is the largest open design question.

Hazard 10 is the least automatable by inference. Synthetic canary signals with known values, injected at the source and checked on arrival, test the whole path continuously and catch what a learned model would miss.

ruVector supplies mechanisms for the cold-path checks: `prime-radiant` for contradiction between related signals (hazards 2, 4 and 9), `ruvector-perception` for a signal that stays silent when its neighbours react (hazard 2), and `ruvector-timesfm` forecast bands for slow drift (hazard 10).

## Spike handling

When arrival rate exceeds budget, the filter steps down a four-rung ladder per series and reports what it suppressed at every rung. The trigger is hazard 6 itself: a per-series token bucket and a global budget.

1. **Pass.** Under budget, every sample goes through with its verdict.
2. **Deduplicate.** Identical consecutive values collapse to a run: value, count, first and last timestamp. Logs and errors collapse by template fingerprint to a counter. Templates are mined online with a fixed-depth parse tree, as in [Drain](https://pinjiahe.github.io/files/pdf/research/ICWS17.pdf) (He et al., ICWS 2017).
3. **Summarise.** Per window the filter emits count, sum, min, max, last and a quantile sketch. [DDSketch](https://www.vldb.org/pvldb/vol12/p2195-masson.pdf) (Masson et al., VLDB 2019) is the proposed sketch because it is fully mergeable with relative-error guarantees, so summaries from several filters can be combined downstream.
4. **Sample.** Last resort, keyed so that related events are kept or dropped together.

**Two invariants**

- **Suppression is always visible.** Every deduplicated or summarised window carries the `summarised` flag and a suppressed count. Without this the filter would itself cause "missing updates" and "updates infrequent" downstream.
- **Counts survive.** Summaries preserve exact counts and sums so that conservation checks on the cold path still hold during a spike.

**Near-duplicates.** Exact fingerprints miss the flood of similar-but-different errors that a zone failure produces. Novel templates are sent to the cold path, embedded once, and clustered by similarity. The cluster id returns to the hot path, which then treats the whole cluster as one template. Embedding cost is paid per new pattern, not per event.

This goes beyond the existing collector and Vector transforms in three ways: the rungs are one adaptive policy, not separately configured stages; similarity extends deduplication past exact matches; and what was shed is reported in a form the plausibility checks can use.

## ruVector as a dependency

The rule is reuse first: wherever ruVector has a component for a need, the filter uses it and builds nothing similar. This is based on the [ruVector repository](https://github.com/ruvnet/ruvector) at commit `36563ff` (24 November 2026): the full README, plus the descriptions and guides of relevant crates the README does not list. The README covers only a fraction of the 201 crates. Source code was not reviewed, so maturity is as each crate's own guide states it.

| Need | Reused from ruVector |
| --- | --- |
| The control structure: signals, controllers, actions and how they connect | `ruvector-graph` (graph and hypergraph, Cypher-style paths); `rvlite` where SQL or SPARQL access helps |
| Contradiction between related signals | `prime-radiant` (coherence engine that scores disagreement across a graph); `ruvector-mincut` to locate the boundary |
| A signal that stays silent when its neighbours react; an expected update that never comes | `ruvector-perception` (delta, boundary, coherence, proof, action pipeline with contradiction and absence detection) |
| Values outside their expected band; slow drift | `ruvector-timesfm` (TimesFM forecasts with p10 to p90 bands and band-based anomaly detection); CUSUM drift scoring in `neural-trader-coherence` |
| Permit, hold or deny a control action | The Anytime-Valid Coherence Gate: `cognitum-gate-kernel`, `cognitum-gate-tilezero`, and `mcp-gate` for agents |
| Near-duplicate clustering of errors and alerts | `ruvector-core` (HNSW and flat search with metadata filters); `ruvector-cluster-rag`; `ruvector-e-means` |
| Absorbing floods of new patterns | `ruvector-lsm-ann` (in-memory write layer with background compaction) |
| Deciding what is worth remembering | `ruvector-memory-admission`; `ruvector-agent-memory` for compaction |
| Favouring recent states over old ones | `ruvector-temporal-coherence` (recency and coherence gating) |
| A verdict that can decline to judge | `@ruvector/typesafe` (typed choose, score and abstain decisions) |
| Tamper-evident record of verdicts and actions | `rvf` and the AgenticDB witness log (hash-linked lineage) |
| Evidence gates before a threshold or rule is promoted | `ruvector-proof-gate` |
| Learning from operator feedback and action outcomes | `sona` (adaptation from trajectories and rewards); causal edges in AgenticDB |
| Circuit breaking on the action path | `@ruvector/tiny-dancer` |
| Ordering events across filter instances | `ruvector-delta-consensus` (CRDTs and causal ordering) |
| Letting AI agents query plausibility state | The ruVector MCP server |
| Serving the cold path | `ruvector-server`; `ruvector-metrics` for its own Prometheus-compatible metrics |

**Limits to design around**

- None of it belongs on the hot path. The `ruvector-timesfm` guide gives about 45 ms per forecast on CPU and 4 ms on GPU, and its model weights are downloaded separately.
- `ruvector-perception` is demonstrated on synthetic physical-sensor data only, by its own statement. Applying it to telemetry is unproven.
- Most of the relevant crates are at version 0.1: `prime-radiant`, the coherence gate, `mcp-gate`, `ruvector-proof-gate` and `ruvector-delta-consensus`.
- The default hash embedder is a test double, and the ONNX embedder is a text model. The filter needs an embedding of metric windows and log templates, which is the main research item on the cold path.
- The README's own known boundaries: temporal coherence is a proof of concept, a reopened HNSW database rebuilds its index, replication and Raft are incomplete, and memory compaction is not wired into the default path.
- Collections and filters are stated not to be an authorisation boundary, so multi-tenant isolation must be handled outside it.

**What is missing.** Nothing found in the repository provides per-series stream state, staleness timers, quantile sketches, log template mining or OTLP handling. There is no Go module and no C ABI: the three `-ffi` crates are Node bindings. So the Go processor holds only the stream checks and calls a Rust service for everything ruVector provides. One exception is worth testing: `cognitum-gate-kernel` is a `no_std` WASM kernel, so it may run inside a Go process through a WASM runtime.

**Consequence.** If the memory layer is slow or down, the filter continues with hot-path checks and sets the `unchecked` flag for hazards 2, 4, 9 and 10. The plausibility system must not fail together with the thing it watches.

## Contributing to ruVector

Adrian is working with ruVector's author, so gaps that are useful beyond this project are proposed upstream, not built privately. The README asks that a new capability claim come with an implementation link and reproducible evidence; the simulator's scored scenarios supply the evidence.

| Proposed contribution | Gap it fills | Form |
| --- | --- | --- |
| C ABI and Go bindings for the cold-path interface | No Go module or C ABI; the `-ffi` crates are Node bindings | New binding crate and Go module |
| Mergeable quantile sketches and windowed series summaries | Nothing stores or summarises a time series, though `ruvector-timesfm` consumes them | New crate |
| General drift and change detection | CUSUM exists only inside `neural-trader-coherence` | Extract into a shared crate |
| Telemetry embedders: metric windows and log templates to vectors | The default embedder is a test double; the ONNX one is a text model | Implementations of the existing `EmbeddingProvider` interface |
| Log template mining | No online log parser to feed clustering | New crate, feeding `ruvector-cluster-rag` |
| Telemetry as a domain for `ruvector-perception` | Demonstrated on synthetic physical-sensor data only | Metrics, logs and traces as modalities, validated on the simulator |
| Control contract and STPA hazard reasons in the coherence gate | The gate judges coherence, not a controller's declared intent | Extension to `cognitum-gate-kernel` and `mcp-gate` |
| OTLP ingestion | No OpenTelemetry input | Adapter for `ruvector-server` |
| The simulator as a benchmark | Reproducible evidence for the rows above | Example and benchmark in the repository |

**What stays in this project.** The verdict specification, the dependency-free hot path in Rust and Go, the Collector processor, the control contract schema and the visualisation. They are specific to plausibility filtering, and the hot path must not depend on ruVector.

**Order.** Bindings come first, because the Go processor needs them at milestone 5. Sketches, drift detection and embedders follow with the cold path. The perception and gate extensions come with milestones 7 and 8.

## Language strategy

Go is the mainstream implementation, because the OpenTelemetry Collector is the main use case. Rust is the reference for the hot path and the only implementation of the cold path.

| Route to Go and others | Strength | Cost |
| --- | --- | --- |
| C ABI from Rust, called through cgo | Fastest way to a working Go binding | Per-call overhead and scheduler friction, so it needs a batch call; harder cross-compilation |
| WebAssembly core in a pure-Go runtime | No cgo, one artefact for many languages | Slower hot path |
| Native port of the hot path | Best latency; fits an OpenTelemetry Collector processor | Two implementations to keep identical |
| Sidecar service | Any language, clean isolation | A network hop on a latency-sensitive path |

**Recommendation.** Write the hot path in Rust first, then port it natively to Go as a Collector processor early, not late. The C ABI remains for languages without a native port. Three things keep two implementations identical:

- The hot path has no dependencies and no platform-specific behaviour.
- The verdict wire format and every threshold rule are written down as a specification.
- A corpus of golden tests (an input stream and the exact verdicts expected), generated by the simulator, is the conformance suite every implementation must pass.

The cold path stays in Rust as a service behind a narrow interface, so ruVector is never a porting concern.

**Crate layout**

- `plausibility-core`: hot path, no dependencies
- `plausibility-memory`: cold path, depends on ruVector
- `plausibility-ffi`: C ABI with batch calls
- `plausibility-otel`: OTLP in and out

## Failure behaviour and self-monitoring

The filter sits in the observability path, so it is subject to the same ten hazards and must be designed against them.

- **Fail open.** On internal error or overload, samples pass through with the `unchecked` flag. The filter never blocks telemetry.
- **Bounded memory.** Series cardinality is capped. Beyond the cap, new series pass unchecked and a counter records how many.
- **Own heartbeat.** The filter emits its own liveness, lag and suppression counts as ordinary signals, checked by a peer or a downstream instance.
- **Canaries.** Synthetic signals with known values are injected upstream and verified on arrival, exercising the whole path continuously.
- **Deterministic replay.** Any verdict can be reproduced from the recorded input stream and the threshold version in force, which is what makes the golden tests and incident review possible.

## Model and control filters

The same approach applies to STPA's other two checklists, but the data is less standard, so each controller first declares a control contract.

**One graph for all three.** The STPA control structure is stored in ruVector as a graph: processes and controllers are nodes; feedback paths and control actions are edges. Each feedback edge gets the observability filter. Each control-action edge gets the control filter. Each controller node gets the model filter. All three emit the same verdict record.

**Control contract.** A small declared record per controller, human, automated or AI:

- the signals it reads
- the actions it can take, and on what
- the effect it expects from each action, and how soon
- its version, and the version of the runbook, configuration or prompt it works from

The contract plays the role for controllers that a semantic-convention registry plays for telemetry. Where a controller already has a machine-readable definition (an autoscaler spec, an SLO, a runbook as code) the contract is derived from it.

**Control filter.** Sits where actions already pass through a choke point, and returns allow, hold or deny with a flag per hazard.

| Hazard | Check |
| --- | --- |
| Not provided | A trigger fired and no expected action followed within its deadline |
| Unsafe action | Blast radius above a limit, or acting on signals whose confidence is low |
| Safe but too early | Action before the target is ready to accept it |
| Safe but too late | Action after the window in which it could help |
| Wrong sequence | Order differs from the runbook's, or from sequences that worked before |
| Stopped too soon | The declared effect has not appeared when the action ends |
| Applied too long | Repeat count or duration beyond a cap |
| Conflicts | Two controllers acting on one target in opposite directions |
| Coordination problems | Controllers acting from different versions or plans |
| Degradation over time | Runbooks and tools not exercised recently; canary actions failing |

Choke points that exist today: Kubernetes admission control and audit events, cloud control-plane audit logs, delivery pipeline events ([CDEvents](https://cdevents.dev/)), feature-flag changes, and tool calls from AI agents over the [Model Context Protocol](https://modelcontextprotocol.io/). The last is the most uniform: a proxy in front of an agent's tools sees every action it attempts.

**Start from the coherence gate.** ruVector's Anytime-Valid Coherence Gate already decides whether it is safe to act, using three stacked filters: graph structure by min-cut, distribution shift, and accumulated evidence. `mcp-gate` exposes it to agents as `permit_action`, `get_receipt` and `replay_decision`, with a signed receipt for each decision. The control filter is built on the gate, not beside it. This project adds the control contract as the gate's input, the ten hazard flags as reasons in its decisions, and signal confidence from the observability filter as evidence.

**Model filter.** A controller's model cannot be read directly, so the filter watches proxies for it.

| Hazard | Check |
| --- | --- |
| Model mismatch | The effect a controller expected from an action differs from what was observed |
| Missing inputs | A signal in the contract is absent or low-confidence |
| Missing updates | The system changed (a deploy, a topology change) and the model did not |
| Updates too rapid | Configuration, prompt or runbook changing faster than its effects can be seen |
| Updates infrequent | Many system changes since the model was last revised |
| Updates delayed | The controller's view lags the system by more than its time constant |
| Coordination problems | Two controllers of one process hold different versions or different views |
| Degradation over time | Prediction error trending upward |

Model mismatch is the strongest signal and the hardest to get: it needs each controller's expected effect, either declared in the contract or learned from past action and outcome pairs, which is what ruVector's trajectory learning is for. `prime-radiant` can then score how far a controller's declared expectations contradict what was observed.

**Standards to lean on.** Fewer than for telemetry, and none complete.

| Area | Existing standard | Gap |
| --- | --- | --- |
| Telemetry | OTLP and semantic conventions | Small |
| Action events | [CloudEvents](https://cloudevents.io/), CDEvents, Kubernetes audit | No common vocabulary for operational actions |
| AI agent actions | Model Context Protocol; OpenTelemetry GenAI conventions | Intent and expected effect are not captured |
| Controller definitions | Autoscaler specs, [OpenSLO](https://openslo.com/), runbooks as code | Nothing describes a controller's inputs, actions and expected effects together |

The control contract is the piece this project would have to define. It is the main new specification, and the main adoption risk.

## Simulator

The simulator generates telemetry for a small model system, injects hazards on a script, and records the ground truth, so every verdict can be scored. It serves testing, benchmarking and demos from one tool.

**Model system.** The payment example from the resilience deck: customer, API, fraud gateway and payment service, replicated across three zones, with an observability path and a controller. Each component emits metrics, logs and traces as OTLP with realistic rates, diurnal load and noise.

**Hazard injectors.** One per sensor-metric hazard, applied to any signal for any interval: drop updates, zero a value, overflow a counter, corrupt values, reorder, burst, thin out, delay, mismatch versions, and drift slowly.

**Scenarios.** A scenario is a seeded, replayable script of load and injections.

| Scenario | What it exercises |
| --- | --- |
| Ten single-hazard scenarios | One hazard each, on one signal: the basic conformance set |
| Zone failure with retry storm | Zeroed signals, an alert flood and the spike ladder together |
| Stale dashboard | Delayed and out-of-order updates while the system itself is healthy |
| Canary update with version mismatch | Coordination problems across agent and schema versions |
| Slow leak | Degradation over hours, compressed in time |
| Clean run | No injections: measures the false-positive rate |

**Outputs.** An OTLP stream that can be played live into a Collector or written to a file; a ground-truth log naming every injected fault; and a score comparing verdicts with ground truth, as detection rate, false-positive rate and time to detect per hazard. Recorded runs become the golden corpus that keeps the Go and Rust hot paths identical.

**Properties.** Deterministic from a seed, able to run faster than real time, and able to drive load high enough to trigger every rung of the spike ladder.

**Controllers and actions.** The simulated autoscaler, AI controller and operators emit their actions and declare control contracts, and scenarios can inject control and model hazards (a conflicting action, a stale runbook, a wrong bottleneck assumption) with the same ground truth.

## Visualisation

A live view shows the system, the confidence in each signal, and what the filter is doing about it. Because verdicts travel as OTLP attributes, standard dashboards work without extra code; a purpose-built view is added for demos.

- **Topology view.** The model system drawn as in the deck, with each signal path coloured by confidence and marked with its active hazard flags. Offline zones and suppressed paths are visible at a glance.
- **Signal timeline.** For a selected signal: raw values, the verdict stream, and the injected faults from ground truth, on one time axis. This is where a detection is seen to follow an injection.
- **Spike ladder panel.** Which rung each busy series is on, with samples in, samples out and counts suppressed.
- **Scoreboard.** Detection rate, false positives and time to detect per hazard for the running scenario.
- **Filter health.** Hot-path latency distribution, series cardinality, and cold-path lag.

The view reads a verdict event stream from the filter and the ground-truth stream from the simulator, and can replay a recorded run. With ground truth switched off it becomes the operational view for a real deployment.

## Milestones and open questions

**Milestones**

1. **Specification and simulator.** Verdict format, threshold rules, and a simulator with the ten single-hazard scenarios and ground truth. Its recorded runs are the first golden corpus.
2. **Rust reference core.** `plausibility-core` with the seven hot-path checks, passing the corpus, with a latency benchmark. No ruVector.
3. **Go Collector processor.** Native Go port of the hot path as an OpenTelemetry Collector processor, passing the same corpus, with the spike ladder over OTLP metrics and logs.
4. **Visualisation.** Topology view, signal timeline and scoreboard over the simulator and the filter, for demos.
5. **Cold path.** The control-structure graph, cross-signal checks for hazards 2, 4 and 9, and similarity clustering, built on `ruvector-graph`, `prime-radiant` and `ruvector-perception`, as a Rust service the Go processor consults.
6. **State memory and canaries.** Learned baselines, operator feedback, and synthetic canary signals for hazard 10.
7. **Control contract and control filter.** Contract schema, simulated controllers that declare it, and a control filter built on ruVector's coherence gate and `mcp-gate`, in front of AI agent tool calls as the first choke point.
8. **Model filter.** Expected-effect tracking and prediction error per controller, using action and outcome history.

**Open questions**

- Where does the filter run first inside the Collector deployment: on each host as an agent, or at a central gateway? Cross-signal checks need a view that spans hosts.
- Where does topology come from: traces, declared dependencies, or learned co-movement?
- How are windows of metrics embedded for state memory, and is that worth doing before simpler baselines are exhausted?
- How is confidence calibrated, so that a value of 200 means the same thing across signal types?
- What should a controller do with low confidence: hold its last action, fall back to a safe default, or escalate?
- Is the measured hot-path cost really under one microsecond per sample at realistic cardinality? The target is an estimate, not a measurement.
- Can the control contract be derived from what controllers already publish, or must it be hand-written? Hand-written contracts will go stale, which is a model hazard in its own right.
- Which ruVector components are stable enough to depend on today? Several are marked experimental or research, and each needs checking against the current repository before the cold path is designed around it.
- How does a human controller's model get represented at all: by the dashboards and runbooks they use, or not at first?
- Which contributions does ruVector's author want inside the monorepo, and which as separate crates that depend on it?
- Does `ruvector-perception` generalise from physical sensing to telemetry, or is a sibling crate on the same pattern the better route?
- Can `cognitum-gate-kernel` run in-process in the Go Collector through a WASM runtime at acceptable latency?

## References

**Method**

- Leveson, N. and Thomas, J. (2018). [STPA Handbook](https://www.flighttestsafety.org/images/STPA_Handbook.pdf).
- Cockcroft, A. [Failing Without Falling](https://github.com/adrianco/slides/blob/master/FailingWithoutFalling-9.29.pdf): source of the sensor-metric, model and control-action hazard lists.
- Cockcroft, A. (2020). [Failover, chaos engineering and fault tolerance](https://stackoverflow.blog/2020/10/23/adrian-cockcroft-aws-failover-chaos-engineering-fault-tolerance-distaster-recovery/), Stack Overflow Blog.

**Sensor validation**

- Henry, M. P. and Clarke, D. W. (1993). [The self-validating sensor: rationale, definitions and examples](https://ora.ox.ac.uk/objects/uuid:85b7252b-bb44-465b-b648-a845896f5a6c/files/m2d1c6ce417914ea079a161b5beca6a4c).
- University of Oxford. [Sensor fusion with SEVA sensors](https://eng.ox.ac.uk/airg/research/others/sensor-fusion): consistency checking of redundant measurements.
- Feng, Z., Wang, Q. and Shida, K. (2007). [A review of self-validating sensor technology](https://doi.org/10.1108%2F02602280710723488).

**Telemetry quality and pipelines**

- OpenTelemetry (2025). [Observability by design: OpenTelemetry Weaver](https://opentelemetry.io/blog/2025/otel-weaver/), including live-check.
- Kröhling, J. P. [Instrumentation Score: quantifying telemetry quality](https://www.apmdigest.com/instrumentation-score-quantifying-telemetry-quality).
- OpenTelemetry (2026). [Reducing log volume with the log deduplication processor](https://opentelemetry.io/blog/2026/log-deduplication-processor/).
- Vector. [Dedupe transform](https://vector.dev/docs/reference/configuration/transforms/dedupe/) and related transforms.
- Brazil, B. [Staleness and PromQL](https://www.robustperception.io/staleness-and-promql).

**Algorithms**

- Masson, C., Rim, J. E. and Lee, H. K. (2019). [DDSketch: a fast and fully-mergeable quantile sketch with relative-error guarantees](https://www.vldb.org/pvldb/vol12/p2195-masson.pdf). PVLDB 12(12).
- He, P., Zhu, J., Zheng, Z. and Lyu, M. R. (2017). [Drain: an online log parsing approach with fixed depth tree](https://pinjiahe.github.io/files/pdf/research/ICWS17.pdf). ICWS 2017.

**Dependency**

- Cohen, R. [ruVector](https://github.com/ruvnet/ruvector). Repository at commit `36563ff` (24 November 2026): README read in full, with the descriptions and guides of crates it does not list.

**Standards for actions and controllers** (cited from general knowledge, not opened on 9 December 2026)

- [CDEvents](https://cdevents.dev/): a common specification for continuous delivery events.
- [CloudEvents](https://cloudevents.io/): a specification for describing event data.
- [Model Context Protocol](https://modelcontextprotocol.io/): the tool-calling interface used by AI agents.
- [OpenSLO](https://openslo.com/): a specification for defining service level objectives.
- Kubernetes [admission control](https://kubernetes.io/docs/reference/access-authn-authz/admission-controllers/) and [auditing](https://kubernetes.io/docs/tasks/debug/debug-cluster/audit/).

Sources were found by web search on 9 December 2026. Most were read as search excerpts, not in full; the two Cockcroft sources were opened directly, and the ruVector repository was cloned and read locally.
