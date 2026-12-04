"""Metaharness as retort's ROUTING AGENT: pick the stack for every language cell.

For each (task, language) cell of an experiment, ``@metaharness/router`` (ruvnet's
cost-optimal router, k-NN over labelled examples) chooses which stack runs it: a local
Hermes model or a frontier model at a particular effort level. retort then executes the
routed design unchanged, so a routed run gets every preflight, scorer and provenance
record a hand-designed run gets.

**The router's only source of results is ``optimal.json``** — the routing feed
``retort report optimal --routing-json`` publishes for other tools. Nothing measured is
hard-wired here or in ``config/metaharness.yaml``: regenerate optimal.json and the routes
follow. That closes the loop the docs describe (retort measures -> optimal.json ->
metaharness routes -> the routed runs land in master.db -> optimal.json again).

How optimal.json becomes the router's training set:

* **Candidates** — every (stack, effort) that appears as a ``cloud`` or ``local`` route
  of the task in ``routes``. The router therefore picks model AND effort.
* **Labelled examples** — one per (candidate, language): ``quality`` = that cell's
  ``pass`` where the candidate IS the cell's route, else an explicit ``0``. optimal.json
  lists only the stacks that cleared the bar in each cell, so "not listed" means "not
  shown to qualify", and the explicit zero stops a k-NN from borrowing another
  language's result and routing an untested model there.
* **Cost** — the candidate's mean ``cost`` (USD/run) over the cells it is routed in.
  ``Router`` takes ONE cost per candidate, so a router is built per task. Local stacks
  are ``$0`` in optimal.json already.
* **Embedding** — one-hot over the task's languages; with ``k=1`` the nearest example
  is the language's own cell.

What config/metaharness.yaml supplies is *execution only*: which retort agent runs a
model family, and which serving preset a local model id loads.

The **decision** is made in Node by the real library (``scripts/metaharness-router/
route.mjs``), never re-implemented here. Its receipt (every candidate's prediction and
cost, plus the optimal.json it was trained on) is written next to the design.
"""
from __future__ import annotations

import csv
import hashlib
import json
import shutil
import subprocess
from dataclasses import dataclass
from pathlib import Path
from typing import Any

from retort import metaharness_config

REPO = Path(__file__).resolve().parents[2]
BRIDGE = REPO / "scripts" / "metaharness-router" / "route.mjs"
OPTIMAL_JSON = REPO / "optimal.json"
ROUTES_FILE = "metaharness-routes.json"


class RoutingError(RuntimeError):
    pass


@dataclass(frozen=True)
class Candidate:
    """One routable option from optimal.json: a stack at one effort level."""

    id: str
    stack: str
    kind: str          # "local" | "cloud"
    models: tuple[str, ...]
    effort: str


def load_spec(cfg: dict[str, Any] | None = None) -> dict[str, Any]:
    cfg = cfg or metaharness_config.load()
    spec = cfg.get("routing_agent")
    if not spec or not spec.get("agents"):
        raise RoutingError("config/metaharness.yaml has no routing_agent.agents")
    return spec


def load_feed(path: Path | str | None = None) -> dict[str, Any]:
    p = Path(path) if path else OPTIMAL_JSON
    try:
        raw = p.read_bytes()
        feed = json.loads(raw)
    except (OSError, ValueError) as exc:
        raise RoutingError(f"cannot read routing feed {p}: {exc}") from exc
    if not isinstance(feed.get("routes"), dict):
        raise RoutingError(f"{p} has no `routes` -- regenerate it with "
                           "`retort report optimal --routing-json optimal.json`")
    feed["_source"] = {"path": str(p), "sha256": hashlib.sha256(raw).hexdigest(),
                       "generated_at": feed.get("generated_at"),
                       "master_db_runs": feed.get("master_db_runs")}
    return feed


def candidates(feed: dict[str, Any], task: str) -> dict[str, Candidate]:
    """Every (stack, effort) that optimal.json routes some language of ``task`` to."""
    out: dict[str, Candidate] = {}
    for cell in (feed["routes"].get(task) or {}).values():
        for kind, rec in _entries(cell):
            cid = f"{rec['stack']}@{rec.get('effort') or 'default'}"
            out.setdefault(cid, Candidate(cid, rec["stack"], kind,
                                          tuple(rec.get("models") or ()),
                                          rec.get("effort") or "default"))
    return out


def _entries(cell: dict | None):
    """(kind, record) pairs of a routes cell; tolerates the older flat shape."""
    if not cell:
        return []
    if "cloud" in cell or "local" in cell:
        return [(k, cell[k]) for k in ("local", "cloud") if cell.get(k)]
    return [("cloud", cell)]


def training_problem(feed: dict[str, Any], task: str, languages: list[str],
                     spec: dict[str, Any]) -> tuple[dict[str, Any], dict[str, Candidate], dict]:
    """The router's inputs for one task, built from optimal.json only."""
    routes = feed["routes"].get(task)
    if routes is None:
        raise RoutingError(f"optimal.json has no routes for task {task!r} "
                           f"(has: {sorted(feed['routes'])})")
    cands = candidates(feed, task)
    evidence: dict[tuple[str, str], dict] = {}
    for lang in languages:
        for kind, rec in _entries(routes.get(lang)):
            cid = f"{rec['stack']}@{rec.get('effort') or 'default'}"
            evidence[(cid, lang)] = {"n": rec.get("n"), "pass": rec.get("pass"),
                                     "cost": rec.get("cost")}
    router_cands = []
    for cid in cands:
        examples, costs = [], []
        for i, lang in enumerate(languages):
            ev = evidence.get((cid, lang))
            examples.append({"embedding": one_hot(i, len(languages)),
                             "quality": float(ev["pass"]) if ev else 0.0})
            if ev and ev["cost"] is not None:
                costs.append(float(ev["cost"]))
        if not costs:
            continue   # routed only in languages outside this experiment
        router_cands.append({"id": cid, "costPerMTok": sum(costs) / len(costs),
                             "examples": examples})
    problem = {"k": int(spec.get("k", 1)), "qualityBar": float(spec.get("quality_bar", 1.0)),
               "candidates": router_cands}
    return problem, cands, evidence


