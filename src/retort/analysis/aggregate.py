"""Aggregate every experiment's ``retort.db`` into one master results table.

As the program accumulates experiments, per-DB analysis stops being enough —
you want to ask cross-experiment questions ("every opus-4.8 brazil run across
exp-3/4/5", "rest-api-crud vs brazil duration by model"). This builds a single
wide, tidy table (one row per run) from all ``experiment-*/retort.db`` files,
tagged with the experiment and task, so pandas/SQL can slice across the whole
program. It is rebuilt from scratch each run, so it always reflects current data
(re-run it after a re-evaluation pass to pick up new metrics).
"""
from __future__ import annotations

import json
import os
import re
import sqlite3
from pathlib import Path

from retort.analysis.agent_context import agent_context_for

# Scored response metrics, in canonical column order.
METRICS = [
    "code_quality", "test_coverage", "defect_rate", "maintainability",
    "idiomatic", "token_efficiency", "requirement_coverage",
    # GATING metric — a run can implement every checklist item and still answer
    # wrongly, so this must reach the pooled dataset or no analysis can see the
    # difference. It was missing from this list when the gate shipped, and
    # exp-57's six runs aggregated into master.db without it: the very column
    # that decided their pass/fail was absent from the file every report reads.
    # NULL for tasks with no golden answers, and for every run predating it.
    "factual_accuracy",
    # Measurement, not a gate: how fast the produced program actually runs.
    "runtime",
    # ATDD conformance graded by Dave Farley's msec:atdd-review (exp-83+). NULL
    # for every run not scored with it — it is opt-in and costs a review per run.
    "atdd_review",
]
# Side-channel telemetry (underscore-prefixed in run_results) -> clean column.
TELEMETRY = {
    "_duration_seconds": "duration_seconds",
    "_tokens": "tokens",
    "_cost_usd": "cost_usd",
    "_turns": "turns",
    # Peak CONTEXT (largest prompt fed to the model in the run) — distinct from
    # `tokens`, which is the run's total spend. Answers "is the context window
    # sized right?", and a ballooning context predicts a non-terminating run.
    "_max_context_tokens": "max_context_tokens",
    # Context telemetry for agents with no per-turn usage (Hermes), from its
    # usage file, lcm.db and the serving log — see local_runner._hermes_context_metadata
    # and _BaseStackManager.serving_stats.
    "_mean_context_tokens": "mean_context_tokens",
    "_compactions": "compactions",
    "_serving_calls": "serving_calls",
    "_prefill_seconds": "prefill_seconds",
    "_decode_seconds": "decode_seconds",
    # 1.0 when the run only reached its outcome on the self-repair SECOND attempt.
    # A `second_try` pass counts at HALF credit toward pass-proportion.
    "_second_try": "second_try",
    # A second-try run's cost/duration/tokens/turns are BOTH attempts' totals
    # (run/attempts.py; older rows backfilled by scripts/backfill_second_try_spend.py).
    # Attempt 1's share, so either attempt can still be read on its own.
    "_attempt1_cost_usd": "attempt1_cost_usd",
    "_attempt1_duration_seconds": "attempt1_duration_seconds",
    "_attempt1_tokens": "attempt1_tokens",
    "_attempt1_turns": "attempt1_turns",
    # Turn-like measure for harnesses that report no turn count. Codex fires one
    # `turn.completed` per exec regardless of work done, so `turns` stays NULL for
    # it while `agent_steps` carries its item.completed count (12-27/run vs
    # Claude's 10-30 turns). Separate columns on purpose — they are not the same
    # quantity, and a shared column would hide that.
    "_agent_steps": "agent_steps",
    # 1.0 when the agent CLI priced the run at a costBasis other than "list" (#57):
    # its cost_usd is a fallback rate, not the model's price — exclude it from cost.
    "_cost_unverified": "cost_unverified",
    # #56: 1.0 when the stall guard / hard wall killed an attempt of this run. Also
    # BACKFILLED for older runs from their error_message ("Killed after Ns —
    # stalled", "Timeout after Ns (hard wall)"), which every guard kill has written.
    "_killed_by_stall": "killed_by_stall",
    "_killed_by_wall": "killed_by_wall",
    # #47: 1.0 for a brokered (openrouter/...) model id whose serving upstream —
    # and so quantization — no harness reported: the run mixes an uncontrolled factor.
    "_upstream_unrecorded": "upstream_unrecorded",
}
# Design factors promoted to their own column in the master table.
#
# THIS LIST MUST BE EXTENDED WHEN A NEW FACTOR SHIPS. It was
# ["language", "model", "tooling", "prompt"] when exp-49 introduced `effort`
# (thinking level), so all 63 of its runs aggregated with the factor SILENTLY
# DROPPED — the experiment's own retort.db had it, master.db did not, and no
# error was raised. `unknown_factors()` below exists so that cannot recur
# quietly: it reports any factor key present in the data but missing here.
FACTORS = ["language", "model", "tooling", "prompt", "effort", "agent", "stack"]
# `owner` = the experiments/<owner>/ segment: who ran the experiment. Carried into
# the master table so contributed studies are attributable and can be filtered
# (e.g. compare only your own runs, or audit a contributor's before merging).
TEXT_COLS = [
    "experiment", "owner", "task", "judge", "status", "started_at", "finished_at",
] + FACTORS + [
    # DERIVED factor, not a design column: what the agent had loaded besides the
    # task (mcp-cleared / mcp-enabled / unverified). See analysis/agent_context.py.
    "agent_context",
]
# Measured evidence behind `agent_context`, per run.
CONTEXT_COLS = ["mcp_tools_loaded", "mcp_calls", "first_turn_prompt_tokens"]


