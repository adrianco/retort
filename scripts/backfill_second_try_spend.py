#!/usr/bin/env python3
"""Backfill attempt 1's spend into historical self-repair (second-try) runs.

Until run/attempts.py (2026-12-14), a run that needed the self-repair second chance
recorded only the REPAIR attempt's cost, time, tokens and turns; attempt 1's spend was
stored nowhere but its archived agent log (exp-106: $0.76 recorded, $6.90 spent). This
re-derives attempt 1 from ``runs/<cell>/rep<N>-failed/`` -- where retort moves attempt 1
before archiving the repair -- with retort's own harness parsers, and adds it to the
run's totals exactly as combine_attempts() now does for new runs:

* _cost_usd, _tokens, _turns, _agent_steps   += attempt 1's
* _duration_seconds += attempt 1's wall clock (TASK.md mtime -> last agent-log write).
  Validated PER RUN: used only when the same cell's attempt 2 reproduces its recorded
  _duration_seconds within 10 s by the same method (true for 166/205 second-try runs;
  older local Hermes experiments write the log at a different moment). Otherwise the
  duration is left as recorded and the run is reported -- cost/tokens/turns still land.
* _max_context_tokens = max of the two
* _attempt1_{cost_usd,duration_seconds,tokens,turns} rows record attempt 1's share

Idempotent: a run that already has any _attempt1_* row is skipped. A run whose attempt-1
archive or log is missing is reported and left unchanged -- never guessed.

    python scripts/backfill_second_try_spend.py              # dry run: what would change
    python scripts/backfill_second_try_spend.py --apply      # write, then: retort aggregate
"""
from __future__ import annotations

import argparse
import json
import sqlite3
import sys
from pathlib import Path

import yaml

REPO = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(REPO / "src"))

from retort.playpen.local_runner import _parse_agent_usage  # noqa: E402
from retort.run.persist import _iter_archive_cells, _run_config_from_cell_name  # noqa: E402

MAX_ATTEMPT_S = 24 * 3600   # an mtime gap beyond a day is not a run's wall clock
DURATION_TOL_S = 10.0       # attempt 2's mtime clock must match its recorded duration


def _harness_for(agent: str, exp_dir: Path) -> str:
    """Map a design's agent level to the CLI adapter that ran it."""
    try:
        ws = yaml.safe_load((exp_dir / "workspace.yaml").read_text()) or {}
        prof = ((ws.get("playpen") or {}).get("local_agents") or {}).get(agent) or {}
        if prof.get("harness"):
            return str(prof["harness"])
    except (OSError, yaml.YAMLError):
        pass
    return {"hermes-local": "hermes"}.get(agent, agent)


def _attempt1_dir(exp_dir: Path, run_config: dict, replicate: int) -> Path | None:
    runs = exp_dir / "runs"
    if not runs.is_dir():
        return None
    want = {k: str(v) for k, v in run_config.items()}
    for name, cell in _iter_archive_cells(runs):
        if (_run_config_from_cell_name(name) or {}) == want:
            d = cell / f"rep{replicate}-failed"
            return d if d.is_dir() else None
    return None


def _wall_clock(d: Path) -> float | None:
    try:
        dt = (d / "_agent_stdout.log").stat().st_mtime - (d / "TASK.md").stat().st_mtime
    except OSError:
        return None
    return dt if 0 < dt < MAX_ATTEMPT_S else None


def attempt1_figures(exp_dir: Path, run_config: dict, replicate: int,
                     recorded_duration: float | None = None) -> dict | str:
    """Attempt 1's spend, or a reason string when it cannot be recovered."""
    d = _attempt1_dir(exp_dir, run_config, replicate)
    if d is None:
        return "no rep<N>-failed archive"
    log = d / "_agent_stdout.log"
    if not log.exists():
        return f"no agent log in {d.name}"
    agent = str(run_config.get("agent") or "claude-code")
    tokens, md = _parse_agent_usage(_harness_for(agent, exp_dir), log.read_text(errors="replace"),
                                    d, str(run_config.get("model") or ""))
    try:
        cost = float(md["total_cost_usd"])
    except (KeyError, TypeError, ValueError):
        return f"agent log in {d.name} carries no cost"

    def num(k):
        try:
            return float(md[k])
        except (KeyError, TypeError, ValueError):
            return None

    duration = _wall_clock(d)
    a2_clock = _wall_clock(d.parent / f"rep{replicate}")
    if (duration is not None and (recorded_duration is None or a2_clock is None
                                  or abs(a2_clock - recorded_duration) > DURATION_TOL_S)):
        duration = None   # the file-time clock is not trustworthy for this run
    return {"dir": d, "cost": cost, "tokens": float(tokens or 0), "turns": num("num_turns"),
            "steps": num("codex_items"), "peak": num("max_context_tokens"),
            "duration": duration, "basis": md.get("cost_basis")}


def _metrics(con, run_id: int) -> dict[str, float]:
    return dict(con.execute("SELECT metric_name, value FROM run_results WHERE run_id=?",
                            (run_id,)).fetchall())


