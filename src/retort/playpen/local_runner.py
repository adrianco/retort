"""Local playpen runner — executes agents directly on the host.

No Docker required. Each run gets an isolated temp directory.
The agent CLI is invoked with the task prompt and the output
is collected for scoring.
"""

from __future__ import annotations

import json
import logging
import os
import re
import shutil
import signal
import shlex
import subprocess
import sys
import tempfile
import time
import uuid
from pathlib import Path
from typing import TYPE_CHECKING

from retort.config.schema import LocalAgentConfig, LocalInferenceCost
from retort.playpen.prompt_plugins import claude_isolation_args
from retort.playpen.runner import (
    RunArtifacts,
    StackConfig,
    TaskSpec,
    stack_metadata,
)

if TYPE_CHECKING:
    from retort.playpen.stack_reload import OmlxStackManager

logger = logging.getLogger(__name__)

# Files/dirs that are seeded into the workspace (task spec, support data, the
# agent's own telemetry) rather than produced by the agent. Excluded from the
# progress fingerprint so the stall detector keys on the agent *writing code*.
_PROGRESS_SKIP_DIRS = {".git", "data", "__pycache__", "node_modules", "target", ".venv", "venv"}
_PROGRESS_SKIP_FILES = {
    "_agent_stdout.log", "_agent_stderr.log", ".hermes_usage.json",
    "_hermes_session.jsonl",
    # Written by retort AFTER the stack reload, before the agent starts. Must be
    # skipped or it counts as "the agent wrote something" — which would defeat
    # both the stall detector and the no-write guard (the guard that caught
    # exp-49's three empty 80B cells instead of recording them as false zeros).
    "_effective_stack.json",
    "TASK.md", "stack.json", "README.md", "prompts.txt",
}


def _playpen_root() -> Path:
    """Root for playpen workspaces — under $HOME, never the system temp dir.

    Agents refuse to write into paths they consider system-owned (macOS
    ``mkdtemp`` returns ``/var/folders/...``, and ``/var`` trips Hermes'
    sensitive-path guard). Keeping playpens under ``~/.retort/work`` lets the
    agent's normal file tools work.

    Deliberately OUTSIDE the repo. Scratch here reached 3,326 workspaces and
    510,863 files; git stats the working tree even for ignored paths, so a
    repo-local root would slow every git command in the repo several-fold. It
    also bounds the blast radius of a mis-pathed agent — see
    ``_assert_inside_playpen_root``. Override with ``RETORT_HOME``.
    """
    base = os.environ.get("RETORT_HOME")
    root = (Path(base).expanduser() if base else Path.home() / ".retort") / "work"
    root.mkdir(parents=True, exist_ok=True)
    return root


#: Paths a playpen must never be, even if it somehow resolved under the root.
#: Checked against BOTH the raw and the resolved path: on macOS /tmp is a
#: symlink to /private/tmp, so resolving first let "/tmp" slip straight through.
_FORBIDDEN_WORKSPACES = ("/", "/Users", "/home", "/tmp", "/private/tmp",
                         "/var", "/private/var")


def _assert_inside_playpen_root(workspace: Path, root: Path | None = None, *,
                                what: str) -> None:
    """Refuse to run an agent anywhere but inside the playpen root.

    WHY. An agent once ran with ``cwd=$HOME`` and wrote an entire bookshop
    implementation into the home directory — ``~/README.md`` still reads
    "# Book Collection REST API", beside app.go, books.db and several project
    directories. Nothing failed, because the writes SUCCEEDED; they just landed
    somewhere nobody looked for weeks.

    The harness already guards the opposite case — a run that writes NOTHING
    aborts as a suspected harness fault. There was no guard for writing to the
    WRONG PLACE, which is the more dangerous of the two: a coding agent pointed
    at the repo could edit ``src/``, ``experiments/`` or ``master.db`` and
    silently corrupt results rather than merely littering.

    Raising here turns that silent success into a startup failure.
    """
    # Validate against the runner's OWN work_dir when it has one. A caller that
    # explicitly configures a work_dir has declared where playpens belong, and
    # checking against the global default instead would reject that valid setup
    # while still not catching anything extra.
    root = (root or _playpen_root()).resolve()
    try:
        resolved = workspace.resolve()
    except OSError as exc:                       # unresolvable path is also a refusal
        raise RuntimeError(f"{what}: cannot resolve workspace {workspace}: {exc}")

    if (str(resolved) in _FORBIDDEN_WORKSPACES
            or str(workspace) in _FORBIDDEN_WORKSPACES
            or resolved == Path.home().resolve()):
        raise RuntimeError(
            f"{what}: refusing to run an agent in {resolved} — that is a home or "
            f"system directory, not a playpen. Expected something under {root}."
        )
    if not resolved.is_relative_to(root):
        raise RuntimeError(
            f"{what}: workspace {resolved} is outside the playpen root {root}. "
            f"Refusing to start: an agent writing here would land outside its "
            f"sandbox (this is how a bookshop implementation ended up in $HOME). "
            f"Set RETORT_HOME if the root is meant to be elsewhere."
        )


def _progress_fingerprint(workspace: Path) -> tuple[int, int, int]:
    """(file_count, total_size, max_mtime_ns) over agent-produced files.

    A change in this fingerprint between polls means the agent wrote or grew a
    file — i.e. it is making productive progress. Seeded/support files and the
    agent's own logs are excluded so provisioning doesn't read as progress.
    """
    count = 0
    size = 0
    mtime_ns = 0
    for root, dirs, files in os.walk(workspace):
        dirs[:] = [d for d in dirs if d not in _PROGRESS_SKIP_DIRS]
        for name in files:
            if name in _PROGRESS_SKIP_FILES or name.endswith((".stdout", ".stderr")):
                continue
            try:
                st = (Path(root) / name).stat()
            except OSError:
                continue
            count += 1
            size += st.st_size
            if st.st_mtime_ns > mtime_ns:
                mtime_ns = st.st_mtime_ns
    return count, size, mtime_ns


def _kill_proc_tree(proc: subprocess.Popen) -> None:
    """SIGTERM then SIGKILL the process's whole session (agent + children)."""
    for sig in (signal.SIGTERM, signal.SIGKILL):
        try:
            os.killpg(os.getpgid(proc.pid), sig)
        except (ProcessLookupError, PermissionError):
            return
        try:
            proc.wait(timeout=5)
            return
        except subprocess.TimeoutExpired:
            continue


def _pids_with_cwd_under(root: Path) -> list[int]:
    """PIDs (this user's, not ours) whose working directory is inside ``root``.

    Best-effort via ``lsof``: returns [] if it is missing or fails, so a cleanup
    never breaks a run.
    """
    try:
        out = subprocess.run(
            ["lsof", "-a", "-u", str(os.getuid()), "-d", "cwd", "-Fpn"],
            capture_output=True, text=True, timeout=20,
        ).stdout
    except (OSError, subprocess.SubprocessError):
        return []
    try:
        root_s = str(root.resolve())
    except OSError:
        return []
    pids: list[int] = []
    pid: int | None = None
    for line in out.splitlines():
        if line.startswith("p"):
            pid = int(line[1:]) if line[1:].isdigit() else None
        elif line.startswith("n") and pid is not None:
            path = line[1:]
            if (path == root_s or path.startswith(root_s + os.sep)) and pid != os.getpid():
                pids.append(pid)
    return pids


def _reap_orphans_under(root: Path, grace_secs: float = 3.0) -> list[int]:
    """Kill every process still running inside ``root`` — a finished playpen.

    WHY. An agent that starts a server in the background (``uvicorn --reload &``,
    ``./bookserver &``, ``nohup``/``setsid``) leaves it running after the agent
    exits. ``_kill_proc_tree`` only fires when a guard kills the run, and a
    daemonised server has left the process group anyway. On 2026-09-29 ten such
    orphans were found, aged 2 hours to 68 days: one ``uvicorn --reload`` had used
    ~9% CPU through 26 days of experiments (contaminating wall-clock, which retort
    measures), and others held ports 8000/3000 that a later run's server would
    collide with — a failure indistinguishable from the model's. Matching on the
    working directory catches the daemonised ones a process-group kill misses.

    Returns the PIDs signalled. SIGTERM, then SIGKILL for anything left after
    ``grace_secs``.
    """
    pids = _pids_with_cwd_under(root)
    if not pids:
        return []
    for p in pids:
        try:
            os.kill(p, signal.SIGTERM)
        except (ProcessLookupError, PermissionError):
            pass
    deadline = time.monotonic() + grace_secs
    alive = list(pids)
    while alive and time.monotonic() < deadline:
        time.sleep(0.2)
        alive = [p for p in alive if _pid_alive(p)]
    for p in alive:
        try:
            os.kill(p, signal.SIGKILL)
        except (ProcessLookupError, PermissionError):
            pass
    logger.warning("Reaped %d orphaned process(es) left in %s: %s", len(pids), root, pids)
    return pids


def _pid_alive(pid: int) -> bool:
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        return True
    return True


def _agent_activity_paths(harness: str, env: dict[str, str]) -> tuple[Path, ...]:
    """Files an agent writes once per turn, used by the stall guard as progress.

    Only Hermes needs it today (oneshot mode prints nothing until the end). Safe
    because only one experiment runs at a time on this machine (CLAUDE.md), so the
    session store's activity is this run's.
    """
    if harness == "hermes":
        home = _hermes_home(env)
        return (home / "state.db-wal", home / "lcm.db-wal")
    return ()


def _hermes_home(env: dict[str, str] | None) -> Path:
    """Hermes' data dir for this run: ``HERMES_HOME`` if the run's env sets it."""
    return Path((env or {}).get("HERMES_HOME") or Path.home() / ".hermes")


def _run_with_progress_guard(
    cmd: list[str],
    *,
    cwd: Path,
    env: dict[str, str],
    hard_wall_secs: int,
    stall_secs: int,
    poll_secs: int = 15,
    activity_paths: tuple[Path, ...] = (),
) -> tuple[int, str, str, float, str | None]:
    """Run ``cmd`` under two independent limits, returning
    ``(returncode, stdout, stderr, elapsed, kill_reason)``.

    - **hard wall** (``hard_wall_secs``): an absolute backstop set high, so
      genuinely slow-but-productive work is allowed to finish. ``kill_reason`` →
      ``"hard_wall"``.
    - **stall** (``stall_secs``, 0 disables): kill early when the run makes NO
      progress for this long — neither new agent output nor any workspace file
      change. This is the *unproductive loop / hang* guard, so a stuck run dies
      in minutes instead of burning the whole wall. ``kill_reason`` → ``"stall"``.

    A run that streams output or keeps writing files resets the stall clock every
    poll, so long single-turn generation is never mistaken for a stall.

    ``activity_paths`` are extra files whose modification counts as progress. They
    exist because some agents show NEITHER signal while working: Hermes in oneshot
    mode prints nothing until it finishes, and a turn that only reads files changes
    no workspace file. On 2026-10-19 ThinkingCap-Qwen3.8-27B (~12 tok/s, 2-4 min of
    thinking a turn) completed a tool-calling turn every 2-4 minutes on the hard task
    — visible in oMLX's log, prompt growing 22K -> 33K — and was killed at exactly 25
    minutes as "stalled". Hermes writes its session store (``state.db-wal``) once per
    turn, so watching it tells a slow-but-working agent from a hung one.
    """
    out_path = cwd / "_agent_stdout.log"
    err_path = cwd / "_agent_stderr.log"
    reason: str | None = None
    with open(out_path, "wb") as out_f, open(err_path, "wb") as err_f:
        proc = subprocess.Popen(
            cmd, cwd=cwd, env=env, stdout=out_f, stderr=err_f,
            # No agent reads stdin: the prompt is an argument. `codex exec` with a
            # non-TTY stdin that is merely OPEN blocks forever on "Reading additional
            # input from stdin..." -- found 2026-12-15 when a smoke driver launched
            # from a background shell hung Luna for 5 min with zero output. Runs
            # launched under nohup/</dev/null were fine, which is why it hid.
            stdin=subprocess.DEVNULL,
            start_new_session=True,
        )
        start = time.monotonic()
        last_progress = start
        last_signal: tuple[int, ...] = ()
        while True:
            try:
                proc.wait(timeout=poll_secs)
                break  # exited on its own
            except subprocess.TimeoutExpired:
                pass
            now = time.monotonic()
            try:
                out_sz = out_path.stat().st_size + err_path.stat().st_size
            except OSError:
                out_sz = 0
            fp = _progress_fingerprint(cwd)
            act = 0
            for ap in activity_paths:
                try:
                    act = max(act, ap.stat().st_mtime_ns)
                except OSError:
                    pass
            cur = (out_sz, *fp, act)
            if cur != last_signal:
                last_progress = now
                last_signal = cur
            if now - start > hard_wall_secs:
                reason = "hard_wall"
                break
            if stall_secs and (now - last_progress) > stall_secs:
                reason = "stall"
                break
        if reason:
            _kill_proc_tree(proc)
    elapsed = time.monotonic() - start
    try:
        stdout_text = out_path.read_text(errors="replace")
    except OSError:
        stdout_text = ""
    try:
        stderr_text = err_path.read_text(errors="replace")
    except OSError:
        stderr_text = ""
    rc = proc.returncode if proc.returncode is not None else 124
    return rc, stdout_text, stderr_text, elapsed, reason

#: Isolate the claude-code agent under test from the HOST's user configuration.
#:
#: Without these, `claude -p` in a playpen inherits everything the machine's owner
#: has installed. Probed 2026-09-29 (CLI 2.1.284) it loaded 6 MCP servers / 418 MCP
#: tools (ruvnet-brain, claude-flow, and the claude.ai Gmail / Docs / Drive /
#: Calendar connectors), the ruvnet-brain plugin's skills and hooks, and the user's
#: ~/.claude/CLAUDE.md — whose hook made the agent run a `search_ruvnet` query
#: before answering a one-line question. None of that is part of the stack being
#: measured, it differs per machine, and provenance.json recorded none of it.
#:
#: * ``--strict-mcp-config`` + an empty ``--mcp-config`` → no MCP servers at all.
#: * ``--setting-sources project,local`` → skip USER settings, which is what drops
#:   user-enabled plugins (skills + hooks) and the user CLAUDE.md. Auth still works
#:   (OAuth is not a setting), and the user settings carried no model/effort, so
#:   the `default` effort level means the same as before.
#:
#: NOT ``--bare``: it also stops reading OAuth/keychain credentials, which breaks
#: subscription auth. Built-in skills and the built-in agents-md/telemetry plugins
#: remain — they ship with the CLI, so they are part of the CLI version recorded.
CLAUDE_AGENT_ISOLATION_ARGS = (
    "--strict-mcp-config", "--mcp-config", '{"mcpServers":{}}',
    "--setting-sources", "project,local",
)