def one_hot(i: int, n: int) -> list[float]:
    v = [0.0] * n
    v[i] = 1.0
    return v


def execution(c: Candidate, spec: dict[str, Any]) -> dict[str, str]:
    """How retort runs a candidate: agent, model id, serving preset (config, not results)."""
    if not c.models:
        raise RoutingError(f"optimal.json gives no model id for {c.stack!r}; "
                           "add `models` to its FEATURED_STACKS entry")
    model = c.models[0]
    for rule in spec["agents"]:
        if model.startswith(rule["prefix"]):
            agent = rule["agent"]
            break
    else:
        raise RoutingError(f"no routing_agent.agents rule matches model {model!r}")
    preset = "none"
    if c.kind == "local":
        preset = (spec.get("local_presets") or {}).get(model, "")
        if not preset:
            raise RoutingError(f"local model {model!r} has no routing_agent.local_presets entry")
    return {"agent": agent, "model": model, "preset": preset}


def call_router(payload: dict[str, Any], node: str = "node") -> dict[str, Any]:
    """Run the routing decision in metaharness's own library."""
    if not (BRIDGE.parent / "node_modules" / "@metaharness" / "router").exists():
        raise RoutingError(
            f"@metaharness/router is not installed: run `npm ci` in {BRIDGE.parent}")
    if shutil.which(node) is None:
        raise RoutingError(f"node runtime {node!r} not found")
    proc = subprocess.run([node, str(BRIDGE)], input=json.dumps(payload),
                          capture_output=True, text=True, timeout=120)
    if proc.returncode != 0:
        raise RoutingError(f"metaharness router failed: {proc.stderr.strip()[:2000]}")
    return json.loads(proc.stdout)


def route(feed: dict[str, Any], task: str, languages: list[str] | None = None,
          spec: dict[str, Any] | None = None) -> dict[str, Any]:
    """Route every language of ``task``; returns the receipt (see ROUTES_FILE)."""
    spec = spec or load_spec()
    languages = languages or sorted(feed["routes"].get(task) or {})
    problem, cands, evidence = training_problem(feed, task, languages, spec)
    if not problem["candidates"]:
        raise RoutingError(f"optimal.json routes nothing for task {task!r}")
    queries = [{"task": task, "language": lang,
                "embedding": one_hot(i, len(languages))} for i, lang in enumerate(languages)]
    result = call_router({"routers": {task: problem}, "queries": queries})
    cells = []
    for r in result["routes"]:
        pick = r["pick"]
        c = cands[pick["id"]]
        cells.append({
            "language": r["language"],
            "candidate": c.id, "stack": c.stack, "kind": c.kind, "effort": c.effort,
            **execution(c, spec),
            "predicted_quality": pick["predictedQuality"], "met_bar": pick["metBar"],
            "router_cost": pick["costPerMTok"],
            "evidence": evidence.get((c.id, r["language"])),
            "considered": sorted(
                ({**p, "evidence": evidence.get((p["id"], r["language"]))}
                 for p in r["predictions"]),
                key=lambda p: p["cost"]),
        })
    return {
        "task": task,
        "router": result["router"],
        "trained_on": feed["_source"],
        "settings": {"k": problem["k"], "quality_bar": problem["qualityBar"],
                     "embedding": "one-hot(language)", "languages": languages,
                     "cost": "candidate's mean optimal.json cost (USD/run) over its routed cells"},
        "cells": cells,
        "differs_from_feed": differs_from_feed(feed, task, cells),
    }


def differs_from_feed(feed: dict[str, Any], task: str, cells: list[dict]) -> list[dict]:
    """Cells where the router's pick is not optimal.json's own cheapest entry.

    The source of a difference is the Router's ONE-cost-per-candidate model: a candidate
    that is cheap on average can beat one that is cheaper in this particular cell.
    Reported, not suppressed.
    """
    out = []
    for c in cells:
        entries = [rec for _, rec in _entries(feed["routes"][task].get(c["language"]))]
        if not entries:
            continue
        best = min(entries, key=lambda r: r.get("cost") or 0.0)
        best_id = f"{best['stack']}@{best.get('effort') or 'default'}"
        if best_id != c["candidate"]:
            out.append({"language": c["language"], "metaharness": c["candidate"],
                        "optimal_json_cheapest": best_id})
    return out


def write_design(receipt: dict[str, Any], out_csv: Path, prompt: str = "neutral") -> Path:
    """Write the routed design matrix ``retort run --design`` executes."""
    cols = ["run", "language", "agent", "prompt", "model", "effort", "stack"]
    with out_csv.open("w", newline="") as fh:
        w = csv.writer(fh)
        w.writerow(cols)
        for i, c in enumerate(receipt["cells"]):
            w.writerow([i, c["language"], c["agent"], prompt, c["model"], c["effort"], c["preset"]])
    return out_csv