def _add(con, run_id: int, have: dict, metric: str, delta: float | None) -> None:
    if delta is None:
        return
    if metric in have:
        con.execute("UPDATE run_results SET value=value+? WHERE run_id=? AND metric_name=?",
                    (delta, run_id, metric))
    else:
        con.execute("INSERT INTO run_results (run_id, metric_name, value) VALUES (?,?,?)",
                    (run_id, metric, delta))


def _insert(con, run_id: int, metric: str, value: float | None) -> None:
    if value is not None:
        con.execute("INSERT INTO run_results (run_id, metric_name, value) VALUES (?,?,?)",
                    (run_id, metric, value))


def backfill_db(db: Path, apply: bool) -> tuple[list[dict], list[dict]]:
    exp_dir = db.parent
    con = sqlite3.connect(db) if apply else sqlite3.connect(f"file:{db}?mode=ro", uri=True)
    cols = {r[1] for r in con.execute("PRAGMA table_info(run_results)")}
    done, skipped = [], []
    try:
        rows = con.execute(
            "SELECT er.id, er.replicate, er.run_config_json FROM experiment_runs er "
            "JOIN run_results rr ON rr.run_id = er.id "
            "WHERE rr.metric_name='_second_try' AND rr.value=1").fetchall()
        for run_id, rep, cfg_json in rows:
            have = _metrics(con, run_id)
            if any(k.startswith("_attempt1_") for k in have):
                continue
            cfg = json.loads(cfg_json or "{}")
            a1 = attempt1_figures(exp_dir, cfg, rep, have.get("_duration_seconds"))
            rec = {"db": str(db.relative_to(REPO)), "run_id": run_id, "replicate": rep,
                   "cell": cfg}
            if isinstance(a1, str):
                skipped.append({**rec, "reason": a1})
                continue
            rec.update({k: a1[k] for k in ("cost", "tokens", "turns", "duration")},
                       recorded_cost=have.get("_cost_usd"))
            done.append(rec)
            if not apply:
                continue
            _add(con, run_id, have, "_cost_usd", a1["cost"])
            _add(con, run_id, have, "_tokens", a1["tokens"])
            _add(con, run_id, have, "_turns", a1["turns"])
            _add(con, run_id, have, "_agent_steps", a1["steps"])
            _add(con, run_id, have, "_duration_seconds", a1["duration"])
            if a1["peak"] is not None and a1["peak"] > have.get("_max_context_tokens", 0):
                if "_max_context_tokens" in have:
                    con.execute("UPDATE run_results SET value=? WHERE run_id=? AND "
                                "metric_name='_max_context_tokens'", (a1["peak"], run_id))
                else:
                    _insert(con, run_id, "_max_context_tokens", a1["peak"])
            if a1["basis"] and a1["basis"] not in ("list", "list-price-per-token") \
                    and "_cost_unverified" not in have:
                _insert(con, run_id, "_cost_unverified", 1.0)
            _insert(con, run_id, "_attempt1_cost_usd", a1["cost"])
            _insert(con, run_id, "_attempt1_tokens", a1["tokens"])
            _insert(con, run_id, "_attempt1_turns", a1["turns"])
            _insert(con, run_id, "_attempt1_duration_seconds", a1["duration"])
        if apply:
            con.commit()
    finally:
        con.close()
    assert "metric_name" in cols
    return done, skipped


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--apply", action="store_true", help="write the changes (default: dry run)")
    ap.add_argument("--experiments-dir", type=Path, default=REPO / "experiments")
    args = ap.parse_args()
    all_done, all_skipped = [], []
    for db in sorted(args.experiments_dir.rglob("retort.db")):
        if "/runs/" in str(db):
            continue
        done, skipped = backfill_db(db, args.apply)
        all_done += done
        all_skipped += skipped
    added = sum(r["cost"] for r in all_done)
    no_dur = sum(1 for r in all_done if r["duration"] is None)
    recorded = sum(r["recorded_cost"] or 0 for r in all_done)
    verb = "Backfilled" if args.apply else "Would backfill"
    print(f"{verb} {len(all_done)} second-try runs: attempt-1 spend ${added:,.2f} on top of "
          f"${recorded:,.2f} recorded ({len(all_skipped)} not recoverable; "
          f"{no_dur} of the {len(all_done)} keep their recorded duration, clock unverified).")
    for r in sorted(all_done, key=lambda r: -r["cost"])[:15]:
        c = r["cell"]
        print(f"  {r['db'].split('/')[2]:44.44} {c.get('language', ''):10} "
              f"{str(c.get('model', '')):26.26} +${r['cost']:.2f} "
              f"(recorded ${r['recorded_cost'] or 0:.2f}) +{(r['duration'] or 0) / 60:.0f} min")
    reasons: dict[str, int] = {}
    for r in all_skipped:
        key = r["reason"].split(" in ")[0]
        reasons[key] = reasons.get(key, 0) + 1
    for k, n in sorted(reasons.items(), key=lambda kv: -kv[1]):
        print(f"  not recoverable: {n} x {k}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