def _real_codex_home() -> Path:
    return Path(os.environ.get("CODEX_HOME") or Path.home() / ".codex")


def _make_clean_codex_home(dest: Path, real_home: Path,
                           tooling: str | None = None) -> Path:
    """A fresh CODEX_HOME holding ONLY a link to the owner's ``auth.json``.

    Codex isolation, the counterpart of CLAUDE_AGENT_ISOLATION_ARGS. The owner's
    CODEX_HOME carries config.toml (5 MCP servers — ruvnet-brain, ruflo,
    computer-use, node_repl, openaiDeveloperDocs — a plugin, and a default
    model + ``model_reasoning_effort``), AGENTS.md, and memories. exp-57..60's
    agents CALLED ruvnet-brain / ruflo ~240 times, and an effort=`default` cell ran
    at the owner's configured effort, not the model's. ``--ignore-user-config`` is
    NOT enough: probed 2026-09-30 (codex-cli 0.156.1), AGENTS.md still loaded under
    it. A clean home drops all of it (verified: agent reports no such instructions;
    `search_ruvnet` → "is not a function"; auth works). One home PER RUN, because
    Codex writes memories/state into it and a shared one would carry them between
    runs. Removed at teardown.
    """
    shutil.rmtree(dest, ignore_errors=True)
    dest.mkdir(parents=True)
    auth = real_home / "auth.json"
    if auth.exists():
        (dest / "auth.json").symlink_to(auth)
    # A tooling level with an MCP server adds back exactly that server (tooling_mcp).
    from retort.playpen.tooling_mcp import codex_config_toml, server_for
    server = server_for(tooling)
    if server is not None:
        (dest / "config.toml").write_text(codex_config_toml(server))
    return dest


#: Recorded in provenance so a reader (and `agent_context`) can see the isolation.
CODEX_AGENT_ISOLATION = ("CODEX_HOME=<fresh per-run dir with only a link to auth.json>",)

# Agent CLI commands — maps agent name to command builder
AGENT_COMMANDS: dict[str, list[str]] = {
    "claude-code": [
        "claude", "-p", "{prompt}",
        "--output-format", "text",
        "--max-turns", "50",
    ],
}

# Short aliases track the latest stable release; versioned aliases (e.g. "opus-4.6") pin to a specific release.
MODEL_ALIASES: dict[str, str] = {
    # Short aliases — update when a new model generation ships
    "opus": "claude-opus-4-7",
    "sonnet": "claude-sonnet-4-6",
    "haiku": "claude-haiku-4-5",
    # Versioned aliases — never change; enable cross-version comparisons
    "opus-4.6": "claude-opus-4-6",
    "opus-4.7": "claude-opus-4-7",
    "opus-4.8": "claude-opus-4-8",
    "sonnet-4.5": "claude-sonnet-4-5",
    "sonnet-4.6": "claude-sonnet-4-6",
    "sonnet-5": "claude-sonnet-5",
    "sonnet5": "claude-sonnet-5",
    "haiku-4.5": "claude-haiku-4-5",
    "fable-5": "claude-fable-5",
    # Opus 5 (2026-07). Verified callable: `claude -p --model claude-opus-5` self-reports
    # the id and bills, while a bogus id 404s — so acceptance proves real routing, not a
    # silent fallback to the CLI default. NOTE the bare `opus` alias above deliberately
    # still pins 4.7: changing it would retroactively repoint any existing config that
    # says `opus` (e.g. a --resume of an old experiment) at a different model.
    "opus-5": "claude-opus-5",
    "opus5": "claude-opus-5",
    # Fast-mode variant: a "<id>-fast" model level runs the same model with
    # Claude Code fast mode on (faster output) — handled in _build_agent_command.
    "opus-4.8-fast": "claude-opus-4-8-fast",
}


# Signatures an agent CLI emits when it's cut off by a usage / rate limit (a
# 5-hour or weekly cap, a 429, exhausted quota). A run that ends this way did NOT
# fail on the model's merits — it never got to do the work — so the caller treats
# it as "not attempted" (re-run on resume) rather than scoring it as a failure.
_USAGE_LIMIT_RE = re.compile(
    r"usage limit|rate.?limit|limit reached|limit will reset|too many requests"
    r"|\b429\b|insufficient.*quota|quota.*exceeded|/upgrade to increase",
    re.IGNORECASE,
)

# An agent whose file-writing tool is BLOCKED produces no code and scores a false
# zero — indistinguishable, in the metrics, from a model that simply can't do the
# task. That cost us ~10 experiments: playpens lived under macOS /var/folders, and
# Hermes refuses to write to anything under /var ("Refusing to write to sensitive
# system path"), so 41/48 runs in exp-27 were quietly fighting the harness.
# Detect it and stop the experiment rather than record garbage.
_TOOL_REFUSAL_RE = re.compile(
    r"Refusing to (?:write|create|modify)[^\n]{0,160}"
    r"|File-mutation verifier:[^\n]{0,160}NOT modified[^\n]{0,80}"
    r"|(?:permission denied|read-only file system)[^\n]{0,80}",
    re.IGNORECASE,
)


def _model_cli_args(model_level: str) -> list[str]:
    """``claude`` CLI args selecting a model factor/level.

    Returns ``--model <id>`` plus the fast-mode ``--settings`` when the level
    carries a ``-fast`` suffix. Fast mode is a Claude Code *setting*, not a
    distinct model ID, so the suffix is stripped and ``{"fastMode": true}`` is
    passed instead. Shared by the agent run and the second-opinion eval so both
    drive fast-mode models the same way. Empty input → no args.
    """
    if not model_level:
        return []
    resolved = MODEL_ALIASES.get(model_level, model_level)
    extra: list[str] = []
    if resolved.endswith("-fast"):
        resolved = resolved[: -len("-fast")]
        extra = ["--settings", '{"fastMode": true}']
    return ["--model", resolved, *extra]


#: Effort levels the `claude` CLI accepts for `--effort` (its "thinking level").
#: `default` is NOT one of them — it is retort's name for *passing no flag at all*,
#: which is what every run before exp-49 did. Keeping it as an explicit level means
#: the historical baseline is a addressable cell rather than an absence.
#: `xhigh` was missing until 2026-07-29 — `claude --help` lists it, and exp-49's
#: sweep therefore skipped a level that exists. Codex exposes the SAME five
#: (plus `ultra`, see CODEX_ONLY_EFFORT_LEVELS), so these five are exactly the
#: levels on which the two vendors can be compared like-for-like.
EFFORT_LEVELS = ("default", "low", "medium", "high", "xhigh", "max")

#: Levels Codex accepts that Claude does not. `ultra` sits ABOVE `max` on Sol,
#: Terra and Luna. It went unmeasured through exp-49 and exp-55 — both swept
#: low..max — because nothing named it: the codex path accepted it ad hoc while
#: this module's only list stopped at `max`. Naming it makes the gap visible to
#: the next person reading for what has and has not been measured.
CODEX_ONLY_EFFORT_LEVELS = ("ultra",)

#: Everything the codex harness will accept.
CODEX_EFFORT_LEVELS = EFFORT_LEVELS + CODEX_ONLY_EFFORT_LEVELS

#: Levels both `claude` and `codex` support — the matched set for a cross-vendor
#: effort comparison. `default` is excluded: it means "pass no flag", and the two
#: CLIs choose DIFFERENT defaults (Claude's sits near `high`; Codex Terra defaults
#: to `medium` and Sol to `low`), so it is not a common operating point.
CROSS_VENDOR_EFFORT_LEVELS = ("low", "medium", "high", "xhigh", "max")


def _effort_cli_args(effort_level: str) -> list[str]:
    """``claude`` CLI args selecting the thinking/reasoning effort factor.

    Empty or ``default`` → no flag, i.e. whatever the CLI chooses for that model.
    That is deliberately distinct from ``medium``: a probe across versions showed
    the default does NOT correspond to any single named level (Opus 4.7's default
    emitted a thinking block while its own ``low``/``medium``/``high`` emitted
    none), so collapsing "default" into a named level would silently mislabel
    every run recorded before this factor existed.

    Verified to take effect, not merely accepted (CLAUDE.md): with
    ``--output-format stream-json`` the response carries a ``thinking`` content
    block at ``max`` and none at ``low`` on Opus 4.7/4.8/5, and model output
    tokens rise monotonically with the level (Fable 5: 342 → 3499, ~10x).
    """
    if not effort_level or effort_level == "default":
        return []
    if effort_level not in EFFORT_LEVELS:
        raise ValueError(
            f"unknown effort level {effort_level!r}; expected one of {', '.join(EFFORT_LEVELS)}"
        )
    return ["--effort", effort_level]


#: `upstream` factor levels that mean "let OpenRouter route" (no pin).
_UNPINNED_UPSTREAM = frozenset({"", "any", "none", "default", "unpinned"})


def _upstream_pin(stack: StackConfig) -> list[str]:
    """The OpenRouter upstream(s) this cell pins, from the ``upstream`` factor (#47).

    OpenRouter fans one model id out across upstreams at differing quantization
    (kimi-k3: mxfp4 at some, fp8 at others), so an unpinned brokered run is a
    mixture over an uncontrolled stack factor. ``upstream: fireworks`` pins one
    provider slug; ``upstream: baseten|wafer`` allows exactly those. Pinning is
    what turns quantization at fixed weights into a designable factor.
    """
    raw = str(stack.extra.get("upstream") or "").strip()
    if raw.lower() in _UNPINNED_UPSTREAM:
        return []
    return [p.strip() for p in raw.split("|") if p.strip()]


def _lcm_env(lcm_cfg: object) -> dict[str, str]:
    """A preset's ``lcm:`` map as LCM_* env vars: ``{fresh_tail_max_tokens: 65536}`` ->
    ``{"LCM_FRESH_TAIL_MAX_TOKENS": "65536"}``. Booleans become "true"/"false"; a
    non-mapping (absent, null) yields nothing."""
    if not isinstance(lcm_cfg, dict):
        return {}
    out: dict[str, str] = {}
    for key, value in lcm_cfg.items():
        if value is None:
            continue
        name = str(key).upper()
        if not name.startswith("LCM_"):
            name = "LCM_" + name
        out[name] = ("true" if value else "false") if isinstance(value, bool) else str(value)
    return out


def _hermes_context_engine_problem(hermes_config: str | None) -> str | None:
    """Why the configured Hermes context engine would silently NOT load, or None.

    exp-119 smoke (2026-12-23): hermes-lcm >= 6d5b946 refuses to open an ``lcm.db``
    readable by group/other (mode 0644), Hermes logs "Context engine 'lcm' not found"
    and falls back to its built-in compressor, and the run proceeds at a different
    compaction policy with nothing in the result to show it. Fail the run up front
    instead. Also checks the plugin directory exists."""
    if not hermes_config or not Path(hermes_config).exists():
        return None
    try:
        import yaml as _yaml

        cfg = _yaml.safe_load(Path(hermes_config).read_text()) or {}
    except Exception:  # noqa: BLE001 — unreadable config is reported elsewhere
        return None
    engine = (cfg.get("context") or {}).get("engine")
    if engine != "lcm":
        return None
    home = Path(hermes_config).parent
    if not (home / "plugins" / "hermes-lcm").is_dir():
        return f"context.engine is lcm but {home / 'plugins' / 'hermes-lcm'} is missing"
    db = Path(os.environ.get("LCM_DATABASE_PATH") or home / "lcm.db")
    if db.exists() and db.stat().st_mode & 0o077:
        return (f"hermes-lcm refuses {db} with mode {oct(db.stat().st_mode & 0o777)}: "
                f"Hermes would fall back to its built-in compressor. chmod 600 {db}*")
    return None


def _serving_death_message(death: dict[str, str]) -> str:
    """The error text for a run whose serving layer died under it (#59)."""
    msg = f"SERVING LAYER DIED mid-run ({death.get('serving_exit') or 'status unknown'})"
    tail = death.get("serving_log_tail")
    if tail:
        msg += "; serving log ends:\n" + tail
    return msg


