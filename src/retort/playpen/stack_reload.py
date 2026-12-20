"""Reload the local serving stack at a design's model-selection point.

A local sweep over inference levers (sampling params, quant, model weights) is a
single retort experiment whose **model factor** names a *stack preset*. Each
preset fixes the served model plus its sampling parameters. When the experiment
advances to a cell whose preset differs from the one currently loaded, the runner
calls :meth:`ensure`, which restarts the serving layer to match and waits for it
to come back warm. Sort the design by preset and reloads happen only at each
boundary.

**Three serving backends are supported**, selected by ``serving.backend`` (default
``omlx``). All expose the same OpenAI-compatible endpoint on ``host:port``, so the
Hermes agent talks to any of them transparently:

- **oMLX** (Apple-Silicon MLX): fastest for the arches its bundled ``mlx-lm``
  supports (Qwen, DeepSeek, …) and the tool formats it parses (Qwen/Llama/Harmony).
- **llama.cpp** (``llama-server``): Metal-native, serves **GGUF**, and renders tool
  calls from the model's own chat template via ``--jinja`` — so it handles models
  oMLX can't (custom tool formats like Mistral ``[TOOL_CALLS]`` or poolside's XML,
  and arches mlx-lm lacks). This is how a model outside oMLX's support gets tested.
- **Swiftlet** (``swiftlet-server``): a Swift + Metal runtime that streams routed MoE
  experts from SSD, so model size stops being bounded by RAM — the reason to care is
  models that do *not* fit (an 80B on a 32 GB box, or the Qwen3.5-397B config it
  ships), not faster inference on ones that do. Its own endpoint cannot do tool
  calls at all, so this backend launches ``swiftlet-server`` on an internal port and
  puts :mod:`retort.playpen.swiftlet_shim` in front of it to translate; see that
  module for what the translation costs. **Slow**: 7–11 tok/s (35B) / 4.5–5 tok/s
  (80B) published, against ~54/~61 measured on oMLX — budget the timeout accordingly.

The preset registry is a YAML file::

    serving:
      backend: omlx                     # or: llamacpp
      # --- oMLX fields ---
      omlx_bin: /Applications/oMLX.app/Contents/MacOS/omlx-cli
      model_dir: /Users/me/models
      settings_path: /Users/me/.omlx/settings.json
      # --- llama.cpp fields ---
      llama_bin: llama-server           # on PATH via `brew install llama.cpp`
      ngl: 999                          # layers to offload to Metal (999 = all)
      # --- swiftlet fields ---
      swiftlet_bin: swiftlet-server     # built from the Swiftlet checkout
      upstream_port: 8081               # swiftlet-server; the shim owns `port`
      shim_max_tokens: 4096             # Swiftlet's own default (512) truncates agents
      # --- shared ---
      host: 127.0.0.1
      port: 8080
      hermes_config: /Users/me/.hermes/config.yaml
      serve_flags: [...]                # extra flags passed to the server
      log: /tmp/serving.log
      warm_timeout_s: 300
    presets:
      s1:                               # oMLX preset
        model: Qwen3.6-35B-A3B
        context_length: 262144
        sampling: {temperature: 0.6, top_p: 0.95, top_k: 20, repetition_penalty: 1.0}
      laguna:                           # llama.cpp preset
        model: Laguna-XS-2.1            # the served alias Hermes addresses
        gguf: poolside/Laguna-XS-2.1-GGUF:Q4_K_M   # HF repo[:quant], or a local .gguf path
        context_length: 262144
        sampling: {temperature: 0.6, top_p: 0.95, top_k: 20, repetition_penalty: 1.0}
      sw35:                             # swiftlet preset
        model: Qwen3.6-35B-A3B          # the name Hermes addresses; the shim advertises it
        qpack: /Volumes/models/Qwen3.6-35B-A3B-qpack   # the .qpack container directory
        cache_gb: 12                    # expert-cache budget (see the sweep note below)
        context_length: 262144
        # NOTE: no `sampling:` — Swiftlet hardcodes its own and this backend
        # REFUSES a preset that declares sampling it cannot enforce.
"""

from __future__ import annotations

import atexit
import json
import logging
import os
import re
import signal
import subprocess
import sys
import time
import urllib.request
from pathlib import Path
from typing import Any

import yaml

logger = logging.getLogger(__name__)

_SAMPLING_KEYS = ("temperature", "top_p", "top_k", "min_p", "repetition_penalty")

# oMLX logs the prompt length of every completion:
#   "Chat completion: 88 tokens in 2.58s (52.0 tok/s), prompt: 21806, finish_reason=..."
_OMLX_PROMPT_RE = re.compile(r"prompt:\s*(\d+)")
# llama-server (1.x) never logs a call's prompt size on its own line, so the
# old ``n_prompt_tokens`` pattern matched nothing and every llama.cpp run since
# exp-90 recorded no peak context (removed 2026-12-20). Per task it logs, at info level:
#   "slot print_timing: id  0 | task 206 | prompt eval time =  2094.50 ms /   547 tokens (...)"
#   "slot print_timing: id  0 | task 206 |        eval time =  4785.99 ms /    82 tokens (...)"
#   "slot      release: id  0 | task 206 | stop processing: n_tokens = 16012, truncated = 0"
# ``prompt eval`` counts only the tokens NOT served from the prompt cache, so the
# prompt is the end-of-call context minus that call's generated tokens:
# 16012 - 82 = 15930. See ``llama_call_readings``.
_LLAMA_TASK_RE = re.compile(r"\| task (\d+) \|(.*)$")
_LLAMA_PREFILL_RE = re.compile(r"prompt eval time\s*=\s*([\d.]+) ms /\s*(\d+) tokens")
_LLAMA_DECODE_RE = re.compile(r"(?<!prompt )eval time\s*=\s*([\d.]+) ms /\s*(\d+) tokens")
_LLAMA_RELEASE_RE = re.compile(r"stop processing: n_tokens\s*=\s*(\d+)")


