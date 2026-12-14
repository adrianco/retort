"""Combine a self-repair run's two attempts into the run's recorded totals.

A gate-failed run gets one self-repair attempt, seeded with attempt 1's code. When
cli.py adopts that second attempt as the run's result, its artifacts used to be
recorded wholesale -- so the run's cost, time, tokens and turns were attempt 2's
alone, and attempt 1's spend was recorded nowhere. exp-106 is the case that showed
it: Opus 5.5 spent $6.14 / 23.2 min / 74 turns on attempt 1 and $0.76 / 3.6 min /
18 turns on the repair, and retort.db said $0.76. Every second-try cell's cost in
optimal.json was understated the same way.

The repair is not a fresh start (it continues attempt 1's work), so the cost of the
run's outcome is the sum of both. ``combine_attempts`` returns attempt 2's artifacts
(its workspace, exit code and verdict are the run's) with the spend fields summed,
and attempt 1's own figures kept as ``attempt1_*`` metadata -> ``_attempt1_*``
metrics, so either attempt can still be read on its own.
"""
from __future__ import annotations

import dataclasses

from retort.playpen.runner import RunArtifacts

#: metadata keys holding a per-attempt count that the run total must sum
_SUMMED = ("total_cost_usd", "num_turns", "codex_items", "omp_cost_sum_all_turns",
           "omp_assistant_turns")
#: comma-joined id lists to concatenate (OpenRouter billing reconcile)
_JOINED = ("openrouter_generation_ids",)
#: cost bases counted as list price: "list" is the Claude CLI's own basis,
#: "list-price-per-token" is retort pricing a codex run from pricing.py (#57).
#: persist.py imports this; defined here so this module needs nothing from persist.
VERIFIED_COST_BASES = frozenset({"list", "list-price-per-token"})

#: attempt-1 figures persisted as their own metrics: metadata key -> metric name
ATTEMPT1_METRICS = {
    "attempt1_cost_usd": "_attempt1_cost_usd",
    "attempt1_duration_seconds": "_attempt1_duration_seconds",
    "attempt1_tokens": "_attempt1_tokens",
    "attempt1_turns": "_attempt1_turns",
}


def _num(v) -> float | None:
    try:
        return float(v) if v not in (None, "") else None
    except (TypeError, ValueError):
        return None


def _fmt(x: float) -> str:
    return str(int(x)) if float(x).is_integer() else repr(x)


def combine_attempts(a1: RunArtifacts, a2: RunArtifacts) -> RunArtifacts:
    """Attempt 2's artifacts with spend summed over both attempts."""
    m1, m2 = dict(a1.metadata or {}), dict(a2.metadata or {})
    md = dict(m2)
    for key in _SUMMED:
        x, y = _num(m1.get(key)), _num(m2.get(key))
        if x is not None or y is not None:
            md[key] = _fmt((x or 0.0) + (y or 0.0))
    for key in _JOINED:
        ids = [s for s in (m1.get(key), m2.get(key)) if s]
        if ids:
            md[key] = ",".join(ids)
    peaks = [p for p in (_num(m1.get("max_context_tokens")), _num(m2.get("max_context_tokens")))
             if p is not None]
    if peaks:
        md["max_context_tokens"] = _fmt(max(peaks))
    # A total is only list-priced if both parts are: keep a non-list basis if either has one.
    for basis in (m1.get("cost_basis"), m2.get("cost_basis")):
        if basis and basis not in VERIFIED_COST_BASES:
            md["cost_basis"] = basis
            break
    for key, value in (("attempt1_cost_usd", _num(m1.get("total_cost_usd"))),
                       ("attempt1_duration_seconds", a1.duration_seconds),
                       ("attempt1_tokens", a1.token_count),
                       ("attempt1_turns", _num(m1.get("num_turns")))):
        if value is not None:
            md[key] = _fmt(float(value))
    return dataclasses.replace(
        a2,
        duration_seconds=(a1.duration_seconds or 0.0) + (a2.duration_seconds or 0.0),
        token_count=(a1.token_count or 0) + (a2.token_count or 0),
        metadata=md,
    )


def attempt1_metrics(metadata: dict | None) -> list[tuple[str, float]]:
    """(metric_name, value) rows for the ``attempt1_*`` figures in ``metadata``."""
    out = []
    for key, metric in ATTEMPT1_METRICS.items():
        v = _num((metadata or {}).get(key))
        if v is not None:
            out.append((metric, v))
    return out