class LocalRunner:
    """Executes experiment runs in local temp directories.

    Each run gets a fresh directory with the task spec. The configured
    agent CLI is invoked and the resulting code is left in the directory
    for scoring.
    """

    def __init__(
        self,
        *,
        timeout_minutes: int = 30,
        stall_minutes: int = 0,
        max_turns: int = 30,
        default_model: str | None = None,
        default_thinking: str | None = None,
        local_agents: dict[str, LocalAgentConfig] | None = None,
        work_dir: Path | None = None,
        eval_model: str | None = None,
        local_inference_cost: LocalInferenceCost | None = None,
        prompts_dir: Path | None = None,
        stack_manager: OmlxStackManager | None = None,
    ) -> None:
        self.timeout_minutes = timeout_minutes
        # Stall guard: kill a run that makes no progress for this many minutes
        # (0 disables). Lets a high timeout_minutes be a backstop for slow-but-
        # productive work while unproductive loops still die fast.
        self.stall_minutes = stall_minutes
        # Reloads the local serving stack (oMLX model + sampling params) when a
        # cell's model factor names a different stack preset — the model-
        # selection point of a within-experiment sampling/quant sweep.
        self.stack_manager = stack_manager
        self.max_turns = max_turns
        self.default_model = default_model
        self.default_thinking = default_thinking
        self.local_agents = local_agents or {}
        # Playpens live under $HOME, NOT the system temp dir. On macOS mkdtemp()
        # lands in /var/folders/..., and agents' safety guards classify anything
        # under /var as a "sensitive system path" — Hermes then REFUSES every
        # write_file into the workspace ("Refusing to write to sensitive system
        # path: app.py"). A resilient model routes around it via the shell (burning
        # turns); a less resilient one writes nothing at all and scores a false
        # zero. This silently depressed every local Hermes run (41/48 in exp-27,
        # 6/6 in exp-26) until it was caught in exp-28.
        self.work_dir = work_dir or Path(tempfile.mkdtemp(
            prefix="retort-local-", dir=_playpen_root()
        ))
        self._envs: dict[str, _EnvInfo] = {}
        # repo-pr mode: env_id -> the cached base clone whose worktree this
        # playpen is, so execute() can capture the patch and teardown can
        # remove the worktree.
        self._repo_pr: dict[str, Path] = {}
        # When set, invoke evaluate-run skill after each successful run.
        self.eval_model = eval_model
        # When set, compute run cost from hardware model instead of agent-reported cost.
        self.local_inference_cost = local_inference_cost
        # Directory containing named prompt files (<name>.md) for the prompt factor.
        # None means prompt injection is disabled (factor absent or always "none").
        self.prompts_dir = prompts_dir

    def _write_effective_stack(self, workspace: Path, preset: str | None) -> None:
        """Record the stack as it stands AFTER the reload, per run.

        The experiment-level ``provenance.json`` is written once, before any cell
        runs — and the serving stack is reloaded *per cell*, after that. So its
        ``agent_config`` block records whatever the PREVIOUS experiment happened
        to leave behind: an exp-49 smoke run recorded exp-47's gpt-oss model and
        131072 context while actually running the 35B at 262144. For a multi-stack
        experiment one pre-run snapshot can never be right for every cell.

        This writes the effective config into the run's own workspace, so each
        archived run carries the stack it actually executed on. Best-effort: a
        failure here must never abort a run (the whole point is bookkeeping).
        """
        if self.stack_manager is None:
            return
        try:
            data: dict = {"preset": preset}
            cfg_path = (self.stack_manager.serving or {}).get("hermes_config")
            if cfg_path and Path(cfg_path).exists():
                import yaml as _yaml

                cfg = _yaml.safe_load(Path(cfg_path).read_text()) or {}
                # Record the EFFECTIVE agent config, including any per-preset
                # overrides. `verify_on_stop` is here because exp-62 varies it as
                # its only factor: a setting that is not recorded cannot be
                # verified afterwards, and CLAUDE.md's first principle is that a
                # parameter set-but-not-verified is worse than none.
                keys = ["model", "context_length", "max_turns", "verify_on_stop"]
                all_presets = getattr(self.stack_manager, "presets", {}) or {}
                overrides = (all_presets.get(preset) or {}).get("hermes") or {}
                keys += [str(k) for k in overrides if str(k) not in keys]
                data["hermes"] = {k: cfg.get(k) for k in keys}
                # Hermes keeps these NESTED (`agent.verify_on_stop`, `agent.max_turns`,
                # `model.context_length`), so the top-level reads above recorded null for
                # every run since exp-62 while verify_on_stop was in fact ON (found
                # 2026-12-05). Record the values from where Hermes reads them.
                agent = cfg.get("agent") or {}
                model_cfg = cfg.get("model") if isinstance(cfg.get("model"), dict) else {}
                security = cfg.get("security") or {}
                data["hermes_effective"] = {
                    "model": model_cfg.get("default"),
                    "context_length": model_cfg.get("context_length"),
                    "max_turns": agent.get("max_turns"),
                    "verify_on_stop": agent.get("verify_on_stop"),
                    "protected_instruction_files": security.get(
                        "protected_instruction_files", True),
                }
                # The context-engine plugin is part of the stack too (exp-119: an lcm
                # upgrade changed compaction). Record its git commit.
                lcm_dir = Path(cfg_path).parent / "plugins" / "hermes-lcm"
                if (cfg.get("context") or {}).get("engine") and lcm_dir.is_dir():
                    rev = subprocess.run(["git", "-C", str(lcm_dir), "rev-parse", "HEAD"],
                                         capture_output=True, text=True, timeout=10)
                    data["hermes_effective"]["context_engine"] = {
                        "engine": (cfg.get("context") or {}).get("engine"),
                        "lcm_plugin_commit": rev.stdout.strip() or None}
            presets = getattr(self.stack_manager, "presets", {}) or {}
            if preset in presets:
                p = presets[preset]
                data["preset_config"] = {
                    "model": p.get("model"),
                    "context_length": p.get("context_length"),
                    "context_threshold": p.get("context_threshold"),
                    "lcm": p.get("lcm"),
                    "sampling": p.get("sampling"),
                }
            # The server's actual command line: serving flags (MTP, KV-cache type, ...)
            # are parameters too, and stacks.yaml is intent, not proof (exp-103).
            cmds = getattr(self.stack_manager, "launch_cmds", None)
            if isinstance(cmds, list) and cmds:
                data["server_launch_cmds"] = cmds
            # oMLX >= 0.8.5 serves the MODEL's own record (request > model > global),
            # so the record is the effective sampling -- record what it says.
            msp = getattr(self.stack_manager, "_model_settings_path", None)
            try:
                _msp_ok = callable(msp) and preset in presets and msp().exists()
            except AttributeError:   # a multi-backend stack whose active backend is not oMLX
                _msp_ok = False
            if _msp_ok:
                rec = (json.loads(msp().read_text()).get("models") or {}).get(
                    presets[preset].get("model")) or {}
                data["omlx_model_record"] = {k: rec.get(k) for k in (
                    "temperature", "top_p", "top_k", "min_p", "repetition_penalty",
                    "presence_penalty", "frequency_penalty", "force_sampling")}
            (workspace / "_effective_stack.json").write_text(json.dumps(data, indent=1))
        except Exception:  # noqa: BLE001 — bookkeeping must not break a run
            logger.debug("could not record effective stack", exc_info=True)

    def _resolve_model(self, stack: StackConfig) -> str:
        """Effective model id for this run, for recording in stack.json.

        Precedence mirrors execution: an explicit ``model=`` factor wins; else the
        local-agent profile's configured model (this is where ``hermes-local`` etc.
        carry their model — the case that used to leave stack.json's model blank);
        else the runner-wide default.
        """
        factor = stack.extra.get("model")
        if factor:
            return factor
        agent_cfg = self.local_agents.get(stack.agent)
        if agent_cfg is not None and agent_cfg.model:
            return agent_cfg.model
        return self.default_model or ""

    def provision(self, stack: StackConfig, task: TaskSpec) -> str:
        """Create a workspace directory with the task spec."""
        env_id = f"retort-{uuid.uuid4().hex[:12]}"
        env_dir = self.work_dir / env_id
        env_dir.mkdir(parents=True, exist_ok=True)
        # Refuse before a single file is seeded. See _assert_inside_playpen_root:
        # an agent that runs outside the playpen writes successfully to the wrong
        # place, which nothing else in the harness detects.
        _assert_inside_playpen_root(env_dir, self.work_dir, what="provision")

        # repo-pr mode: check the pinned base repo out as a git WORKTREE instead of
        # copying it. Shares one cached clone's object store (no per-attempt copy of
        # a 30K-line repo) and keeps real history so the deliverable can be a
        # `git format-patch`. Falls through to the normal path if git/clone fails,
        # so a task is never wedged by it.
        if task.is_repo_pr:
            from retort.playpen import repo_pr
            base = repo_pr.ensure_base_clone(task.base_repo, task.base_ref)
            if base is not None and repo_pr.add_worktree(
                    base, env_dir, task.base_ref, f"retort/{env_id}"):
                self._repo_pr[env_id] = base
                logger.info("repo-pr: worktree for %s at %s (%s@%s)",
                            env_id, env_dir, task.base_repo, task.base_ref or "HEAD")
            else:
                logger.warning("repo-pr: worktree unavailable — falling back to a "
                               "plain workspace for %s", env_id)

        # Copy supporting files from the task's support_dir, if any. Used
        # for tasks where the prompt references external files (e.g.
        # brazil-bench needs the kaggle CSVs from the source repo). Done
        # FIRST so TASK.md/stack.json overwrite any colliding files in
        # the support tree.
        if task.support_dir is not None:
            _copy_support_files(task.support_dir, env_dir)

        # Write the task prompt (overwrites any TASK.md that came from
        # the support dir — the loader-extracted prompt wins).
        (env_dir / "TASK.md").write_text(task.prompt)

        # Write stack metadata — include all factor levels so evaluate-run
        # has full context (model, tooling, etc. alongside language/agent), and
        # ALWAYS record the resolved model so master.db never sees a blank one.
        stack_data = stack_metadata(stack, self._resolve_model(stack))
        (env_dir / "stack.json").write_text(json.dumps(stack_data))

        # Init git repo — many agents expect it. Skip if the support
        # files already brought one, or (repo-pr) the worktree provides a
        # `.git` FILE pointing at the cached clone.
        # files already brought a .git dir along.
        if not (env_dir / ".git").exists():
            org_context = stack.extra.get("org_context", "none")
            if org_context != "none":
                _clone_org_repo(env_dir, org_context)
            else:
                subprocess.run(
                    ["git", "init", "-q"],
                    cwd=env_dir,
                    capture_output=True,
                )

        # tooling:graphify pre-run hook — build a knowledge graph of the SEEDED
        # code (offline, $0) so the agent can query relationships. Done after the
        # seed + git init so it graphs the existing tree; best-effort (a no-op if
        # graphify isn't installed, or on a greenfield task with nothing to graph).
        if stack.extra.get("tooling") == "graphify":
            from retort.playpen.graphify_hook import build_graph
            stats = build_graph(env_dir)
            if stats:
                logger.info("graphify graph seeded for %s: %s", env_id, stats)

        # Python runs get a ready venv with `python`, `pip` and pytest, put on
        # PATH in _build_env. Provisioning — NOT agent work — so it happens
        # before the seed fingerprint below (and `venv` is in _PROGRESS_SKIP_DIRS,
        # or the thousands of files pip writes would read as agent progress and
        # defeat both the stall detector and the no-write guard).
        if (stack.language or "").lower() == "python":
            if ensure_python_venv(env_dir) is not None:
                logger.info("python venv provisioned for %s", env_id)

        self._envs[env_id] = _EnvInfo(
            env_id=env_id,
            workspace=env_dir,
            stack=stack,
            task=task,
            # Snapshot the seeded workspace so execute() can tell whether the
            # agent wrote ANYTHING (see the no-write harness check).
            seed_fp=_progress_fingerprint(env_dir),
        )

        logger.info("Provisioned local env %s at %s", env_id, env_dir)
        return env_id

    def upstream_pin_problem(self, stack: StackConfig) -> str | None:
        """Why this cell's ``upstream`` pin cannot take effect, or None if it can.

        Only opencode passes OpenRouter provider routing today (per-model options
        in its opencode.json). Any other harness, or a model that is not an
        ``openrouter/`` id, would silently run UNPINNED -- so it is refused.
        """
        pin = _upstream_pin(stack)
        if not pin:
            return None
        model = self._model_for(stack)
        if not model.startswith("openrouter/"):
            return (f"upstream={'|'.join(pin)} pins an OpenRouter upstream, but model "
                    f"{model!r} is not an openrouter/ id")
        harness = self._resolve_harness(stack)
        if harness != "opencode":
            return (f"upstream={'|'.join(pin)} on {model}: harness {harness!r} cannot "
                    "pass OpenRouter provider routing (only opencode can)")
        return None

    def _serving_death(self, log_mark: int | None) -> dict[str, str] | None:
        """Metadata describing a dead serving layer, or None if it is alive (or
        there is no managed serving layer to ask)."""
        probe = getattr(self.stack_manager, "serving_death_report", None)
        if probe is None:
            return None
        try:
            report = probe(log_mark)
        except Exception:  # noqa: BLE001 — a failed probe must not mask the run
            logger.warning("serving-health probe failed", exc_info=True)
            return None
        if not report:
            return None
        return {
            "serving_died": "true",
            "serving_exit": str(report.get("server_exit", "")),
            "serving_log_tail": str(report.get("log_tail", ""))[-2000:],
        }

    def execute(self, env_id: str, stack: StackConfig, task: TaskSpec) -> RunArtifacts:
        """Run the agent CLI in the workspace directory."""
        info = self._envs.get(env_id)
        if info is None:
            return RunArtifacts(
                stderr=f"Unknown environment: {env_id}",
                exit_code=1,
            )

        # Model-selection point: if this cell names a different serving-stack
        # preset (model weights / sampling params) than is currently loaded,
        # reload it before running. No-op when the preset is unchanged, so a
        # design sorted by preset reloads only at each boundary. The preset is a
        # dedicated ``stack`` factor — NOT ``model``, which the CLI passes to the
        # agent as the served model id.
        if self.stack_manager is not None:
            preset = stack.extra.get("stack")
            try:
                self.stack_manager.ensure(preset)
            except Exception as exc:  # never let a reload error abort the run silently
                return RunArtifacts(
                    output_dir=info.workspace,
                    stderr=f"Stack reload failed for preset {preset!r}: {exc}",
                    exit_code=1,
                )
            self._write_effective_stack(info.workspace, preset)

        pin_problem = self.upstream_pin_problem(stack)
        if pin_problem:
            return RunArtifacts(output_dir=info.workspace,
                                stderr=f"HARNESS: {pin_problem}", exit_code=1)
        if self.stack_manager is not None and self._resolve_harness(stack) == "hermes":
            engine_problem = _hermes_context_engine_problem(
                (self.stack_manager.serving or {}).get("hermes_config"))
            if engine_problem:
                return RunArtifacts(output_dir=info.workspace,
                                    stderr=f"HARNESS: {engine_problem}", exit_code=1)

        try:
            cmd = self._build_agent_command(stack, task, info.workspace)
        except ValueError as exc:
            return RunArtifacts(
                output_dir=info.workspace,
                stderr=str(exc),
                exit_code=1,
            )

        # Checked again at launch, not just at provision: the workspace is what
        # becomes the agent's cwd, and this is the last point before an agent
        # with write tools is started.
        _assert_inside_playpen_root(info.workspace, self.work_dir, what="execute")

        env = self._build_env(stack, info.workspace)
        if self._resolve_harness(stack) == "codex":
            env["CODEX_HOME"] = str(_make_clean_codex_home(
                self._codex_home_for(env_id), _real_codex_home(),
                tooling=stack.extra.get("tooling")))
        if self._resolve_harness(stack) == "opencode":
            self._write_opencode_config(info.workspace, stack)
            env["OPENCODE_DB"] = str(self._opencode_db_path(info.workspace))

        toolchain_file = None
        if self._resolve_harness(stack) == "hermes":
            toolchain_file = _pin_hermes_toolchain(
                env, tooling=stack.extra.get("tooling"))

        hung = _hung_interpreters(env)
        if hung:
            # A HARNESS fault, not the model's: fail in seconds, loudly, instead
            # of letting the agent burn the whole wall waiting on it.
            return RunArtifacts(
                output_dir=info.workspace,
                stderr=("HARNESS: python3 on the agent's PATH hangs at startup: "
                        + ", ".join(hung) + ". Every tool that shells out to it "
                        "(node-gyp, pip, pytest) will hang. Fix the host first."),
                exit_code=125,
                metadata={"kill_reason": "hung_interpreter"},
            )

        hard_wall_secs = self.timeout_minutes * 60
        stall_secs = self.stall_minutes * 60  # 0 ⇒ stall guard disabled

        # Cursor into the serving log, so we can measure THIS run's peak context.
        log_mark = (
            self.stack_manager.log_offset() if self.stack_manager is not None else None
        )

        logger.info("Executing %s in %s", stack.agent, info.workspace)

        try:
            # Run under the progress guard: a high hard wall lets slow-but-
            # productive work finish, while the stall guard kills a run that
            # makes no progress (no new output, no file writes) — an
            # unproductive loop or hang — in minutes instead of the whole wall.
            returncode, stdout_text, stderr_text, elapsed, kill_reason = (
                _run_with_progress_guard(
                    cmd,
                    cwd=info.workspace,
                    env=env,
                    activity_paths=_agent_activity_paths(self._resolve_harness(stack), env),
                    hard_wall_secs=hard_wall_secs,
                    stall_secs=stall_secs,
                )
            )

            if kill_reason is not None:
                # Killed by a guard. The workspace still holds whatever code the
                # agent wrote, so it is scored downstream; the run is recorded
                # as crashed (exit 124) with a reason for post-hoc diagnosis.
                if kill_reason == "stall":
                    msg = (
                        f"Killed after {elapsed:.0f}s — stalled "
                        f"(no progress for {self.stall_minutes}m, unproductive loop)"
                    )
                else:
                    msg = f"Timeout after {elapsed:.0f}s (hard wall)"
                kill_meta = {"kill_reason": kill_reason}
                if self._resolve_harness(stack) == "hermes":
                    # Killing the oneshot CLIENT does not stop the agent: from
                    # Hermes v0.23.0 the turn runs inside the gateway daemon and
                    # keeps going. exp-96's timed-out typescript run carried on
                    # for 66 more minutes, through the next run, holding the
                    # single llama-server slot. Stop it here too.
                    _hb = self._hermes_bin_for(stack)
                    kill_meta["hermes_gateway_stopped"] = str(_stop_hermes_gateway(_hb))
                    # A killed run writes no usage file; export its sessions by
                    # cwd so the transcript (and delegate_task use) is archived.
                    _export_hermes_session(info.workspace, _hb, _hermes_home(env))
                death = self._serving_death(log_mark)
                if death:
                    kill_meta.update(death)
                    msg += "\n" + _serving_death_message(death)
                return RunArtifacts(
                    output_dir=info.workspace,
                    stderr=(stderr_text[-5000:] + "\n" + msg) if stderr_text else msg,
                    exit_code=124,
                    duration_seconds=elapsed,
                    metadata=kill_meta,
                )

            # stdout/stderr already streamed to _agent_stdout.log/_agent_stderr.log
            # by the guard (same files _persist_agent_output would write), so a
            # failed run stays diagnosable after the workspace is archived.
            # The usage parser must key on the SAME harness the command builder
            # ran (claude-code / omp / gemini / hermes), else total_cost_usd/tokens
            # are silently dropped while runner-measured _duration_seconds survives
            # (the exp-7/8 bug). _resolve_harness derives it from the model, so
            # there is one source of truth for both.
            token_count, metadata = _parse_agent_usage(
                self._resolve_harness(stack), stdout_text, info.workspace,
                self._resolve_model(stack),
            )
            cost_usd = _parse_float(metadata.get("total_cost_usd"), 0.0)

            # #47: a pinned run's upstream is known by construction (fallbacks
            # off), so record it -- the harness may not report one (opencode's
            # event stream carries no upstreamProvider). A harness-reported value
            # wins: it is the observation, the pin is the intent.
            pin = _upstream_pin(stack)
            if pin:
                metadata["upstream_pinned"] = "|".join(pin)
                metadata.setdefault("upstream_provider", ",".join(pin))

            # repo-pr mode: the DELIVERABLE is a diff, so commit the agent's work
            # and write attempt.patch into the workspace (which becomes the archive).
            # The base repo itself is never copied into the archive.
            if env_id in self._repo_pr:
                from retort.playpen import repo_pr
                patch = repo_pr.capture_patch(info.workspace, info.task.base_ref)
                metadata["repo_pr_patch"] = patch.name if patch else "none"

            # Hermes logs no tool calls to stdout — export its session transcript
            # so tool-consultation IS verifiable for local runs (see agent_consulted).
            if self._resolve_harness(stack) == "hermes":
                _hb = self._hermes_bin_for(stack)
                _export_hermes_session(info.workspace, _hb, _hermes_home(env))
                metadata["hermes_gateway_stopped"] = str(_stop_hermes_gateway(_hb))
                if toolchain_file is not None:
                    metadata["hermes_toolchain_file"] = str(toolchain_file)

            # Fast mode bills at 2× but the CLI reports the standard-rate cost —
            # scale it up so the recorded cost is what's actually charged.
            if cost_usd > 0.0 and _is_fast_mode_model(stack.extra.get("model", "")):
                cost_usd *= FAST_MODE_COST_MULTIPLIER
                metadata["total_cost_usd"] = str(cost_usd)
                metadata["fast_mode_cost_multiplier"] = str(FAST_MODE_COST_MULTIPLIER)

            # For local models, compute hardware cost when agent doesn't report API cost.
            if cost_usd == 0.0 and self.local_inference_cost is not None and elapsed > 0:
                cost_usd = self.local_inference_cost.cost_for_run(elapsed)
                metadata["total_cost_usd"] = str(cost_usd)
                if token_count > 0:
                    ept = self.local_inference_cost.effective_cost_per_token(token_count, elapsed)
                    metadata["effective_cost_per_token"] = str(ept)

            # A usage/rate-limit cutoff is not a model failure — flag it so the
            # caller leaves the cell unrecorded (re-run on resume) instead of
            # scoring an incomplete workspace as a failure.
            if returncode != 0 and _USAGE_LIMIT_RE.search(
                stderr_text + "\n" + stdout_text
            ):
                metadata["usage_limited"] = "true"

            # Harness self-check. Neither of these is a *model* result:
            #   tool_refusal  — the agent's file tool was actively blocked.
            #   wrote_nothing — the workspace is byte-for-byte as seeded.
            # Both score a false zero that is indistinguishable from "the model
            # can't do it", so the caller stops the experiment instead of
            # recording garbage (see the no-write check in the run loop).
            refusal = _TOOL_REFUSAL_RE.search(stdout_text + "\n" + stderr_text)
            if refusal:
                metadata["tool_refusal"] = refusal.group(0).strip()[:200]
            final_fp = _progress_fingerprint(info.workspace)
            metadata["files_written"] = str(max(0, final_fp[0] - info.seed_fp[0]))
            if final_fp == info.seed_fp:
                metadata["wrote_nothing"] = "true"

            # Peak context this run actually needed — the largest prompt the model
            # was fed. Says whether a big context window is earning its keep, and
            # a ballooning context is a leading indicator of a non-terminating run.
            # The serving log also gives the call count and, on llama.cpp, how the
            # run's model time split between reading the prompt and generating.
            if log_mark is not None and self.stack_manager is not None:
                metadata.update(self.stack_manager.serving_stats(log_mark))

            # The agent died: was it the SERVER that died under it? (#59) A
            # server exit mid-session leaves the agent failing with an empty or
            # generic error, recorded as a model crash. Name it instead, so the
            # caller can leave the cell unrecorded rather than score it.
            if returncode != 0:
                death = self._serving_death(log_mark)
                if death:
                    metadata.update(death)
                    stderr_text = ((stderr_text or "") + "\n"
                                   + _serving_death_message(death)).lstrip("\n")

            artifacts = RunArtifacts(
                output_dir=info.workspace,
                stdout=stdout_text[-10000:],
                stderr=stderr_text[-5000:] if stderr_text else "",
                exit_code=returncode,
                duration_seconds=elapsed,
                token_count=token_count,
                metadata=metadata,
            )
            if self.eval_model is not None and artifacts.succeeded:
                self._post_run_evaluate(info.workspace)
            return artifacts
        except FileNotFoundError as exc:
            return RunArtifacts(
                output_dir=info.workspace,
                stderr=f"Agent CLI not found: {exc}",
                exit_code=127,
            )

    def _hermes_bin_for(self, stack: StackConfig) -> str:
        """The Hermes binary for this stack, with the spawn site's precedence:
        a profile `bin` wins over the stack manager's `hermes_bin`, so session
        export and gateway stop use the SAME binary that ran the agent."""
        hb = (self.stack_manager.serving.get("hermes_bin", "hermes")
              if self.stack_manager is not None else "hermes")
        hp = self.local_agents.get(stack.agent)
        if hp is not None and getattr(hp, "bin", None):
            hb = hp.bin
        return hb

    def teardown(self, env_id: str) -> None:
        """Reap anything the run left running; keep the workspace for scoring.

        Called after scoring and archiving, so nothing retort itself needs is
        still running in the playpen — whatever is, the agent left behind.
        """
        info = self._envs.pop(env_id, None)
        if info is not None:
            _reap_orphans_under(info.workspace)
            shutil.rmtree(self._codex_home_for(env_id), ignore_errors=True)
            logger.info("Env %s torn down (workspace kept at %s)", env_id, info.workspace)

    def _codex_home_for(self, env_id: str) -> Path:
        """This run's private CODEX_HOME — beside the playpen, not inside it, so
        the agent never sees it in its workspace."""
        return self.work_dir / f"{env_id}.codex-home"

    def reap_orphans(self) -> list[int]:
        """End-of-experiment sweep: kill anything still running in the work dir.

        Backstop for per-run teardown — catches a process that was between
        playpens, or a run whose teardown never ran (a crash mid-cell).
        """
        return _reap_orphans_under(self.work_dir) if self.work_dir.exists() else []

    def cleanup_all(self) -> None:
        """Remove the entire work directory after all scoring is done."""
        # repo-pr: detach the worktrees from their cached clone FIRST, so git's
        # worktree registry doesn't keep stale entries pointing at deleted paths
        # (`git worktree list` would show them as prunable forever). Done here, not
        # in teardown(), because scoring reads the workspace after teardown.
        if self._repo_pr:
            from retort.playpen import repo_pr
            for env_id, base in list(self._repo_pr.items()):
                repo_pr.remove_worktree(base, self.work_dir / env_id)
            self._repo_pr.clear()
        if self.work_dir.exists():
            shutil.rmtree(self.work_dir, ignore_errors=True)

    def _load_prompt_file(self, prompt_level: str) -> str:
        """Load and return the text for a named prompt level.

        Raises FileNotFoundError with a clear message if the file is missing,
        so misconfigured experiments fail immediately rather than silently
        running without the intended prompt.
        """
        if self.prompts_dir is None:
            raise FileNotFoundError(
                f"prompt factor level {prompt_level!r} requires a prompts directory, "
                f"but none was configured. Create prompts/{prompt_level}.md next to workspace.yaml."
            )
        path = self.prompts_dir / f"{prompt_level}.md"
        if not path.exists():
            raise FileNotFoundError(
                f"Prompt file not found: {path}\n"
                f"Create prompts/{prompt_level}.md next to workspace.yaml to define this prompt level."
            )
        return path.read_text().strip()

    # opencode tools, granted "allow" so headless runs never auto-deny a tool call.
    _OPENCODE_PERMISSION_TOOLS = ("read", "edit", "glob", "grep", "list", "bash", "task")

    def _write_opencode_config(self, workspace: Path, stack: StackConfig) -> None:
        """Register this run's model + grant permissions in a per-workspace ``opencode.json``.

        opencode validates model ids against its catalog, which ``--pure`` disables;
        a project ``opencode.json`` under ``--dir`` registers the model explicitly
        (the omp ``models.yml`` analog).

        It also grants permissions so the autonomous run isn't auto-denied (the
        headless equivalent of omp/gemini ``--yolo``). The decisive one is
        **``external_directory``**: opencode's default policy is
        ``external_directory: "*" -> ask`` (allowed only for its own tmp/project
        paths), and it treats retort's ``/var/folders/.../<ws>`` workspace as
        *external* — so workspace file access is auto-DENIED in headless and the
        agent aborts mid-task with no code (an intermittent ~10-27% no-code failure,
        root-caused from the recorded sessions + ``--print-logs``). Granting
        ``external_directory: {"*": "allow"}`` (plus the tools) fixes it. Written
        per-workspace so runs are self-contained and never touch a global config.
        """
        model = self._model_for(stack)
        if not model or model == "none":
            return
        prefix = "openrouter/"
        bare = model[len(prefix):] if model.startswith(prefix) else model
        permission: dict[str, object] = {
            t: "allow" for t in self._OPENCODE_PERMISSION_TOOLS
        }
        permission["external_directory"] = {"*": "allow"}
        model_entry: dict[str, object] = {}
        pin = _upstream_pin(stack)
        if pin:
            # #47: OpenRouter provider routing, passed through opencode's per-model
            # options into the request body. allow_fallbacks=False is what makes it
            # a pin: with fallbacks on, OpenRouter may still route elsewhere.
            model_entry["options"] = {
                "provider": {"only": pin, "allow_fallbacks": False}}
        config = {
            "$schema": "https://opencode.ai/config.json",
            "permission": permission,
            "provider": {"openrouter": {"models": {bare: model_entry}}},
        }
        (workspace / "opencode.json").write_text(json.dumps(config))

    def _opencode_db_path(self, workspace: Path) -> Path:
        """Per-run SQLite db path for opencode (set via ``OPENCODE_DB``).

        opencode stores all sessions in one shared db under its data dir (default
        ``~/.local/share/opencode/opencode.db``). Concurrent ``opencode run`` processes
        contend on that single db and a fraction fail to start — controlled A/B at
        concurrency 10: shared db 6/10 vs isolated db 10/10, bails failing ~0.4s at
        startup (db-lock contention). ``OPENCODE_DB=<abs path>`` relocates **only the
        db** per run (verified against the binary + empirically); unlike
        ``XDG_DATA_HOME`` it does NOT move ``auth.json`` or config, so no seeding is
        needed and other XDG tools are unaffected. ``OPENCODE_DATA_DIR`` does NOT work
        for this (it's ignored for the db path — the db stays in the default location).
        Also keeps retort out of the user's personal opencode history. The db sits
        beside (not inside) the workspace so it isn't scored/archived; ``cleanup_all``
        reclaims it.

        Note: db isolation fixes only the *startup-lock* concurrency mode and the
        history pollution. A separate intermittent failure (mid-task abort, no code)
        occurs even at concurrency 1, so opencode still needs low concurrency
        (<=3-4 shards) and a tight timeout.
        """
        data_dir = workspace.parent / f"{workspace.name}.ocdata"
        data_dir.mkdir(parents=True, exist_ok=True)
        return data_dir / "opencode.db"

    def _build_agent_command(
        self, stack: StackConfig, task: TaskSpec, workspace: Path | None = None
    ) -> list[str] | None:
        """Build the CLI command to invoke the agent for this stack.

        The harness follows from the model — the agent is the *same variable* as
        the model, not a separate factor: a `gemini-*` model runs via the Gemini
        CLI, any Claude id via claude-code. So a single `model` factor with mixed
        Claude/Gemini levels routes correctly with no separate `agent` factor.
        An explicit ``local_agents`` profile (omp/custom) overrides the inference.
        """
        harness = self._resolve_harness(stack)
        if harness == "claude-code":
            prompt_level = stack.extra.get("prompt", "none")
            prompt_injection = (
                self._load_prompt_file(prompt_level)
                if prompt_level != "none"
                else ""
            )
            prompt = _build_agent_prompt(stack, prompt_injection)

            # Per-task max_turns wins over workspace-wide setting if set.
            effective_max_turns = task.max_turns if task.max_turns is not None else self.max_turns
            # stream-json (not plain json) so each turn reports its OWN usage —
            # the only way to recover peak context, the model's high-water prompt.
            # Aggregate totals still come from the trailing `result` event, so
            # cost/token accounting is unchanged. `-p` requires --verbose to stream.
            cmd = [
                "claude",
                "-p", prompt,
                "--output-format", "stream-json", "--verbose",
                "--max-turns", str(effective_max_turns),
                "--dangerously-skip-permissions",
                # A plugin prompt level (atdd-skill) adds back exactly its plugin
                # and the MCP servers its manifest declares; others stay isolated.
                # A tooling level with an MCP server (ruvnet-brain) adds that server.
                *claude_isolation_args(prompt_level, CLAUDE_AGENT_ISOLATION_ARGS,
                                       tooling=stack.extra.get("tooling")),
            ]

            # Resolve model alias → versioned ID (+ fast-mode setting if any).
            cmd.extend(_model_cli_args(stack.extra.get("model", "")))
            # Thinking level. Absent factor ⇒ no flag ⇒ the CLI default, which is
            # what every experiment before exp-49 ran at.
            cmd.extend(_effort_cli_args(stack.extra.get("effort", "")))

            return cmd

        if harness == "omp":
            cmd = [
                "omp",
                "-p",
                "--no-session",
                "--mode",
                "json",
            ]

            # Bound the agent, mirroring the claude-code `--max-turns` cap. omp
            # runs until the model stops calling tools; a slow local model that
            # over-iterates (never emitting a final answer) would otherwise run
            # until retort's hard subprocess timeout — which *kills* omp and
            # discards its stdout, so the completed workspace is never scored
            # (it just records "Timeout after Ns", all-zero). `--max-time` makes
            # omp self-terminate gracefully a bit *before* that hard wall, so its
            # output is captured and the code it produced gets built/tested/gated.
            graceful_secs = max(60, self.timeout_minutes * 60 - 120)
            cmd.extend(["--max-time", str(graceful_secs)])

            model = self._model_for(stack)
            if model and model != "none":
                cmd.extend(["--model", model])

            thinking = self._thinking_for(stack)
            if thinking:
                cmd.extend(["--thinking", thinking])

            prompt_level = stack.extra.get("prompt", "none")
            prompt_injection = self._load_prompt_file(prompt_level) if prompt_level != "none" else ""
            cmd.append(_build_agent_prompt(stack, prompt_injection))
            return cmd

        if harness == "hermes":
            # NousResearch Hermes in headless one-shot mode: reads the prompt via
            # `-z`, runs in the playpen cwd, auto-approves tools with `--yolo`.
            # Token/cost telemetry is written to `--usage-file` (Hermes has no
            # JSON usage on stdout), so the parser reads that file, not stdout.
            # Provider + model resolve from ~/.hermes/config.yaml (an
            # openai-compatible `providers.<id>` entry pointing at the local
            # server); the model factor level is passed explicitly with `-m`.
            usage_path = workspace / ".hermes_usage.json"
            # `serving.hermes_bin` (stacks.yaml) lets a workspace point at a specific
            # Hermes executable — e.g. a venv/flake binary that isn't on PATH — instead
            # of relying on a PATH shim. Defaults to the bare `hermes` on PATH.
            # Precedence: the agent PROFILE's own `bin` wins, then
            # `serving.hermes_bin`, then bare PATH. The profile override is what
            # lets the hermes VERSION be a level of the agent factor — serving
            # carries one binary per stacks file, so without it every hermes
            # profile in a design resolves to the same executable and a
            # version comparison silently runs one version twice.
            hermes_bin = "hermes"
            if self.stack_manager is not None:
                hermes_bin = self.stack_manager.serving.get("hermes_bin", "hermes")
            _profile = self.local_agents.get(stack.agent)
            if _profile is not None and getattr(_profile, "bin", None):
                hermes_bin = _profile.bin
            cmd = [
                hermes_bin,
                "--usage-file", str(usage_path),
                "--yolo",
            ]
            model = self._model_for(stack)
            if model and model != "none":
                # Hermes resolves a bare `-m <model>` to no provider ("No LLM
                # provider configured") — it needs the provider explicitly. Encode
                # the profile model as "provider/model" (as omp does) and split it
                # into `--provider <p> -m <m>`; a bare id (no slash) relies on the
                # config's default_provider.
                if "/" in model:
                    provider, model_id = model.split("/", 1)
                    cmd.extend(["--provider", provider, "-m", model_id])
                else:
                    cmd.extend(["-m", model])
            prompt_level = stack.extra.get("prompt", "none")
            prompt_injection = self._load_prompt_file(prompt_level) if prompt_level != "none" else ""
            cmd.extend(["-z", _build_agent_prompt(stack, prompt_injection)])
            return cmd

        if harness == "gemini":
            # Google's Gemini CLI in headless mode: reads TASK.md from the
            # playpen cwd, implements it in place, emits one JSON object.
            # `--yolo` auto-approves tool calls (the non-interactive equivalent
            # of claude's --dangerously-skip-permissions); `--skip-trust` trusts
            # the playpen for this session, else gemini downgrades yolo to its
            # interactive "default" approval mode in an untrusted folder and the
            # run fails (FatalUntrustedWorkspaceError). Auth comes from
            # GEMINI_API_KEY / GOOGLE_API_KEY / ADC / OAuth in the inherited env.
            cmd = ["gemini", "--yolo", "--skip-trust", "--output-format", "json"]

            model = self._model_for(stack)
            if model and model != "none":
                cmd.extend(["--model", model])

            prompt_level = stack.extra.get("prompt", "none")
            prompt_injection = self._load_prompt_file(prompt_level) if prompt_level != "none" else ""
            cmd.extend(["--prompt", _build_agent_prompt(stack, prompt_injection)])
            return cmd

        if harness == "opencode":
            # opencode headless. `--pure` is REQUIRED: without it a plugin hangs
            # the run indefinitely. --pure also disables env-key auth and the
            # models.dev catalog, so auth lives in ~/.local/share/opencode/auth.json
            # and the model is registered in opencode.json (the omp models.yml
            # analog). opencode resolves its workspace from `--dir`, NOT the
            # subprocess cwd, so pass it explicitly. `--format json` streams
            # step_finish events whose part.{cost,tokens} _parse_opencode_usage sums.
            # `--print-logs` sends opencode's internal logs (permission evaluations,
            # step loop, errors) to stderr — separate from the json stdout — so a
            # failed run's persisted _agent_stderr.log shows WHY it failed.
            cmd = ["opencode", "run", "--pure", "--print-logs", "--format", "json"]
            if workspace is not None:
                cmd.extend(["--dir", str(workspace)])

            model = self._model_for(stack)
            if model and model != "none":
                cmd.extend(["--model", model])

            prompt_level = stack.extra.get("prompt", "none")
            prompt_injection = self._load_prompt_file(prompt_level) if prompt_level != "none" else ""
            cmd.append(_build_agent_prompt(stack, prompt_injection))
            return cmd

        if harness == "codex":
            # Codex's non-interactive JSONL mode emits token_count events.  Keep
            # the agent inside the per-run workspace and do not retain a session
            # in the user's Codex history for every Retort replicate.
            cmd = [
                "codex", "exec", "--json", "--ephemeral",
                "--sandbox", "workspace-write",
            ]
            if workspace is not None:
                cmd.extend(["--cd", str(workspace)])

            model = self._model_for(stack)
            if model and model != "none":
                cmd.extend(["--model", model])

            # THINKING LEVEL. Codex has no --effort flag; the level is a config
            # key, so it goes through `-c`. Without this the `effort` factor was
            # silently ignored for codex cells — they all ran at a default
            # (NOT the model's: the owner's config.toml set model_reasoning_effort,
            # so until the 2026-09-30 clean CODEX_HOME an effort=`default` cell ran
            # at that value, e.g. medium even on Sol) while the design
            # claimed to be sweeping it, which is the set-but-unverified failure
            # this project keeps paying for. Same five names as Claude
            # (low/medium/high/xhigh/max) so the two are directly comparable;
            # `ultra` exists on Sol/Terra only and has no Claude counterpart.
            effort = stack.extra.get("effort", "")
            if effort and effort != "default":
                if effort not in CODEX_EFFORT_LEVELS:
                    raise ValueError(
                        f"unknown effort level {effort!r} for codex; expected one of "
                        f"{', '.join(CODEX_EFFORT_LEVELS)}"
                    )
                cmd.extend(["-c", f"model_reasoning_effort={effort}"])

            prompt_level = stack.extra.get("prompt", "none")
            prompt_injection = (
                self._load_prompt_file(prompt_level)
                if prompt_level != "none"
                else ""
            )
            cmd.append(_build_agent_prompt(stack, prompt_injection))
            return cmd

        # Unreachable: _resolve_harness returns a built-in harness.
        raise ValueError(
            f"No command builder for harness {harness!r} "
            f"(agent={stack.agent!r}, model={self._model_for(stack)!r})."
        )

    def _model_for(self, stack: StackConfig) -> str:
        """Return design-matrix model, profile default, then playpen default."""
        profile = self.local_agents.get(stack.agent)
        profile_model = profile.model if profile is not None else None
        return str(stack.extra.get("model") or profile_model or self.default_model or "")

    def _thinking_for(self, stack: StackConfig) -> str:
        """Return design-matrix thinking, profile default, then playpen default."""
        profile = self.local_agents.get(stack.agent)
        profile_thinking = profile.thinking if profile is not None else None
        thinking = stack.extra.get("thinking") or profile_thinking or self.default_thinking or ""
        if str(thinking).lower() in {"", "none", "default", "off", "false"}:
            return ""
        return str(thinking)

    def _resolve_harness(self, stack: StackConfig) -> str:
        """Resolve which agent harness runs this stack — the single source of
        truth for both command building and usage parsing.

        Precedence: an explicit ``local_agents`` profile (omp/custom) wins; then
        an explicit built-in agent name; otherwise the harness is inferred from
        the model, so the agent is the *same variable* as the model and a lone
        `model` factor with mixed Claude/Gemini levels routes with no `agent`
        factor at all.
        """
        profile = self.local_agents.get(stack.agent)
        if profile is not None:
            return profile.harness
        if stack.agent in ("claude-code", "gemini", "omp", "opencode", "codex"):
            return stack.agent
        return _harness_for_model(self._model_for(stack))

    def _build_env(self, stack: StackConfig, workspace: Path | None = None) -> dict[str, str]:
        """Build environment variables for the agent process."""
        import os
        env = os.environ.copy()
        # Hermes >= 0.20 ignores the spawn cwd for its terminal/file tools and
        # operates in $HOME instead, so a playpen run finds no TASK.md, writes
        # nothing, and the spec gate scores it 0.00 -- a harness fault that reads
        # exactly like a model failure. Measured on 0.20.5 vs 0.18.2: same dir,
        # same prompt, same model, 0.18.2 -> /private/tmp/cwdtest,
        # 0.20.5 -> /Users/<user>. Neither `--in DIR` nor `--no-restore-cwd`
        # fixes it on the `-z` oneshot path (both verified); TERMINAL_CWD does,
        # because the terminal and code-exec tools read it directly
        # (hermes cli.py: `os.getenv("TERMINAL_CWD", os.getcwd())`).
        # Harmless on 0.18.2, which honours the spawn cwd anyway.
        if workspace is not None:
            env["TERMINAL_CWD"] = str(workspace)
        # Disable interactive features
        env["CLAUDE_CODE_NON_INTERACTIVE"] = "1"

        # Never hand the agent retort's OWN venv: under `uv run` or an activated
        # shell it is inherited here, and its bin dir would shadow the system
        # python/pip for every language, not just python stacks.
        inherited = env.pop("VIRTUAL_ENV", None)
        if inherited:
            inherited_bin = str(Path(inherited) / "bin")
            env["PATH"] = os.pathsep.join(
                p for p in env.get("PATH", "").split(os.pathsep) if p != inherited_bin)

        # Activate the provisioned python venv (see ensure_python_venv). This is
        # what makes a bare `python` and `pip` resolve at all — without it the
        # agent finds only Homebrew's `python3`, and pays a turn to discover that.
        if workspace is not None and (stack.language or "").lower() == "python":
            venv = python_venv_path(workspace)
            if (venv / "bin" / "python").exists():
                env["VIRTUAL_ENV"] = str(venv)
                env["PATH"] = str(venv / "bin") + os.pathsep + env.get("PATH", "")
                env.pop("PYTHONHOME", None)
        # A stack preset may pin the Hermes lcm compaction point as a first-class
        # field: `presets.<name>.context_threshold`. Export it as LCM_CONTEXT_THRESHOLD
        # so the agent's lcm plugin compacts at that fraction of the context window
        # (0.9 == "full context" — the featured 80B config). This makes the setting
        # part of the stack (recorded in provenance) instead of a manual env var the
        # launcher has to remember. LCMConfig.from_env() honours it over config.yaml.
        preset_name = stack.extra.get("stack")
        if preset_name and self.stack_manager is not None:
            preset = self.stack_manager.presets.get(preset_name, {})
            threshold = preset.get("context_threshold")
            if threshold is not None:
                env["LCM_CONTEXT_THRESHOLD"] = str(threshold)
            # Further lcm knobs as `presets.<name>.lcm: {fresh_tail_max_tokens: 65536, ...}`,
            # exported as LCM_<KEY> (exp-119: the fresh-tail token cap and large-output
            # stubbing, after exp-118 rust overflowed with 8 giant tool results all inside
            # the count-only protected tail). Booleans become "true"/"false".
            for key, value in _lcm_env(preset.get("lcm")).items():
                env[key] = value
        return env

    def _post_run_evaluate(self, run_dir: Path) -> None:
        """Invoke the evaluate-run skill on a completed workspace.

        Produces evaluation.md and findings.jsonl in run_dir. Never raises;
        failures are logged and skipped. Does NOT call file-run-issues —
        findings.jsonl is consumed by the scorer, not the issue tracker.
        """
        skill = _find_skill_path("evaluate-run", start=run_dir)
        if skill is None:
            logger.debug("evaluate-run skill not found, skipping post-run evaluation")
            return

        prompt = f"Follow skill at {skill} for run_dir={run_dir}"
        try:
            proc = subprocess.run(
                ["claude", "-p", prompt, *_model_cli_args(self.eval_model or ""),
                 "--output-format", "text", "--dangerously-skip-permissions"],
                cwd=run_dir,
                capture_output=True,
                text=True,
                timeout=300,
            )
            if proc.returncode != 0:
                logger.warning("evaluate-run exited %d: %s", proc.returncode, proc.stderr[:200])
        except FileNotFoundError:
            logger.warning("claude CLI not found, skipping evaluate-run")
        except subprocess.TimeoutExpired:
            logger.warning("evaluate-run timed out after 300s for %s", run_dir.name)
        except Exception as exc:
            logger.warning("evaluate-run error for %s: %s", run_dir.name, exc)


