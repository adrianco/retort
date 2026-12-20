"""Retort CLI entry point."""

from __future__ import annotations

import json
import os
import shutil
from pathlib import Path

import click

from retort.commands._group import main
from retort.design.factors import FactorRegistry
from retort.design.generator import DesignMatrix, generate_design
from retort.run.attempts import combine_attempts
from retort.run.evaluate import (
    _ensure_requirements_json,
    _eval_tooling_preflight,
    _spec_conformance_passes,
    _tests_did_not_run,
)
from retort.run.persist import (
    _factual_gate_failed,
    _persist_design_matrix,
    _store_run_result,
)
from retort.run.workspace import (
    _archive_run_workspace,
    _repair_prior_run,
    _seed_continue_workspace,
    _seed_repair_workspace,
)


def _ordered_runs(run_configs, reps, reload_key_fn=None):
    """Yield ``(rep, run_idx, run_config)`` in execution order.

    ``run_idx`` is always the cell's index in the design (stable labels/sharding).

    - **No reload key** (default): plain replicate-major — one full pass over
      every cell per replicate. Interrupted/sharded runs get complete factor
      coverage first at lower replication.
    - **Reload key set**: group all runs sharing a key (the reload-triggering
      ``stack`` factor) contiguously so the serving stack is (re)loaded once per
      group, keeping replicate-major *within* each group. Group order follows
      each key's first appearance in the design (so a stack-sorted design is
      honoured). Turns N_stacks × reps reloads into N_stacks.
    """
    indexed = list(enumerate(run_configs))
    if reload_key_fn is None:
        for rep in range(1, reps + 1):
            for run_idx, run_config in indexed:
                yield rep, run_idx, run_config
        return
    groups: dict = {}
    for run_idx, run_config in indexed:
        groups.setdefault(reload_key_fn(run_config), []).append((run_idx, run_config))
    for members in groups.values():
        for rep in range(1, reps + 1):
            for run_idx, run_config in members:
                yield rep, run_idx, run_config


