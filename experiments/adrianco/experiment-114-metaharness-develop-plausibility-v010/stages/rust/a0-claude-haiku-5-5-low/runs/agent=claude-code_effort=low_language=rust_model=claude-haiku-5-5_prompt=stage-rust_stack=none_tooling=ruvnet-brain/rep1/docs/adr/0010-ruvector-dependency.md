# 10. ruVector as a cold-path dependency

Status: accepted · 10 December 2026

## Context

DESIGN.md's rule is reuse first: wherever ruVector has a component, use it. It also lists limits: most relevant crates are 0.1, none belong on the hot path, and source maturity was not reviewed. DESIGN.md open question: which components are stable enough to depend on today.

## Decision

- The hot path (`plausibility-core`, `go/core`) MUST NOT depend on ruVector.
- `plausibility-memory` and the control filter depend on ruVector through git dependencies pinned to a commit, starting at `36563ff` (24 November 2026). Upgrades are explicit commits that re-run the scored scenarios.
- Each ruVector crate is used behind a small trait in `plausibility-memory` (`Topology`, `Coherence`, `Absence`, `Forecast`, `Clusterer`, `Gate`), so a crate that does not work for telemetry can be replaced without touching callers. Replacements are recorded by amending this ADR.

**Intended use of each crate.** Each is accepted for use only when the crate builds at the pinned commit and the scenario that exercises it meets its detection target; a crate that fails either is replaced behind its trait and the replacement recorded here.

| Crate | Intended use |
| --- | --- |
| `ruvector-graph` | Control-structure and topology graph |
| `prime-radiant` | Cross-signal contradiction, hazards 2, 4, 9 |
| `ruvector-mincut` | Locating the incoherent boundary |
| `ruvector-perception` | Silent-neighbour and absence detection, hazard 2 |
| `ruvector-timesfm` | Forecast bands for drift, hazard 10 (weights separate) |
| `cognitum-gate-kernel` | Control filter gate |
| `cognitum-gate-tilezero` | Gate tile fabric |
| `mcp-gate` | MCP permit system (ruVector ADR-067) |
| `ruvector-core` | HNSW search for near-duplicate clustering |
| `ruvector-cluster-rag` | Template clusters |
| `ruvector-lsm-ann` | Absorbing floods of new patterns |
| `ruvector-temporal-coherence` | Recency gating of state memory |
| `ruvector-proof-gate` | Evidence gate before promoting thresholds |
| `ruvector-sona` (`crates/sona`) | Learning from operator feedback |
| `ruvector-server` | Reference for serving |
| `rvf` | Witness log of verdicts and actions |

Drift detection (hazard 10, ADR 14) is a two-sided CUSUM behind a `Drift` trait. Where ruVector does not supply a usable one, it is written as a small dependency-free crate in this project and offered upstream (ADR 16).

## Consequences

The cold path tracks a moving dependency safely. Two crates (`prime-radiant`, `rvf`) sit outside ruVector's workspace and must be referenced by path within the git dependency. Gaps go upstream (ADR 16).