def _find_skill_path(skill_name: str, start: Path) -> Path | None:
    """Walk upward from start to locate skills/<name>/SKILL.md.

    ``start`` is resolved first: a RELATIVE path's ``.parents`` stop at ``.``,
    so `retort recover --experiment-dir experiment-NN/...` run from
    experiments/<owner>/ never reached the repo's skills/ and every
    re-evaluation failed its preflight ("evaluate-run skill not found").
    """
    start = Path(start).resolve()
    for base in [start, *start.parents]:
        candidate = base / "skills" / skill_name / "SKILL.md"
        if candidate.is_file():
            return candidate
    return None


def _build_agent_prompt(stack: StackConfig, prompt_injection: str = "") -> str:
    """Build the common implementation prompt used by local coding agents."""
    prompt = (
        f"You are working in {stack.language}. "
        f"Read TASK.md in the current directory and implement everything it "
        f"asks for. "
        f"Write all code files to the current directory. "
        f"Make sure the code builds and tests pass."
    )

    tooling = stack.extra.get("tooling", "none")
    if tooling == "beads":
        prompt += (
            " Use bd (beads) for task tracking. "
            "Run bd init first, then bd create for each subtask, "
            "bd update --claim to claim work, and bd close when done."
        )
    elif tooling == "graphify":
        prompt += (
            " A code knowledge graph of the existing codebase has been built for "
            "you in graphify-out/. BEFORE editing, consult it to understand "
            "relationships: read graphify-out/GRAPH_REPORT.md for the high-level "
            "map and the highest-connectivity nodes, and run "
            "`graphify query \"<question>\"`, `graphify path \"A\" \"B\"`, or "
            "`graphify explain \"<symbol>\"` to trace what calls what and the blast "
            "radius of a change, instead of grepping the whole tree."
        )
    else:
        from retort.playpen.tooling_mcp import TOOLING_PROMPTS
        prompt += TOOLING_PROMPTS.get(tooling, "")

    if prompt_injection:
        prompt += " " + prompt_injection

    # Direct escape hatch for programmatic callers (e.g. the metaharness local
    # backend injecting a scaffold) that don't drive the prompt-file factor.
    direct = stack.extra.get("prompt_injection", "")
    if direct:
        prompt += " " + direct

    return prompt


