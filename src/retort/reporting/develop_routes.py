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


def _entry(exp: str, stage: dict, attempt: dict) -> dict[str, Any]:
    rung = attempt["rung"]
    effort = rung.get("effort") or "default"
    local = rung.get("agent") == "hermes-local"
    detail = attempt.get("retort") or {}
    tried = [a["rung"]["id"] for a in stage.get("attempts", [])]
    return {
        "stack": f"{rung['model']} ({rung.get('agent')}, {effort})" + (", $0 local" if local else ""),
        "models": [rung["model"]],
        "effort": effort,
        "cost": 0.0 if local else float(attempt.get("cost") or 0.0),
        "pass": 1.0,
        "n": 1,
        "minutes": round((detail.get("duration_s") or 0) / 60, 1),
        "kind": "local" if local else "cloud",
        "scope": f"stage {stage['name']}: " + ", ".join(stage.get("requirements") or []),
        "source": f"metaharness develop ({exp}), rung {tried.index(rung['id']) + 1} of the climb",
        "climb": tried,
    }


def develop_routes(experiments_root: Path) -> dict[str, dict[str, dict]]:
    """{task: {language: {cloud, local, candidates, scope, source}}} from every develop.json."""
    best: dict[tuple[str, str], list[dict]] = {}
    for receipt in sorted(experiments_root.glob("*/experiment-*/develop.json")):
        try:
            rec = json.loads(receipt.read_text())
        except (OSError, ValueError):
            continue
        task = rec.get("task")
        for st in rec.get("stages") or []:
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
