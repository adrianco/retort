"""Routes LEARNED by `retort metaharness develop`, for optimal.json.

master.db routes are whole-task cells: one stack built the whole task in one language and
cleared the bar. A develop stage is narrower: one part of a task (for example Lean, R34, on
plausibility-from-docs), climbed until a rung met that part's requirements. That is the only
measurement retort has for a language with no whole-task cell, so `routing_config` adds a
stage's winner for a (task, language) that master.db has no route for. The entry carries
`scope` and `source` so a consumer can tell it apart, and a master.db route always wins.
"""
from __future__ import annotations

import json
from pathlib import Path
from typing import Any

import yaml


def _cfg(exp_dir: Path) -> dict:
    try:
        return yaml.safe_load((exp_dir / "develop.yaml").read_text()) or {}
    except (OSError, yaml.YAMLError):
        return {}


def _invalid_stages(exp_dir: Path) -> set[str]:
    """Stages a write-up ruled invalid after the run, from develop.yaml's ``invalid_stages``.

    A receipt can record a success that measured nothing: exp-122's rust stage ran while the
    laptop was in clamshell sleep, so its attempts' times (and the local rung's failure) are
    harness artefacts. ``invalid_stages: {rust: "<reason>"}`` keeps the receipt intact as the
    record of what happened while keeping its routes out of optimal.json.
    """
    return set((_cfg(exp_dir).get("invalid_stages") or {}).keys())


def _task_label(exp_dir: Path, recorded: str | None) -> str | None:
    """The task an experiment's develop results belong to.

    ``develop.yaml`` wins over the task name recorded in ``develop.json``, because a task can be
    relabelled after its results land: when plausibility-from-docs moved to the v0.1.0 docs
    (2026-12-17), exp-109/110's develop.yaml became ``plausibility-prerelease`` while their
    develop.json still records the name the task had when they ran.
    """
    return _cfg(exp_dir).get("task") or recorded


def _repair_chain(stage: dict, attempt: dict) -> list[dict]:
    """The winning attempt plus every attempt it repaired, oldest first (ADR-327 decision 5).

    A pass that BUILT ON an earlier failed attempt is not a cold pass at that rung: the route
    a consumer can reproduce is the whole chain, so its cost and time are the chain's.
    """
    by_rung = {a["rung"]["id"]: a for a in stage.get("attempts", []) if not a.get("error")}
    chain, cur, seen = [attempt], attempt, set()
    while (src := (cur.get("retort") or {}).get("repair_of")) and src in by_rung and src not in seen:
        seen.add(src)
        cur = by_rung[src]
        chain.insert(0, cur)
    return chain


def _entry(exp: str, stage: dict, attempt: dict) -> dict[str, Any]:
    rung = attempt["rung"]
    effort = rung.get("effort") or "default"
    local = rung.get("agent") == "hermes-local"
    tried = [a["rung"]["id"] for a in stage.get("attempts", [])]
    chain = _repair_chain(stage, attempt)
    repaired = [a["rung"]["id"] for a in chain[:-1]]
    paid = [a for a in chain if a["rung"].get("agent") != "hermes-local"]
    out = {
        "stack": f"{rung['model']} ({rung.get('agent')}, {effort})" + (", $0 local" if local else "")
                 + (f", repairing {' then '.join(repaired)}" if repaired else ""),
        "models": sorted({a["rung"]["model"] for a in chain}),
        "effort": effort,
        "cost": sum(float(a.get("cost") or 0.0) for a in paid),
        "pass": 1.0,
        "n": 1,
        "minutes": round(sum((a.get("retort") or {}).get("duration_s") or 0 for a in chain) / 60, 1),
        "kind": "local" if local else "cloud",
        "scope": f"stage {stage['name']}: " + ", ".join(stage.get("requirements") or []),
        "source": f"metaharness develop ({exp}), rung {tried.index(rung['id']) + 1} of the climb",
        "climb": tried,
    }
    if repaired:
        out["repair_chain"] = [a["rung"]["id"] for a in chain]
    return out


def develop_routes(experiments_root: Path) -> dict[str, dict[str, dict]]:
    """{task: {language: {cloud, local, candidates, scope, source}}} from every develop.json."""
    best: dict[tuple[str, str], list[dict]] = {}
    for receipt in sorted(experiments_root.glob("*/experiment-*/develop.json")):
        try:
            rec = json.loads(receipt.read_text())
        except (OSError, ValueError):
            continue
        task = _task_label(receipt.parent, rec.get("task"))
        invalid = _invalid_stages(receipt.parent)
        for st in rec.get("stages") or []:
            if st.get("name") in invalid:
                continue
            if st.get("skipped") or st.get("termination") != "success" or not st.get("winner"):
                continue
            win = next((a for a in st["attempts"] if a["rung"]["id"] == st["winner"]["id"] and a.get("success")), None)
            if win is None or not st.get("language"):
                continue
            best.setdefault((task, st["language"]), []).append(_entry(receipt.parent.name, st, win))
    out: dict[str, dict[str, dict]] = {}
    for (task, lang), entries in sorted(best.items()):
        entries.sort(key=lambda e: e["cost"])
        cell: dict[str, Any] = {"candidates": entries, "scope": entries[0]["scope"],
                                "source": entries[0]["source"]}
        for kind in ("cloud", "local"):
            cell[kind] = next((e for e in entries if e["kind"] == kind), None)
        out.setdefault(task, {})[lang] = cell
    return out


def merge(routes: dict[str, dict], learned: dict[str, dict]) -> list[str]:
    """Add learned cells that master.db has no route for; return the 'task/lang' keys added."""
    added = []
    for task, cells in learned.items():
        for lang, cell in cells.items():
            if lang in routes.get(task, {}):
                continue
            routes.setdefault(task, {})[lang] = cell
            added.append(f"{task}/{lang}")
    return added
