"""`retort metaharness ...` — metaharness as the routing agent for an experiment.

`route` asks @metaharness/router which stack runs each language cell and writes the
routed design + its receipt into an experiment directory; `retort run --design` then
executes it. See src/retort/metaharness_router.py for what is trained on what.

`ramp` is the cold start, for a task with no history to route from: climb a ladder of
stacks from the cheapest, rerunning only the cells that failed, until each succeeds. See
src/retort/metaharness_ramp.py.

`develop` hands a staged development task to @metaharness/router's develop(): per-stage
ladders of (model, effort) rungs, priors from optimal.json, and every attempt remembered in
Darwin's SIM memory. `attempt` is its callback: one stage at one rung as a retort run. See
src/retort/metaharness_develop.py.
"""
from __future__ import annotations

import json
from pathlib import Path

import click

from retort.commands._group import main


@main.group("metaharness")
def metaharness() -> None:
    """Metaharness as a routing agent (local Hermes vs cheapest frontier model+effort)."""


@metaharness.command("route")
@click.option("--task", default="rest-api-crud", show_default=True,
              help="optimal.json task to route (rest-api-crud | brazil-soccer-mcp).")
@click.option("--language", "languages", multiple=True,
              help="Language to route (repeatable). Default: every language optimal.json has for the task.")
@click.option("--feed", "feeds", multiple=True,
              help="optimal.json path/URL, or 'published' (repeatable: merged, earlier wins). "
                   "Default: config routing_agent.feed, else discovery (local optimal.json first).")
@click.option("--out", "out_dir", type=click.Path(file_okay=False), required=True,
              help="Experiment directory: writes design.csv and metaharness-routes.json there.")
@click.option("--prompt", default="neutral", show_default=True,
              help="prompt factor level for every routed cell (the training rows ran at neutral).")
@click.option("--min-n", type=int, default=None,
              help="Override routing_agent.min_n: a candidate needs >= N runs in the cell.")
@click.option("--max-minutes", type=float, default=None,
              help="Override routing_agent.max_minutes: drop candidates slower than this (cell mean).")
def route_cmd(task: str, languages: tuple[str, ...], feeds: tuple[str, ...], out_dir: str,
              prompt: str, min_n: int | None, max_minutes: float | None) -> None:
    """Route each language cell with @metaharness/router, trained on optimal.json."""
    from retort import metaharness_router as mr

    try:
        spec = mr.load_spec()
        if min_n is not None:
            spec["min_n"] = min_n
        if max_minutes is not None:
            spec["max_minutes"] = max_minutes
        receipt = mr.route(list(feeds) or None, task, list(languages) or None, spec)
    except mr.RoutingError as exc:
        raise click.ClickException(str(exc)) from exc

    out = Path(out_dir)
    out.mkdir(parents=True, exist_ok=True)
    mr.write_design(receipt, out / "design.csv", prompt=prompt)
    (out / mr.ROUTES_FILE).write_text(json.dumps(receipt, indent=1) + "\n")

    r = receipt["router"]
    for src in (receipt["trained_on"] if isinstance(receipt["trained_on"], list)
                else [receipt["trained_on"]]):
        click.echo(f"Trained on {src['source']} (generated {src['generated_at']}, "
                   f"{src['master_db_runs']} master.db runs)")
    click.echo(f"Routed {len(receipt['cells'])} cells of {task} with {r['package']} {r['version']} "
               f"(k={receipt['settings']['k']}, bar={receipt['settings']['quality_bar']}):")
    for c in receipt["cells"]:
        ev = c["evidence"] or {}
        click.echo(f"  {c['language']:11} -> {c['candidate']:48} predicted {c['predicted_quality']:.2f} "
                   f"(n={ev.get('n')}), ${c['router_cost']:.3f}/run"
                   f"{'' if c['met_bar'] else '  [NO CANDIDATE MET THE BAR]'}")
    for d in receipt.get("differs_from_feed", []):
        click.echo(f"  note: {d['language']}: metaharness picked {d['metaharness']}, "
                   f"optimal.json's cheapest is {d['optimal_json_cheapest']}")
    click.echo(f"Wrote {out / 'design.csv'} and {out / mr.ROUTES_FILE}")


