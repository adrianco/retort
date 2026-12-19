# CONTINUE AN EXISTING BUILD

Earlier work on the task below is ALREADY in this directory. Read it first and BUILD ON IT: keep what works, do not start over. Your instructions for this session say which part of the task to do now.

---

Build the Plausibility system described in the design documents in docs/,
which are ALREADY in this directory:

  - docs/PRFAQ.md            what the first release is and what is in scope
  - docs/DESIGN.md           the initial design
  - docs/adr/0001..0021-*.md the architecture decisions; these refine and
                             OVERRIDE DESIGN.md wherever the two differ

Read all of them before writing code. These documents are the only
specification: there is no other spec, reference code or test corpus. Where they
leave a detail open (for example flag-bit assignments, penalty values or
threshold defaults), choose a value, record the choice in a SPEC.md you write
alongside the code, and apply it the same way in every implementation.

Build in milestone order (DESIGN.md "Milestones"), getting each one working
and tested before starting the next:

  1. The verdict format and hot-path rules written down in SPEC.md, and the
     deterministic simulator (ADR 12) with the single-hazard scenarios, ground
     truth and scorer.
  2. The Rust reference hot path, `plausibility-core` (ADRs 2, 5, 6, 7, 20):
     the seven hot-path checks, the spike ladder, the 16-byte verdict, template
     clusters, no dependencies, no allocation per sample.
  3. The native Go port of the hot path as an OpenTelemetry Collector
     processor (ADR 3), passing the same golden corpus as the Rust core (ADR 4).
  4. Then as much of the rest as you can: visualisation (ADR 11), the cold path
     (ADRs 8, 10, 14, 19), the basic simulation page (ADR 17), absent rules and
     planned drains (ADR 18), the control contract and control filter (ADR 13),
     the model filter (ADR 15), the Lean model (ADR 9), and Kubernetes
     packaging (ADR 21).

Constraints:
- The hot path MUST NOT depend on ruVector or any other crate (ADR 10).
- The Rust and Go hot paths must produce identical verdicts on the same input.
- Do NOT push to any remote, fork any repository or open pull requests. ADR 16
  describes how contributions go upstream; for this task, any code meant for
  upstream stays in this repository as a local crate. Likewise ADR 21's images,
  manifests and release workflow are written and tested locally, never pushed
  to a registry or published.
- Do NOT install or run Kani (`cargo kani`, `kani`), even though ADR 9 names
  it: model-checking runs are too large and slow for this task. Do not write
  Kani proof harnesses. The other verification in ADR 9 (Lean, loom,
  differential and property tests) is allowed.
- Write tests for each component, and a README.md saying how to build, run the
  simulator, and run the tests.