def llama_call_readings(text: str) -> list[dict]:
    """One reading per completed llama-server call in ``text``, in log order.

    Each reading has ``prompt`` (context the call was fed: end-of-call
    ``n_tokens`` minus its generated tokens), ``generated``, and ``prefill_s`` /
    ``decode_s`` (the server's own timings). A call missing its release line
    (server killed mid-call) is dropped: its context is unknown.
    """
    calls: dict[str, dict] = {}
    out: list[dict] = []
    for line in text.splitlines():
        m = _LLAMA_TASK_RE.search(line)
        if not m:
            continue
        task, rest = m.group(1), m.group(2)
        c = calls.setdefault(task, {})
        if (pm := _LLAMA_PREFILL_RE.search(rest)):
            c["prefill_s"] = float(pm.group(1)) / 1000.0
        elif (dm := _LLAMA_DECODE_RE.search(rest)):
            c["decode_s"] = float(dm.group(1)) / 1000.0
            c["generated"] = int(dm.group(2))
        elif (rm := _LLAMA_RELEASE_RE.search(rest)):
            total = int(rm.group(1))
            calls.pop(task, None)
            out.append({
                "prompt": max(0, total - c.get("generated", 0)),
                "generated": c.get("generated", 0),
                "prefill_s": c.get("prefill_s", 0.0),
                "decode_s": c.get("decode_s", 0.0),
            })
    return out

# swiftlet-server logs one line per completion to stderr:
#   "[chatcmpl-1a2b3c4d] 21806 prompt + 238 generated, prefill 12.4s, 7.30 tok/s"
_SWIFTLET_PROMPT_RE = re.compile(r"(\d+)\s+prompt\s*\+")

# sampling key -> llama-server CLI flag (min_p/others map directly)
_LLAMA_SAMPLING_FLAG = {
    "temperature": "--temp",
    "top_p": "--top-p",
    "top_k": "--top-k",
    "min_p": "--min-p",
    "repetition_penalty": "--repeat-penalty",
}

# Command-line fragments of the servers a stack manager launches. _kill_port only
# ever kills a process matching one of these.
_SERVING_SIGNATURES = ("llama-server", "omlx", "swiftlet", "mlx_lm", "mlx-lm")


def _is_serving_process(command: str) -> bool:
    c = command.lower()
    return any(sig in c for sig in _SERVING_SIGNATURES)


def _sig(preset: dict[str, Any]) -> tuple:
    """A hashable signature: reload iff the served stack changes.

    ``cache_gb`` is part of it so that a Swiftlet **expert-cache sweep** — the §3
    inference lever this backend exists to measure — actually restarts the server
    between cells instead of silently reusing the previous budget.
    """
    s = preset.get("sampling", {}) or {}
    # `hermes` overrides are in the signature for the same reason `cache_gb` is:
    # two arms that differ ONLY in an agent setting produce an identical
    # signature otherwise, `ensure()` returns early, and the second arm silently
    # runs on the first arm's config. That is not a slow reload, it is a
    # confidently wrong result — exp-62 varies `verify_on_stop` and nothing else,
    # so without this it would measure one arm twice.
    h = preset.get("hermes", {}) or {}
    return (
        preset.get("model"),
        preset.get("gguf"),
        preset.get("qpack"),
        preset.get("cache_gb"),
        preset.get("context_length"),
        tuple((k, s.get(k)) for k in _SAMPLING_KEYS),
        tuple(sorted((str(k), _hashable(v)) for k, v in h.items())),
        tuple(str(x) for x in preset.get("serve_flags", []) or []),
    )


def _find_nested(cfg: dict, key: str, _depth: int = 0) -> str | None:
    """Path to ``key`` if it exists somewhere BELOW the top level, else None."""
    if _depth > 4:
        return None
    for k, v in cfg.items():
        if not isinstance(v, dict):
            continue
        if key in v:
            return f"{k}.{key}"
        found = _find_nested(v, key, _depth + 1)
        if found:
            return f"{k}.{found}"
    return None


def _warn_misnested(cfg: dict, overrides: dict) -> None:
    """Shout when an override would create a top-level key that really lives nested.

    This is the project's most expensive failure mode in miniature: a setting
    that is written, reported as written, and silently not read. Writing
    `hermes: {verify_on_stop: true}` puts a key at the top level while Hermes
    reads `agent.verify_on_stop`, so the toggle no-ops and the experiment reports
    a confident null. Caught exactly this way while preparing exp-62.
    """
    for key, value in overrides.items():
        if key in cfg or isinstance(value, dict):
            continue
        nested = _find_nested(cfg, key)
        if nested:
            logger.warning(
                "hermes override %r would create a NEW TOP-LEVEL key, but %r "
                "already exists at %r — this almost certainly no-ops. Nest the "
                "override to match the config: hermes: {%s: {...}}",
                key, key, nested, nested.split(".")[0],
            )


def _deep_merge(dst: dict, src: dict) -> bool:
    """Merge ``src`` into ``dst`` in place. True if anything changed.

    Nested dicts merge rather than replace, so setting one key under ``agent``
    does not delete its siblings.
    """
    changed = False
    for key, value in src.items():
        if isinstance(value, dict) and isinstance(dst.get(key), dict):
            if _deep_merge(dst[key], value):
                changed = True
        elif dst.get(key) != value:
            dst[key] = value
            changed = True
    return changed


def _hashable(v: Any) -> Any:
    """Make a nested config value usable in a signature tuple."""
    if isinstance(v, dict):
        return tuple(sorted((str(k), _hashable(x)) for k, x in v.items()))
    if isinstance(v, list):
        return tuple(_hashable(x) for x in v)
    return v