# Keys that appear in a run_config but are NOT design factors, so their absence
# from FACTORS is expected and must not be reported as a dropped factor.
_NON_FACTOR_KEYS = {"framework", "replicate", "task", "prompt_injection"}

# Populated during collection; read by unknown_factors() afterwards.
_SEEN_FACTOR_KEYS: set[str] = set()


def unknown_factors() -> set[str]:
    """Factor keys seen in the data but with no column in the master table.

    A non-empty result means aggregation is SILENTLY DISCARDING a factor: the
    per-experiment retort.db records it, master.db does not, and every
    cross-experiment analysis of that factor is impossible without anyone being
    told. That is exactly what happened to `effort` across all 63 runs of
    exp-49. Callers surface this as a warning.
    """
    return _SEEN_FACTOR_KEYS - set(FACTORS) - _NON_FACTOR_KEYS


def model_from_archives(exp_dir: Path) -> str:
    """The model an experiment ran, recovered from its archived ``stack.json``.

    Some designs name the model only in the agent PROFILE
    (``playpen.local_agents.<name>.model``) rather than as a design column, so
    the run_config carries no `model` and the row aggregates with a blank id —
    260 rows in master.db, which is why the reporting layer has to guess a stack
    from the experiment slug. The runner does record the effective model in each
    run's ``stack.json``, so it is recoverable.

    CONSERVATIVE ON PURPOSE: returns a model only when every archive in the
    experiment agrees. A multi-model experiment returns "" and its rows stay
    blank rather than being assigned a wrong id — mis-attributing runs to a
    model is exactly how gpt-oss runs once got counted as the 35B's.
    """
    models = set()
    for sj in exp_dir.glob("runs/**/stack.json"):
        # Skip "<cell>-failed" / "rep1-failed" snapshots: those are SUPERSEDED
        # attempts kept for diagnosis (a pre-repair copy, or a run that was
        # relaunched under a different config). exp-53 retained a first launch
        # under gpt-5.3-codex before the model was switched to gpt-5.6-luna, so
        # counting them made a single-model experiment look multi-model and the
        # conservative check refused to backfill anything.
        if any(part.endswith("-failed") for part in sj.parts):
            continue
        try:
            m = json.loads(sj.read_text()).get("model")
        except Exception:  # noqa: BLE001 — a damaged archive must not break aggregation
            continue
        if m:
            models.add(m)
        if len(models) > 1:
            return ""
    return models.pop() if len(models) == 1 else ""


