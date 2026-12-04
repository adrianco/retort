"""`retort metaharness ...` — metaharness as the routing agent for an experiment.

`route` asks @metaharness/router which stack runs each language cell and writes the
routed design + its receipt into an experiment directory; `retort run --design` then
executes it. See src/retort/metaharness_router.py for what is trained on what.
"""
from __future__ import annotations

import json
from pathlib import Path

import click

from retort.cli import main


@main.group("metaharness")
def metaharness() -> None:
    """Metaharness as a routing agent (local Hermes vs cheapest frontier model+effort)."""


@metaharness.command("route")
@click.option("--task", default="rest-api-crud", show_default=True,
              help="optimal.json task to route (rest-api-crud | brazil-soccer-mcp).")
@click.option("--language", "languages", multiple=True,
              help="Language to route (repeatable). Default: every language optimal.json has for the task.")
@click.option("--feed", type=click.Path(exists=True), default=None,
              help="Routing feed to train on (default: the repo's optimal.json).")
@click.option("--out", "out_dir", type=click.Path(file_okay=False), required=True,
              help="Experiment directory: writes design.csv and metaharness-routes.json there.")
@click.option("--prompt", default="neutral", show_default=True,
              help="prompt factor level for every routed cell (the training rows ran at neutral).")
def route_cmd(task: str, languages: tuple[str, ...], feed: str | None, out_dir: str,
              prompt: str) -> None:
    """Route each language cell with @metaharness/router, trained on optimal.json."""
    from retort import metaharness_router as mr

    try:
        data = mr.load_feed(feed)
        receipt = mr.route(data, task, list(languages) or None)
    except mr.RoutingError as exc:
        raise click.ClickException(str(exc)) from exc

    out = Path(out_dir)
    out.mkdir(parents=True, exist_ok=True)
    mr.write_design(receipt, out / "design.csv", prompt=prompt)
    (out / mr.ROUTES_FILE).write_text(json.dumps(receipt, indent=1) + "\n")

    r, src = receipt["router"], receipt["trained_on"]
    click.echo(f"Trained on {src['path']} (generated {src['generated_at']}, "
               f"{src['master_db_runs']} master.db runs)")
    click.echo(f"Routed {len(receipt['cells'])} cells of {task} with {r['package']} {r['version']} "
               f"(k={receipt['settings']['k']}, bar={receipt['settings']['quality_bar']}):")
    for c in receipt["cells"]:
        ev = c["evidence"] or {}
        click.echo(f"  {c['language']:11} -> {c['candidate']:48} predicted {c['predicted_quality']:.2f} "
                   f"(n={ev.get('n')}), ${c['router_cost']:.3f}/run"
                   f"{'' if c['met_bar'] else '  [NO CANDIDATE MET THE BAR]'}")
    for d in receipt["differs_from_feed"]:
        click.echo(f"  note: {d['language']}: metaharness picked {d['metaharness']}, "
                   f"optimal.json's cheapest is {d['optimal_json_cheapest']}")
    click.echo(f"Wrote {out / 'design.csv'} and {out / mr.ROUTES_FILE}")
