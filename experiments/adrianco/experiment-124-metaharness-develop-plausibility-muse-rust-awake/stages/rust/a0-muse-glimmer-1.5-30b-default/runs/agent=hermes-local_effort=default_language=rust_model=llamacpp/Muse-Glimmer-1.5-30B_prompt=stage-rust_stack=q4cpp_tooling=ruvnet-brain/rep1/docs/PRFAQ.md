# PRFAQ: Plausibility

Draft · 10 December 2026 · Adrian Cockcroft · updated 17 December 2026 for the v0.1.0 release (getting started, scope)

## Press release

**Plausibility: telemetry that tells your controllers when not to believe it**

*An open-source filter for the OpenTelemetry Collector attaches a confidence verdict to every metric and log, so that autoscalers, AI agents and on-call engineers stop acting on data that does not make sense.*

Today we are releasing Plausibility, an open-source plausibility filter for observability data. It runs inside the OpenTelemetry Collector and checks every sample for the ten ways a sensor can mislead a controller: missing, zeroed, overflowed, corrupted, out of order, too rapid, too infrequent, delayed, inconsistent across versions, and slowly degrading. Each sample leaves the filter carrying a confidence value and a flag for each hazard found, as ordinary OTLP attributes that every backend already stores.

Automated controllers act on whatever their telemetry says. An autoscaler that sees zero traffic from a zone whose agent crashed scales it in. An AI SRE agent that reads a counter that just wrapped concludes there was a traffic collapse. Humans catch these during incidents, slowly and after the damage. As AI agents take over more of the control loop, they need the same skepticism built into the data they read.

"Every incident review I have sat through has a moment where someone says the dashboard was lying," said Adrian Cockcroft. "Process control solved this decades ago with self-validating sensors that report a value, an uncertainty and a status together. Plausibility brings that idea to software telemetry and makes it fast enough to run on every sample."

Plausibility adds under a microsecond per sample on the hot path, allocates no memory per sample, and never blocks telemetry: if anything goes wrong inside the filter, data passes through marked `unchecked`. When traffic spikes, it steps down from passing every sample to deduplicating, summarising and finally sampling, and every record says how many samples it stands for, so the filter never becomes the cause of the missing data it exists to catch.

Cross-signal checks, such as a service reporting zero requests while its upstream and downstream neighbours are busy, run in a companion service built on the ruVector graph and coherence engines. The same verdict extends past telemetry: a control filter sits in front of AI agents' tool calls and returns allow, hold or deny, and a model filter tracks whether each controller's actions have the effect it expected.

Plausibility ships with a simulator of a three-zone payment system that injects every hazard on a script and scores the filter against ground truth, a live visualisation of the system with confidence on every signal path, and a Grafana dashboard. The hot path is specified in a Lean 4 model with machine-checked proofs of its accounting and fail-open properties, and the Rust and Go implementations are tested against that model on millions of random streams.

To get started on Kubernetes, `kubectl apply -f` the release's `install.yaml` to run the filter as a Collector gateway and point your telemetry at it; or add the `plausibility` processor to your own Collector built with the OpenTelemetry Collector Builder. To watch it work first, open the replays of ten public outages, rebuilt in the simulator, in a browser.

## Customer FAQ

**Who is this for?**
Platform and SRE teams running the OpenTelemetry Collector who have, or are building, automated or AI controllers that act on telemetry: autoscalers, deployment gates, remediation bots, AI SRE agents. Also anyone who wants dashboards to show when a signal cannot be trusted.

**What do I get on each sample?**
Three attributes: `plausibility.confidence` (0 to 255), `plausibility.flags` (one bit per hazard plus `unchecked` and `summarised`), and `plausibility.suppressed` (how many samples this record stands for beyond itself). Lag and ladder state are available as further attributes. The full 16-byte record is defined in ADR 0002.

**What should my controller do with low confidence?**
That is the controller's decision, declared in its control contract: hold the last action, fall back to a safe default, or escalate to a person. The control filter can enforce the declared choice for AI agents.

**Will it drop my data?**
No sample is ever dropped without being counted. Under overload, records are merged or sampled, and each carries the number of samples it replaced and the `summarised` flag. Counts and sums are exact, so rates and conservation checks still work downstream.