@main.command("run")
@click.option(
    "--phase",
    type=click.Choice(["screening", "characterization"]),
    required=True,
    help="Experiment phase to execute.",
)
@click.option(
    "--config",
    type=click.Path(exists=True),
    default="workspace.yaml",
    show_default=True,
    help="Path to workspace YAML config.",
)
@click.option(
    "--task",
    "task_source",
    type=str,
    default=None,
    help="Task source URI (e.g., bundled://rest-api-crud). Defaults to first task in config.",
)
@click.option(
    "--replicates",
    type=int,
    default=None,
    help="Override number of replicates per design point.",
)
@click.option(
    "--dry-run",
    is_flag=True,
    help="Show what would be run without executing.",
)
@click.option(
    "--resume",
    is_flag=True,
    help="Skip cells already completed in the workspace database. Use to continue an interrupted experiment.",
)
@click.option(
    "--retry-failed",
    is_flag=True,
    help="With --resume, also re-run `failed` DATA-POINT cells (agent completed "
         "but fell short of a gate) to re-measure them. Note: `crashed` cells "
         "(agent never completed) are ALWAYS re-run on --resume regardless.",
)
@click.option(
    "--shard",
    type=str,
    default=None,
    help=(
        "Run only a slice of the design: 'INDEX/TOTAL' (e.g. '0/4' takes the "
        "1st of 4 shards). Each (run, replicate) pair is hashed deterministically "
        "to a shard. Combine with --resume on a shared retort.db so multiple "
        "polecats can run in parallel without colliding."
    ),
)
@click.option(
    "--rows",
    type=str,
    default=None,
    help=(
        "Execute only these design rows (0-based positions, e.g. '3' or "
        "'0-2,5'). The whole design is still persisted, so row positions stay "
        "stable across calls; other rows are left untouched. Lets a driver run "
        "one cell at a time and hold a cell back (e.g. to avoid the daily scan) "
        "without --resume re-running crashed cells it has already recorded."
    ),
)
@click.option(
    "--design",
    "design_csv",
    type=click.Path(exists=True),
    default=None,
    help=(
        "Path to a CSV design matrix produced by `retort design generate -o`. "
        "When provided, skips auto-generation and runs exactly the cells listed "
        "in the file. Use this to run a manually-trimmed fractional design. "
        "Overrides the workspace design.fraction setting."
    ),
)
@click.option(
    "--install-toolchains/--no-install-toolchains",
    "install_toolchains",
    default=None,
    help=(
        "Override playpen.auto_install_toolchains: install (or skip installing) "
        "the build/test toolchains the language factor needs (go, cargo, dotnet, "
        "…) before running. Defaults to the workspace config."
    ),
)
@click.option(
    "--repair-from",
    type=click.Path(exists=True),
    default=None,
    help=(
        "SELF-REPAIR mode. Path to a base experiment dir (or its retort.db). For "
        "each (language, replicate) cell, seed the playpen with that cell's prior "
        "attempt from the base experiment, drop in a FEEDBACK.md (requirement "
        "checklist + the prior evaluation verdict), and let the agent fix it — "
        "instead of building from scratch. Cells whose prior attempt already "
        "passed are skipped. Use a `prompt: [repair]` factor with a "
        "prompts/repair.md that tells the agent to read FEEDBACK.md and repair the "
        "existing code. Produces a normal retort.db, scored/gated like any run."
    ),
)
@click.option(
    "--seed-from",
    type=click.Path(exists=True, file_okay=False),
    default=None,
    help=(
        "CONTINUE mode (metaharness develop stages). Seed every cell's playpen with the code "
        "in this archived run directory (an earlier stage's rep dir) and prepend a "
        "'continue, do not start over' banner to TASK.md. No FEEDBACK.md: it is not a repair. "
        "Not combinable with --repair-from."
    ),
)
@click.option(
    "--no-second-chance",
    is_flag=True,
    default=False,
    help=(
        "Disable the DEFAULT self-repair second chance. By default, when a cell "
        "fails the gate (agent completed but fell short), it gets ONE repair "
        "attempt — re-seeded with its own code + FEEDBACK.md — before being "
        "recorded; a run that only passes on the second try is a `_second_try` run "
        "counted at HALF credit toward pass-proportion. Use this to turn that off "
        "(e.g. to avoid doubling paid-model cost on failures). Crashes are never "
        "second-chanced (nothing to repair); they retry via --resume."
    ),
)
def run_experiments(
    phase: str,
    config: str,
    task_source: str | None,
    replicates: int | None,
    dry_run: bool,
    resume: bool,
    retry_failed: bool,
    shard: str | None,
    rows: str | None,
    design_csv: str | None,
    install_toolchains: bool | None,
    repair_from: str | None,
    seed_from: str | None,
    no_second_chance: bool,
) -> None:
    """Execute experiment runs for a design matrix.

    Generates the design, provisions playpens, executes each run,
    scores the results, and stores everything in the workspace database.
    """
    if seed_from is not None and repair_from is not None:
        raise click.UsageError("--seed-from and --repair-from are exclusive")
    import yaml as _yaml

    from retort.config.loader import load_workspace
    from retort.playpen.docker_runner import DockerRunner
    from retort.playpen.local_runner import LocalRunner
    from retort.playpen.runner import StackConfig
    from retort.playpen.task_loader import load_task, task_requirements_path
    from retort.scoring.collector import ScoreCollector
    from retort.storage.database import create_tables, get_engine, get_session

    # Load workspace config
    workspace_config = load_workspace(config)

    # Build factor registry
    registry = FactorRegistry()
    for name, factor in workspace_config.factors.items():
        registry.add(name, factor.levels)

    if len(registry) < 2:
        raise click.ClickException("Need at least 2 factors for experiment runs.")

    # Languages whose build/test toolchain the run will need (for the preflight).
    _lang_factor = workspace_config.factors.get("language") or workspace_config.factors.get("languages")
    languages = list(_lang_factor.levels) if _lang_factor else []
    do_install_toolchains = (
        workspace_config.playpen.auto_install_toolchains
        if install_toolchains is None
        else install_toolchains
    )

    if retry_failed and not resume:
        raise click.ClickException("--retry-failed requires --resume.")

    shard_index, shard_total = _parse_shard(shard)
    only_rows = _parse_rows(rows)

    # Generate (or load) design matrix
    if design_csv is not None:
        design = DesignMatrix.from_csv(design_csv, phase)
        click.echo(f"Design matrix: {design.num_runs} runs (loaded from {design_csv})")
    else:
        fraction = workspace_config.design.fraction
        design = generate_design(registry, phase, fraction=fraction)
        if fraction is not None and fraction < 1.0:
            full_n = design.full_factorial_size or design.num_runs
            click.echo(
                f"Design matrix: {design.num_runs}/{full_n} cells "
                f"({fraction:.0%} fraction, {phase})"
            )
        else:
            click.echo(f"Design matrix: {design.num_runs} runs ({phase})")

    # Resolve task
    if task_source is None:
        task_source = workspace_config.tasks[0].source
    task = load_task(task_source)
    click.echo(f"Task: {task.name}")
    # A task can need a toolchain no language level implies (plausibility's Lean
    # model): check/install it in the same preflight as the language toolchains.
    languages += [t for t in task.toolchains if t not in languages]

    # Determine replicates
    reps = replicates or workspace_config.playpen.replicates
    total_runs = design.num_runs * reps
    click.echo(f"Replicates: {reps} ({total_runs} total runs)")

    # Initialize database (needed early so --resume can inspect existing runs
    # before dry-run reports what would actually execute).
    config_dir = Path(config).resolve().parent
    db_path = config_dir / "retort.db"
    engine = get_engine(db_path)
    create_tables(engine)

    # Archive root: per-run workspaces are copied here so artifacts survive
    # /tmp cleanup and process kills.
    archive_root = config_dir / "runs"
    archive_root.mkdir(exist_ok=True)

    # Guarantee a pinned requirement checklist for the spec gate. Without it the
    # evaluate-run skill silently falls back to ad-hoc TASK.md extraction, so
    # requirement_coverage uses a varying denominator and isn't comparable
    # across runs/experiments. Copy the task's canonical REQUIREMENTS.json, or
    # generate one from the prompt (and warn) so every experiment has one.
    _ensure_requirements_json(config_dir, task, task_source, task_requirements_path)

    # Persist the design matrix so downstream `retort report effects --matrix-id`
    # can join run results back to factor levels. Idempotent on resume — looks
    # up by (matrix name + phase) and reuses if found.
    design_session = get_session(engine)
    try:
        matrix_id, run_config_to_row_id = _persist_design_matrix(
            design_session, registry, design, phase, workspace_config,
        )
        design_session.commit()
    except Exception:
        design_session.rollback()
        raise
    finally:
        design_session.close()

    # Build set of (run_config_json, replicate) pairs to skip when resuming.
    skip_keys: set[tuple[str, int]] = set()
    if resume:
        from retort.storage.models import ExperimentRun, RunStatus

        existing_session = get_session(engine)
        try:
            # Skip cells that already hold a DATA POINT: `completed` (passed) and
            # `failed` (ran to completion but fell short of a gate — a genuine
            # measurement). `crashed` rows are never skipped, so a cell whose
            # agent never completed is always re-attempted on --resume.
            # --retry-failed additionally re-runs the `failed` data points (to
            # re-measure genuine failures, e.g. after a fix or for more samples).
            statuses = [RunStatus.completed]
            if not retry_failed:
                statuses.append(RunStatus.failed)
            for row in existing_session.query(
                ExperimentRun.run_config_json, ExperimentRun.replicate
            ).filter(ExperimentRun.status.in_(statuses)).all():
                # Normalize JSON key ordering so config dicts match regardless
                # of how they were serialized originally.
                try:
                    normalized = json.dumps(json.loads(row[0]), sort_keys=True)
                except (TypeError, ValueError):
                    normalized = row[0]
                skip_keys.add((normalized, row[1]))
        finally:
            existing_session.close()
        if skip_keys:
            click.echo(f"Resume: {len(skip_keys)} run(s) already recorded — will skip.")

    # Reload-minimising order. Computed HERE rather than at the execution loop so
    # the dry-run preview below and the real run below that are driven by the SAME
    # value — the preview used to render a naive replicate-major order regardless,
    # which is a lie precisely where it matters: `--dry-run` is what you reach for
    # to check sequencing, and it showed m35/m80/m35/m80 (a reload per cell) for a
    # design the runner actually executes grouped (one reload per stack).
    _reload_key_fn = None
    if workspace_config.playpen.runner == "local" and workspace_config.playpen.stack_presets:
        _reload_key_fn = lambda rc: rc.get("stack")  # noqa: E731

    # A `tooling: graphify` cell whose agent never opened the graph is a
    # `tooling: none` cell wearing a label, and its null is worthless. The
    # detector for that is `graph_usage_score` — but ScoreCollector runs ONLY the
    # metrics named in `responses:`, so a workspace that varies graphify without
    # listing it silently skips the one check that makes the arm interpretable.
    # (This bit the project once already at a level below: agent_consulted() had
    # the right semantics and a docstring naming this use, and was wired to
    # nothing but a test.)
    _tooling_levels = {
        (rc.get("tooling") or "none") for rc in design.run_configs()
    }
    if "graphify" in _tooling_levels and "graph_usage_score" not in [r.name for r in workspace_config.responses]:
        click.echo(
            "⚠️  This design varies `tooling: graphify` but `responses:` does not "
            "include `graph_usage_score`.\n"
            "    Without it nothing records whether the agent actually CONSULTED "
            "the graph, and a\n"
            "    graphify cell that ignored it is indistinguishable from "
            "`tooling: none` — so a null\n"
            "    result would be unfalsifiable. Add it to `responses:`.",
            err=True,
        )

    if dry_run:
        click.echo("\n[dry-run] Design matrix:")
        if shard_total > 1:
            click.echo(f"Shard: {shard_index}/{shard_total} — only owned cells run.")
        if _reload_key_fn is not None:
            click.echo("Order: grouped by stack — each serving stack loads once.")
        will_run = 0
        will_skip = 0
        will_other_shard = 0
        for rep, i, run_config in _ordered_runs(design.run_configs(), reps, _reload_key_fn):
            config_key = json.dumps(run_config, sort_keys=True)
            if only_rows is not None and i not in only_rows:
                continue
            if not _shard_owns(config_key, rep, shard_index, shard_total):
                will_other_shard += 1
                click.echo(f"  [shrd] Run {i+1} rep {rep}: {run_config}")
                continue
            marker = "skip" if (config_key, rep) in skip_keys else "RUN "
            if marker == "skip":
                will_skip += 1
            else:
                will_run += 1
            click.echo(f"  [{marker}] Run {i+1} rep {rep}: {run_config}")
        msg = f"\nWould execute {will_run} runs ({will_skip} skipped"
        if shard_total > 1:
            msg += f", {will_other_shard} owned by other shards"
        msg += "). Exiting."
        click.echo(msg)
        if languages and workspace_config.playpen.runner == "local":
            from retort.playpen.toolchains import ensure_toolchains, format_report

            statuses = ensure_toolchains(languages, install=False)
            click.echo("\n[dry-run] Toolchain preflight (no install):")
            for line in format_report(statuses, installed_action=False):
                click.echo(line)
        engine.dispose()
        return

    # Disk-space preflight. A run writes a fresh playpen per cell (a full app +
    # its build tree — node_modules/target can be GB each) and the local serving
    # layer keeps a paged-SSD KV cache that grows to its configured cap. On a
    # near-full disk the agent's writes fail and the run scores false zeros
    # (indistinguishable from an incapable model), or oMLX degrades. Fail fast.
    _playpen_root = os.path.expanduser(
        str(getattr(workspace_config.playpen, "playpen_root", "") or "~/.retort/work")
    )
    _probe = _playpen_root if os.path.isdir(_playpen_root) else os.path.expanduser("~")
    _free_gb = shutil.disk_usage(_probe).free / 2**30
    if _free_gb < 5:
        raise click.ClickException(
            f"Low disk: only {_free_gb:.0f} GB free at {_probe}. An experiment writes "
            f"large per-cell playpens and a growing serving cache; a near-full disk scores "
            f"false zeros. Free space first (clear ~/.cache/omlx-ssd, ~/.retort/work, and "
            f"thin local snapshots: `tmutil thinlocalsnapshots / 100000000000 4`), then re-run."
        )
    if _free_gb < 15:
        # The hard floor was 15 GB until PR #45 lowered it to 5 for a constrained
        # VM. That is a reasonable need, but 5–15 GB is precisely where a run
        # completes and scores FALSE ZEROS rather than failing outright — the
        # failure mode this project keeps having to un-publish. So the band that
        # used to abort now warns in its own right, naming the risk.
        click.echo(
            f"⚠️  Disk preflight: only {_free_gb:.0f} GB free at {_probe}. This is BELOW the "
            f"level that used to abort a run. A run can still complete here and score false "
            f"zeros when the playpen or serving cache fills mid-way — treat any all-zero "
            f"cell from this run as suspect and check disk before believing it.",
            err=True,
        )
    elif _free_gb < 40:
        click.echo(
            f"⚠️  Disk preflight: {_free_gb:.0f} GB free at {_probe} — low; a long run may "
            f"fill it (the oMLX paged-SSD cache grows to its cap). Consider clearing caches.",
            err=True,
        )
    else:
        click.echo(f"Disk preflight: {_free_gb:.0f} GB free — ok.")

    # Toolchain preflight — ensure the build/test toolchain each language factor
    # level needs is present, installing missing ones when enabled. Best-effort:
    # failures warn but never abort (scorers already skip on a missing tool), so
    # a run is never worse off than without this step.
    if languages and workspace_config.playpen.runner == "local":
        from retort.playpen.toolchains import ensure_toolchains, format_report

        if do_install_toolchains:
            click.echo("Toolchain preflight (installing missing toolchains):")
        else:
            click.echo("Toolchain preflight (check only — auto-install disabled):")
        statuses = ensure_toolchains(languages, install=do_install_toolchains)
        for line in format_report(statuses, installed_action=do_install_toolchains):
            click.echo(line)

    # Set up runner and scorer
    runner_type = workspace_config.playpen.runner
    if runner_type == "local":
        prompts_dir = config_dir / "prompts"
        stack_manager = None
        if workspace_config.playpen.stack_presets:
            from retort.playpen.stack_reload import make_stack_manager
            registry_path = config_dir / workspace_config.playpen.stack_presets
            # backend (oMLX / llama.cpp) is chosen by serving.backend in the registry
            stack_manager = make_stack_manager(registry_path)
            # Make Hermes' turn cap agree with the one this workspace declares.
            # Hermes reads max_turns from its config file (no CLI flag), so
            # without this it runs at whatever the file last said — which was 30,
            # while workspaces declared 200. Runs needing more were silently
            # truncated and scored as model failures.
            stack_manager.agent_max_turns = workspace_config.playpen.max_turns

        # Local-agent binary preflight. A configured local agent whose CLI can't
        # be resolved crashes EVERY cell that uses it at 0.0s ("Agent CLI not
        # found"), which is indistinguishable from a model that produced nothing —
        # a harness failure masquerading as a model result. Check up front and
        # warn with the concrete fix, before a single cell is burned.
        _local_agents = workspace_config.playpen.local_agents or {}
        if _local_agents:
            import os as _os
            import shutil as _sh

            _serving = getattr(stack_manager, "serving", {}) or {}

            def _agent_cli(_name: str, _spec) -> str:
                # _spec is a LocalAgentConfig (pydantic), not a dict — use getattr.
                # A profile-level `bin` wins over the stack-level serving value —
                # mirrors local_runner's spawn-site precedence so the preflight
                # checks the executable that will actually run.
                _pb = getattr(_spec, "bin", None)
                if _pb:
                    return _pb
                _harness = getattr(_spec, "harness", None) or _name
                if _harness == "hermes":
                    return _serving.get("hermes_bin", "hermes")
                return _harness  # omp / gemini / opencode / codex use their CLI name

            _missing: list[tuple[str, str]] = []
            for _an, _spec in _local_agents.items():
                _bin = _agent_cli(_an, _spec)
                _ok = _bin if (_os.path.isabs(_bin) and _os.path.exists(_bin)) else _sh.which(_bin)
                if _ok is None:
                    _missing.append((_an, _bin))
            if _missing:
                click.echo("Local-agent preflight:")
                for _an, _bin in _missing:
                    _hint = (
                        f" — set serving.hermes_bin in {workspace_config.playpen.stack_presets} "
                        "to the hermes binary's path"
                        if _bin == "hermes"
                        else f" — install it or put '{_bin}' on PATH"
                    )
                    click.echo(
                        f"  ⚠ agent '{_an}': CLI '{_bin}' not found{_hint}. "
                        "Every cell using it will crash at 0.0s."
                    )
            else:
                click.echo(f"Local-agent preflight: {len(_local_agents)} agent(s) OK.")

        # JUDGE PREFLIGHT. `_eval_tooling_preflight` already existed for this
        # exact purpose but was only wired into rescore/reevaluate, never into a
        # RUN — so an experiment discovered a dead judge one cell at a time and
        # recorded every cell with requirement_coverage NULL. That is worse than
        # crashing: the data looks complete and cannot be pooled with anything.
        # Costs one trivial prompt; saves a whole grid.
        if workspace_config.evaluation.enabled:
            _ok, _msg = _eval_tooling_preflight(
                getattr(workspace_config.evaluation, "model", None),
                config_dir / "runs",
            )
            if not _ok:
                raise click.ClickException(
                    f"JUDGE PREFLIGHT FAILED — {_msg}\n\n"
                    "  requirement_coverage is this project's primary response. "
                    "Running now would record every cell with it NULL, which "
                    "looks like complete data and silently cannot be pooled.\n"
                    "  If the judge is not authenticated, run `/login` at an "
                    "interactive terminal (local-only; it does not work over "
                    "Remote Control) and check with:\n"
                    "      claude -p 'Reply with exactly: OK'\n"
                    "  To run without a spec gate on purpose, set "
                    "`evaluation: {enabled: false}` — but see the standing note "
                    "that an ungated experiment is not comparable."
                )
            click.echo(f"Judge preflight: {_msg}")

        runner = LocalRunner(
            timeout_minutes=workspace_config.playpen.timeout_minutes,
            stall_minutes=workspace_config.playpen.stall_minutes,
            max_turns=workspace_config.playpen.max_turns,
            default_model=workspace_config.playpen.model,
            default_thinking=workspace_config.playpen.thinking,
            local_agents=workspace_config.playpen.local_agents,
            local_inference_cost=workspace_config.playpen.local_inference_cost,
            prompts_dir=prompts_dir if prompts_dir.is_dir() else None,
            stack_manager=stack_manager,
        )
    elif runner_type == "metaharness":
        from retort.playpen.metaharness_runner import MetaHarnessRunner
        runner = MetaHarnessRunner(
            timeout_minutes=workspace_config.playpen.timeout_minutes,
            max_turns=workspace_config.playpen.max_turns,
            default_model=workspace_config.playpen.model,
        )
    elif runner_type == "docker":
        # DockerRunner used to fall back to a SIMULATION (random token counts,
        # a 10% random failure rate) when `docker` was absent — and every
        # runner name that matched nothing above landed here too, so a typo
        # or the reserved `cloud` name produced a grid of invented results
        # that looked like data. The simulation is gone (docker_runner.py);
        # refuse here as well so the message names the fix.
        if shutil.which("docker") is None:
            raise click.ClickException(
                "runner: docker requested but `docker` is not on PATH. Set "
                "`playpen.runner: local` (the supported path) or install docker."
            )
        runner = DockerRunner(timeout_minutes=workspace_config.playpen.timeout_minutes)
    else:
        # `cloud` is a reserved name in the schema with no runner behind it;
        # anything else is a typo. Neither may silently run something else.
        from retort.config.schema import RunnerType
        _implemented = [r.value for r in RunnerType if r.value != "cloud"]
        raise click.ClickException(
            f"runner: {runner_type!r} has no implementation. Choose one of "
            f"{' | '.join(_implemented)}. (`cloud` is reserved for a future "
            "runner and is not runnable.)"
        )
    metric_names = [r.name for r in workspace_config.responses]
    collector = ScoreCollector(metrics=metric_names)


    # #47: an `upstream` pin the harness cannot pass to OpenRouter would run the
    # cell UNPINNED while the design says pinned -- the set-but-not-applied
    # parameter this project exists to catch. Refuse before any cell runs.
    from retort.playpen.local_runner import _upstream_pin
    _pin_check = getattr(runner, "upstream_pin_problem", None)
    _pin_problems = set()
    for _rc in design.run_configs():
        _st = StackConfig.from_run_config(_rc)
        if _pin_check is not None:
            _problem = _pin_check(_st)
        elif _upstream_pin(_st):
            _problem = f"runner {runner_type!r} cannot pin an OpenRouter upstream"
        else:
            _problem = None
        if _problem:
            _pin_problems.add(_problem)
    if _pin_problems:
        raise click.ClickException(
            "upstream pin cannot take effect:\n  " + "\n  ".join(sorted(_pin_problems)))

    # Fail fast: validate agent types before any runs start.
    if runner_type == "local":
        _supported_agents = {"claude-code", *workspace_config.playpen.local_agents}
        for _rc in design.run_configs():
            _agent = _rc.get("agent", "claude-code") or "claude-code"
            if _agent not in _supported_agents and _agent != "unknown":
                raise click.ClickException(
                    f"Agent {_agent!r} is not implemented. "
                    f"Only {sorted(_supported_agents)} are supported in this release. "
                    f"Remove or replace unsupported agent levels in your workspace config."
                )

        # PLUGIN-PROMPT PRECHECK. A plugin prompt level (atdd-skill) is only the
        # treatment if the isolated agent can reach the plugin's MCP server at the
        # right tier. Unreached, every such cell quietly measures the prompt text
        # alone — the 2026-10-01 probe showed it fails silently. One billed call.
        from retort.playpen import prompt_plugins as _pp
        from retort.playpen.local_runner import CLAUDE_AGENT_ISOLATION_ARGS as _iso
        _plugin_levels = sorted({
            str(rc.get("prompt")) for rc in design.run_configs()
            if rc.get("prompt") in _pp.PROMPT_PLUGINS
            and (rc.get("agent") or "claude-code") == "claude-code"
        })
        for _lvl in _plugin_levels:
            try:
                _ok, _msg = _pp.preflight(_lvl, _iso)
            except FileNotFoundError as _exc:
                _ok, _msg = False, str(_exc)
            if not _ok:
                raise click.ClickException(
                    f"PLUGIN PREFLIGHT FAILED for prompt level {_lvl!r} — {_msg}\n"
                    "  If the MCP server needs sign-in, run /mcp in an interactive "
                    "claude session and authenticate, then retry."
                )
            click.echo(f"Plugin preflight ({_lvl}): {_msg}")

    # Capture the FULL stack this experiment runs on — versions, model revisions,
    # sampling params, agent config, harness settings — and write it beside the
    # data. A pass-proportion is meaningless without the stack it was measured on:
    # every wrong conclusion so far (temp=1.0 sampling, the /var playpen the agent
    # couldn't write to, the omp-vs-hermes agent swap) came from a stack variable
    # nobody recorded. The manifest is a reported result, not a debug aid.
    try:
        from retort.reporting import provenance as _prov
        _presets = None
        _backend = None
        if workspace_config.playpen.stack_presets:
            import yaml as _yaml
            _registry = _yaml.safe_load(
                (config_dir / workspace_config.playpen.stack_presets).read_text()
            ) or {}
            _presets = _registry.get("presets")
            _backend = ((_registry.get("serving") or {}).get("backend") or "omlx")
        _manifest = _prov.capture(
            repo=Path(__file__).resolve().parents[2],
            config_dir=config_dir,
            playpen_config=workspace_config.playpen,
            stack_presets=_presets,
            serving_backend=_backend,
            model_ids=[
                str(rc.get("model")) for rc in design.run_configs() if rc.get("model")
            ],
            # Which agents the design ACTUALLY runs, so provenance records the
            # stack that ran rather than every stack installed on the box.
            agents=sorted({str(rc.get("agent") or "claude-code")
                           for rc in design.run_configs()}),
            prompt_levels=sorted({str(rc["prompt"]) for rc in design.run_configs()
                                  if rc.get("prompt")}),
            tooling_levels=sorted({str(rc["tooling"]) for rc in design.run_configs()
                                   if rc.get("tooling")}),
        )
        _path = _prov.write(_manifest, config_dir)
        click.echo("\nStack provenance (recorded to %s):" % _path.name)
        for _line in _prov.summarize(_manifest):
            click.echo(_line)
    except Exception as _exc:  # noqa: BLE001 — provenance must never block a run
        click.echo(f"  (provenance capture failed: {_exc})", err=True)

    click.echo("\nStarting experiment runs...")

    completed = 0
    failed = 0
    crashed = 0
    skipped = 0
    # Cells whose SERVING LAYER died under the agent (#59): not model results, so
    # left unrecorded (re-run on --resume). Two in a row stops the run — a server
    # that keeps dying would otherwise burn every remaining cell.
    serving_deaths = 0
    serving_death_streak = 0
    accumulated_cost = 0.0
    accumulated_tokens = 0
    # Harness self-check: consecutive runs where the agent wrote no files at all.
    # A blocked file tool scores false zeros that mimic a model incapability, so a
    # streak of them stops the experiment instead of poisoning the data.
    no_write_streak = 0
    no_write_abort_after = workspace_config.playpen.no_write_abort_after
    cost_limit = workspace_config.playpen.cost_limit_usd
    token_limit = workspace_config.playpen.token_limit

    # Reload-minimising order. When a cell change forces an expensive serving-
    # stack reload (a `stack` factor driving stack_presets — sampling params or,
    # later, different model weights), group all runs sharing a stack contiguously
    # so each stack loads exactly ONCE, and keep replicate-major *within* the
    # group. Without a reload cost, fall back to plain replicate-major (full
    # coverage first at lower replication). See _ordered_runs.
    # _reload_key_fn is computed once, above the dry-run block, so the preview and
    # this loop can never disagree about execution order.

    session = get_session(engine)
    try:
        # Replicate-major order: complete one full pass over every design cell
        # (full factor coverage) before starting the next replicate. So an
        # interrupted, resumed, or incrementally-sharded run yields complete
        # coverage at lower replication rather than full replication of a few
        # cells. Replicate is the outer loop; the design cells are the inner.
        # (When a reload key is set, runs are grouped by stack first — see above.)
        for rep, run_idx, run_config in _ordered_runs(
            design.run_configs(), reps, _reload_key_fn
        ):
                stack = StackConfig.from_run_config(run_config)
                config_key = json.dumps(run_config, sort_keys=True)
                label = f"[{run_idx+1}/{design.num_runs} rep {rep}/{reps}]"
                if only_rows is not None and run_idx not in only_rows:
                    continue
                if not _shard_owns(config_key, rep, shard_index, shard_total):
                    # Belongs to a different shard. Don't even mark it skipped —
                    # another polecat will pick it up.
                    continue
                if (config_key, rep) in skip_keys:
                    click.echo(f"  {label} {stack.language}/{stack.framework}/{stack.agent} — skip (resume)")
                    skipped += 1
                    continue
                # Self-repair mode: only run cells whose prior attempt failed and
                # left code to fix; skip the rest (nothing to repair).
                repair_prior = None
                if repair_from is not None:
                    repair_prior = _repair_prior_run(repair_from, stack.language, rep)
                    if repair_prior is None:
                        click.echo(f"  {label} {stack.language}/{stack.framework}/{stack.agent} — skip (no repairable prior)")
                        skipped += 1
                        continue
                click.echo(f"  {label} {stack.language}/{stack.framework}/{stack.agent}", nl=False)

                estimated_timeout = _estimate_run_timeout(
                    session, run_config, workspace_config.playpen.timeout_minutes
                )
                if estimated_timeout != runner.timeout_minutes:
                    click.echo(f" [timeout={estimated_timeout}m]", nl=False)
                runner.timeout_minutes = estimated_timeout

                env_id = runner.provision(stack, task)
                if repair_prior is not None:
                    _seed_repair_workspace(
                        runner.work_dir / env_id, repair_prior,
                        config_dir / "REQUIREMENTS.json",
                    )
                elif seed_from is not None:
                    _seed_continue_workspace(runner.work_dir / env_id, Path(seed_from))
                try:
                    artifacts = runner.execute(env_id, stack, task)
                    if artifacts.usage_limited:
                        # Not a model failure — the agent never got to do the
                        # work. Leave this cell UNRECORDED so --resume re-runs it,
                        # and stop the run so the remaining cells aren't burned
                        # against the same exhausted limit. (teardown via finally)
                        click.echo(" — usage limit (not recorded)", err=True)
                        raise _UsageLimitStop()
                    if artifacts.metadata.get("serving_died") == "true":
                        serving_deaths += 1
                        serving_death_streak += 1
                        _note_serving_death(config_dir, run_config, rep, artifacts,
                                            serving_death_streak)
                        continue  # teardown via finally; the cell stays unrecorded

                    # Harness self-check — STOP rather than record false zeros.
                    # A blocked file-write tool and a model that simply can't do
                    # the task are indistinguishable in the metrics (both produce
                    # no code, requirement_coverage 0). Recording those as model
                    # results is how a harness bug masquerades as a "capability
                    # wall" — it cost us ~10 experiments before it was caught.
                    #
                    # BUT only abort when the refusal actually blocked the work:
                    # the workspace must be byte-for-byte as seeded (wrote_nothing).
                    # Some agents (Hermes) emit a benign per-turn advisory —
                    # "File-mutation verifier: N file(s) were NOT modified this turn"
                    # — on any turn that happens not to write a file; that matches
                    # the refusal regex yet the run still produces a complete, passing
                    # implementation. Aborting on it discarded good 80B runs (exp-30).
                    _refusal = artifacts.metadata.get("tool_refusal")
                    if _refusal and artifacts.metadata.get("wrote_nothing") == "true":
                        raise click.ClickException(
                            f"HARNESS BROKEN — the agent's file tool was refused:\n"
                            f"    {_refusal}\n\n"
                            f"  Workspace: {artifacts.output_dir}\n"
                            f"  The agent could not write into its own playpen, so this "
                            f"run (and any like it) would score a FALSE ZERO that looks "
                            f"identical to a model that can't do the task.\n"
                            f"  Stopping so the harness can be fixed rather than "
                            f"recording garbage. Nothing was written for this cell; "
                            f"--resume will re-run it once fixed.\n"
                            f"  Known cause: playpens under a path the agent considers "
                            f"system-owned (e.g. macOS /var/folders). Playpens now live "
                            f"under ~/.retort/work."
                        )
                    if artifacts.metadata.get("wrote_nothing") == "true":
                        no_write_streak += 1
                        if (no_write_abort_after
                                and no_write_streak >= no_write_abort_after):
                            raise click.ClickException(
                                f"HARNESS SUSPECTED — {no_write_streak} consecutive runs "
                                f"wrote NO files at all.\n\n"
                                f"  Workspace: {artifacts.output_dir}\n"
                                f"  A model that can't do the task still *writes something*. "
                                f"Writing nothing, repeatedly, points at the harness (a "
                                f"blocked/mis-pathed file tool, a bad workspace, a serving "
                                f"layer that never returns tool calls) — not the model.\n"
                                f"  Stopping so it can be diagnosed rather than recording "
                                f"false zeros. Check the agent's stdout in the workspace "
                                f"(_agent_stdout.log). Set playpen.no_write_abort_after: 0 "
                                f"to disable this check."
                            )
                    else:
                        no_write_streak = 0

                    scores = collector.collect(artifacts, stack)

                    # Conformance gate: an agent-succeeded run whose tests never
                    # executed is not a valid success — record it as failed.
                    tests_failed = _tests_did_not_run(scores)

                    # Archive before teardown wipes the workspace. The spec gate
                    # below reads the archived code; the eval reads the just-
                    # computed mechanical scores from scores.json (the run isn't
                    # in the DB yet), so drop those alongside the code.
                    archived = _archive_run_workspace(
                        archive_root, run_config, rep, artifacts,
                        visibility=workspace_config.experiment.visibility,
                        # On --retry-failed this run supersedes a prior attempt's
                        # archive; replace it (preserving the old as rep<N>-failed)
                        # so the archive matches the scores we persist (#42).
                        replace_existing=retry_failed,
                    )
                    if archived is not None:
                        try:
                            (archived / "scores.json").write_text(json.dumps(scores.to_dict()))
                        except OSError:
                            pass

                    # Spec-conformance gate: a second-opinion eval (judge =
                    # evaluation.model) must confirm the code implements the
                    # task's requirements. Runs only when evaluation is enabled
                    # and the run is otherwise valid (agent succeeded + tests
                    # ran). The run fails only if two independent evals both
                    # fall short of full requirement coverage.
                    spec_failed = False
                    req_cov = None
                    if (workspace_config.evaluation.enabled
                            and artifacts.succeeded and not tests_failed
                            and archived is not None):
                        try:
                            spec_verdict, req_cov = _spec_conformance_passes(
                                archived,
                                workspace_config.evaluation,
                                workspace_config.experiment.visibility,
                                local_agents=workspace_config.playpen.local_agents,
                            )
                            # Only an explicit False (two real short opinions)
                            # fails the run; None (eval couldn't run) does not.
                            spec_failed = spec_verdict is False
                        except Exception as exc:
                            click.echo(f"  (spec gate crashed: {exc}; not gating)", err=True)

                    # Third gate: the answers must be RIGHT, not just present.
                    # A brazil run can implement every checklist item and still
                    # double-count the overlapping match files; requirement_coverage
                    # cannot see that, because it asks whether a capability exists.
                    # Scores below 1.0 mean a golden-answer assertion failed.
                    factual_failed = _factual_gate_failed(scores)
                    run_ok = (artifacts.succeeded and not tests_failed
                              and not spec_failed and not factual_failed)
                    # A run that never completed (agent crash / timeout kill /
                    # server unreachable) is not a data point — it is retried.
                    # A completed-but-gate-failed run IS a data point (progress).
                    run_crashed = not artifacts.succeeded

                    # DEFAULT self-repair: a gate-FAILURE (agent completed but fell
                    # short) gets ONE repair attempt, re-seeded with its own code +
                    # FEEDBACK.md. A crash has no artifact to repair; a --repair-from
                    # cell is already a repair. A second-try PASS is recorded like
                    # any run but flagged `_second_try` → HALF credit in analysis.
                    second_try = False
                    second_try_death = None
                    if (not run_ok and not run_crashed and not no_second_chance
                            and repair_from is None and archived is not None):
                        click.echo(" — 2nd chance…", nl=False)
                        # count the first attempt's spend toward the run totals
                        if artifacts.metadata:
                            try:
                                accumulated_cost += float(artifacts.metadata.get("total_cost_usd") or 0)
                            except (TypeError, ValueError):
                                pass
                        accumulated_tokens += artifacts.token_count or 0
                        prior = {"dir": archived, "status": "failed", "req_cov": req_cov}
                        env_id2 = runner.provision(stack, task)
                        try:
                            _seed_repair_workspace(
                                runner.work_dir / env_id2, prior,
                                config_dir / "REQUIREMENTS.json",
                            )
                            a2 = runner.execute(env_id2, stack, task)
                            if a2.metadata.get("serving_died") == "true":
                                # The server died under the REPAIR attempt: neither
                                # attempt is a complete measurement of the cell.
                                second_try_death = a2
                            elif not a2.usage_limited:
                                s2 = collector.collect(a2, stack)
                                tf2 = _tests_did_not_run(s2)
                                arch2 = _archive_run_workspace(
                                    archive_root, run_config, rep, a2,
                                    visibility=workspace_config.experiment.visibility,
                                    # the second-chance attempt supersedes attempt 1's
                                    # rep<N> archive — replace it so the archive holds
                                    # the workspace whose scores we record (#42).
                                    replace_existing=True,
                                )
                                if arch2 is not None:
                                    try:
                                        (arch2 / "scores.json").write_text(json.dumps(s2.to_dict()))
                                    except OSError:
                                        pass
                                sf2 = False
                                rc2 = None
                                if (workspace_config.evaluation.enabled and a2.succeeded
                                        and not tf2 and arch2 is not None):
                                    try:
                                        v2, rc2 = _spec_conformance_passes(
                                            arch2, workspace_config.evaluation,
                                            workspace_config.experiment.visibility,
                                            local_agents=workspace_config.playpen.local_agents)
                                        sf2 = v2 is False
                                    except Exception as exc:
                                        click.echo(f"  (2nd-chance gate crashed: {exc})", err=True)
                                # adopt the second attempt as the recorded result —
                                # but keep attempt 1's guard kill (stall/wall) on
                                # record, or it is lost with its artifacts (#56).
                                first_kill = (artifacts.metadata or {}).get("kill_reason")
                                if first_kill:
                                    a2.metadata = dict(a2.metadata or {})
                                    a2.metadata["first_attempt_kill_reason"] = first_kill
                                # ...and record the RUN's spend, not just the repair's:
                                # the repair continues attempt 1's work, so cost, time,
                                # tokens and turns are the sum of both (exp-106: $6.90,
                                # not the repair's $0.76). Attempt 1's share is kept as
                                # _attempt1_* metrics.
                                artifacts, scores = combine_attempts(artifacts, a2), s2
                                tests_failed, spec_failed, req_cov, archived = tf2, sf2, rc2, arch2
                                # Reassign factual_failed too — it is stored, and
                                # leaving attempt 1's value here would record the
                                # retry under the first attempt's verdict.
                                factual_failed = _factual_gate_failed(s2)
                                run_ok = (a2.succeeded and not tf2 and not sf2
                                          and not factual_failed)
                                run_crashed = not a2.succeeded
                                second_try = True
                        finally:
                            runner.teardown(env_id2)

                    if second_try_death is not None:
                        serving_deaths += 1
                        serving_death_streak += 1
                        _note_serving_death(config_dir, run_config, rep,
                                            second_try_death, serving_death_streak)
                        continue
                    serving_death_streak = 0

                    status = ("ok*" if (run_ok and second_try) else "ok" if run_ok
                              else "CRASH" if run_crashed else "FAIL")
                    score_str = ", ".join(
                        f"{k}={v:.2f}" for k, v in scores.to_dict().items()
                    )
                    token_str = ""
                    if artifacts.token_count > 0:
                        cost = artifacts.metadata.get("total_cost_usd", "0")
                        token_str = f" tokens={artifacts.token_count:,} cost=${float(cost):.4f}"
                    click.echo(f" — {status} ({artifacts.duration_seconds:.1f}s) [{score_str}]{token_str}")
                    if not artifacts.succeeded and artifacts.stderr:
                        click.echo(f"    error: {artifacts.stderr[:200]}", err=True)
                    elif tests_failed and artifacts.succeeded:
                        click.echo("    gate: tests did not run (test_coverage=0) — marked failed", err=True)
                    elif spec_failed:
                        click.echo(f"    gate: spec not met (requirement_coverage={req_cov} on two evals) — marked failed", err=True)
                    elif factual_failed:
                        click.echo("    gate: answers wrong (factual_accuracy<1.0) — marked failed", err=True)

                    # Store results
                    _store_run_result(
                        session, run_config, phase, run_idx, rep,
                        artifacts, scores,
                        design_row_id=run_config_to_row_id.get(config_key),
                        # factual_failed MUST be here. It drives `run_ok`, which
                        # sets the console verdict and the rep<N>-failed archive
                        # name — but the DB status comes from THIS argument, and
                        # omitting it recorded a failing run as `completed`. The
                        # monitor and every downstream query read the DB, so the
                        # gate fired everywhere except the place that counts.
                        conformance_reason=(
                            "tests did not run (test_coverage=0)" if tests_failed
                            else f"spec not met (requirement_coverage={req_cov})"
                            if spec_failed
                            else "answers wrong (factual_accuracy<1.0)"
                            if factual_failed else None
                        ),
                        conformance_failed=(tests_failed or spec_failed
                                            or factual_failed),
                        requirement_coverage=req_cov,
                        # a --repair-from cell is itself a repair (2nd attempt),
                        # so it too counts at half credit.
                        second_try=(second_try or repair_from is not None),
                    )
                    # Commit per-run so an interrupt loses at most one run.
                    session.commit()

                    if workspace_config.mlflow is not None:
                        from retort.mlflow_sink import log_run_to_mlflow
                        try:
                            log_run_to_mlflow(
                                workspace_config.mlflow,
                                workspace_config.experiment.name or "retort",
                                run_config, phase, run_idx, rep,
                                artifacts, scores,
                            )
                        except Exception as exc:
                            click.echo(f"  (mlflow log failed: {exc}; continuing)", err=True)

                    if run_ok:
                        completed += 1
                    elif run_crashed:
                        crashed += 1
                    else:
                        failed += 1

                    if artifacts.metadata:
                        try:
                            accumulated_cost += float(artifacts.metadata.get("total_cost_usd") or 0)
                        except (TypeError, ValueError):
                            pass
                    accumulated_tokens += artifacts.token_count or 0
                    if cost_limit is not None and accumulated_cost > cost_limit:
                        raise click.ClickException(
                            f"cost_limit_usd ${cost_limit:.2f} exceeded "
                            f"(accumulated ${accumulated_cost:.4f}) — aborting"
                        )
                    if token_limit is not None and accumulated_tokens > token_limit:
                        raise click.ClickException(
                            f"token_limit {token_limit:,} exceeded "
                            f"(accumulated {accumulated_tokens:,} tokens) — aborting"
                        )
                finally:
                    runner.teardown(env_id)
    except _UsageLimitStop:
        # Graceful stop: commit what finished, leave the limited + remaining
        # cells unrecorded. A plain `--resume` picks them up — no --retry-failed
        # needed, and no usage-limit casualty is mis-scored as a model failure.
        session.commit()
        click.echo(
            "\n⚠ Usage/rate limit reached — stopped cleanly. Completed cells are "
            "saved; the interrupted cell was NOT recorded. Resume with --resume "
            "once your limit resets.",
            err=True,
        )
    except Exception:
        session.rollback()
        raise
    finally:
        session.close()
        engine.dispose()
        # Post-experiment orphan sweep: anything an agent left running in the work
        # dir (a backgrounded server) would otherwise outlive this run and contend
        # with the next one's timings. See _reap_orphans_under.
        reap = getattr(runner, "reap_orphans", None)
        if reap is not None:
            reaped = reap()
            if reaped:
                click.echo(f"Reaped {len(reaped)} orphaned process(es) left by agents: {reaped}")

    summary = f"\nDone: {completed} completed, {failed} failed out of {total_runs}"
    if crashed:
        summary += f" ({crashed} crashed — retried on --resume)"
    if skipped:
        summary += f" ({skipped} skipped via resume)"
    if serving_deaths:
        summary += (f" ({serving_deaths} not recorded: the serving layer died — "
                    "re-run with --resume; see serving-deaths.jsonl)")
    click.echo(summary)