def _pin_hermes_toolchain(env: dict, tooling: str | None = None) -> Path:
    """Make the Hermes agent's terminal resolve the SAME toolchain the scorer uses.

    From v0.23.0 Hermes builds its terminal env from a LOGIN-shell snapshot
    (the agent runs in a gateway daemon started via osascript, not under
    retort's process env). On macOS a login shell's path_helper puts
    /etc/paths first, so the agent got /usr/local/bin/node (Node 22) and the
    python.org python3 while retort's scorer ran Homebrew's Node 26. exp-96's
    re-run: the agent built better-sqlite3 v9 under Node 22 and saw 13/13
    tests pass; the scorer, on Node 26, could not load or rebuild it and
    recorded "tests did not run" -- three TOOLING zeros (#71). Hermes sources
    ``terminal.shell_init_files`` in that snapshot shell, so retort writes the
    agent env's PATH to a file there and registers it. Idempotent.
    """
    import yaml

    script = _playpen_root() / "hermes-toolchain.sh"
    script.parent.mkdir(parents=True, exist_ok=True)
    path = env.get("PATH") or os.environ.get("PATH", "")
    body = ("# Written by retort before each Hermes run: the agent's terminal uses\n"
            "# the scorer's toolchain (#71). Do not edit; it is rewritten.\n"
            f"export PATH={shlex.quote(path)}\n")
    if not script.exists() or script.read_text() != body:
        script.write_text(body)
    cfg_path = Path(env.get("HERMES_HOME") or Path.home() / ".hermes") / "config.yaml"
    try:
        cfg = yaml.safe_load(cfg_path.read_text()) or {}
    except (OSError, yaml.YAMLError):
        logger.warning("Hermes config %s unreadable; toolchain not pinned", cfg_path)
        return script
    term = cfg.get("terminal")
    if not isinstance(term, dict):
        term = cfg["terminal"] = {}
    changed = False
    files = list(term.get("shell_init_files") or [])
    if str(script) not in files:
        term["shell_init_files"] = files + [str(script)]
        changed = True
    # The tooling level's MCP server, and ONLY it: set_hermes_mcp also removes a
    # previous run's server, so a tooling=none run is isolated again.
    from retort.playpen.tooling_mcp import server_for, set_hermes_mcp
    changed = set_hermes_mcp(cfg, server_for(tooling)) or changed
    if changed:
        cfg_path.write_text(yaml.safe_dump(cfg, sort_keys=False))
    return script


