"""Metaharness RAMP: find the cheapest stack that works on a task with no history.

`metaharness_router` routes from optimal.json, so it needs earlier measurements of the
task. The ramp is the cold start: run every language cell on the cheapest rung of a
ladder, and rerun only the cells that failed on the next stronger rung, until each cell
succeeds or the ladder runs out. The first rung that succeeds in a cell is the minimum
stack for it; the failures below it are the evidence.

This is metaharness's own "Barbarian & Scholar" pattern (metaharness
packages/darwin-mode/LEARNINGS.md §5: N-tier cheap->frontier escalation of only the
residual each tier failed; §25: gate escalation on binary ground truth, not a learned
difficulty score). @metaharness/router 0.4.1 has no escalation API, and the in-loop
cascade in greenfield-solve.mjs switches OpenRouter models inside one agent run, so
neither can climb across retort stacks (Hermes / codex / claude-code). The ground truth
here is retort's own verdict.

Each rung runs as its OWN sub-experiment, ``rung<N>-<model>/`` under the experiment
directory: a copy of the parent's workspace.yaml (renamed ``<name>-rung<N>``), its
stacks.yaml and prompts dir, and a design of the cells still unsolved, executed by an
ordinary ``retort run --design design.csv --resume``. So a rung gets every preflight,
gate, scorer and provenance record a hand-designed run gets; this module only writes
designs, reads verdicts back out of each rung's retort.db, and keeps the receipt
(``ramp.json``) in the parent.

Why one directory per rung and not one shared retort.db: retort keys design rows by
POSITION and refuses a --design that maps a different cell onto a stored row, and
``--resume`` always reruns crashed cells -- so a cumulative design would rerun a lower
rung's crashed cell on every higher rung.

Every rung starts from a FRESH workspace (the task's seed), not the previous rung's
work, so a rung's result measures that stack alone.

The ladder lives in ``ramp.yaml`` next to workspace.yaml::

    languages: [rust]
    prompt: neutral
    success: {rule: pass}            # or {rule: coverage, min: 0.6}
    rungs:
      - {agent: hermes-local, model: llamacpp/Qwen4-35B-A3B-mtp, effort: default, stack: q4mtp}
      - {agent: codex, model: gpt-6-luna, effort: low}
      - {agent: claude-code, model: claude-haiku-5-5, effort: low}

Success rules:

* ``pass`` -- the run fully passed UNATTENDED: status ``completed`` and not a
  self-repair second try (which aggregate counts at half credit).
* ``coverage`` -- requirement_coverage >= ``min``, for tasks too large for any stack to
  fully pass. A crashed run (agent never completed) never succeeds under either rule.
"""
from __future__ import annotations

import csv
import json
import re
import shutil
import sqlite3
import subprocess
import sys
from dataclasses import asdict, dataclass, field
from datetime import datetime, UTC
from pathlib import Path
from typing import Any
from collections.abc import Callable

import yaml

RAMP_FILE = "ramp.yaml"
# Copied from the parent experiment into every rung directory (workspace.yaml's
# stack_presets / prompts_dir are relative paths).
_RUNG_COPIES = ("stacks.yaml", "prompts")
RECEIPT_FILE = "ramp.json"
DESIGN_COLUMNS = ["run", "language", "agent", "prompt", "model", "effort", "stack"]


class RampError(RuntimeError):
    pass


@dataclass(frozen=True)
class Rung:
    agent: str
    model: str
    effort: str = "low"
    stack: str = "none"

    @property
    def id(self) -> str:
        tail = "" if self.stack == "none" else f"[{self.stack}]"
        return f"{self.agent}:{self.model}@{self.effort}{tail}"


@dataclass(frozen=True)
class Success:
    rule: str = "pass"
    min: float | None = None


@dataclass
class RampSpec:
    rungs: list[Rung]
    languages: list[str]
    prompt: str = "neutral"
    success: Success = field(default_factory=Success)
    #: A `tooling` factor level applied to EVERY rung (e.g. ruvnet-brain: an MCP
    #: server, playpen/tooling_mcp.py). "none" writes no column, so a ramp without
    #: it produces exactly the designs it always did.
    tooling: str = "none"


def load_spec(path: Path) -> RampSpec:
    try:
        raw = yaml.safe_load(path.read_text()) or {}
    except OSError as exc:
        raise RampError(f"cannot read {path}: {exc}") from exc
    try:
        rungs = [Rung(**{k: str(v) for k, v in r.items()}) for r in raw.get("rungs") or []]
    except TypeError as exc:
        raise RampError(f"{path}: bad rung ({exc})") from exc
    if not rungs:
        raise RampError(f"{path}: no rungs")
    langs = [str(x) for x in raw.get("languages") or []]
    if not langs:
        raise RampError(f"{path}: no languages")
    s = raw.get("success") or {}
    success = Success(rule=str(s.get("rule", "pass")), min=s.get("min"))
    if success.rule not in ("pass", "coverage"):
        raise RampError(f"{path}: success.rule must be pass or coverage, got {success.rule!r}")
    if success.rule == "coverage" and not (
        isinstance(success.min, (int, float)) and 0 < success.min <= 1
    ):
        raise RampError(f"{path}: success.rule coverage needs 0 < success.min <= 1")
    return RampSpec(rungs, langs, str(raw.get("prompt", "neutral")), success,
                    str(raw.get("tooling", "none")))


