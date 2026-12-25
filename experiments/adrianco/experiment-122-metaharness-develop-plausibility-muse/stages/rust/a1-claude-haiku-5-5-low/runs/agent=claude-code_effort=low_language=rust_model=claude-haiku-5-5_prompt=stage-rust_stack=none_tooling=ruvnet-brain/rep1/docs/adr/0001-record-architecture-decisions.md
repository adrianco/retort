# 1. Record architecture decisions

Status: accepted · 10 December 2026

## Context

Plausibility has two hot-path implementations, a formal model, a cold-path service built on a fast-moving dependency, and several new specifications. Decisions made early (wire format, arithmetic, conformance) are expensive to reverse once a second implementation exists.

## Decision

Record each hard-to-reverse decision as a numbered ADR in `docs/adr`, with status, context, decision and consequences. Superseded ADRs stay, marked with the ADR that replaces them. Open questions from `DESIGN.md` are closed by ADRs, which cite the question.

## Consequences

Reviewers can trace any behaviour in the specification back to a decision and its reason. Changing a decision means writing a new ADR, which is deliberate friction.