def _hung_interpreters(env: dict, timeout: float = 20.0) -> list[str]:
    """Every ``python3`` on the agent's PATH that does not start within ``timeout``.

    exp-96 (2026-11-12): /usr/local/bin/python3 (python.org 3.11) hung at
    startup because a ``.pth`` file put a ~/Documents directory on sys.path
    and macOS had blocked access to ~/Documents. node-gyp runs ``python3``
    to build native npm modules, so every ``npm install`` with better-sqlite3
    hung, and TypeScript runs took 35-60 min instead of 3-9 -- a harness fault
    that looked like a slow model. ALL candidates are checked, not just the
    first, because tools the agent runs may resolve a different one.
    """
    hung: list[str] = []
    seen: set[str] = set()
    for d in (env.get("PATH") or os.environ.get("PATH", "")).split(os.pathsep):
        cand = os.path.join(d, "python3") if d else ""
        if not cand or not os.access(cand, os.X_OK):
            continue
        real = os.path.realpath(cand)
        if real in seen:
            continue
        seen.add(real)
        try:
            subprocess.run([cand, "-c", "pass"], env=env, capture_output=True,
                           timeout=timeout, stdin=subprocess.DEVNULL)
        except subprocess.TimeoutExpired:
            hung.append(cand)
        except OSError:
            continue
    return hung


def _stop_hermes_gateway(hermes_bin: str) -> bool:
    """Stop the gateway daemon a Hermes >= v0.23.0 run started.

    From v0.23.0 a oneshot client does not run the agent in its own process: it
    starts (via ``osascript``, reparented to init) a detached ``gateway run
    --idle-exit`` daemon and the agent loop runs THERE. That daemon outlives the
    run and the next run attaches to it, so runs would share one agent process,
    its caches and the language servers it spawned (pyright, seen in exp-96's
    smoke), and it sits resident through later timing measurements. Its cwd is not
    the playpen, so the cwd-based orphan reaper never sees it. Stopping it after
    every run restores one fresh agent process per run. Older Hermes has no
    daemon; the stop is then a harmless no-op. Returns True if the command ran
    cleanly.
    """
    try:
        # --yes: the gateway still lists the just-finished (or just-killed)
        # turn as a live session, and without --yes `stop` refuses (exit 1,
        # "would be interrupted") when there is no terminal to ask y/N on --
        # which silently failed 5 of 6 stops in exp-96.
        r = subprocess.run([hermes_bin, "gateway", "stop", "--yes"],
                           capture_output=True, text=True, timeout=60)
    except (OSError, subprocess.SubprocessError) as exc:
        logger.warning("hermes gateway stop failed: %s", exc)
        return False
    if r.returncode != 0:
        logger.warning("hermes gateway stop exited %d: %s", r.returncode,
                       (r.stderr or r.stdout)[-300:])
    return r.returncode == 0


def _hermes_session_ids_for(workspace: Path, hermes_home: Path) -> list[str]:
    """Ids of the Hermes sessions whose ``cwd`` is ``workspace``, oldest first.

    That is the oneshot session plus any ``delegate_task`` sub-agent sessions it
    spawned (they inherit the cwd). Read straight from Hermes' SQLite store,
    read-only, because a run killed by a guard never writes
    ``.hermes_usage.json``, so it has no recorded session id. Also,
    ``hermes sessions export --cwd`` skips a session that was never ended, which is
    exactly the killed run's own session. Best-effort: any failure returns [].
    """
    import sqlite3

    db = hermes_home / "state.db"
    if not db.is_file():
        return []
    try:
        con = sqlite3.connect(f"file:{db}?mode=ro", uri=True, timeout=5)
        try:
            rows = con.execute(
                "SELECT id FROM sessions WHERE cwd = ? ORDER BY started_at",
                (str(workspace),),
            ).fetchall()
        finally:
            con.close()
    except sqlite3.Error:
        return []
    return [r[0] for r in rows if r[0]]


def _export_hermes_session(
    workspace: Path, hermes_bin: str, hermes_home: Path | None = None,
) -> None:
    """Persist the Hermes run's full transcript (with tool calls) to
    ``_hermes_session.jsonl`` in the workspace: one JSON line per session, the
    oneshot session first, then any ``delegate_task`` sub-agent sessions.

    Hermes writes only a minimal ~11-line stdout with NO tool-call log, so a
    consultation check ("did the agent read GRAPH_REPORT.md / run graphify?")
    can't grep ``_agent_stdout.log`` for a local run the way it can for
    claude-code's stream-json. But Hermes DOES persist the full transcript in its
    SQLite session store. The session id comes from ``.hermes_usage.json`` when the
    run finished; a run killed by the hard wall or stall guard has no usage file, so
    its sessions are found by workspace cwd instead (exp-114: both killed local
    attempts left no transcript, so their ``delegate_task`` use had to be inferred
    from the server log). Best-effort: a missing id / failed export just skips.
    """
    import json as _json

    ids: list[str] = []
    usage = workspace / ".hermes_usage.json"
    if usage.is_file():
        try:
            sid = _json.loads(usage.read_text()).get("session_id")
        except (OSError, ValueError):
            sid = None
        if sid:
            ids.append(str(sid))
    home = hermes_home if hermes_home is not None else Path.home() / ".hermes"
    for sid in _hermes_session_ids_for(workspace, home):
        if sid not in ids:
            ids.append(sid)
    lines: list[str] = []
    for sid in ids:
        try:
            r = subprocess.run(
                [hermes_bin, "sessions", "export", "--session-id", sid,
                 "--format", "jsonl", "-"],
                capture_output=True, text=True, timeout=60,
            )
        except (OSError, subprocess.SubprocessError):
            continue
        if r.returncode == 0 and r.stdout.strip():
            lines.append(r.stdout.rstrip("\n"))
    if lines:
        try:
            (workspace / "_hermes_session.jsonl").write_text("\n".join(lines) + "\n")
        except OSError:
            pass


def agent_consulted(run_dir: Path, *patterns: str) -> bool | None:
    """Did the agent's transcript reference any of ``patterns`` (case-insensitive)?

    Cross-agent consultation detector: claude-code / omp log their tool calls to
    ``_agent_stdout.log`` (stream-json); Hermes' tool calls live in
    ``_hermes_session.jsonl`` (exported post-run by ``_export_hermes_session``).
    Checks whichever transcripts exist. Returns None when NONE is present (can't
    tell — don't mistake a missing log for "the agent ignored the tool"), else
    True/False. Use it to verify e.g. that a ``tooling: graphify`` cell actually
    read ``GRAPH_REPORT.md`` / ran ``graphify`` before trusting a graphify signal.
    """
    import re as _re

    blobs: list[str] = []
    for name in ("_hermes_session.jsonl", "_agent_stdout.log"):
        p = run_dir / name
        if p.is_file():
            try:
                blobs.append(p.read_text(errors="replace"))
            except OSError:
                pass
    if not blobs:
        return None
    blob = "\n".join(blobs)
    return any(_re.search(_re.escape(pat), blob, _re.IGNORECASE) for pat in patterns)


def _persist_agent_output(workspace: Path, stdout: str, stderr: str) -> None:
    """Write the agent's raw stdout/stderr into the run dir for post-hoc diagnosis.

    The full ``--format json`` / ``--mode json`` stream and stderr are often the
    only record of WHY an agent run failed (a denied tool permission, an empty
    model response, a hung step). Persisted as ``_agent_stdout.log`` /
    ``_agent_stderr.log`` (underscore-prefixed ``.log`` so scorers ignore them);
    the workspace is the archive, so these survive into ``runs/.../repN/``.
    """
    try:
        (workspace / "_agent_stdout.log").write_text(stdout)
        (workspace / "_agent_stderr.log").write_text(stderr)
    except OSError:
        logger.debug("Failed to persist agent output in %s", workspace)


def _parse_agent_usage(
    agent: str, stdout_text: str, workspace: Path | None = None, model: str = ""
) -> tuple[int, dict[str, str]]:
    """Parse token/cost metadata from known local-agent output formats."""
    if agent == "claude-code":
        return _parse_claude_usage(stdout_text)
    if agent == "omp":
        return _parse_omp_usage(stdout_text)
    if agent == "opencode":
        return _parse_opencode_usage(stdout_text)
    if agent == "gemini":
        return _parse_gemini_usage(stdout_text)
    if agent == "codex":
        return _parse_codex_usage(stdout_text, model)
    if agent == "hermes":
        # Hermes writes telemetry to a --usage-file in the playpen, not stdout.
        return _parse_hermes_usage(workspace)
    return 0, {}


