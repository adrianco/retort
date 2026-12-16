"""Metaharness DEVELOP: metaharness drives a development task in stages, and learns.

``retort metaharness ramp`` climbs one ladder for a whole task from a fresh workspace each
time, so it measures stacks. ``develop`` uses the same pieces to get work done.
``@metaharness/router``'s ``develop()`` (ADR-326/327/328, ruvnet/metaharness#588) is the
driver. This module supplies everything retort-specific:

* **Stages.** ``develop.yaml`` splits the task into stages, for example rust (R1-R22), go
  (R23-R25) and lean (R34). Each stage has its own requirement subset, ladder and prompt
  (``prompts/stage-<name>.md``). A stage can continue from an earlier stage's best work
  (``retort run --seed-from``).
* **Ladders.** Every model is tried at each of its efforts (default low, then medium)
  before the next model. A model with no effort dial (a local Hermes stack) gets one rung.
* **Priors.** ``priors.from_optimal_json`` seeds the memory with that optimal.json task's
  routes, for example rest-api-crud's ``go`` cell, which routes to the local Qwen3-Coder-Next
  under Hermes. Recall then finds ``rest-api-crud:go`` as a problem similar to
  ``plausibility-from-docs:go``, and the router's ``similarStart`` starts the Go stage on
  that rung. A language with no route, such as Lean, matches nothing and climbs cold.
* **Attempts.** ``run_attempt`` runs one stage at one rung as an ordinary sub-experiment
  (``stages/<stage>/a<N>-<rung>/``) with ``retort run --no-second-chance``, so the run gets
  every preflight, gate, judge and provenance record. Repair is metaharness's job, not
  retort's default second chance. The stage verdict is the judge's ``findings.jsonl``
  restricted to the stage's requirements: met only if none of them is missing or partial.
* **Feedback and repair** (ADR-327 decision 5). The router hands every attempt the
  distinct diagnoses of earlier failures at the stage, from this climb and from memory, and
  this climb's best failed attempt. ``run_attempt`` appends the diagnoses to the attempt's
  stage prompt. With ``repair: true`` (the default), it builds on the best failed attempt's
  code instead of the stage's starting point, and lists that attempt's judge findings
  (evidence and suggested fix) for the agent to fix. A crashed attempt (score 0) is never
  repaired from. exp-109 ran without this: five Go rungs failed the same R25 clause, each
  one unaware of the others.
* **Memory.** Every attempt, failures included, goes into Darwin's ``SimMemory``
  (``develop-sim.json`` in the experiment directory) through ``simExperience()``. The next
  develop run, or the next task with a matching stage, starts where the last success was.

The Node half is ``packages/retort-route/bin/retort-develop.mjs``. ``develop()`` calls back
into ``retort metaharness attempt`` once per attempt.
"""
from __future__ import annotations

import csv
import json
import re
import shutil
import subprocess
import sys
from pathlib import Path
from typing import Any

import yaml

from retort import metaharness_ramp as mr

DEVELOP_FILE = "develop.yaml"
RESOLVED_FILE = "develop.resolved.json"
RECEIPT_FILE = "develop.json"
MEMORY_FILE = "develop-sim.json"
_COPIES = ("stacks.yaml", "prompts")
REPO = Path(__file__).resolve().parents[2]
BRIDGE = REPO / "packages" / "retort-route" / "bin" / "retort-develop.mjs"


class DevelopError(RuntimeError):
    pass


def rung_id(agent: str, model: str, effort: str | None) -> str:
    """Same id scheme as @metaharness/router's rungId()."""
    return f"{agent}:{model}" + (f"@{effort}" if effort else "")


def _expand_requirements(spec: list[str]) -> list[str]:
    """``["R1-R22", "R34"]`` -> ``["R1", ..., "R22", "R34"]``."""
    out: list[str] = []
    for item in spec:
        m = re.fullmatch(r"R(\d+)\s*-\s*R(\d+)", str(item).strip())
        if m:
            out += [f"R{i}" for i in range(int(m.group(1)), int(m.group(2)) + 1)]
        else:
            out.append(str(item).strip())
    return out