def models_from_agent_profiles(exp_dir: Path) -> dict[str, str]:
    """``{agent_profile: model}`` declared in the workspace's ``local_agents``.

    The second recoverable source of a missing model, and for exp-16..exp-27 the
    ONLY one: those runs predate the model being written into ``stack.json``
    (verified — every archive from exp-16 to exp-27 has no ``model`` key, exp-28
    onward has one), so ``model_from_archives`` correctly returns nothing and 251
    rows aggregate blank. Their designs do name the model, just not as a design
    column: ``playpen.local_agents.<name>.model``.

    This is DESIGN-DECLARED, not inferred from the experiment slug — the same
    grade of evidence as a `model` factor level, which is why it is safe to write
    into the column rather than curate downstream.

    Keyed BY AGENT because an experiment can run two models at once: exp-12
    declares `qwen-local: lmlocal/qwen2.5-coder:7b` alongside
    `llama-local: lmlocal/llama3.2:3b`. A single per-experiment value would
    mis-attribute half its rows — the exact failure `model_from_archives`
    guards against by refusing multi-model experiments.
    """
    out: dict[str, str] = {}
    ws = exp_dir / "workspace.yaml"
    if not ws.exists():
        return out
    try:
        import yaml

        cfg = yaml.safe_load(ws.read_text()) or {}
    except Exception:  # noqa: BLE001 — a damaged config must not break aggregation
        return out
    agents = ((cfg.get("playpen") or {}).get("local_agents") or {})
    if not isinstance(agents, dict):
        return out
    for name, spec in agents.items():
        model = (spec or {}).get("model") if isinstance(spec, dict) else None
        if isinstance(name, str) and isinstance(model, str) and model:
            out[name] = model
    return out


def judge_for(exp_dir: Path) -> str:
    """Which judge graded this experiment, as ``harness:model`` (or "" if unknown).

    `requirement_coverage` — the number every headline in this repo rests on — is
    an LLM's opinion. It is only comparable across experiments if the SAME judge
    produced it. Since PR #45 the judge is configurable (`evaluation.judge`, with
    Claude and Codex runners), so an unrecorded judge would let two experiments
    graded by different models be averaged into one pass-proportion with nothing
    to indicate it. That is the same silent-variable failure as `effort` being
    dropped from FACTORS, and Hermes running at a turn cap nobody recorded.

    Read from the experiment's own workspace.yaml because the judge is configured
    per experiment, not per run.
    """
    wf = exp_dir / "workspace.yaml"
    if not wf.exists():
        wf = exp_dir.parent / "workspace.yaml"   # task sub-workspace layout
    if not wf.exists():
        return ""
    try:
        import yaml as _yaml

        cfg = _yaml.safe_load(wf.read_text()) or {}
    except Exception:  # noqa: BLE001 — a malformed config must not break aggregation
        return ""
    ev = cfg.get("evaluation") or {}
    if not isinstance(ev, dict):
        return ""
    judge = ev.get("judge")
    if isinstance(judge, dict):
        harness = judge.get("harness") or judge.get("profile") or "?"
        return f"{harness}:{judge.get('model') or '?'}"
    # Legacy: evaluation.model is a Claude model driven by claude-code.
    if ev.get("model"):
        return f"claude-code:{ev['model']}"
    return ""


def task_for(exp_dir: Path) -> str:
    """Best-effort task name for an experiment, from its workspace.yaml source.

    Falls back to sniffing generated run artifacts when workspace.yaml didn't
    survive archival (some local experiments only kept their retort.db). Both
    tasks stamp their identity into every run's output — brazil-bench's guide
    names its MCP server "BrazilianSoccerMcp"/"brazilian_soccer_mcp" and ships
    Kaggle CSV fixtures; rest-api-crud's book-catalog spec gets built/named
    "bookapi"/"book-api"/"bookshop" — so a filename scan is a cheap, reliable
    second signal even without the source config.
    """
    wf = exp_dir / "workspace.yaml"
    if wf.exists():
        m = re.search(r"source:\s*(\S+)", wf.read_text())
        if m:
            src = m.group(1).lower()
            if "rest-api-crud" in src or "bookshop" in src:
                return "rest-api-crud"
            if "brazil" in src or "soccer" in src:
                return "brazil-soccer-mcp"
            return m.group(1)
    return _sniff_task_from_runs(exp_dir) or "unknown"


