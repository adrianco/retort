#!/usr/bin/env python3
"""Backfill context telemetry into archived Hermes runs (2026-12-20).

Hermes streams nothing while it works and reports no per-call usage, so until
2026-12-20 a Hermes run recorded no context metric at all on llama.cpp (the serving
log pattern matched a line llama.cpp 1.x never prints) and only peak context on oMLX.
New runs now record these from the run itself; this script re-derives them for
archived runs.

From each run's archived ``.hermes_usage.json`` plus Hermes' own stores (every
Hermes run that has a usage file):

* ``_mean_context_tokens`` = prompt tokens / api_calls  (average prompt per call;
  older Hermes excluded cache reads from input_tokens — see _hermes_prompt_tokens)
* ``_compactions``         = LCM summary nodes for the run's sessions in lcm.db

A self-repair second-try run sums both attempts' tokens/calls/compactions.

From a llama.cpp serving log, only with ``--llama-log LOG:EXPERIMENT_DIR``, and only
when the server was restarted for every cell (one ``load_model`` per run, as
``scripts/drive_exp115_116.py`` does). The LAST N segments of LOG are matched to the
experiment's N runs in start order, and each match is checked against the run's own
``api_calls`` before anything is written:

* ``_max_context_tokens``, ``_serving_calls``, ``_prefill_seconds``, ``_decode_seconds``

    python scripts/backfill_hermes_context.py experiments/adrianco/experiment-116-*/*
    python scripts/backfill_hermes_context.py --apply \\
        --llama-log ~/.retort/llama-exp116.log:experiments/adrianco/experiment-116-muse-glimmer-15/rest-api-crud \\
        experiments/adrianco/experiment-116-muse-glimmer-15/rest-api-crud
    # then: retort aggregate

Dry run by default. Re-running overwrites with the same values (idempotent).
"""
from __future__ import annotations

import argparse
import json
import re
import sqlite3
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(REPO / "src"))

from retort.playpen.local_runner import _hermes_context_metadata, _hermes_prompt_tokens  # noqa: E402
from retort.playpen.stack_reload import llama_call_readings  # noqa: E402
from retort.run.persist import (  # noqa: E402
    _iter_archive_cells,
    _persist_metric_values,
    _run_config_from_cell_name,
)

_REP_RE = re.compile(r"^rep(\d+)(-failed)?$")
# The stack manager's warm probe is the first call after every load: a tiny prompt.
_WARM_PROBE_MAX_PROMPT = 500


def usage_metrics(cell_dir: Path) -> dict[tuple[int], dict[str, float]]:
    """{replicate: metrics} from the cell's rep dirs (attempts of a rep combined)."""
    by_rep: dict[int, list[dict]] = {}
    for rep in sorted(cell_dir.iterdir()):
        m = _REP_RE.match(rep.name)
        uf = rep / ".hermes_usage.json"
        if not (m and uf.is_file()):
            continue
        try:
            usage = json.loads(uf.read_text())
        except ValueError:
            continue
        by_rep.setdefault(int(m.group(1)), []).append((rep, usage))
    out = {}
    for rep_n, attempts in by_rep.items():
        inp = sum(_hermes_prompt_tokens(u) for _, u in attempts)
        calls = sum(int(u.get("api_calls") or 0) for _, u in attempts)
        metrics: dict[str, float] = {}
        if calls and inp:
            metrics["_mean_context_tokens"] = round(inp / calls)
        comp = [
            _hermes_context_metadata(u, rep).get("compactions") for rep, u in attempts
        ]
        if comp and all(c is not None for c in comp):
            metrics["_compactions"] = sum(int(c) for c in comp)
        metrics["__api_calls"] = calls
        out[rep_n] = metrics
    return out


def llama_segments(log: Path) -> list[list[dict]]:
    """Per-server-launch call readings, warm probe dropped, in log order."""
    segments: list[list[str]] = []
    for line in log.read_text(errors="replace").splitlines():
        if "load_model: loading model" in line:
            segments.append([])
        elif segments:
            segments[-1].append(line)
    out = []
    for seg in segments:
        calls = llama_call_readings("\n".join(seg))
        if calls and calls[0]["prompt"] <= _WARM_PROBE_MAX_PROMPT:
            calls = calls[1:]
        out.append(calls)
    return out


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("experiment_dirs", nargs="+", type=Path)
    ap.add_argument("--llama-log", action="append", default=[],
                    help="LOG:EXPERIMENT_DIR — match LOG's last N server launches to the N runs")
    ap.add_argument("--apply", action="store_true")
    args = ap.parse_args()

    logs = {}
    for spec in args.llama_log:
        log, _, exp = spec.partition(":")
        logs[Path(exp).resolve()] = Path(log).expanduser()

    for exp in args.experiment_dirs:
        db = exp / "retort.db"
        runs_root = exp / "runs"
        if not (db.is_file() and runs_root.is_dir()):
            continue
        rows: list[tuple[dict, int, dict]] = []
        for cell_name, cell_dir in _iter_archive_cells(runs_root):
            cfg = _run_config_from_cell_name(cell_name)
            if cfg is None:
                continue
            for rep_n, metrics in usage_metrics(cell_dir).items():
                rows.append((cfg, rep_n, metrics))
        if not rows:
            continue

        log = logs.get(exp.resolve())
        if log is not None:
            con = sqlite3.connect(db)
            order = [
                (json.loads(cfg), rep)
                for cfg, rep in con.execute(
                    "SELECT run_config_json, replicate FROM experiment_runs ORDER BY started_at"
                )
            ]
            con.close()
            segs = llama_segments(log)[-len(order):]
            if len(segs) != len(order):
                print(f"{exp}: {len(segs)} server launches for {len(order)} runs — log NOT used")
            else:
                for (cfg, rep), calls in zip(order, segs):
                    match = next(
                        (m for c, r, m in rows if r == rep and all(cfg.get(k) == v for k, v in c.items())),
                        None,
                    )
                    if match is None or not calls:
                        continue
                    # Hermes' own call count vs the server's: a mismatch beyond a
                    # couple of auxiliary calls means the segment is not this run.
                    if abs(len(calls) - match["__api_calls"]) > 3:
                        print(f"{exp}: {cfg.get('language')} rep{rep}: {len(calls)} server calls "
                              f"vs {match['__api_calls']} Hermes api_calls — log NOT used for it")
                        continue
                    match["_max_context_tokens"] = max(c["prompt"] for c in calls)
                    match["_serving_calls"] = len(calls)
                    match["_prefill_seconds"] = round(sum(c["prefill_s"] for c in calls), 1)
                    match["_decode_seconds"] = round(sum(c["decode_s"] for c in calls), 1)

        for cfg, rep_n, metrics in rows:
            metrics = {k: v for k, v in metrics.items() if not k.startswith("__")}
            label = f"{exp.name}/{cfg.get('language')} rep{rep_n}"
            print(label, metrics)
            if args.apply and metrics:
                if not _persist_metric_values(db, cfg, rep_n, metrics):
                    print(f"  ! no matching run row for {label}")
    if not args.apply:
        print("\n(dry run — pass --apply to write, then `retort aggregate`)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