def _note_serving_death(config_dir: Path, run_config: dict, rep: int,
                        artifacts, streak: int) -> None:
    """Report a cell whose serving layer died under it, and keep the evidence.

    The cell is deliberately NOT written to retort.db: it is not a measurement of
    the model (#59 -- exp-91 recorded one as a model ``crashed`` with an empty
    error, and ``diagnose`` then called it GENUINE). ``serving-deaths.jsonl`` in
    the experiment directory keeps what is known -- the server's exit status
    (a signal names who stopped it) and the end of its log. Raises on the second
    death in a row: a server that keeps dying needs fixing, not more cells.
    """
    import datetime as _dt

    meta = artifacts.metadata or {}
    exit_desc = meta.get("serving_exit") or "status unknown"
    click.echo(f" — SERVING LAYER DIED ({exit_desc}); not recorded, "
               "re-run on --resume", err=True)
    tail = meta.get("serving_log_tail") or ""
    if tail:
        click.echo("    serving log ends: " + tail.splitlines()[-1][:200], err=True)
    try:
        with open(config_dir / "serving-deaths.jsonl", "a") as f:
            f.write(json.dumps({
                "at": _dt.datetime.now(_dt.timezone.utc).isoformat(timespec="seconds"),
                "run_config": run_config, "replicate": rep,
                "duration_seconds": artifacts.duration_seconds,
                "agent_exit_code": artifacts.exit_code,
                "kill_reason": meta.get("kill_reason"),
                "serving_exit": exit_desc, "serving_log_tail": tail,
                "agent_stderr_tail": (artifacts.stderr or "")[-1000:],
            }) + "\n")
    except OSError as exc:
        click.echo(f"    (could not write serving-deaths.jsonl: {exc})", err=True)
    if streak >= 2:
        raise click.ClickException(
            f"the serving layer died under {streak} consecutive cells — stopping "
            "rather than burning the rest of the design against it. Nothing was "
            "recorded for those cells; fix the server (see serving-deaths.jsonl and "
            "the serving log) and re-run with --resume.")