def _sniff_task_from_runs(exp_dir: Path) -> str | None:
    """Infer the task from generated artifact names when workspace.yaml is gone.

    Scans (a bounded number of) archived run paths for each task's distinctive
    project/binary naming. Returns None — never a guess — when neither
    signature is found, so callers still fall back to "unknown" rather than
    silently mislabeling.
    """
    runs_dir = exp_dir / "runs"
    if not runs_dir.exists():
        return None
    brazil_markers = ("brazil", "soccer", "kaggle")
    crud_markers = ("bookapi", "book-api", "bookshop")
    # os.walk with dependency-dir pruning, not rglob()+islice(): a naive
    # bounded rglob scan is order-dependent — os.scandir doesn't guarantee
    # any particular entry order, so on a large archive (e.g. a 95-run
    # experiment with full node_modules/.venv trees per rep) an arbitrary
    # index cutoff can non-deterministically miss the marker some runs and
    # hit it on others, observed live. Pruning the bulky non-source dirs
    # instead keeps the walk both fast AND complete/deterministic.
    _prune = {
        "node_modules", ".venv", "venv", "target", "obj", "bin",
        "__pycache__", "site-packages", "dist", "build", ".git",
        "_build", "deps", ".rebar3", ".pytest_cache",
    }
    for dirpath, dirnames, filenames in os.walk(runs_dir):
        dirnames[:] = [d for d in dirnames if d not in _prune]
        for name in (*dirnames, *filenames):
            low = name.lower()
            if any(m in low for m in brazil_markers):
                return "brazil-soccer-mcp"
            if any(m in low for m in crud_markers):
                return "rest-api-crud"
    return None


def _owner_of(db: Path, root: Path) -> str:
    """Who ran this experiment — the ``experiments/<owner>/`` path segment.

    Experiments live under ``experiments/<owner>/experiment-*/`` so contributors
    can land their own studies by pull request without colliding, and so every run
    carries an attribution. Returns "" for the legacy flat layout
    (``experiment-*/`` at the repo root).
    """
    try:
        parts = db.relative_to(root).parts
    except ValueError:
        parts = db.parts
    if "experiments" in parts:
        i = parts.index("experiments")
        if i + 1 < len(parts) and not parts[i + 1].startswith("experiment-"):
            return parts[i + 1]
    # The caller may have pointed the root AT an owner dir
    # (--experiments-dir experiments/adrianco), in which case the relative path
    # holds no "experiments" segment and the owner is the root's own name. Fall
    # back to the ABSOLUTE path so attribution survives either invocation —
    # without this, aggregating that way silently produced unqualified labels.
    abs_parts = db.resolve().parts
    if "experiments" in abs_parts:
        i = abs_parts.index("experiments")
        if i + 1 < len(abs_parts) and not abs_parts[i + 1].startswith("experiment-"):
            return abs_parts[i + 1]
    return ""


def _experiment_label(parent: Path) -> str:
    """experiment-7 | experiment-7-brazil | experiment-107-ramp-rung2-haiku: the
    experiment dir's name plus every sub-dir down to the DB, so labels are unique."""
    parts = [parent.name]
    p = parent
    while not p.name.startswith("experiment-") and p.parent != p:
        p = p.parent
        parts.insert(0, p.name)
    return "-".join(parts) if p.name.startswith("experiment-") else parent.name