def make_stack_manager(registry_path: str | Path) -> "_BaseStackManager":
    """Build the stack manager for the backend named in ``serving.backend``
    (default ``omlx``; ``multi`` = several backends, one per preset)."""
    data = yaml.safe_load(Path(registry_path).read_text()) or {}
    backend = (data.get("serving", {}) or {}).get("backend", "omlx")
    if backend == "multi":
        return MultiStackManager(registry_path, data)
    if backend == "omlx":
        return OmlxStackManager(registry_path)
    if backend in ("llamacpp", "llama.cpp", "llama_cpp"):
        return LlamaCppStackManager(registry_path)
    if backend == "swiftlet":
        return SwiftletStackManager(registry_path)
    raise ValueError(
        f"unknown serving.backend {backend!r} (expected omlx, llamacpp or swiftlet)"
    )


class _BaseStackManager:
    """Backend-agnostic stack manager: preset bookkeeping, readiness/warm probes,
    peak-context telemetry, and the Hermes config update. Subclasses implement
    ``_apply`` (the backend-specific restart)."""

    _prompt_re: re.Pattern = _OMLX_PROMPT_RE
    #: Hermes provider entries kept pointed at this stack's server.
    _hermes_providers: tuple[str, ...] = ("mlxlocal",)

    def __init__(self, registry_path: str | Path, data: dict | None = None) -> None:
        if data is None:
            data = yaml.safe_load(Path(registry_path).read_text()) or {}
        self.serving: dict[str, Any] = data.get("serving", {})
        self.presets: dict[str, dict] = data.get("presets", {})
        if not self.presets:
            raise ValueError(f"no presets in stack registry {registry_path}")
        self._loaded_sig: tuple | None = None
        # Workspace `playpen.max_turns`, written into the Hermes config on each
        # reload. Hermes has no --max-turns CLI flag, so the config file is the
        # only way to make its cap agree with the one the experiment declared.
        # Left None ⇒ leave whatever the file says (and it said 30, silently
        # truncating local runs — see _ensure_hermes_model).
        self.agent_max_turns: int | None = None
        # Serving processes this manager started (see shutdown()).
        self._launched: list[subprocess.Popen] = []
        #: The command line(s) of the CURRENT stack's server(s), as launched -- the
        #: effective serving flags (e.g. MTP) for each run's _effective_stack.json.
        self.launch_cmds: list[list[str]] = []
        #: The process(es) serving the CURRENT stack (reset on each reload), so a
        #: dead server's exit status can be reported without confusing it with an
        #: earlier stack's server that a reload killed on purpose.
        self._current_procs: list[subprocess.Popen] = []
        self._atexit_registered = False

    # -- public API ---------------------------------------------------------

    def ensure(self, preset_name: str | None) -> None:
        """Reload the stack for ``preset_name`` unless it is already loaded."""
        if preset_name is None or preset_name not in self.presets:
            logger.warning(
                "stack preset %r not in registry; leaving server as-is", preset_name
            )
            return
        preset = self.presets[preset_name]
        sig = _sig(preset)
        if sig == self._loaded_sig and self._serving():
            return  # already the active stack AND actually serving
        if sig == self._loaded_sig:
            # The signature says this stack is loaded; the port says otherwise.
            # `_loaded_sig` tracks INTENT, not reality, so a server that died
            # mid-experiment was never noticed: every later cell ran against a
            # dead port and failed with "API call failed after 3 retries:
            # Connection error" in ~20 seconds, scoring 0.00 on every metric.
            # That is indistinguishable from a model that cannot do the task —
            # and it is what wrecked exp-60's arm B, where the server had been
            # down for 13 minutes before the run that "failed".
            logger.warning(
                "serving stack %r is marked loaded but nothing is answering on "
                "port %s — reloading rather than running cells against a dead "
                "server", preset_name, self.serving.get("port", 8080),
            )
        logger.info("reloading serving stack -> preset %s (%s)", preset_name, sig)
        self.launch_cmds = []
        self._current_procs = []
        self._apply(preset)
        self._loaded_sig = sig

    # -- peak context -------------------------------------------------------

    def _serving(self) -> bool:
        """Is something actually answering on the serving port right now?

        Cheap and best-effort: a failed probe means "reload", never "abort", so a
        transient blip costs a reload rather than an experiment.
        """
        host = self.serving.get("host", "127.0.0.1")
        port = int(self.serving.get("port", 8080))
        try:
            with urllib.request.urlopen(
                    f"http://{host}:{port}/v1/models", timeout=5):
                return True
        except Exception:  # noqa: BLE001 — any failure means "not serving"
            return False

    def serving_death_report(self, since_offset: int | None = None) -> dict | None:
        """None if the server is answering; else what is known about its death.

        Called after an agent exits abnormally (#59). In exp-91 llama-server exited
        mid-session -- its log ends ``cleaning up before exit...`` -- and the cell
        was recorded as a model ``crashed`` with an EMPTY error, which ``diagnose``
        then called GENUINE. A run whose server died is not a measurement of the
        model, so the caller leaves it unrecorded; this report is what gets kept.

        ``server_exit`` names the exit status of the process retort launched for
        this stack when it has exited -- a negative status is the signal that
        killed it, which is the first clue to *who* stopped it.
        """
        if self._serving():
            return None
        exits = []
        for proc in self._current_procs:
            rc = proc.poll()
            if rc is None:
                exits.append(f"pid {proc.pid} still running but not answering")
            elif rc < 0:
                try:
                    name = signal.Signals(-rc).name
                except ValueError:
                    name = f"signal {-rc}"
                exits.append(f"pid {proc.pid} killed by {name}")
            else:
                exits.append(f"pid {proc.pid} exited with status {rc}")
        return {
            "server_exit": "; ".join(exits) or "not launched by retort (status unknown)",
            "log_tail": self.serving_log_tail(since_offset),
        }

    def serving_log_tail(self, since_offset: int | None = None, lines: int = 20) -> str:
        """Last ``lines`` lines of the serving log (since ``since_offset`` if given)."""
        path = Path(self.serving.get("log", "/tmp/serving.log"))
        try:
            with open(path, "rb") as f:
                if since_offset is not None:
                    f.seek(since_offset)
                else:
                    f.seek(max(0, path.stat().st_size - 64_000))
                chunk = f.read()
        except OSError:
            return ""
        return "\n".join(chunk.decode("utf-8", "replace").splitlines()[-lines:])

    def log_offset(self) -> int:
        """Current size of the serving log — a cursor to measure one run from."""
        try:
            return Path(self.serving.get("log", "/tmp/serving.log")).stat().st_size
        except OSError:
            return 0

    def _serving_log_since(self, since_offset: int) -> str | None:
        path = Path(self.serving.get("log", "/tmp/serving.log"))
        try:
            with open(path, "rb") as f:
                f.seek(since_offset)
                return f.read().decode("utf-8", "replace")
        except OSError:
            return None

    def call_readings(self, text: str) -> list[dict]:
        """Per-call readings (``prompt`` at least) parsed from serving-log text."""
        return [{"prompt": int(p)} for p in self._prompt_re.findall(text)]

    def peak_prompt_tokens(self, since_offset: int) -> int | None:
        """Largest prompt (context) the model was fed since ``since_offset`` —
        best-effort, parsed from the serving log (returns None if unavailable)."""
        text = self._serving_log_since(since_offset)
        if text is None:
            return None
        return max((c["prompt"] for c in self.call_readings(text)), default=None)

    def serving_stats(self, since_offset: int) -> dict[str, str]:
        """Run telemetry from the serving log since ``since_offset``, as run metadata.

        ``max_context_tokens`` (peak prompt), ``serving_calls``, and — where the
        server logs timings (llama.cpp) — ``prefill_seconds`` / ``decode_seconds``:
        time spent reading the prompt vs generating. Empty if nothing was logged.
        """
        text = self._serving_log_since(since_offset)
        calls = self.call_readings(text) if text else []
        if not calls:
            return {}
        stats = {
            "max_context_tokens": str(max(c["prompt"] for c in calls)),
            "serving_calls": str(len(calls)),
        }
        if any("prefill_s" in c for c in calls):
            stats["prefill_seconds"] = f"{sum(c.get('prefill_s', 0.0) for c in calls):.1f}"
            stats["decode_seconds"] = f"{sum(c.get('decode_s', 0.0) for c in calls):.1f}"
        return stats

    # -- shared internals ---------------------------------------------------

    def _apply(self, preset: dict) -> None:  # pragma: no cover - abstract
        raise NotImplementedError

    def _kill_port(self, port: int | None = None) -> None:
        """Free ``port`` for our server — but only by killing OUR kind of server.

        This used to ``kill -9`` whatever held the port. On 2026-11-12 port 8080
        belonged to an unrelated user app (WirePod), which the next llama.cpp
        reload would have killed. A port held by anything that is not a serving
        process is a configuration error to report, not something to destroy.
        """
        port = int(self.serving.get("port", 8080)) if port is None else int(port)
        pids = subprocess.run(
            # LISTEN only: plain `tcp:<port>` also lists every CLIENT connected to
            # it (exp-96: a Hermes gateway with a closed connection to the server),
            # and those were being kill -9'd too.
            ["lsof", "-ti", f"tcp:{port}", "-sTCP:LISTEN"], capture_output=True, text=True
        ).stdout.split()
        foreign = []
        for pid in pids:
            command = subprocess.run(
                ["ps", "-o", "command=", "-p", pid], capture_output=True, text=True
            ).stdout.strip()
            if not _is_serving_process(command):
                foreign.append(f"pid {pid}: {command or '?'}")
                continue
            subprocess.run(["kill", "-9", pid], capture_output=True)
        if foreign:
            raise RuntimeError(
                f"port {port} is held by a process that is not a model server "
                f"({'; '.join(foreign)}). Refusing to kill it -- set serving.port "
                "to a free port instead."
            )
        time.sleep(3)

    def _launch(self, cmd: list[str]) -> None:
        log_path = self.serving.get("log", "/tmp/serving.log")
        log_f = open(log_path, "ab")
        # Detached so it outlives this call; the port-kill above reclaims it next reload.
        proc = subprocess.Popen(cmd, stdout=log_f, stderr=log_f, start_new_session=True)
        self._launched.append(proc)
        self._current_procs.append(proc)
        self.launch_cmds.append([str(c) for c in cmd])
        if not self._atexit_registered:
            atexit.register(self.shutdown)
            self._install_sigterm_cleanup()
            self._atexit_registered = True

    def _install_sigterm_cleanup(self) -> None:
        """Stop our server on SIGTERM too: atexit does not run on SIGTERM.

        A detached run (``nohup driver &``) inherits SIGINT as IGNORED -- POSIX shells
        ignore SIGINT for background jobs and Python keeps an inherited SIG_IGN -- so
        SIGTERM is the only way to stop one, and it used to skip atexit and orphan the
        server (2026-12-05, exp-100). The handler shuts the server down, then restores
        whatever handler was there and re-delivers the signal, so the process still
        terminates exactly as it would have. Main thread only (signal.signal's rule).
        """
        import threading
        if threading.current_thread() is not threading.main_thread():
            return
        previous = signal.getsignal(signal.SIGTERM)

        def _on_sigterm(signum, frame):  # noqa: ARG001
            try:
                self.shutdown()
            finally:
                signal.signal(signal.SIGTERM, previous if previous is not None else signal.SIG_DFL)
                if callable(previous):
                    previous(signum, frame)
                else:
                    os.kill(os.getpid(), signal.SIGTERM)

        signal.signal(signal.SIGTERM, _on_sigterm)

    def shutdown(self) -> list[int]:
        """Stop every serving process THIS manager launched; return their pids.

        The server is started detached so it survives from one cell to the next,
        and nothing stopped it when the run ended. exp-99 (2026-12-04) left an oMLX
        server orphaned to init holding 23 GB through the next, all-cloud half of the
        experiment, the resident-process contention CLAUDE.md warns about. Registered
        with atexit on first launch, so a normal exit, an exception or Ctrl-C all
        clean up (SIGKILL cannot be caught). Only processes we started are touched: a
        server someone else launched on the port is left alone. Idempotent.
        """
        stopped = []
        for proc in self._launched:
            if proc.poll() is not None:
                continue
            try:
                os.killpg(proc.pid, signal.SIGTERM)
                try:
                    proc.wait(timeout=10)
                except subprocess.TimeoutExpired:
                    os.killpg(proc.pid, signal.SIGKILL)
                    proc.wait(timeout=5)
                stopped.append(proc.pid)
            except (ProcessLookupError, PermissionError, subprocess.TimeoutExpired):
                logger.warning("could not stop serving process %s", proc.pid, exc_info=True)
        self._launched = [p for p in self._launched if p.poll() is None]
        self._loaded_sig = None
        if stopped:
            logger.info("stopped serving process(es) %s at end of run", stopped)
        return stopped

    def _ensure_hermes_model(
        self, model: str, context_length: int | None, max_turns: int | None = None,
        overrides: dict[str, Any] | None = None,
    ) -> None:
        """Point Hermes at this preset's model, WITHOUT losing its context length.

        The per-model ``context_length`` is load-bearing: without it Hermes probes
        its fallback tiers (256K -> 128K -> 64K…) and lands on 128K, and lcm then
        compacts at ~85% of *that*. Never rebuild the ``models`` map (that silently
        dropped the setting when switching models); always write context length back.

        ``max_turns`` is equally load-bearing and was NOT managed here until
        2026-07-25. Hermes takes its turn cap from this config file (it has no CLI
        flag), so it ran at whatever the file happened to say — 30 — while retort's
        workspace declared 200 and `provenance.json` dutifully recorded *both*
        without anyone noticing they disagreed. A local run needing more than 30
        turns was silently truncated and scored as a failure, indistinguishable
        from a model that could not do the task. Three of exp-39's twelve brazil
        runs stopped at exactly 90 api_calls (3 per turn x 30), two with near-zero
        coverage — which is why the local hard-task "capability wall" needs
        re-testing with the cap lifted.
        """
        cfg_path = self.serving.get("hermes_config")
        if not cfg_path:
            return
        cfg_path = Path(cfg_path)
        cfg = yaml.safe_load(cfg_path.read_text()) or {}
        changed = False
        if isinstance(cfg.get("model"), dict):
            # Hermes >= v0.23.0 (config v52) keeps `model: {default, context_length}`
            # and migrates the legacy root `context_length` / `max_turns` keys ONLY
            # when the new location is empty -- so a root write is silently ignored
            # once the config has been migrated. Write the canonical locations.
            msec = cfg["model"]
            if msec.get("default") != model:
                msec["default"] = model
                changed = True
            if context_length and msec.get("context_length") != context_length:
                msec["context_length"] = context_length
                changed = True
        else:
            if cfg.get("model") != model:
                cfg["model"] = model
                changed = True
            if context_length and cfg.get("context_length") != context_length:
                cfg["context_length"] = context_length
                changed = True
            if max_turns and cfg.get("max_turns") != max_turns:
                cfg["max_turns"] = max_turns
                changed = True
        if max_turns and (isinstance(cfg.get("model"), dict) or isinstance(cfg.get("agent"), dict)):
            # `agent.max_turns` wins over the root key in every Hermes that has it.
            agent_sec = cfg.setdefault("agent", {})
            if agent_sec.get("max_turns") != max_turns:
                agent_sec["max_turns"] = max_turns
                changed = True
        providers = cfg.get("providers") or {}
        base = providers.get("mlxlocal")
        for name in self._hermes_providers:
            prov = providers.get(name)
            if prov is None:
                if base is None:
                    continue
                # Created from mlxlocal's shape (api_mode, api_key, name) -- see
                # _hermes_providers on LlamaCppStackManager for why it must exist.
                prov = {k: v for k, v in base.items() if k not in ("models", "default_model")}
                providers[name] = prov
                cfg["providers"] = providers
                changed = True
            # Hermes reaches the server through this URL, so it must follow
            # serving.host/port. It was never written here: a stack moved off 8080
            # would have left Hermes talking to whatever else held 8080 (#66).
            api = (f"http://{self.serving.get('host', '127.0.0.1')}:"
                   f"{int(self.serving.get('port', 8080))}/v1")
            if prov.get("api") != api:
                prov["api"] = api
                changed = True
            if prov.get("default_model") != model:
                prov["default_model"] = model
                changed = True
            models = prov.setdefault("models", {}) or {}
            entry = dict(models.get(model) or {})
            if context_length and entry.get("context_length") != context_length:
                entry["context_length"] = context_length
                changed = True
            if models.get(model) != entry:
                models[model] = entry
                changed = True
            prov["models"] = models
        # Arbitrary per-preset agent settings, written LAST so a preset can
        # override anything above it. This is what lets an experiment vary an
        # agent capability (`verify_on_stop`) as a factor instead of editing a
        # single shared config file by hand between arms.
        #
        # DEEP MERGE, because Hermes' settings are NESTED and a flat write is a
        # silent no-op. The real config carries
        #
        #     agent:
        #       verify_on_stop: false
        #
        # so assigning cfg["verify_on_stop"] adds a top-level key Hermes never
        # reads while the nested one stays false — both arms of exp-62 would have
        # run verify-OFF and reported a null. Mirror the config's own shape:
        # `hermes: {agent: {verify_on_stop: true}}` merges into `agent`, leaving
        # its siblings intact.
        _warn_misnested(cfg, overrides or {})
        if _deep_merge(cfg, overrides or {}):
            changed = True
        if changed:
            cfg_path.write_text(yaml.safe_dump(cfg, sort_keys=False))

    def _wait_ready(self, model: str, timeout_s: int | None = None) -> None:
        host = self.serving.get("host", "127.0.0.1")
        port = int(self.serving.get("port", 8080))
        deadline = time.monotonic() + (timeout_s or int(self.serving.get("warm_timeout_s", 300)))
        url = f"http://{host}:{port}/v1/models"
        while time.monotonic() < deadline:
            try:
                with urllib.request.urlopen(url, timeout=5) as r:
                    # llama-server may serve under the alias; accept any 200 that
                    # lists a model, and match by name when present.
                    body = r.read().decode("utf-8", "replace")
                    if model in body or '"object"' in body:
                        return
            except Exception:
                pass
            time.sleep(3)
        raise RuntimeError(f"server did not expose model {model!r} within timeout")

    def _warm(self, model: str) -> None:
        """One tiny generation so the model is resident before the timed run."""
        host = self.serving.get("host", "127.0.0.1")
        port = int(self.serving.get("port", 8080))
        body = json.dumps({
            "model": model,
            "messages": [{"role": "user", "content": "hi"}],
            "max_tokens": 2,
        }).encode()
        req = urllib.request.Request(
            f"http://{host}:{port}/v1/chat/completions",
            data=body, headers={"Content-Type": "application/json"},
        )
        try:
            urllib.request.urlopen(req, timeout=int(self.serving.get("warm_timeout_s", 300)))
        except Exception as exc:
            logger.warning("warm request failed (continuing): %s", exc)