def run_config(rung: Rung, language: str, prompt: str,
               tooling: str = "none") -> dict[str, str]:
    """The run_config retort stores for a design row (design columns minus ``run``)."""
    cfg = {"language": language, "agent": rung.agent, "prompt": prompt,
           "model": rung.model, "effort": rung.effort, "stack": rung.stack}
    if tooling != "none":
        cfg["tooling"] = tooling
    return cfg


def write_design(path: Path, rung: Rung, languages: list[str], prompt: str,
                 tooling: str = "none") -> Path:
    cols = DESIGN_COLUMNS + (["tooling"] if tooling != "none" else [])
    with path.open("w", newline="") as fh:
        w = csv.writer(fh)
        w.writerow(cols)
        for i, lang in enumerate(languages):
            cfg = run_config(rung, lang, prompt, tooling)
            w.writerow([i, *(cfg[c] for c in cols[1:])])
    return path


def read_cell(db_path: Path, cfg: dict[str, str]) -> dict[str, Any] | None:
    """Latest run of ``cfg`` in retort.db with its status, error and metrics; None if absent."""
    if not db_path.exists():
        return None
    con = sqlite3.connect(f"file:{db_path}?mode=ro", uri=True)
    try:
        rows = con.execute(
            "SELECT id, status, error_message, run_config_json FROM experiment_runs ORDER BY id DESC"
        ).fetchall()
        for run_id, status, err, cfg_json in rows:
            try:
                stored = json.loads(cfg_json or "{}")
            except ValueError:
                continue
            if all(str(stored.get(k)) == v for k, v in cfg.items()):
                metrics = dict(con.execute(
                    "SELECT metric_name, value FROM run_results WHERE run_id=?", (run_id,)
                ).fetchall())
                return {"run_id": run_id, "status": status, "error": err, "metrics": metrics}
    finally:
        con.close()
    return None


def verdict(cell: dict[str, Any] | None, success: Success) -> tuple[bool, str]:
    """(succeeded, reason) for one cell under the ramp's success rule."""
    if cell is None:
        return False, "no run recorded"
    status, m = cell["status"], cell["metrics"]
    if status == "crashed":
        err = (cell.get("error") or "?")[:120]
        return False, f"crashed, agent did not complete ({err}): check the harness"
    if status not in ("completed", "failed"):
        return False, f"status {status}"
    if success.rule == "pass":
        if status != "completed":
            return False, "failed a gate"
        # The headline pass is a METRIC, not the status (optimal.PASS_SQL): coverage
        # >= 1.0 and no wrong answers. Status alone can disagree -- `retort recover`
        # flipped exp-106 (coverage 0.94) to `completed` after its rescore step.
        cov, facts = m.get("requirement_coverage"), m.get("factual_accuracy")
        if cov is None or cov < 1.0:
            return False, f"status completed but requirement_coverage {cov} < 1.0"
        if facts is not None and facts < 1.0:
            return False, f"factual_accuracy {facts:.2f} < 1.0"
        if m.get("_second_try") == 1.0:
            return False, "passed only on the self-repair second try (half credit)"
        return True, "passed unattended"
    cov = m.get("requirement_coverage")
    if cov is None:
        return False, "no requirement_coverage recorded"
    ok = cov >= float(success.min)
    return ok, f"requirement_coverage {cov:.2f} {'>=' if ok else '<'} {success.min}"


_SUMMARY = (("cost_usd", "_cost_usd"), ("duration_s", "_duration_seconds"), ("turns", "_turns"),
            ("tokens", "_tokens"), ("requirement_coverage", "requirement_coverage"))


def summarise(cell: dict[str, Any] | None) -> dict[str, Any]:
    m = (cell or {}).get("metrics") or {}
    return {k: m.get(src) for k, src in _SUMMARY}


def rung_dir_name(i: int, rung: Rung) -> str:
    slug = re.sub(r"[^A-Za-z0-9.]+", "-", rung.model.split("/")[-1]).strip("-").lower()
    return f"rung{i}-{slug}"


def prepare_rung(exp_dir: Path, i: int, rung: Rung, languages: list[str], prompt: str,
                 tooling: str = "none") -> Path:
    """Create (or reuse) rung ``i``'s sub-experiment directory with its design."""
    d = exp_dir / rung_dir_name(i, rung)
    d.mkdir(exist_ok=True)
    ws = yaml.safe_load((exp_dir / "workspace.yaml").read_text()) or {}
    exp = ws.setdefault("experiment", {})
    exp["name"] = f"{exp.get('name') or exp_dir.name}-rung{i}"
    header = (f"# GENERATED by `retort metaharness ramp` from ../workspace.yaml -- rung {i} of the\n"
              f"# ladder in ../ramp.yaml: {rung.id}. Edit the parent, not this copy.\n")
    (d / "workspace.yaml").write_text(header + yaml.safe_dump(ws, sort_keys=False))
    for name in _RUNG_COPIES:
        src, dst = exp_dir / name, d / name
        if src.is_dir():
            shutil.copytree(src, dst, dirs_exist_ok=True)
        elif src.is_file():
            shutil.copy2(src, dst)
    write_design(d / "design.csv", rung, languages, prompt, tooling)
    return d