def collect_runs(experiments_dir: Path) -> list[dict]:
    """One dict per run across all experiment DBs, wide (a column per metric)."""
    rows: list[dict] = []
    # Find experiment DBs in BOTH layouts, so a repo mid-migration still aggregates:
    #   experiments/<owner>/experiment-*/           (current — per-contributor)
    #   experiment-*/                               (legacy flat)
    # and in each, the DB may sit at the experiment root or one task sub-workspace
    # down (experiment-7/brazil/retort.db), or two down for a `metaharness ramp`,
    # which gives each rung its own sub-experiment (experiment-107/ramp/rung2-x/).
    # NOT `metaharness develop` attempts (experiment-109/stages/<stage>/a<N>-x/):
    # each is told to do one stage's requirement subset, but the judge scores it
    # on the whole spec, so it would land on the board as a failing whole-task
    # run. Their results reach optimal.json through develop.json instead
    # (retort.reporting.develop_routes), scoped to the stage.
    patterns = (
        "experiment-*/retort.db", "experiment-*/*/retort.db",
        "*/*/experiment-*/retort.db", "*/*/experiment-*/*/retort.db",
        "*/*/experiment-*/*/rung*/retort.db",
    )
    db_paths: set[Path] = set()
    for pat in patterns:
        db_paths |= set(experiments_dir.glob(pat))
    for db in sorted(db_paths):
        parent = db.parent
        # SMOKE WORKSPACES ARE NOT EXPERIMENTS. A `smoke*` task sub-dir is a
        # viability check run before a grid (does the model load? does the
        # test bed produce a measurable result?) — not a designed cell. Left
        # in, its rows inflate the arm they resemble: exp-64's 2-cell 8-bit
        # smoke made the 8-bit's n read 12 instead of 10, and exp-62's smoke
        # runs sat in the 35B's rust column. Skip them at the source.
        if "smoke" in parent.name.lower():
            continue
        # Nested DBs (parent is the task sub-dir) get a compound label so each
        # row's `experiment` is unique, e.g. experiment-7-brazil. The label is
        # derived from the experiment dir name only, so it is stable across the
        # move to experiments/<owner>/.
        exp = _experiment_label(parent)
        owner = _owner_of(db, experiments_dir)
        # QUALIFY THE LABEL BY OWNER: "<githubid>/experiment-NN-slug".
        #
        # Experiment NUMBERS are only unique within a contributor's namespace —
        # experiments/<owner>/ prevents path collisions but not numbering ones.
        # PR #45 landed schoch/experiment-50/51/52 while adrianco/experiment-50
        # already existed, so a bare "experiment-50" in master.db would silently
        # merge two unrelated experiments into one group and average across them.
        # The owner is already known here; putting it in the label makes every
        # cross-experiment query and every blog table unambiguous.
        if owner and not exp.startswith(f"{owner}/"):
            exp = f"{owner}/{exp}"
        task = task_for(parent)
        judge = judge_for(parent)
        # Recover a model the design didn't name as a column (see docstring).
        fallback_model = model_from_archives(parent)
        profile_models = models_from_agent_profiles(parent)
        # Absolute path required: SQLite's URI opener is unreliable with a
        # relative `file:` path in mode=ro — it can spuriously raise
        # "unable to open database file" depending on the DB's WAL/-shm
        # state (observed live: it silently dropped 20 of 21 local experiment
        # DBs from the aggregate, each swallowed by the OperationalError catch
        # below with no error surfaced). Resolving to an absolute path avoids
        # the failure mode entirely.
        con = sqlite3.connect(f"file:{db.resolve()}?mode=ro", uri=True)
        con.row_factory = sqlite3.Row
        try:
            runs = con.execute(
                "SELECT id, replicate, status, started_at, finished_at, "
                "run_config_json"
                + (", error_message" if "error_message" in {
                    c[1] for c in con.execute("PRAGMA table_info(experiment_runs)")}
                   else ", NULL AS error_message")
                + " FROM experiment_runs"
            ).fetchall()
        except sqlite3.OperationalError:
            con.close()
            continue
        for r in runs:
            cfg = json.loads(r["run_config_json"] or "{}")
            row: dict = {
                "experiment": exp, "owner": owner, "task": task, "judge": judge,
                "status": r["status"],
                "replicate": r["replicate"], "started_at": r["started_at"],
                "finished_at": r["finished_at"],
            }
            _SEEN_FACTOR_KEYS.update(k for k in cfg if k not in _NON_FACTOR_KEYS)
            for f in FACTORS:
                row[f] = cfg.get(f)
            if not row.get("model"):
                # Archives first (the effective model the runner recorded), then
                # the design's own agent profile keyed by THIS row's agent.
                row["model"] = fallback_model or profile_models.get(row.get("agent")) or None
            row.update(agent_context_for(parent, cfg, r["replicate"]))
            for m in METRICS:
                row[m] = None
            for c in TELEMETRY.values():
                row[c] = None
            for mr in con.execute(
                "SELECT metric_name, value FROM run_results WHERE run_id=?", (r["id"],)
            ):
                name = mr["metric_name"]
                if name in METRICS:
                    row[name] = mr["value"]
                elif name in TELEMETRY:
                    row[TELEMETRY[name]] = mr["value"]
            if (str(row.get("model") or "").startswith("openrouter/")
                    and row.get("upstream_unrecorded") is None):
                # #47 backfill: omp recorded the upstream inside the cost row's
                # metadata_json; a brokered run without it served from an unknown one.
                meta = con.execute(
                    "SELECT metadata_json FROM run_results WHERE run_id=? AND metric_name='_cost_usd'",
                    (r["id"],)).fetchone() if "metadata_json" in {
                        c[1] for c in con.execute("PRAGMA table_info(run_results)")} else None
                if not (meta and meta[0] and "upstream_provider" in meta[0]):
                    row["upstream_unrecorded"] = 1.0
            err = (r["error_message"] or "")
            if row.get("killed_by_stall") is None and "stalled (no progress" in err:
                row["killed_by_stall"] = 1.0
            if row.get("killed_by_wall") is None and "(hard wall)" in err:
                row["killed_by_wall"] = 1.0
            rows.append(row)
        con.close()
    return rows