class OmlxStackManager(_BaseStackManager):
    """Serve MLX models via oMLX (Apple-Silicon mlx-lm)."""

    _prompt_re = _OMLX_PROMPT_RE

    def _apply(self, preset: dict) -> None:
        sampling = preset.get("sampling", {}) or {}
        self._write_sampling(sampling)
        self._write_model_sampling(preset["model"], sampling)
        self._ensure_hermes_model(
            preset["model"], preset.get("context_length"), self.agent_max_turns,
            preset.get("hermes"),
        )
        self._restart_server()
        self._wait_ready(preset["model"])
        self._check_model_sampling(preset["model"], sampling)
        self._warm(preset["model"])

    # Penalties a model's own recommended settings may carry. If the preset does not
    # set one, it is removed from the model's record so the neutral default applies
    # (a recommended presence_penalty is exactly the kind of knob that derailed the
    # tool loop before).
    _UNSET_IF_ABSENT = ("presence_penalty", "frequency_penalty", "min_p")

    def _model_settings_path(self) -> Path:
        explicit = self.serving.get("model_settings_path")
        if explicit:
            return Path(explicit)
        return Path(self.serving["settings_path"]).parent / "model_settings.json"

    def _write_model_sampling(self, model: str, sampling: dict) -> None:
        """Pin the preset's sampling on the MODEL's own oMLX record.

        oMLX 0.8.5 seeds ~/.omlx/model_settings.json with each model's recommended
        sampling (from its generation_config) the first time it sees the model, and
        resolves request > per-model > global. Hermes sends no sampling, so the
        per-model value won and the global settings.json written above was ignored:
        on 2026-12-04 Qwen4, ThinkingCap and the Qwen3-Coder-Next 80B were all seeded
        at temperature 1.0 while retort's presets (and provenance) said 0.6/0.7.
        Writing the preset into the model's record makes retort's value the one
        served. oMLX never re-seeds a model that has a record, so it persists.
        """
        if not sampling:
            return
        path = self._model_settings_path()
        try:
            data = json.loads(path.read_text()) if path.exists() else {}
        except ValueError as exc:
            raise RuntimeError(f"cannot parse {path}: {exc}") from exc
        data.setdefault("version", 3)
        entry = data.setdefault("models", {}).setdefault(model, {})
        for k in _SAMPLING_KEYS:
            if sampling.get(k) is not None:
                entry[k] = sampling[k]
        for k in self._UNSET_IF_ABSENT:
            if sampling.get(k) is None:
                entry.pop(k, None)
        entry["force_sampling"] = False
        path.write_text(json.dumps(data, indent=4))

    def _check_model_sampling(self, model: str, sampling: dict) -> None:
        """After the restart, the model's record must still carry the preset's values.

        A parameter set but not verified is worse than none (CLAUDE.md): refuse to run
        rather than measure at a temperature the provenance does not report.
        """
        path = self._model_settings_path()
        if not sampling or not path.exists():
            return
        entry = (json.loads(path.read_text()).get("models") or {}).get(model) or {}
        wrong = {k: (entry.get(k), sampling[k]) for k in _SAMPLING_KEYS
                 if sampling.get(k) is not None and entry.get(k) != sampling[k]}
        if wrong:
            raise RuntimeError(
                f"oMLX model settings for {model!r} do not match the preset after restart "
                f"(served vs preset: {wrong}); oMLX would serve the wrong sampling")

    def _write_sampling(self, sampling: dict) -> None:
        """Patch oMLX settings.json sampling — the request default oMLX applies
        when the client (Hermes) omits sampling params (verified honored)."""
        path = Path(self.serving["settings_path"])
        settings = json.loads(path.read_text())
        s = settings.setdefault("sampling", {})
        for k in _SAMPLING_KEYS:
            if k in sampling and sampling[k] is not None:
                s[k] = sampling[k]
        path.write_text(json.dumps(settings, indent=2))

    def _restart_server(self) -> None:
        host = self.serving.get("host", "127.0.0.1")
        port = int(self.serving.get("port", 8080))
        self._kill_port()
        cmd = [
            self.serving["omlx_bin"], "serve",
            "--model-dir", self.serving["model_dir"],
            "--host", host, "--port", str(port),
            *self.serving.get("serve_flags", []),
        ]
        self._launch(cmd)