def ladder_for(models: dict[str, dict], names: list[str], default_efforts: list[str]) -> list[dict]:
    """Rungs for a stage: each named model at each of its efforts, models in the order given."""
    rungs = []
    for name in names:
        if name not in models:
            raise DevelopError(f"ladder names unknown model {name!r} (define it under models:)")
        m = models[name]
        efforts = m.get("efforts", default_efforts)
        cost = m.get("cost", 0)
        for effort in (efforts or [None]):
            c = cost if isinstance(cost, (int, float)) else (cost or {}).get(effort, 0)
            rungs.append({
                "id": rung_id(m["agent"], m["model"], effort), "agent": m["agent"],
                "model": m["model"], **({"effort": effort} if effort else {}),
                "stack": m.get("stack", "none"), "cost": float(c),
            })
    return rungs


def _route_rung(entry: dict, routing: dict, models: dict[str, dict]) -> str | None:
    """The ladder rung id an optimal.json route corresponds to, or None if not on any ladder."""
    model = (entry.get("models") or [None])[0]
    if not model:
        return None
    for m in models.values():
        if m["model"] == model:
            effort = entry.get("effort")
            if not m.get("efforts", ["x"]):          # no effort dial: one rung
                return rung_id(m["agent"], model, None)
            return rung_id(m["agent"], model, None if effort == "default" else effort)
    agent = next((a["agent"] for a in routing.get("agents", []) if model.startswith(a["prefix"])), None)
    return rung_id(agent, model, None if entry.get("effort") == "default" else entry.get("effort")) if agent else None


def priors_from_optimal(optimal: dict, task: str, models: dict[str, dict], routing: dict) -> list[dict]:
    """One remembered success per (language, route) of ``task`` in optimal.json."""
    out = []
    for lang, cell in sorted((optimal.get("routes", {}).get(task) or {}).items()):
        for kind in ("local", "cloud"):
            e = (cell or {}).get(kind)
            if not e:
                continue
            rid = _route_rung(e, routing, models)
            if rid is None:
                continue
            out.append({
                "problemKey": f"{task}:{lang}", "rungId": rid, "success": True,
                "score": float(e.get("pass", 1.0)),
                "diagnosis": (f"optimal.json {kind} route for {task} {lang}: {e.get('stack')} "
                              f"pass {e.get('pass')} n={e.get('n')} ${e.get('cost', 0):.3f}/run"),
                "evidenceIds": [f"optimal.json:{optimal.get('generated_at', '?')}"],
            })
    return out


