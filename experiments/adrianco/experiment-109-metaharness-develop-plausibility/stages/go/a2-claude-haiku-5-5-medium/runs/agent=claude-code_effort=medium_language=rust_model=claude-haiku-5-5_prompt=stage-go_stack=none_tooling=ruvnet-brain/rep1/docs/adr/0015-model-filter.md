# 15. Model filter

Status: accepted · 10 December 2026

## Context

A controller's process model cannot be read directly. DESIGN.md proposes proxies: expected effect versus observed, missing inputs, and version and update-rate checks.

## Decision

- `plausibility-model` tracks, for each action the control filter allows, the expected effect from the contract (signal, direction, magnitude, deadline) and the observed change in that signal, using verdict-weighted values (low-confidence samples excluded).
- Prediction error per controller is accumulated and its trend tested with the same CUSUM as ADR 14. `prime-radiant` scores the contradiction between a controller's declared expectations and observations across the graph.
- The eight model hazards in DESIGN.md map to checks on: prediction error (mismatch, degradation), contract signals' confidence (missing inputs), deploy and topology events against contract version (missing updates, infrequent), contract version change rate against effect deadlines (too rapid), controller's last-read sample age against its time constant (delayed), and differing versions among controllers of one target (coordination).
- Expected effects not declared in a contract are learned from action and outcome pairs (`ruvector-sona` trajectories), and marked learned so their confidence is lower.
- A human controller's model is represented, for version 1, by the runbook and dashboard declared in their contract (closes that open question for version 1).

## Consequences

The model filter depends on the control filter's action stream and the contracts. The wrong-bottleneck scenario is its acceptance test.