class LlamaCppStackManager(_BaseStackManager):
    """Serve GGUF models via llama.cpp's ``llama-server`` (Metal-native).

    Renders tool calls from the model's own chat template with ``--jinja``, so it
    handles tool formats oMLX can't parse. Sampling is baked into the launch as
    server defaults (llama-server has no runtime settings file); the model source
    is the preset's ``gguf`` (a local ``.gguf`` path, or an HF ``repo[:quant]`` that
    llama-server downloads), served under the preset's ``model`` name via ``--alias``.
    """

    def call_readings(self, text: str) -> list[dict]:
        return llama_call_readings(text)

    #: retort runs llama.cpp stacks as ``--provider llamacpp``. Hermes v0.23.0 made
    #: ``llamacpp`` an alias for ITS OWN managed local server, and with no config
    #: entry of that name it refuses ("The local model server is turned off")
    #: without contacting ours -- every run a 10 s crash (exp-96 smoke, #67). A
    #: ``providers.llamacpp`` entry pointing at our server takes precedence.
    _hermes_providers = ("mlxlocal", "llamacpp")

    def _apply(self, preset: dict) -> None:
        # llama-server takes sampling as launch-time defaults, so there is no
        # separate settings write — it's folded into the restart.
        self._ensure_hermes_model(
            preset["model"], preset.get("context_length"), self.agent_max_turns,
            preset.get("hermes"),
        )
        self._restart_server(preset)
        self._wait_ready(preset["model"])
        self._warm(preset["model"])

    def _restart_server(self, preset: dict) -> None:
        host = self.serving.get("host", "127.0.0.1")
        port = int(self.serving.get("port", 8080))
        self._kill_port()
        cmd = self._launch_cmd(preset, host, port)
        self._launch(cmd)

    def _launch_cmd(self, preset: dict, host: str, port: int) -> list[str]:
        gguf = str(preset["gguf"])
        model_flag = (
            ["-m", gguf]
            if (gguf.endswith(".gguf") or gguf.startswith(("/", "~", ".")))
            else ["-hf", gguf]
        )
        cmd = [
            self.serving.get("llama_bin", "llama-server"),
            *model_flag,
            "--alias", str(preset["model"]),          # serve under the design's model id
            "--host", host, "--port", str(port),
            "-ngl", str(self.serving.get("ngl", 999)),  # offload all layers to Metal
            "--jinja",                                   # tool calls via the model's template
        ]
        if preset.get("context_length"):
            cmd += ["-c", str(preset["context_length"])]
        for k, v in (preset.get("sampling") or {}).items():
            flag = _LLAMA_SAMPLING_FLAG.get(k)
            if flag and v is not None:
                cmd += [flag, str(v)]
        cmd += list(self.serving.get("serve_flags", []))
        # Per-preset flags (e.g. MTP speculative decoding, exp-103): two presets of ONE
        # backend can then differ in serving, as a routed design needs. They are part of
        # the preset, so they are part of its signature and a switch restarts the server.
        cmd += [str(x) for x in preset.get("serve_flags", [])]
        return cmd