def resolve(exp_dir: Path, optimal_path: Path | None = None) -> dict[str, Any]:
    """develop.yaml -> the plan the Node bridge runs (written as develop.resolved.json)."""
    try:
        raw = yaml.safe_load((exp_dir / DEVELOP_FILE).read_text()) or {}
    except OSError as exc:
        raise DevelopError(f"cannot read {exp_dir / DEVELOP_FILE}: {exc}") from exc
    models = raw.get("models") or {}
    for name, m in models.items():
        if not m.get("agent") or not m.get("model"):
            raise DevelopError(f"model {name!r} needs agent and model")
    efforts = raw.get("efforts") or ["low", "medium"]
    stages, seen = [], set()
    for s in raw.get("stages") or []:
        name = str(s["name"])
        reqs = _expand_requirements(s.get("requirements") or [])
        if not reqs:
            raise DevelopError(f"stage {name!r} has no requirements")
        if not (exp_dir / "prompts" / f"stage-{name}.md").exists():
            raise DevelopError(f"stage {name!r} needs prompts/stage-{name}.md")
        dep = s.get("continue_from")
        if dep and dep not in seen:
            raise DevelopError(f"stage {name!r} continues from {dep!r}, which does not run before it")
        seed = s.get("seed_from")
        if seed and dep:
            raise DevelopError(f"stage {name!r}: seed_from and continue_from are exclusive")
        if seed:
            seed_path = (exp_dir / seed).resolve()
            if not seed_path.is_dir():
                raise DevelopError(f"stage {name!r}: seed_from {seed_path} is not a directory")
        stages.append({
            "name": name, "language": str(s.get("language", name)),
            "problemKey": f"{raw['task']}:{s.get('language', name)}",
            "requirements": reqs,
            "ladder": ladder_for(models, s.get("ladder") or list(models), s.get("efforts", efforts)),
            **({"dependsOn": dep, "seed": "best-failed"} if dep else {}),
            # An existing build to start from (e.g. an earlier experiment's archived run).
            **({"seedFrom": str(seed_path)} if seed else {}),
            **({"maxAttempts": int(s["max_attempts"])} if s.get("max_attempts") else {}),
            **({"maxCost": float(s["max_cost"])} if s.get("max_cost") else {}),
        })
        seen.add(name)
    if not stages:
        raise DevelopError(f"{exp_dir / DEVELOP_FILE}: no stages")
    via = str(raw.get("feedback_via", "prompt"))
    if via not in ("prompt", "agentdb"):
        raise DevelopError(f"feedback_via must be prompt or agentdb, not {via!r}")
    if via == "agentdb" and raw.get("tooling") != "agentdb":
        raise DevelopError("feedback_via: agentdb needs tooling: agentdb (the agents' read view of the store)")
    pri = raw.get("priors") or {}
    priors: list[dict] = []
    optimal_meta = None
    if pri.get("from_optimal_json"):
        from retort import metaharness_config
        optimal_path = optimal_path or REPO / "optimal.json"
        optimal = json.loads(optimal_path.read_text())
        routing = (metaharness_config.load().get("routing_agent") or {})
        priors = priors_from_optimal(optimal, str(pri["from_optimal_json"]), models, routing)
        optimal_meta = {"path": str(optimal_path), "generated_at": optimal.get("generated_at"),
                        "master_db_runs": optimal.get("master_db_runs"),
                        "task": pri["from_optimal_json"]}
    return {
        "task": raw["task"], "cell_language": raw.get("cell_language", "rust"),
        "tooling": raw.get("tooling", "none"), "budget": raw.get("budget_usd"),
        "repair": bool(raw.get("repair", True)),
        "feedback_limit": int(raw.get("feedback_limit", 5)),
        "feedback_via": via,
        # Per-model prompt text (e.g. inviting a local model's agent to delegate sub-tasks).
        "prompt_extra": {m["model"]: str(m["prompt_extra"]) for m in models.values()
                         if m.get("prompt_extra")},
        "policy": {"similarStart": bool(pri.get("similar_start", True)),
                   "skipAfterFailures": int(raw.get("skip_after_failures", 1))},
        "memory": str(exp_dir / MEMORY_FILE),
        "scope": {"ownerId": "retort", "repoId": "retort", "benchmarkId": "retort-develop",
                  "harnessVersion": "retort-develop-1"},
        "priors": priors, "optimal_json": optimal_meta, "stages": stages,
        "exp_dir": str(exp_dir),
        "attempt_cmd": [str(Path(sys.executable).with_name("retort")), "metaharness", "attempt",
                        "--dir", str(exp_dir)],
    }


# ---------------------------------------------------------------------------------------
# One attempt = one sub-experiment
# ---------------------------------------------------------------------------------------

def attempt_dir_name(index: int, rung: dict) -> str:
    slug = re.sub(r"[^A-Za-z0-9.]+", "-", f"{rung['model'].split('/')[-1]}-{rung.get('effort', 'default')}")
    return f"a{index}-{slug.strip('-').lower()}"


def _run_config(plan: dict, stage: dict, rung: dict) -> dict[str, str]:
    cfg = {"language": plan["cell_language"], "agent": rung["agent"],
           "prompt": f"stage-{stage['name']}", "model": rung["model"],
           "effort": rung.get("effort", "default"), "stack": rung.get("stack", "none")}
    if plan.get("tooling", "none") != "none":
        cfg["tooling"] = plan["tooling"]
    return cfg