@metaharness.command("ramp")
@click.option("--dir", "exp_dir", type=click.Path(file_okay=False, exists=True), default=".",
              show_default=True, help="Experiment directory holding workspace.yaml and ramp.yaml.")
@click.option("--dry-run", is_flag=True, help="Write each rung's design and print the plan; run nothing.")
@click.option("--start-rung", type=int, default=0, show_default=True,
              help="Resume an interrupted ramp: rungs below this are judged from retort.db, not rerun.")
def ramp_cmd(exp_dir: str, dry_run: bool, start_rung: int) -> None:
    """Climb ramp.yaml's ladder (cheapest first) until each language cell succeeds.

    Each rung is its own sub-experiment (rung<N>-<model>/, a copy of workspace.yaml) run
    by an ordinary `retort run --design design.csv --resume`, from a fresh workspace;
    only cells that failed the rung below move up. The receipt (ramp.json) is rewritten
    after every rung.
    """
    from retort import metaharness_ramp as ramp

    try:
        receipt = ramp.ramp(Path(exp_dir), dry_run=dry_run, start_rung=start_rung, echo=click.echo)
    except ramp.RampError as exc:
        raise click.ClickException(str(exc)) from exc
    if dry_run:
        return
    click.echo("Minimum stack per language:")
    for lang, stack in receipt["minimum"].items():
        click.echo(f"  {lang:11} {stack or 'NOTHING ON THE LADDER SUCCEEDED'}")
    click.echo(f"Total ${receipt['cost_usd_total']:.2f}, {receipt['duration_s_total'] / 60:.0f} min "
               f"agent time. Receipt: {Path(exp_dir) / ramp.RECEIPT_FILE}")


@metaharness.command("develop")
@click.option("--dir", "exp_dir", type=click.Path(file_okay=False, exists=True), default=".",
              show_default=True, help="Experiment directory holding workspace.yaml and develop.yaml.")
@click.option("--dry-run", is_flag=True,
              help="Seed the priors and print each stage's rung order and skips; run nothing.")
@click.option("--optimal-json", type=click.Path(dir_okay=False, exists=True), default=None,
              help="optimal.json for priors (default: the repo's).")
def develop_cmd(exp_dir: str, dry_run: bool, optimal_json: str | None) -> None:
    """Let metaharness drive a staged development task, learning as it goes.

    Stages, ladders and priors come from develop.yaml. The receipt is develop.json, and the
    learned memory is develop-sim.json (Darwin SimMemory).
    """
    from retort import metaharness_develop as md

    try:
        rc = md.develop(Path(exp_dir).resolve(), dry_run=dry_run,
                        optimal_path=Path(optimal_json).resolve() if optimal_json else None)
    except md.DevelopError as exc:
        raise click.ClickException(str(exc)) from exc
    raise SystemExit(rc)


@metaharness.command("attempt")
@click.option("--dir", "exp_dir", type=click.Path(file_okay=False, exists=True), required=True)
@click.option("--stage", required=True)
@click.option("--rung-json", required=True, help="The rung, as the router passes it.")
@click.option("--index", type=int, required=True, help="Attempt index within the stage.")
@click.option("--seed-from", type=click.Path(file_okay=False, exists=True), default=None,
              help="Continue from this earlier stage's archived run directory.")
@click.option("--feedback-json", default=None,
              help="The router's failure notes for this attempt (ADR-327 feedback), as JSON.")
@click.option("--repair-of-json", default=None,
              help="The best failed attempt to repair (rung, score, diagnosis, result), as JSON.")
def attempt_cmd(exp_dir: str, stage: str, rung_json: str, index: int, seed_from: str | None,
                feedback_json: str | None, repair_of_json: str | None) -> None:
    """Run ONE develop stage attempt; print its result as one JSON line (develop's callback)."""
    from retort import metaharness_develop as md

    try:
        res = md.run_attempt(Path(exp_dir).resolve(), stage, json.loads(rung_json), index, seed_from,
                             feedback=json.loads(feedback_json) if feedback_json else None,
                             repair_of=json.loads(repair_of_json) if repair_of_json else None)
    except (md.DevelopError, ValueError) as exc:
        res = {"harness_error": str(exc)}
    click.echo(json.dumps(res))