def _write_receipt(exp_dir: Path, receipt: dict[str, Any]) -> None:
    (exp_dir / RECEIPT_FILE).write_text(json.dumps(receipt, indent=1) + "\n")


def _default_runner(retort_bin: str) -> Callable[[Path], int]:
    def run(rung_dir: Path) -> int:
        cmd = [retort_bin, "run", "--phase", "screening", "--design", "design.csv", "--resume"]
        with (rung_dir / "run.log").open("a") as log:
            return subprocess.run(cmd, cwd=rung_dir, stdout=log, stderr=subprocess.STDOUT).returncode
    return run


def ramp(exp_dir: Path, *, dry_run: bool = False, start_rung: int = 0,
         runner: Callable[[Path], int] | None = None,
         echo: Callable[[str], Any] = print) -> dict[str, Any]:
    """Climb the ladder in ``exp_dir``; returns (and writes) the receipt.

    ``runner(rung_dir) -> exit code`` executes one rung's sub-experiment; the default
    shells out to ``retort run --design design.csv --resume`` there. ``start_rung``
    resumes an interrupted ramp: earlier rungs are judged from their retort.db, not
    rerun, and the starting rung's ``--resume`` finishes only what it had left.
    """
    spec = load_spec(exp_dir / RAMP_FILE)
    if not (exp_dir / "workspace.yaml").exists():
        raise RampError(f"{exp_dir}: no workspace.yaml")
    runner = runner or _default_runner(str(Path(sys.executable).with_name("retort")))
    receipt: dict[str, Any] = {
        "started_at": datetime.now(UTC).isoformat(timespec="seconds"),
        "ladder": [r.id for r in spec.rungs], "success": asdict(spec.success),
        "languages": spec.languages, "tooling": spec.tooling,
        "fresh_workspace_per_rung": True,
        "rungs": [], "minimum": {},
    }
    remaining = list(spec.languages)
    for i, rung in enumerate(spec.rungs):
        if not remaining:
            break
        if i < start_rung:
            echo(f"rung {i} {rung.id}: judged from retort.db (not rerun)")
            db = exp_dir / rung_dir_name(i, rung) / "retort.db"
            remaining = _judge_rung(receipt, db, i, rung, remaining, spec, echo)
            continue
        rung_dir = prepare_rung(exp_dir, i, rung, remaining, spec.prompt, spec.tooling)
        echo(f"rung {i} {rung.id}: {len(remaining)} cell(s) {remaining} -> {rung_dir.name}/")
        if dry_run:
            receipt["rungs"].append({"rung": i, "stack": rung.id, "dir": rung_dir.name,
                                     "languages": remaining, "dry_run": True})
            continue
        rc = runner(rung_dir)
        remaining = _judge_rung(receipt, rung_dir / "retort.db", i, rung, remaining, spec, echo, rc)
        _write_receipt(exp_dir, receipt)   # after every rung, so results land as they go
    for lang in remaining:
        receipt["minimum"].setdefault(lang, None)
    cells = [c for r in receipt["rungs"] for c in r.get("cells", [])]
    receipt["cost_usd_total"] = sum(c.get("cost_usd") or 0.0 for c in cells)
    receipt["duration_s_total"] = sum(c.get("duration_s") or 0.0 for c in cells)
    receipt["finished_at"] = datetime.now(UTC).isoformat(timespec="seconds")
    if not dry_run:
        _write_receipt(exp_dir, receipt)
    return receipt


def _judge_rung(receipt: dict[str, Any], db: Path, i: int, rung: Rung, remaining: list[str],
                spec: RampSpec, echo: Callable[[str], Any], rc: int | None = None) -> list[str]:
    """Record rung ``i``'s verdict per language; return the languages still unsolved."""
    cells, still = [], []
    for lang in remaining:
        cell = read_cell(db, run_config(rung, lang, spec.prompt, spec.tooling))
        ok, why = verdict(cell, spec.success)
        cells.append({"language": lang, "succeeded": ok, "reason": why, **summarise(cell)})
        echo(f"  {lang:11} {'OK  ' if ok else 'FAIL'} {why}")
        if ok:
            receipt["minimum"][lang] = rung.id
        else:
            still.append(lang)
    entry: dict[str, Any] = {"rung": i, "stack": rung.id, "dir": rung_dir_name(i, rung),
                             "cells": cells}
    if rc is not None:
        entry["retort_exit"] = rc
    receipt["rungs"].append(entry)
    return still