def prepare_attempt(exp_dir: Path, plan: dict, stage: dict, rung: dict, index: int) -> Path:
    d = exp_dir / "stages" / stage["name"] / attempt_dir_name(index, rung)
    if d.exists():
        raise DevelopError(f"{d} exists: an attempt directory is never reused")
    d.mkdir(parents=True)
    ws = yaml.safe_load((exp_dir / "workspace.yaml").read_text()) or {}
    exp = ws.setdefault("experiment", {})
    exp["name"] = f"{exp.get('name') or exp_dir.name}-{stage['name']}-a{index}"
    header = (f"# GENERATED by `retort metaharness attempt` from ../../../workspace.yaml: stage "
              f"{stage['name']} attempt {index}, {rung['id']}. Edit the parent, not this copy.\n")
    (d / "workspace.yaml").write_text(header + yaml.safe_dump(ws, sort_keys=False))
    for name in _COPIES:
        src = exp_dir / name
        if src.is_dir():
            shutil.copytree(src, d / name, dirs_exist_ok=True)
        elif src.is_file():
            shutil.copy2(src, d / name)
    cfg = _run_config(plan, stage, rung)
    cols = ["run", *cfg]
    with (d / "design.csv").open("w", newline="") as fh:
        w = csv.writer(fh)
        w.writerow(cols)
        w.writerow([0, *cfg.values()])
    return d


def _rep_dir(attempt_dir: Path) -> Path | None:
    hits = sorted(attempt_dir.glob("runs/**/rep1"), key=lambda p: len(p.parts)) or \
        sorted(attempt_dir.glob("runs/**/rep1-failed"), key=lambda p: len(p.parts))
    return hits[0] if hits else None


def stage_verdict(rep_dir: Path | None, requirements: list[str]) -> dict[str, Any]:
    """Met only if the judge ran and none of the stage's requirements is missing/partial."""
    if rep_dir is None or not (rep_dir / "findings.jsonl").exists():
        return {"judged": False, "unmet": requirements, "notes": ["no judge findings for this attempt"]}
    unmet, notes = [], []
    for line in (rep_dir / "findings.jsonl").read_text().splitlines():
        try:
            f = json.loads(line)
        except ValueError:
            continue
        if "requirement" in str(f.get("kind", "")) and f.get("id") in requirements:
            unmet.append(f["id"])
            kind = str(f.get("kind", "")).replace("requirement_", "")
            fix = str(f.get("suggestion") or "").strip()
            notes.append(f"{f['id']} {kind}: {str(f.get('title', ''))[:160]}"
                         + (f" (fix: {fix[:400]})" if fix else ""))
    return {"judged": True, "unmet": sorted(set(unmet), key=lambda r: int(r[1:]) if r[1:].isdigit() else 0),
            "notes": notes}


def _stage_findings(rep_dir: Path, requirements: list[str]) -> list[dict]:
    """The judge's findings on ``requirements`` from an earlier attempt's findings.jsonl."""
    out = []
    try:
        lines = (Path(rep_dir) / "findings.jsonl").read_text().splitlines()
    except OSError:
        return out
    for line in lines:
        try:
            f = json.loads(line)
        except ValueError:
            continue
        if "requirement" in str(f.get("kind", "")) and f.get("id") in requirements:
            out.append(f)
    return out


def feedback_section(stage: dict, feedback: list[dict] | None, repair_of: dict | None) -> str:
    """Prompt text telling an attempt what earlier attempts at this stage missed.

    The notes are the judge's findings, so they are presented as evidence to check against
    the code and the design documents, not as instructions that override them.
    """
    parts: list[str] = []
    n = len(stage["requirements"])
    if repair_of:
        met = round(float(repair_of.get("score", 0)) * n)
        parts += ["", "## REPAIR: build on the best earlier attempt at this stage", "",
                  f"The code in this directory is the best earlier attempt at this stage "
                  f"({repair_of.get('rung', {}).get('id', '?')}). An independent judge found it "
                  f"met {met} of this stage's {n} requirements. Keep what works. Fix what the "
                  f"judge found missing, and check each fix against the design documents:"]
        found = _stage_findings(Path(repair_of["result"]), stage["requirements"]) \
            if repair_of.get("result") else []
        for f in found:
            kind = str(f.get("kind", "")).replace("requirement_", "")
            parts.append(f"- **{f.get('id')} ({kind})**: {f.get('title', '')}")
            if f.get("evidence"):
                parts.append(f"  - evidence: {str(f['evidence'])[:800]}")
            if f.get("suggestion"):
                parts.append(f"  - suggested fix: {str(f['suggestion'])[:800]}")
        if not found:
            parts.append(f"- {str(repair_of.get('diagnosis', ''))[:1500]}")
    notes = [x for x in (feedback or []) if x.get("diagnosis")]
    if notes:
        parts += ["", "## What earlier attempts at this stage missed", "",
                  "An independent judge checked these earlier attempts. Do not repeat their misses:"]
        for x in notes:
            src = "this run" if x.get("source") == "this-climb" else "an earlier run"
            parts.append(f"- [{x.get('rungId', '?')}, {src}] {' '.join(str(x['diagnosis']).split())[:1500]}")
    return ("\n".join(parts) + "\n") if parts else ""