class SwiftletStackManager(_BaseStackManager):
    """Serve ``.qpack`` models via Swiftlet, fronted by the tool-calling shim.

    Two processes per reload, because Swiftlet's endpoint cannot do tool calls:

    - ``swiftlet-server`` on ``serving.upstream_port`` (default 8081), and
    - :mod:`retort.playpen.swiftlet_shim` on ``serving.port`` — the address Hermes
      is pointed at. The shim renders ``tools`` into the prompt and parses
      ``<tool_call>`` tags back into OpenAI ``tool_calls``.

    **Sampling is not configurable and this class refuses to pretend otherwise.**
    ``swiftlet-server`` exposes no sampling flags at all; ``SwiftletSession``
    hardcodes temperature 0.7 / top-p 0.8 and bans EOS below a minimum length. A
    preset that declares ``sampling:`` here would be silently ignored — the exact
    set-but-unverified failure that made "the 35B scores 0.38" really mean "0.38 *at
    temp 1.0*". So a declared sampling block raises unless
    ``serving.allow_unenforced_sampling: true`` says the divergence is understood.

    **``cache_gb`` is passed but unenforceable on the stock binary**, and that is
    worth stating plainly: ``Sources/SwiftletServer/main.swift`` builds a
    ``QwenCPUModel`` with ``retainAllLayers = true`` — the *CPU* path. The Metal
    expert cache (``QwenMetalModel(modelDir:cacheBudgetGB:)``) and its ``--cache-gb``
    flag exist only on the ``swiftlet`` CLI's ``--gpu`` path. Until the server is
    taught to use the Metal model, a cache sweep through this backend measures
    nothing. The flag is emitted so it works the moment that lands, and
    :meth:`_launch_cmd` is the one place to change.
    """

    _prompt_re = _SWIFTLET_PROMPT_RE

    def _apply(self, preset: dict) -> None:
        self._check_sampling(preset)
        self._ensure_hermes_model(
            preset["model"], preset.get("context_length"), self.agent_max_turns,
            preset.get("hermes"),
        )
        self._restart_server(preset)
        self._wait_ready(preset["model"])
        self._warm(preset["model"])

    def _check_sampling(self, preset: dict) -> None:
        declared = {
            k: v for k, v in (preset.get("sampling") or {}).items() if v is not None
        }
        if not declared or self.serving.get("allow_unenforced_sampling"):
            if declared:
                logger.warning(
                    "swiftlet cannot enforce sampling %s; running at its built-in "
                    "temperature 0.7 / top_p 0.8 (allow_unenforced_sampling is set)",
                    declared,
                )
            return
        raise ValueError(
            f"swiftlet backend cannot enforce sampling {sorted(declared)} — "
            "swiftlet-server has no sampling flags and SwiftletSession hardcodes "
            "temperature 0.7 / top_p 0.8. Drop the sampling block from the preset, "
            "or set serving.allow_unenforced_sampling: true to record that the "
            "run does NOT use the declared values."
        )

    def _restart_server(self, preset: dict) -> None:
        host = self.serving.get("host", "127.0.0.1")
        port = int(self.serving.get("port", 8080))
        upstream_port = int(self.serving.get("upstream_port", 8081))
        self._kill_port(port)
        self._kill_port(upstream_port)
        self._launch(self._launch_cmd(preset, upstream_port))
        self._launch(self._shim_cmd(preset, host, port, upstream_port))

    def _launch_cmd(self, preset: dict, upstream_port: int) -> list[str]:
        """The ``swiftlet-server`` command.

        Note it binds 127.0.0.1 itself and takes no ``--host``; only the shim is
        reachable on ``serving.host``.
        """
        cmd = [
            str(self.serving.get("swiftlet_bin", "swiftlet-server")),
            "--model", str(preset["qpack"]),
            "--port", str(upstream_port),
        ]
        if preset.get("cache_gb") is not None:
            # No-op on the stock CPU-path server; see the class docstring.
            cmd += ["--cache-gb", str(preset["cache_gb"])]
        cmd += list(self.serving.get("serve_flags", []))
        return cmd

    def _shim_cmd(
        self, preset: dict, host: str, port: int, upstream_port: int
    ) -> list[str]:
        return [
            sys.executable, "-m", "retort.playpen.swiftlet_shim",
            "--listen-host", host,
            "--listen-port", str(port),
            "--upstream-port", str(upstream_port),
            "--model-name", str(preset["model"]),
            "--read-timeout-s", str(int(self.serving.get("warm_timeout_s", 300)) * 6),
            "--max-tokens", str(int(self.serving.get("shim_max_tokens", 4096))),
        ]