def _parse_hermes_usage(
    workspace: Path | None, hermes_home: Path | None = None
) -> tuple[int, dict[str, str]]:
    """Read Hermes' ``--usage-file`` JSON (.hermes_usage.json) from the playpen.

    Fields: input_tokens / output_tokens / total_tokens / estimated_cost_usd /
    completed / failed. Local inference reports a null cost, so cost falls back
    to 0 (the runner then applies any configured hardware-cost model).
    """
    if workspace is None:
        return 0, {}
    path = workspace / ".hermes_usage.json"
    try:
        data = json.loads(path.read_text())
    except (OSError, ValueError):
        return 0, {}
    total = data.get("total_tokens")
    if total is None:
        total = (data.get("input_tokens") or 0) + (data.get("output_tokens") or 0)
    metadata: dict[str, str] = {}
    cost = data.get("estimated_cost_usd")
    metadata["total_cost_usd"] = str(cost if cost is not None else 0.0)
    if data.get("model"):
        metadata["model"] = str(data["model"])
    # Turn count — Hermes reports `api_calls` (one per model round-trip), the local
    # equivalent of claude-code's `num_turns`. Without this, local runs record no
    # turns at all and can't be compared with cloud stacks on the "how many agentic
    # steps did it take?" axis — the axis versions-blog.md shows is the dominant
    # driver of time and cost.
    if data.get("api_calls") is not None:
        metadata["num_turns"] = str(data["api_calls"])
    metadata.update(_hermes_context_metadata(data, workspace, hermes_home))
    return int(total or 0), metadata


def _hermes_prompt_tokens(usage: dict) -> int:
    """All prompt tokens a Hermes run sent, cached or not.

    Hermes changed what ``input_tokens`` means. Older releases (exp-31..64) counted
    only the uncached part, with ``total = input + output + cache_read``
    (361,648 + 81,218 + 4,753,408 = 5,196,274). Current ones include the cache,
    with ``total = input + output`` (454,796 + 13,077 = 467,873). Tell them apart
    by the file's own total, so an old run's prompt is not read as ~5% of itself.
    """
    inp = int(usage.get("input_tokens") or 0)
    out = int(usage.get("output_tokens") or 0)
    cached = int(usage.get("cache_read_tokens") or 0) + int(usage.get("cache_write_tokens") or 0)
    total = usage.get("total_tokens")
    if cached and total is not None and int(total) == inp + out + cached:
        return inp + cached
    return inp


def _hermes_context_metadata(
    usage: dict, workspace: Path, hermes_home: Path | None = None
) -> dict[str, str]:
    """Context telemetry for a Hermes run, from its usage file and session stores.

    Hermes streams nothing while it works and reports no per-call usage, so the
    peak context comes from the serving log (``serving_stats``). These two come
    from Hermes itself, and work for archived runs too (``retort recover``):

    * ``mean_context_tokens`` — prompt tokens / ``api_calls``: the average prompt
      per model call (see ``_hermes_prompt_tokens`` for what counts).
    * ``compactions`` — LCM summary nodes written for the run's sessions (root
      plus ``delegate_task`` children) in ``lcm.db``. A run that compacted hit its
      context threshold; one that didn't never needed its window.
    """
    import sqlite3

    out: dict[str, str] = {}
    calls = usage.get("api_calls") or 0
    prompt = _hermes_prompt_tokens(usage)
    if calls and prompt:
        out["mean_context_tokens"] = str(round(prompt / int(calls)))
    home = hermes_home or _hermes_home(None)
    ids = [str(usage["session_id"])] if usage.get("session_id") else []
    ids += [i for i in _hermes_session_ids_for(workspace, home) if i not in ids]
    if not ids:
        return out
    try:
        state = sqlite3.connect(f"file:{home / 'state.db'}?mode=ro", uri=True)
        try:
            marks = ",".join("?" * len(ids))
            ids += [
                r[0] for r in state.execute(
                    f"SELECT id FROM sessions WHERE parent_session_id IN ({marks})", ids
                ) if r[0] not in ids
            ]
        finally:
            state.close()
    except sqlite3.Error:
        pass
    try:
        lcm = sqlite3.connect(f"file:{home / 'lcm.db'}?mode=ro", uri=True)
        try:
            marks = ",".join("?" * len(ids))
            (n,) = lcm.execute(
                f"SELECT COUNT(*) FROM summary_nodes WHERE depth = 0 AND session_id IN ({marks})",
                ids,
            ).fetchone()
        finally:
            lcm.close()
        out["compactions"] = str(n)
    except sqlite3.Error:
        pass
    return out


def _parse_float(value: str | None, default: float) -> float:
    """Parse a float metadata field without letting bad telemetry abort a run."""
    if value is None:
        return default
    try:
        return float(value)
    except (TypeError, ValueError):
        return default


# Claude Code **fast mode** (the `/fast` toggle / fastMode setting) is billed at
# exactly 2× the standard per-token rate for Opus 4.8 (input $5→$10, output
# $25→$50 per Mtok; cache rates scale the same), per the 4.8 announcement:
# https://www.anthropic.com/news/claude-opus-4-8
# BUT the CLI's reported `total_cost_usd` computes at the STANDARD rate — verified
# by probe: a fast-mode call reports the standard-priced figure, not 2×. So to
# record the cost the user is actually billed, multiply fast-mode runs by this.
FAST_MODE_COST_MULTIPLIER = 2.0


def _is_fast_mode_model(model: str) -> bool:
    """True if a model factor selects Claude Code fast mode (a `-fast` suffix)."""
    if not model:
        return False
    return MODEL_ALIASES.get(model, model).endswith("-fast")


def _harness_for_model(model: str) -> str:
    """Infer the agent harness from the model id — the agent follows from the
    model, so a single `model` factor selects both. A `gemini-*` id runs via the
    Gemini CLI; every Claude id (claude-*/opus/sonnet/haiku/fable, including the
    short aliases) runs via claude-code. Local/omp models are not name-inferable,
    so they route via an explicit ``local_agents`` profile instead of this rule.
    """
    resolved = MODEL_ALIASES.get(model, model)
    if resolved.startswith("gemini") or resolved.startswith("models/gemini"):
        return "gemini"
    return "claude-code"


def _turn_context(usage: dict) -> int:
    """Prompt tokens fed to the model on one turn — i.e. its CONTEXT.

    Every prompt token counts, whether fresh, read from cache, or written to
    cache; ``output_tokens`` is generation, not context, so it is excluded.
    """
    return (
        (usage.get("input_tokens") or 0)
        + (usage.get("cache_read_input_tokens") or 0)
        + (usage.get("cache_creation_input_tokens") or 0)
    )


def _parse_claude_usage(stdout_text: str) -> tuple[int, dict[str, str]]:
    """Parse Claude Code's usage — either a single JSON result or a JSON stream.

    ``--output-format stream-json`` emits one event per turn, each carrying *that
    turn's* usage, which is the only way to recover **peak context** (the model's
    high-water prompt). ``--output-format json`` emits a single aggregate result
    with no per-turn breakdown. Both are accepted: archived runs (single JSON)
    keep parsing, and new runs additionally report ``max_context_tokens``.
    """
    def _totals(data: dict, peak: int = 0) -> tuple[int, dict[str, str]]:
        usage = data.get("usage", {}) or {}
        token_count = _turn_context(usage) + (usage.get("output_tokens") or 0)
        metadata = {
            "input_tokens": str(usage.get("input_tokens", 0)),
            "output_tokens": str(usage.get("output_tokens", 0)),
            "cache_read_input_tokens": str(usage.get("cache_read_input_tokens", 0)),
            "cache_creation_input_tokens": str(
                usage.get("cache_creation_input_tokens", 0)
            ),
            "total_cost_usd": str(data.get("total_cost_usd", 0.0)),
            "num_turns": str(data.get("num_turns", 0)),
            "duration_api_ms": str(data.get("duration_api_ms", 0)),
            "stop_reason": data.get("stop_reason", ""),
        }
        # costBasis: "list" when the CLI knows the model's price; "unknown" when it
        # does not and bills a fallback rate (#57: 2.1.282 billed Sonnet 5.5 ~1.9x,
        # 2.1.287 billed Haiku 5.5 ~40x). Recorded so a wrong cost cannot pass silently.
        bases = sorted({str(v.get("costBasis")) for v in (data.get("modelUsage") or {}).values()
                        if isinstance(v, dict) and v.get("costBasis")})
        if bases:
            metadata["cost_basis"] = ",".join(bases)
            if bases != ["list"]:
                logger.warning(
                    "claude CLI priced this run at costBasis=%s, not list -- total_cost_usd "
                    "is NOT the model's list price (CLI too old for the model id?)", bases)
        if peak:
            metadata["max_context_tokens"] = str(peak)
        return token_count, metadata

    # Single aggregate JSON result (the legacy/`--output-format json` shape).
    try:
        return _totals(json.loads(stdout_text))
    except (ValueError, KeyError):
        pass

    # JSON stream: peak context = the largest per-turn prompt.
    peak = 0
    result: dict = {}
    for line in stdout_text.splitlines():
        line = line.strip()
        if not line or not line.startswith("{"):
            continue
        try:
            ev = json.loads(line)
        except ValueError:
            continue
        etype = ev.get("type")
        if etype == "assistant":
            peak = max(peak, _turn_context((ev.get("message") or {}).get("usage") or {}))
        elif etype == "result":
            result = ev
    if not result and not peak:
        return 0, {}
    return _totals(result, peak)


def _parse_omp_usage(stdout_text: str) -> tuple[int, dict[str, str]]:
    """Parse OMP's newline-delimited JSON events.

    omp emits one ``message_end`` per assistant turn, each carrying *that turn's*
    usage (not a running total). Per-run cost and tokens are therefore the **sum
    across turns** — taking only the final turn (the old "last-wins" behaviour)
    badly under-counts a multi-turn agentic run. Observed on a 14-turn run: the
    final turn was $0.0097 but the summed cost was $0.1399 (-93%), and the sum
    matched OpenRouter's billed ``/generation`` total exactly.

    For OpenRouter-routed runs we also capture each call's ``responseId`` and the
    ``upstreamProvider`` so spend can be reconciled per run against the billing
    API. These extra fields appear only when present, so local/offline omp runs
    are unchanged in shape. ``omp_cost_sum_all_turns`` mirrors ``total_cost_usd``
    (kept as explicit provenance for the reconcile/validator).
    """
    provider = ""
    model = ""
    stop_reason = ""
    response_ids: list[str] = []
    upstreams: list[str] = []
    input_sum = output_sum = cache_read_sum = cache_write_sum = 0
    total_tokens_sum = 0
    cost_sum = 0.0
    assistant_turns = 0
    peak_context = 0  # high-water prompt across turns — see _turn_context

    for line in stdout_text.splitlines():
        try:
            event = json.loads(line)
        except ValueError:
            continue

        message = event.get("message")
        if not isinstance(message, dict):
            continue
        if event.get("type") != "message_end":
            continue

        provider = str(message.get("provider") or provider)
        model = str(message.get("model") or model)
        stop_reason = str(message.get("stopReason") or stop_reason)

        rid = message.get("responseId")
        if rid and (not response_ids or response_ids[-1] != str(rid)):
            response_ids.append(str(rid))
        upstream = message.get("upstreamProvider")
        if upstream and str(upstream) not in upstreams:
            upstreams.append(str(upstream))

        usage = message.get("usage")
        if isinstance(usage, dict):
            assistant_turns += 1
            t_in = int(usage.get("input", 0) or 0)
            t_out = int(usage.get("output", 0) or 0)
            t_cr = int(usage.get("cacheRead", 0) or 0)
            t_cw = int(usage.get("cacheWrite", 0) or 0)
            input_sum += t_in
            output_sum += t_out
            cache_read_sum += t_cr
            cache_write_sum += t_cw
            # Peak CONTEXT = the largest prompt any single turn was fed
            # (prompt tokens only — output is generation, not context).
            peak_context = max(peak_context, t_in + t_cr + t_cw)
            total_tokens_sum += int(usage.get("totalTokens", t_in + t_out + t_cr + t_cw) or 0)
            turn_cost = usage.get("cost")
            if isinstance(turn_cost, dict):
                cost_sum += float(turn_cost.get("total", 0.0) or 0.0)

    if assistant_turns == 0:
        return 0, {}

    metadata = {
        "input_tokens": str(input_sum),
        "output_tokens": str(output_sum),
        "cache_read_input_tokens": str(cache_read_sum),
        "cache_creation_input_tokens": str(cache_write_sum),
        "total_cost_usd": str(cost_sum),
        "provider": provider,
        "model": model,
        "stop_reason": stop_reason,
    }
    if peak_context:
        metadata["max_context_tokens"] = str(peak_context)
    # OpenRouter reconciliation hooks — present only on OpenRouter-routed runs.
    if response_ids:
        metadata["openrouter_generation_ids"] = ",".join(response_ids)
        metadata["omp_assistant_turns"] = str(assistant_turns)
        metadata["omp_cost_sum_all_turns"] = str(cost_sum)
    if upstreams:
        metadata["upstream_provider"] = ",".join(upstreams)
    return total_tokens_sum, metadata