**What happens if the filter itself fails?**
It fails open: samples pass through with `unchecked`. It also emits its own heartbeat, lag and suppression counts as ordinary metrics, and canary signals with known values test the whole path continuously.

**How fast is it?**
The target, and an acceptance criterion for release, is under one microsecond per sample at the 99th percentile with 100 000 active series, with zero allocations per sample, in both the Rust and Go implementations. Measurements are published with each release.

**Does it need ruVector?**
The hot path has no dependencies. Hazards 2, 4, 9 and 10 (zeroed, cross-signal corruption, coordination and slow degradation) need the cold-path service, which uses ruVector. Without it, those hazards are marked `unchecked` and everything else works.

**How does it know which signals relate to each other?**
From a topology you declare, from service maps derived from traces, or both. The accuracy of the cross-signal checks depends on the accuracy of that topology.

**Is it an anomaly detector?**
No. It judges whether the data is believable, not whether the system is healthy. A real outage produces plausible data showing an outage; a crashed agent produces implausible data showing nothing.

**Which languages?**
Go (the Collector processor) and Rust (the reference implementation and cold path). A C ABI covers other languages.

## Internal FAQ

**Why build this rather than use an existing processor?**
Deduplication, throttling and schema conformance exist separately; nothing combines all ten hazards, a per-sample verdict, cross-signal consistency, and load shedding that keeps the evidence plausibility needs. See "Does this already exist" in `DESIGN.md`.

**Why two implementations?**
The Collector is Go and the hot path must be native there for latency. Rust is the reference and hosts the cold path. Two implementations are kept identical by a written specification, a Lean model that is the tie-breaker, a golden corpus from the simulator, and differential testing on random streams.

**Why formal methods for a telemetry filter?**
The filter's value depends on it never hiding a hazard and never losing count. Those are exactly the properties that slip in edge cases (window rolls, rung changes, staleness during a run) and that tests sample sparsely. Proving them once in Lean and checking both implementations against the model is cheaper than finding them in production.

**What is the biggest risk?**
Adoption of the control contract, the new specification controllers must declare for the control and model filters. Mitigation: derive contracts from existing definitions (autoscaler specs, OpenSLO, runbooks as code) wherever possible, and make the observability filter useful without any contract.

**What is the second biggest risk?**
False positives. A filter that cries wolf will be switched off. The clean-run scenario measures the false-positive rate on every build, and release requires it to be at most 0.1 percent of samples.

**What about ruVector maturity?**
Several crates we use are at version 0.1. The cold path pins a ruVector commit, isolates each crate behind a small trait, and records in ADR 0010 which crates were verified to build and work. Gaps are contributed upstream through a fork with simulator evidence.

**How do we know detection works?**
Every scenario in the simulator records ground truth. Release requires at least 95 percent detection per hot-path hazard and 80 percent for cold-path hazards, with time to detect reported.

## Scope of the first release

**In scope**

- Verdict format and hot-path specification, with Lean model and proofs.
- `plausibility-core` (Rust) and the Go Collector processor, conformance-tested against each other and the Lean model.
- The seven hot-path checks and the four-rung spike ladder.
- Cold-path service on ruVector: topology graph, hazards 2, 4, 9 and 10, near-duplicate clustering, learned baselines, canaries, operator feedback.
- Control contract schema, control filter as an MCP proxy for AI agents, model filter.
- Simulator, golden corpus, scorer.
- Local web visualisation, Prometheus and Grafana dashboards.
- Replays of public incidents rebuilt in the simulator, as self-contained web pages, with a step-by-step explainer.
- Release packaging: Collector and cold-path container images (amd64, arm64), binaries, Kubernetes manifests and values for the OpenTelemetry Helm chart.
- ruVector contributions as draft PRs from a fork.

**Out of scope**

- Business-level anomaly detection.
- Storage, alerting or a telemetry pipeline of our own.
- Schema and naming conformance (left to OpenTelemetry Weaver).
- Multi-tenant isolation in the cold path.
- Choke points other than MCP for the control filter (Kubernetes admission, CDEvents) beyond design notes.
- Confidence calibration across signal types: version 1 uses a fixed penalty table.