_BACKEND_CLASSES = {"omlx": "OmlxStackManager", "llamacpp": "LlamaCppStackManager",
                    "llama.cpp": "LlamaCppStackManager", "swiftlet": "SwiftletStackManager"}


class MultiStackManager:
    """Several serving backends in one experiment: each preset names its ``backend``.

    Needed once routing spans engines: a metaharness-routed design can send one
    language to a llama.cpp stack (Qwen4, exp-100) and another to an oMLX stack (the
    80B), and a stacks.yaml used to carry exactly one backend. Registry shape::

        serving:
          backend: multi
          hermes_bin: ... ; hermes_config: ... ; host: ... ; port: 8081   # shared
          backends:
            omlx:     {omlx_bin: ..., model_dir: ..., settings_path: ..., log: ...}
            llamacpp: {llama_bin: ..., ngl: 999, serve_flags: [...], log: ...}
        presets:
          m80:   {backend: omlx, model: ...}
          q4cpp: {backend: llamacpp, model: ..., gguf: ...}

    Each backend gets its own ordinary manager. Switching backends shuts the other
    one's server down first (both serve on the same port), so exactly one model
    server is ever resident -- the contention rule, and memory on a 64 GB machine.
    """

    def __init__(self, registry_path: str | Path, data: dict | None = None) -> None:
        if data is None:
            data = yaml.safe_load(Path(registry_path).read_text()) or {}
        serving = dict(data.get("serving") or {})
        backends = serving.pop("backends", None) or {}
        serving.pop("backend", None)
        self.presets: dict[str, dict] = data.get("presets") or {}
        if not self.presets:
            raise ValueError(f"no presets in stack registry {registry_path}")
        missing = sorted(n for n, p in self.presets.items()
                         if (p or {}).get("backend") not in backends)
        if missing:
            raise ValueError(f"multi-backend presets must name a backend in serving.backends "
                             f"({sorted(backends)}): {missing}")
        self._shared = serving
        self._subs: dict[str, _BaseStackManager] = {}
        for name, cfg in backends.items():
            presets = {n: p for n, p in self.presets.items() if p.get("backend") == name}
            if not presets:
                continue
            cls = globals()[_BACKEND_CLASSES[name]]
            self._subs[name] = cls(registry_path, {
                "serving": {**serving, **(cfg or {}), "backend": name}, "presets": presets})
        self._active: str | None = None
        self._agent_max_turns: int | None = None

    # -- the interface LocalRunner / cli / provenance use ----------------------
    @property
    def serving(self) -> dict[str, Any]:
        if self._active:
            return self._subs[self._active].serving
        return dict(self._shared)

    @property
    def agent_max_turns(self) -> int | None:
        return self._agent_max_turns

    @agent_max_turns.setter
    def agent_max_turns(self, value: int | None) -> None:
        self._agent_max_turns = value
        for sub in self._subs.values():
            sub.agent_max_turns = value

    def ensure(self, preset_name: str | None) -> None:
        if preset_name is None or preset_name not in self.presets:
            logger.warning("stack preset %r not in registry; leaving server as-is", preset_name)
            return
        backend = self.presets[preset_name]["backend"]
        if self._active and self._active != backend:
            logger.info("switching serving backend %s -> %s", self._active, backend)
            self._subs[self._active].shutdown()
        self._active = backend
        self._subs[backend].ensure(preset_name)

    @property
    def launch_cmds(self) -> list[list[str]]:
        return self._subs[self._active].launch_cmds if self._active else []

    def log_offset(self) -> int:
        return self._subs[self._active].log_offset() if self._active else 0

    def peak_prompt_tokens(self, since_offset: int) -> int | None:
        return self._subs[self._active].peak_prompt_tokens(since_offset) if self._active else None

    def serving_stats(self, since_offset: int) -> dict[str, str]:
        return self._subs[self._active].serving_stats(since_offset) if self._active else {}

    def serving_death_report(self, since_offset: int | None = None) -> dict | None:
        if not self._active:
            return None
        return self._subs[self._active].serving_death_report(since_offset)

    def shutdown(self) -> list[int]:
        stopped: list[int] = []
        for sub in self._subs.values():
            stopped += sub.shutdown()
        return stopped

    def _model_settings_path(self) -> Path:
        sub = self._subs.get(self._active or "")
        if sub is None or not hasattr(sub, "_model_settings_path"):
            raise AttributeError("no active oMLX backend")
        return sub._model_settings_path()
