"""The click command groups, and the CLI plumbing shared by more than one command.

Every command module imports its group from here (``from retort.commands._group
import main``) rather than from ``retort.cli``, so importing any command module on
its own works and no module needs a re-export hub. ``retort.cli`` defines the
``run`` command on ``main`` and imports every command module so they register.
"""
from __future__ import annotations

import json
import sys

import click

from retort import __version__
from retort.design.factors import FactorRegistry


@click.group()
@click.version_option(version=__version__, prog_name="retort")
def main() -> None:
    """Retort — Platform Evolution Engine.

    Distill the best from the combinatorial mess.
    """


@main.group()
def design() -> None:
    """Design matrix generation commands."""


@main.group()
def report() -> None:
    """Analysis and reporting commands."""


@main.group()
def plugin() -> None:
    """Plugin management commands."""


@main.group()
def export() -> None:
    """Export experiment data for downstream analysis."""


@main.group()
def tasks() -> None:
    """Task registry commands (the task sources retort can run)."""


def _load_factors(config_path: str | None) -> FactorRegistry:
    """Load factors from a YAML config file or JSON stdin."""
    if config_path is not None:
        return _load_from_yaml(config_path)
    else:
        return _load_from_stdin()


def _load_from_yaml(path: str) -> FactorRegistry:
    """Load factors from a workspace YAML file."""
    try:
        import yaml
    except ImportError:
        click.echo(
            "Error: pyyaml required for --config. Install with: pip install pyyaml",
            err=True,
        )
        sys.exit(1)

    with open(path) as f:
        data = yaml.safe_load(f)

    factors_spec = data.get("factors", {})
    if not factors_spec:
        click.echo(f"Error: no 'factors' key found in {path}", err=True)
        sys.exit(1)

    registry = FactorRegistry()
    for name, spec in factors_spec.items():
        levels = spec if isinstance(spec, list) else spec.get("levels", [])
        registry.add(name, levels)
    return registry


def _load_from_stdin() -> FactorRegistry:
    """Load factors from JSON on stdin."""
    if sys.stdin.isatty():
        click.echo(
            "Error: no --config provided and stdin is a TTY. "
            "Pipe JSON factor spec or use --config.",
            err=True,
        )
        sys.exit(1)

    data = json.load(sys.stdin)
    return FactorRegistry.from_dict(data)