AGENTDB_FILE = "agentdb.db"
AGENTDB_WRITER = REPO / "packages" / "retort-route" / "bin" / "agentdb-record.mjs"


def attempt_env(exp_dir: Path, plan: dict) -> dict[str, str] | None:
    """The `retort run` environment: agentdb mode points the agent's server at the shared store."""
    if plan.get("feedback_via") != "agentdb":
        return None
    import os
    return {**os.environ, "RETORT_AGENTDB_PATH": str(exp_dir / AGENTDB_FILE)}


def agentdb_pointer(stage: dict, plan: dict, repair_of: dict | None) -> str:
    """The `feedback_via: agentdb` prompt section: WHERE the feedback is, never what it says."""
    parts = ["", "## Earlier attempts at this stage", ""]
    if repair_of:
        parts.append("The code in this directory is the best earlier attempt at this stage. "
                     "An independent judge found it did not meet every requirement of this stage. "
                     "Keep what works and fix what is missing.")
    parts.append(f"An independent judge's findings on every earlier attempt are in your agentdb "
                 f"memory, as episodes whose task starts \"{plan['task']} stage {stage['name']}\". "
                 f"Search it, then read each relevant episode in full with agentdb_get, before you "
                 f"change code. Check each finding against the code and the design documents.")
    return "\n".join(parts) + "\n"


def agentdb_episode(exp_dir: Path, plan: dict, stage: dict, rung: dict, index: int,
                    result: dict) -> dict:
    """What `feedback_via: agentdb` stores for one judged attempt: the judge's own findings."""
    found = _stage_findings(Path(result["result"]), stage["requirements"]) if result.get("result") else []
    lines = []
    for f in found:
        kind = str(f.get("kind", "")).replace("requirement_", "")
        lines.append(f"{f.get('id')} ({kind}): {f.get('title', '')}")
        if f.get("evidence"):
            lines.append(f"  evidence: {str(f['evidence'])[:1500]}")
        if f.get("suggestion"):
            lines.append(f"  suggested fix: {str(f['suggestion'])[:1500]}")
    unmet = (result.get("retort") or {}).get("unmet") or []
    verdict = "met every requirement" if result.get("success") else \
        ("unmet " + ", ".join(unmet) if unmet else result.get("diagnosis", "failed"))
    titles = "; ".join(str(f.get("title", "")) for f in found)
    return {
        "path": str(exp_dir / AGENTDB_FILE), "session_id": exp_dir.name,
        "task": f"{plan['task']} stage {stage['name']} attempt {index} ({rung['id']}): {verdict}. {titles}"[:1000],
        "critique": "\n".join(lines) or str(result.get("diagnosis", "")),
        "reward": float(result.get("score", 0.0)), "success": bool(result.get("success")),
    }


def _record_agentdb(episode: dict) -> None:
    r = subprocess.run(["node", str(AGENTDB_WRITER)], input=json.dumps(episode), text=True,
                       capture_output=True, timeout=300)
    if r.returncode != 0:
        raise DevelopError(f"agentdb-record failed: {r.stderr[-800:]}")