def _parse_codex_usage(stdout_text: str, model: str = "") -> tuple[int, dict[str, str]]:
    """Parse usage from ``codex exec --json``.

    VERIFIED against codex-cli 0.145.0 (2026-07-28) by running the real command
    and reading its JSONL, because the first implementation was written to a
    different, assumed shape and silently produced zeros. What it actually emits:

        {"type": "thread.started", "thread_id": "..."}
        {"type": "turn.started"}
        {"type": "item.completed", "item": {...}}
        {"type": "turn.completed", "usage": {"input_tokens": 30425,
             "cached_input_tokens": 24064, "cache_write_input_tokens": 0,
             "output_tokens": 103, "reasoning_output_tokens": 40}}

    Two things the earlier version got wrong: there is **no ``payload``
    wrapper** (``type`` is top level), and there is **no ``token_count``
    event** — usage rides on ``turn.completed``. Against real output that
    parser returned ``usage=None, turns=0``, so every Codex run would have
    recorded 0 tokens, 0 turns and \\$0 — free and effortless, and therefore the
    winner of every cheapest-qualifying ranking in the reporting layer.

    TOKEN SEMANTICS (OpenAI's, which these fields follow):
      * ``input_tokens`` INCLUDES ``cached_input_tokens``; the cached part bills
        at a ~10x lower rate. On the verification run 79% of input was cached.
      * ``output_tokens`` INCLUDES ``reasoning_output_tokens``.
    Adding either pair together double-counts — ~490% high on the probe run,
    and worse on agentic runs where cache reads dominate.

    Usage on ``turn.completed`` is cumulative for the session, so the last event
    is the run total.
    """
    usage: dict | None = None
    turns = 0
    items = 0
    for line in stdout_text.splitlines():
        try:
            event = json.loads(line)
        except ValueError:
            continue
        if not isinstance(event, dict):
            continue
        # Tolerate a `payload` envelope in case a future version adds one back.
        node = event.get("payload") if isinstance(event.get("payload"), dict) else event
        etype = node.get("type")
        if etype == "item.completed":
            items += 1
        if etype in {"turn.completed", "turn_complete"}:
            turns += 1
            candidate = node.get("usage")
            if isinstance(candidate, dict):
                usage = candidate
        elif etype == "token_count":
            info = node.get("info")
            if isinstance(info, dict) and isinstance(info.get("total_token_usage"), dict):
                usage = info["total_token_usage"]

    if usage is None:
        return 0, {}

    def _int(name: str) -> int:
        try:
            return int(usage.get(name) or 0)
        except (TypeError, ValueError):
            return 0

    input_tokens = _int("input_tokens")          # includes cached
    cached_tokens = _int("cached_input_tokens")
    cache_write = _int("cache_write_input_tokens")
    output_tokens = _int("output_tokens")        # includes reasoning
    reasoning_tokens = _int("reasoning_output_tokens")
    # NOT input + output + reasoning: that double-counts reasoning.
    total_tokens = _int("total_tokens") or (input_tokens + output_tokens)

    metadata = {
        "input_tokens": str(input_tokens),
        "output_tokens": str(output_tokens),
        "reasoning_output_tokens": str(reasoning_tokens),
        "cache_read_input_tokens": str(cached_tokens),
        "cache_creation_input_tokens": str(cache_write),
    }
    # DELIBERATELY NO num_turns. Codex fires ONE `turn.completed` per `codex exec`
    # invocation no matter how many steps the agent took — the verification run
    # wrote a file across 4 item events and still reported a single turn. Claude
    # Code's `num_turns` counts agent-loop round trips, so the two are different
    # quantities sharing a name. Recording codex as "1 turn" would put it at the
    # bottom of the turn axis that versions-blog is built on and make it look
    # radically more efficient than every other stack, which is exactly the kind
    # of silent incomparability this project keeps having to un-publish.
    # `codex_items` is recorded instead as an honest, differently-named proxy.
    if items:
        metadata["codex_items"] = str(items)
    if turns:
        metadata["codex_exec_turns"] = str(turns)

    # A ChatGPT subscription exposes no per-run price, but "no price" must not
    # become "$0" — that is an unmeasured cost masquerading as a free one. Every
    # other metered stack in this repo is recorded at LIST PRICE per token
    # (Claude's CLI reports exactly that, and it is not billed on a Max plan
    # either), so compute the same basis here. Unknown model => leave it absent
    # rather than guess.
    from retort.pricing import estimate_openai_cost_usd

    cost = estimate_openai_cost_usd(
        model,
        input_tokens=input_tokens,
        output_tokens=output_tokens,
        cached_input_tokens=cached_tokens,
        cache_write_input_tokens=cache_write,
    )
    if cost is not None:
        metadata["total_cost_usd"] = str(cost)
        metadata["cost_basis"] = "list-price-per-token"

    return total_tokens, metadata


# Gemini API pricing, USD per 1M tokens (input, output), base context tier.
# The Gemini CLI reports token counts but NOT a dollar cost, so retort computes
# it from these. Verify/adjust against current Google pricing before trusting
# the cost column — these are the published base-tier rates, not tiered by
# context length or cached-token discounts.
GEMINI_PRICING: dict[str, tuple[float, float]] = {
    "gemini-2.5-pro": (1.25, 10.0),
    "gemini-2.5-flash": (0.30, 2.50),
    "gemini-2.5-flash-lite": (0.10, 0.40),
}


def _parse_opencode_usage(stdout_text: str) -> tuple[int, dict[str, str]]:
    """Parse opencode's ``--format json`` event stream.

    opencode emits newline-delimited JSON events; each assistant step ends with a
    ``step_finish`` event whose ``part`` carries that step's ``cost`` (USD) and
    ``tokens`` ({total, input, output, reasoning, cache:{read,write}}). Per-run
    usage is the **sum across steps** (like omp sums per-turn). opencode reports its
    own dollar cost, so — unlike omp — no ``/generation`` reconcile is needed; it
    also does not surface an OpenRouter generation id, so none is recorded.
    """
    input_sum = output_sum = cache_read_sum = cache_write_sum = 0
    total_tokens_sum = 0
    cost_sum = 0.0
    steps = 0
    for line in stdout_text.splitlines():
        line = line.strip()
        if not line:
            continue
        try:
            event = json.loads(line)
        except (json.JSONDecodeError, ValueError):
            continue
        if not isinstance(event, dict) or event.get("type") != "step_finish":
            continue
        part = event.get("part")
        if not isinstance(part, dict):
            continue
        steps += 1
        cost_sum += _parse_float(str(part.get("cost", 0.0)), 0.0)
        tokens = part.get("tokens")
        if isinstance(tokens, dict):
            input_sum += int(tokens.get("input", 0) or 0)
            output_sum += int(tokens.get("output", 0) or 0)
            total_tokens_sum += int(tokens.get("total", 0) or 0)
            cache = tokens.get("cache")
            if isinstance(cache, dict):
                cache_read_sum += int(cache.get("read", 0) or 0)
                cache_write_sum += int(cache.get("write", 0) or 0)

    if steps == 0:
        return 0, {}

    return total_tokens_sum, {
        "input_tokens": str(input_sum),
        "output_tokens": str(output_sum),
        "cache_read_input_tokens": str(cache_read_sum),
        "cache_creation_input_tokens": str(cache_write_sum),
        "total_cost_usd": str(cost_sum),
    }


def _find_first(data: object, keys: tuple[str, ...]) -> object:
    """Depth-first search a nested dict/list for the first of `keys` present."""
    if isinstance(data, dict):
        for k in keys:
            if k in data and not isinstance(data[k], (dict, list)):
                return data[k]
        for v in data.values():
            found = _find_first(v, keys)
            if found is not None:
                return found
    elif isinstance(data, list):
        for v in data:
            found = _find_first(v, keys)
            if found is not None:
                return found
    return None


def _parse_gemini_usage(stdout_text: str) -> tuple[int, dict[str, str]]:
    """Parse the Gemini CLI's JSON output (`--output-format json`).

    Verified against Gemini CLI 0.46, which emits one object:
        {"response": ..., "stats": {"models": {"<model>": {"tokens": {
            "input"/"prompt", "candidates", "thoughts", "cached", "total", ...}}}}}
    The model name is the stats.models KEY. Token field names are the CLI's own
    (input/candidates/cached/total/thoughts), NOT the API's *TokenCount names.
    `thoughts` (thinking tokens) bill as output, so they're folded into the
    output total for cost. The CLI reports no dollar cost, so it is derived from
    GEMINI_PRICING (0.0 if the model is unknown — the caller then falls back to
    the hardware-cost path or records no cost).
    """
    try:
        data = json.loads(stdout_text)
    except ValueError:
        return 0, {}
    if not isinstance(data, dict):
        return 0, {}

    # Locate the per-model tokens block (and the model name, which is its key).
    model = ""
    tokens: dict = {}
    models = (data.get("stats") or {}).get("models") if isinstance(data.get("stats"), dict) else None
    if isinstance(models, dict) and models:
        model = next(iter(models))
        entry = models[model]
        if isinstance(entry, dict) and isinstance(entry.get("tokens"), dict):
            tokens = entry["tokens"]

    def _tok(keys: tuple[str, ...]) -> int:
        # Prefer the located tokens block; fall back to a recursive search so a
        # future CLI schema shift (or API-style names) still yields numbers.
        src = tokens if tokens else data
        return int(_parse_float(str(_find_first(src, keys)), 0.0))

    input_tokens = _tok(("input", "prompt", "promptTokenCount", "input_tokens"))
    answer_tokens = _tok(("candidates", "candidatesTokenCount", "output_tokens", "output"))
    thoughts_tokens = _tok(("thoughts",))
    output_tokens = answer_tokens + thoughts_tokens  # thinking tokens bill as output
    cached_tokens = _tok(("cached", "cachedContentTokenCount", "cached_tokens"))
    total_field = _tok(("total", "totalTokenCount", "total_tokens"))
    total_tokens = total_field or (input_tokens + output_tokens + cached_tokens)

    if not model:
        model_val = _find_first(data, ("model", "modelVersion"))
        model = model_val if isinstance(model_val, str) else ""

    # Prefer a CLI-reported cost if one ever appears; else derive from pricing.
    cost = _parse_float(str(_find_first(data, ("total_cost_usd", "cost"))), 0.0)
    if cost == 0.0:
        rate = GEMINI_PRICING.get(model) or GEMINI_PRICING.get(MODEL_ALIASES.get(model, model))
        if rate is not None:
            cost = (input_tokens * rate[0] + output_tokens * rate[1]) / 1_000_000

    return total_tokens, {
        "input_tokens": str(input_tokens),
        "output_tokens": str(output_tokens),
        "thoughts_tokens": str(thoughts_tokens),
        "cache_read_input_tokens": str(cached_tokens),
        "cache_creation_input_tokens": "0",
        "total_cost_usd": str(cost),
        "model": model,
    }


def _clone_org_repo(env_dir: Path, repo_url: str) -> None:
    """Shallow-clone a repo into env_dir to establish org context.

    The workspace gets a .git dir with a remote pointing to the given repo,
    which causes SessionStart hooks that gate on org membership to fire.
    Only the .git metadata is kept; the cloned working tree is discarded.
    """
    clone_dir = env_dir / ".org-clone-tmp"
    try:
        result = subprocess.run(
            ["git", "clone", "--depth", "1", "--quiet", repo_url, str(clone_dir)],
            capture_output=True,
            text=True,
            timeout=120,
        )
    except (subprocess.TimeoutExpired, FileNotFoundError, OSError) as exc:
        logger.warning(
            "Failed to clone %s for org_context (%s), falling back to git init",
            repo_url, exc,
        )
        subprocess.run(["git", "init", "-q"], cwd=env_dir, capture_output=True)
        return
    if result.returncode != 0:
        logger.warning(
            "Failed to clone %s for org_context, falling back to git init: %s",
            repo_url, result.stderr[:200],
        )
        subprocess.run(["git", "init", "-q"], cwd=env_dir, capture_output=True)
        return

    clone_git = clone_dir / ".git"
    if clone_git.exists():
        shutil.move(str(clone_git), str(env_dir / ".git"))
    shutil.rmtree(clone_dir, ignore_errors=True)

    logger.info("Cloned %s for org_context in %s", repo_url, env_dir)


def _copy_support_files(src: Path, dst: Path) -> None:
    """Copy the contents of src into dst, skipping the source's .git dir.

    Used by LocalRunner.provision to bring task support files (data
    fixtures, supporting docs, etc.) into the workspace alongside the
    prompt. The agent gets a fresh git repo (initialized later), not
    the source repo's history.
    """
    for item in src.iterdir():
        if item.name == ".git":
            continue
        target = dst / item.name
        if item.is_dir():
            shutil.copytree(item, target, dirs_exist_ok=True)
        else:
            shutil.copy2(item, target)


#: Name of the venv retort provisions into a python workspace. Must be one of
#: the names the scorer's ``find_venv`` looks for, so the scorer REUSES this
#: interpreter instead of building a second, different one.
PYTHON_VENV_DIR = "venv"


def python_venv_path(workspace: Path) -> Path:
    """Where the provisioned python venv lives inside ``workspace``."""
    return workspace / PYTHON_VENV_DIR


def ensure_python_venv(workspace: Path) -> Path | None:
    """Create a ready-to-use venv in a python workspace. Returns it, or None.

    WHY this exists. Without it the agent inherits the bare host environment,
    which has three measurable consequences:

    1. **There is no ``python``.** macOS/Homebrew ship ``python3`` only. Every
       python run that reaches for ``python`` burns a turn on
       ``command not found`` and a retry — observed in the fastest recorded run
       of all three tasks, across two vendors and three models. It is charged to
       the model as agent work, and it is really a property of this machine.
    2. **Dependency installs are unpredictable.** ``pip install`` against a
       Homebrew interpreter hits ``externally-managed-environment`` and fails,
       so an agent either has to know to build a venv first (some do, some do
       not) or gives up and hand-rolls stdlib-only code. That is a difference in
       the *stack*, silently attributed to the model.
    3. **The scorer built a DIFFERENT interpreter.** ``ensure_python_env``
       reuses a venv if the agent shipped one and otherwise creates a throwaway.
       So a suite could be written against the agent's interpreter and graded on
       another one, with a different python version and a different dependency
       set. Provisioning one venv up front makes the agent and the scorer share
       it — the same interpreter writes and grades the tests.

    Best-effort: any failure returns None and the run proceeds exactly as it did
    before, because a missing venv must never be the reason a run fails.
    """
    venv = python_venv_path(workspace)
    if (venv / "bin" / "python").exists():
        return venv
    try:
        subprocess.run(
            [sys.executable, "-m", "venv", str(venv)],
            capture_output=True, timeout=180,
        )
    except (subprocess.TimeoutExpired, FileNotFoundError, OSError) as exc:
        logger.warning("python venv creation failed in %s: %s", workspace, exc)
        return None
    if not (venv / "bin" / "python").exists():
        logger.warning("python venv creation produced no interpreter in %s", workspace)
        return None
    # Preinstall the test runner. The scorer needs pytest + pytest-cov to read a
    # coverage number at all; installing it here means the agent does not spend a
    # turn on it and cannot pick a conflicting version.
    try:
        subprocess.run(
            [str(venv / "bin" / "pip"), "install", "-q", "pytest", "pytest-cov"],
            capture_output=True, timeout=300,
        )
    except (subprocess.TimeoutExpired, FileNotFoundError, OSError):
        logger.debug("pytest preinstall failed in %s (agent may install it)", venv)
    return venv


class _EnvInfo:
    """Internal tracking for a provisioned environment."""

    __slots__ = ("env_id", "workspace", "stack", "task", "seed_fp")

    def __init__(
        self,
        env_id: str,
        workspace: Path,
        stack: StackConfig,
        task: TaskSpec,
        seed_fp: tuple[int, int, int] = (0, 0, 0),
    ) -> None:
        self.env_id = env_id
        self.workspace = workspace
        self.stack = stack
        self.task = task
        # Fingerprint of the workspace as SEEDED (task spec + support files), taken
        # before the agent runs. If it is unchanged afterwards, the agent wrote
        # nothing at all — which usually means its file tool was blocked, not that
        # the model was useless. See _TOOL_REFUSAL_RE.
        self.seed_fp = seed_fp
