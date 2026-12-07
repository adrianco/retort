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

The translation (optimal.json -> ``metaharness-routing-dataset@1``) and the **decision**
both live in the ``retort-route`` package (``packages/retort-route``), which other repos use
on their own; this module calls its CLI and adds only retort's execution mapping. Its
receipt (every candidate's prediction and cost, plus the optimal.json it was trained on)
is written next to the design.
"""
from __future__ import annotations

import csv
import json
import shutil
import subprocess
from dataclasses import dataclass
from pathlib import Path
from typing import Any

from retort import metaharness_config

REPO = Path(__file__).resolve().parents[2]
PACKAGE = REPO / "packages" / "retort-route"
CLI = PACKAGE / "bin" / "retort-route.mjs"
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
    """Read a local optimal.json (default: this checkout's) -- used for the feed comparison."""
    p = Path(path) if path else OPTIMAL_JSON
    try:
        feed = json.loads(p.read_bytes())
    except (OSError, ValueError) as exc:
        raise RoutingError(f"cannot read routing feed {p}: {exc}") from exc
    if not isinstance(feed.get("routes"), dict):
        raise RoutingError(f"{p} has no `routes` -- regenerate it with "
                           "`retort report optimal --routing-json optimal.json`")
    return feed


def _entries(cell: dict | None):
    """(kind, record) pairs of a routes cell; tolerates the older flat shape."""
    if not cell:
        return []
    if "cloud" in cell or "local" in cell:
        return [(k, cell[k]) for k in ("local", "cloud") if cell.get(k)]
    return [("cloud", cell)]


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


def _feed_args(feed: Path | str | list | None, spec: dict[str, Any]) -> list[str]:
    """``--feed`` arguments: explicit feed(s), else config ``routing_agent.feed``, else
    none (the package then discovers: $RETORT_OPTIMAL_JSON, the repo's optimal.json,
    the published feed). Relative paths resolve against the repo root."""
    feeds = feed if feed is not None else spec.get("feed")
    if feeds is None:
        return []
    out = []
    for f in ([feeds] if isinstance(feeds, (str, Path)) else feeds):
        f = str(f)
        if f != "published" and not f.startswith(("http://", "https://")) and not Path(f).is_absolute():
            f = str(REPO / f)
        out += ["--feed", f]
    return out


def call_package(feed_args: list[str], task: str, languages: list[str] | None,
                 spec: dict[str, Any], node: str = "node") -> dict[str, Any]:
    """Run retort-route (translator + @metaharness/router) and return its JSON."""
    if not (PACKAGE / "node_modules" / "@metaharness" / "router").exists():
        raise RoutingError(f"retort-route's dependencies are not installed: run `npm ci` in {PACKAGE}")
    if shutil.which(node) is None:
        raise RoutingError(f"node runtime {node!r} not found")
    cmd = [node, str(CLI), "route", "--json", "--task", task, *feed_args,
           "--k", str(int(spec.get("k", 1))), "--bar", str(float(spec.get("quality_bar", 1.0)))]
    for lang in languages or []:
        cmd += ["--language", lang]
    # Evidence / time filters (routing_agent.min_n, .max_minutes): opt-in, see retort-route.
    if spec.get("min_n"):
        cmd += ["--min-n", str(int(spec["min_n"]))]
    if spec.get("max_minutes"):
        cmd += ["--max-minutes", str(float(spec["max_minutes"]))]
    # cwd = repo root, so discovery finds this checkout's optimal.json first.
    proc = subprocess.run(cmd, capture_output=True, text=True, timeout=180, cwd=REPO)
    if proc.returncode != 0:
        raise RoutingError(f"retort-route failed: {proc.stderr.strip()[:2000]}")
    return json.loads(proc.stdout)


def route(feed: Path | str | list | None, task: str, languages: list[str] | None = None,
          spec: dict[str, Any] | None = None) -> dict[str, Any]:
    """Route every language of ``task``; returns the receipt (see ROUTES_FILE).

    ``feed``: a path/URL, a list of them (merged, earlier wins), or None for the config's
    ``routing_agent.feed`` / discovery (see ``_feed_args``).
    """
    spec = spec or load_spec()
    result = call_package(_feed_args(feed, spec), task, languages, spec)
    cells = []
    for r in result["routes"]:
        c = Candidate(r["candidate"], r["stack"], r["kind"], tuple(r["models"]), r["effort"])
        cells.append({
            "language": r["language"],
            "candidate": c.id, "stack": c.stack, "kind": c.kind, "effort": c.effort,
            **execution(c, spec),
            "predicted_quality": r["predictedQuality"], "met_bar": r["metBar"],
            "router_cost": r["cost"],
            "evidence": r["evidence"],
            "considered": r["considered"],
        })
    receipt = {
        "task": task,
        "router": {**result["router"], "via": "retort-route (packages/retort-route)"},
        "trained_on": result["trained_on"],
        "settings": {"k": result["router"]["k"], "quality_bar": result["router"]["qualityBar"],
                     "embedding": "one-hot(language)",
                     "languages": [c["language"] for c in cells],
                     "cost": "candidate's mean optimal.json cost (USD/run) over its routed cells"},
        "cells": cells,
    }
    src = result["trained_on"]
    if isinstance(src, dict) and not str(src["source"]).startswith(("http://", "https://")):
        receipt["differs_from_feed"] = differs_from_feed(load_feed(src["source"]), task, cells)
    return receipt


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