def run_attempt(exp_dir: Path, stage_name: str, rung: dict, index: int,
                seed_from: str | None = None, runner=None, *,
                feedback: list[dict] | None = None, repair_of: dict | None = None,
                recorder=None) -> dict[str, Any]:
    """Run one stage attempt and return the router's AttemptResult (plus retort detail)."""
    plan = json.loads((exp_dir / RESOLVED_FILE).read_text())
    stage = next((s for s in plan["stages"] if s["name"] == stage_name), None)
    if stage is None:
        raise DevelopError(f"unknown stage {stage_name!r}")
    d = prepare_attempt(exp_dir, plan, stage, rung, index)
    if repair_of and repair_of.get("result"):
        seed_from = repair_of["result"]
    via = plan.get("feedback_via", "prompt")
    if via == "agentdb":
        extra = agentdb_pointer(stage, plan, repair_of) if (feedback or repair_of) else ""
    else:
        extra = feedback_section(stage, feedback, repair_of)
    extra = (("\n" + plan["prompt_extra"][rung["model"]].rstrip() + "\n")
             if rung["model"] in (plan.get("prompt_extra") or {}) else "") + extra
    if extra:
        prompt = d / "prompts" / f"stage-{stage['name']}.md"
        prompt.write_text(prompt.read_text().rstrip("\n") + "\n" + extra)
    cmd = [str(Path(sys.executable).with_name("retort")), "run", "--phase", "screening",
           "--design", "design.csv", "--no-second-chance"]
    if seed_from:
        cmd += ["--seed-from", seed_from]
    env = attempt_env(exp_dir, plan)
    if runner is None:
        with (d / "run.log").open("a") as log:
            rc = subprocess.run(cmd, cwd=d, stdout=log, stderr=subprocess.STDOUT, env=env).returncode
    else:
        rc = runner(d, cmd)
    cell = mr.read_cell(d / "retort.db", _run_config(plan, stage, rung))
    rep = _rep_dir(d)
    detail = {"attempt_dir": str(d.relative_to(exp_dir)), "retort_exit": rc,
              "rep_dir": str(rep) if rep else None, "seed_from": seed_from,
              "repair_of": (repair_of or {}).get("rung", {}).get("id"),
              "feedback_notes": len(feedback or [])}
    if cell is None:
        # retort recorded nothing (usage limit, preflight refusal, interrupted): a harness
        # problem that says nothing about the rung. The bridge turns this into attempt_error.
        return {"harness_error": f"retort run exit {rc} recorded no cell; see {d / 'run.log'}", **detail}
    m = cell["metrics"]
    v = stage_verdict(rep, stage["requirements"])
    met = len(stage["requirements"]) - len(v["unmet"])
    crashed = cell["status"] == "crashed"
    success = bool(v["judged"] and not v["unmet"] and not crashed)
    if crashed:
        diag = f"agent did not complete ({(cell.get('error') or '?')[:200]})"
    elif not v["judged"]:
        diag = "no judge findings"
    elif v["unmet"]:
        diag = "unmet " + "; ".join(v["notes"])[:3500]
    else:
        diag = f"all {len(stage['requirements'])} stage requirements met"
    if repair_of:
        # ADR-327: a pass on top of earlier failed work is a repair, not a cold pass at this rung.
        diag = f"(repairing {(repair_of.get('rung') or {}).get('id', '?')}) {diag}"
    out = {
        "success": success, "score": met / len(stage["requirements"]) if v["judged"] else 0.0,
        "diagnosis": diag, "cost": float(m.get("_cost_usd") or 0.0),
        "evidenceIds": [f"{exp_dir.name}/{detail['attempt_dir']}", f"run_id:{cell['run_id']}"],
        "result": str(rep) if rep else None,
        "retort": {**detail, "status": cell["status"], "unmet": v["unmet"],
                   "requirement_coverage": m.get("requirement_coverage"),
                   "duration_s": m.get("_duration_seconds"), "turns": m.get("_turns"),
                   "tokens": m.get("_tokens")},
    }
    if via == "agentdb":
        (recorder or _record_agentdb)(agentdb_episode(exp_dir, plan, stage, rung, index, out))
    return out


def develop(exp_dir: Path, *, dry_run: bool = False, optimal_path: Path | None = None) -> int:
    """Resolve develop.yaml and hand the run to the Node bridge (metaharness develop())."""
    plan = resolve(exp_dir, optimal_path)
    (exp_dir / RESOLVED_FILE).write_text(json.dumps(plan, indent=1) + "\n")
    if not BRIDGE.exists():
        raise DevelopError(f"missing {BRIDGE}")
    cmd = ["node", str(BRIDGE), "--plan", str(exp_dir / RESOLVED_FILE),
           "--out", str(exp_dir / RECEIPT_FILE)]
    if dry_run:
        cmd.append("--dry-run")
    return subprocess.run(cmd).returncode