def build_master_db(experiments_dir: Path, out_path: Path,
                    allow_shrink: bool = False) -> int:
    """(Re)build the master DB from all experiment DBs. Returns the run count."""
    rows = collect_runs(experiments_dir)
    cols = TEXT_COLS + ["replicate"] + METRICS + list(TELEMETRY.values()) + CONTEXT_COLS

    def coltype(c: str) -> str:
        if c == "replicate":
            return "INTEGER"
        if c in TEXT_COLS:
            return "TEXT"
        return "REAL"

    # REFUSE TO SHRINK. This rebuilds from scratch and deletes the old file
    # first, so a glob that matches nothing silently replaces the entire results
    # history with an empty table — which is exactly what happened when
    # `--experiments-dir experiments` was passed instead of the default `.`
    # (the layout is experiments/<owner>/experiment-*/<task>/retort.db, two
    # levels deeper than that argument allows). 1080 runs became 0 with a
    # cheerful "Aggregated 0 runs" and exit 0. Same guard, same reasoning as
    # promotion.store refusing any write that shortens the changelog: a rebuild
    # that finds less than it did last time is a bug until proven otherwise.
    if out_path.exists():
        try:
            with sqlite3.connect(f"file:{out_path}?mode=ro", uri=True) as old_con:
                had = old_con.execute("SELECT count(*) FROM runs").fetchone()[0]
        except sqlite3.Error:
            had = 0
        if had and len(rows) < had and not allow_shrink:
            raise RuntimeError(
                f"refusing to rebuild {out_path.name}: found {len(rows)} runs but it "
                f"already holds {had}. Check --experiments-dir (the default `.` is "
                f"usually right; the layout is <owner>/experiment-*/<task>/retort.db). "
                f"Pass allow_shrink=True if the loss is intended.")
        out_path.unlink()
    con = sqlite3.connect(out_path)
    con.execute(f"CREATE TABLE runs ({', '.join(f'{c} {coltype(c)}' for c in cols)})")
    placeholders = ", ".join("?" for _ in cols)
    con.executemany(
        f"INSERT INTO runs ({', '.join(cols)}) VALUES ({placeholders})",
        [tuple(r.get(c) for c in cols) for r in rows],
    )
    con.commit()
    con.close()
    return len(rows)


def write_csv(experiments_dir: Path, out_path: Path) -> int:
    """Also emit a CSV of the same wide table (handy for pandas/sharing)."""
    import csv
    rows = collect_runs(experiments_dir)
    cols = TEXT_COLS + ["replicate"] + METRICS + list(TELEMETRY.values()) + CONTEXT_COLS
    with open(out_path, "w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=cols)
        w.writeheader()
        for r in rows:
            w.writerow({c: r.get(c) for c in cols})
    return len(rows)