def _parse_shard(spec: str | None) -> tuple[int, int]:
    """Parse '--shard INDEX/TOTAL' into (index, total). None ⇒ (0, 1)."""
    if not spec:
        return (0, 1)
    if "/" not in spec:
        raise click.ClickException(
            f"--shard must be 'INDEX/TOTAL', got {spec!r} (e.g. '0/4')"
        )
    idx_str, _, total_str = spec.partition("/")
    try:
        idx = int(idx_str)
        total = int(total_str)
    except ValueError as exc:
        raise click.ClickException(f"--shard parts must be integers: {exc}") from None
    if total < 1:
        raise click.ClickException("--shard TOTAL must be ≥ 1")
    if idx < 0 or idx >= total:
        raise click.ClickException(f"--shard INDEX must be in [0, {total - 1}], got {idx}")
    return (idx, total)


def _parse_rows(spec: str | None) -> set[int] | None:
    """Parse '--rows 0-2,5' into {0, 1, 2, 5}. None ⇒ None (every row)."""
    if spec is None or not spec.strip():
        return None
    out: set[int] = set()
    for part in spec.split(","):
        part = part.strip()
        try:
            if "-" in part:
                lo, _, hi = part.partition("-")
                a, b = int(lo), int(hi)
                if a > b:
                    raise ValueError(f"descending range {part!r}")
                out.update(range(a, b + 1))
            else:
                out.add(int(part))
        except ValueError as exc:
            raise click.ClickException(f"--rows: bad entry {part!r}: {exc}") from None
    if any(r < 0 for r in out):
        raise click.ClickException("--rows: row indices must be >= 0")
    return out


