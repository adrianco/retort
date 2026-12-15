# 11. Visualisation: local web view, then Prometheus and Grafana

Status: accepted · 10 December 2026

## Context

DESIGN.md calls for a purpose-built demo view (topology, timeline, spike ladder, scoreboard, filter health) and notes that standard dashboards work because verdicts are OTLP attributes. Docker is not available on the development machine.

## Decision

- **Development view:** a static single-page app in `viz/` (TypeScript compiled to one bundle, SVG for the topology, canvas for timelines, no framework) served by `plausibility-viz`, a small Rust server that streams verdict, ground-truth and filter-health events over WebSocket and replays recorded runs from file. A recorded run can also be embedded in a self-contained HTML page for sharing.
- **Validation:** a Collector built with `ocb` including the plausibility processor exports to Prometheus; Grafana is provisioned from `deploy/grafana` with a dashboard of confidence and flags per signal. Prometheus, Grafana and `ocb` are installed with Homebrew. A check script compares Prometheus counts with the simulator scoreboard.

## Consequences

Fast iteration with no external services during development, and a realistic validation that verdicts survive a standard pipeline. The view has two data sources (WebSocket and file) behind one event interface.