def _estimate_run_timeout(session, run_config: dict, fallback_minutes: int) -> int:
    """Estimate a per-run timeout from historical _duration_seconds in the DB.

    Looks at completed runs with the same factor config first; if none exist,
    falls back to completed runs sharing the same language (the dominant cost
    driver). The adaptive estimate ``ceil(max_observed * 1.5 / 60)`` only ever
    *extends* the configured budget: the result is clamped to
    ``[fallback_minutes, fallback_minutes * 3]``. It never returns less than the
    configured ``timeout_minutes`` — otherwise an early run (before any slow
    run exists to raise the ceiling) could be killed below the user's budget,
    producing a false all-zeros timeout. Returns ``fallback_minutes`` when no
    history is available.
    """
    import math

    from retort.storage.models import ExperimentRun, RunResult, RunStatus

    config_json = json.dumps(run_config, sort_keys=True)

    all_completed = (
        session.query(ExperimentRun.run_config_json, RunResult.value)
        .join(RunResult, RunResult.run_id == ExperimentRun.id)
        .filter(
            ExperimentRun.status == RunStatus.completed,
            RunResult.metric_name == "_duration_seconds",
        )
        .all()
    )

    exact = [v for cfg, v in all_completed if cfg == config_json]
    if exact:
        durations = exact
    else:
        language = run_config.get("language", "")
        durations = [
            v for cfg, v in all_completed
            if language and json.loads(cfg).get("language") == language
        ]

    if not durations:
        return fallback_minutes

    estimated = math.ceil(max(durations) * 1.5 / 60)
    # Adaptive timeout only extends: never below the configured budget, never
    # above 3x it. Clamping the lower bound to fallback_minutes (rather than 5)
    # prevents early, history-poor runs from being killed under budget.
    return max(fallback_minutes, min(estimated, fallback_minutes * 3))


def _shard_owns(config_key: str, rep: int, shard_index: int, shard_total: int) -> bool:
    """Deterministic per-(cell, replicate) sharding.

    A simple modulo over a hash of the (config, replicate) string. Stable
    across runs and across processes — every shard sees the same partition
    so two polecats with --shard 0/4 and --shard 1/4 never both pick the
    same cell.
    """
    if shard_total <= 1:
        return True
    import hashlib
    digest = hashlib.sha1(f"{config_key}#{rep}".encode()).digest()
    bucket = int.from_bytes(digest[:4], "big") % shard_total
    return bucket == shard_index


class _UsageLimitStop(Exception):
    """Raised mid-run when the agent hit a usage/rate limit, to stop the run
    cleanly without recording the interrupted (or remaining) cells as failures."""


# --- command modules: imported so their commands register on the shared groups.
# They import their groups from retort.commands._group, never from this module.
from retort.commands import (  # noqa: E402,F401
    analysis,
    metaharness,
    monitoring,
    rebuild,
    reporting,
    scoring,
    utility,
    workspace,
)

if __name__ == "__main__":
    main()
