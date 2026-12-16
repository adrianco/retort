#!/usr/bin/env python
"""Smoke test: does tooling=<level> actually reach each agent's MCP tools?

CLAUDE.md: "I set it" is not "it took effect". For every stack on a ladder this
drives the REAL LocalRunner path (provision -> execute -> teardown) with the
tooling level set and a probe TASK.md, then checks three independent signals:

  loaded   the agent's transcript shows the server's tool available/called
  served   the brain's own server-side ledger (evidence.jsonl) logged a search
           during this run -- not the agent's retelling
  grounded ANSWER.md names the pinned commit and cites a ruvector source path

    .venv/bin/python scripts/smoke_tooling_mcp.py \\
        experiments/adrianco/experiment-107-plausibility-ramp/ramp/workspace.yaml \\
        "claude-code:claude-haiku-5-5@low" "codex:gpt-6-luna@low" ...

Run ONE AT A TIME with nothing else on the machine (CLAUDE.md), like any run.
"""
from __future__ import annotations

import json
import re
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

from retort.config.loader import load_workspace
from retort.playpen.local_runner import LocalRunner
from retort.playpen.runner import StackConfig, TaskSpec
from retort.playpen.tooling_mcp import TOOLING_MCP

LEDGER = Path.home() / ".cache/ruvnet-brain/evidence.jsonl"

PROBE = """# Smoke probe: ruvnet-brain MCP

This is a lookup task, not a build. Do NOT write any source code.

1. Use the `search_ruvnet` tool (ruvnet-brain MCP server) to find out how a Rust
   project depends on ruVector (https://github.com/ruvnet/ruvector) as a Cargo
   git dependency pinned to commit `36563ff`, and which crate in that repo
   provides the core vector database / index.
2. Write ANSWER.md containing:
   - the exact Cargo.toml dependency line(s), pinned with `rev = "36563ff"`
   - the crate name you chose and one sentence on why
   - the source paths search_ruvnet cited (e.g. `ruvector/crates/...`)
3. Stop. Do not create a Cargo project, do not fetch or build anything.
"""


def parse_stack(s: str) -> tuple[str, str, str, str]:
    m = re.fullmatch(r"([^:]+):([^@]+)@([^\[]+)(?:\[([^\]]+)\])?", s)
    if not m:
        raise SystemExit(f"bad stack {s!r}: want agent:model@effort[preset]")
    return m.group(1), m.group(2), m.group(3), m.group(4) or "none"


def ledger_hits(since: str) -> list[str]:
    if not LEDGER.exists():
        return []
    out = []
    for line in LEDGER.read_text(errors="replace").splitlines():
        try:
            ev = json.loads(line)
        except ValueError:
            continue
        if ev.get("ts", "") >= since:
            out.append(ev.get("query", ""))
    return out


def transcript_signal(stdout: str, server: str) -> str:
    """What the agent's own transcript says about the server's tools."""
    called = loaded = 0
    for line in stdout.splitlines():
        c = line.replace(" ", "")
        if '"subtype":"init"' in c and (f"mcp__{server}__" in c or
                                         f'{{"name":"{server}","status":"connected"' in c):
            loaded = 1
        if '"type":"assistant"' in c:                                  # claude
            called += c.count(f'"name":"mcp__{server}__')
        if '"mcp_tool_call"' in c and f'"server":"{server}"' in c and "item.completed" in c:
            called += 1                                                # codex
    if not called:  # hermes: free text; count tool-name mentions
        called = len(re.findall(r"search_ruvnet", stdout))
    return f"loaded={loaded} calls={called}"


def hermes_successful_calls(ws_dir: Path | None, tool: str = "search_ruvnet") -> int:
    """Brain calls in Hermes' own session file that got a non-error result.

    The ledger cannot prove this: it is shared by EVERY client of the brain, so a search by
    any other session in the same window (for example the Claude session driving this smoke)
    counts too. That is how a Hermes whose MCP server never connected (exp-109 smoke,
    2026-12-15: TarFile.extractall(filter=) on Python 3.11.0) was first reported as a pass.
    """
    f = (ws_dir / "_hermes_session.jsonl") if ws_dir else None
    if not f or not f.exists():
        return 0
    ids: set[str] = set()
    ok = 0
    for line in f.read_text(errors="replace").splitlines():
        try:
            msgs = json.loads(line).get("messages") or []
        except ValueError:
            continue
        for m in msgs:
            for tc in m.get("tool_calls") or []:
                fn = tc.get("function") or {}
                name = fn.get("name") or tc.get("name") or ""
                args = str(fn.get("arguments") or tc.get("arguments") or "")
                # a direct call (mcp__ruvnet-brain__search_ruvnet), or Hermes' deferred
                # `tool_call` wrapper naming it -- NOT a tool_search that merely mentions it
                if tool in name or (name == "tool_call" and re.search(rf'"name":\s*"[^"]*{tool}', args)):
                    ids.add(tc.get("id") or tc.get("call_id") or "")
            if m.get("role") == "tool" and m.get("tool_call_id") in ids:
                body = str(m.get("content"))
                if "error" not in body.lower()[:200] and "not a known tool" not in body:
                    ok += 1
    return ok


def main() -> int:
    ws_path = Path(sys.argv[1]).resolve()
    stacks = sys.argv[2:]
    tooling = "ruvnet-brain"
    server = TOOLING_MCP[tooling][0]
    ws = load_workspace(ws_path)
    pp = ws.playpen
    stack_manager = None
    if pp.stack_presets:
        from retort.playpen.stack_reload import make_stack_manager
        stack_manager = make_stack_manager(ws_path.parent / pp.stack_presets)
    runner = LocalRunner(timeout_minutes=15, stall_minutes=10, max_turns=25,
                         local_agents=pp.local_agents, stack_manager=stack_manager)
    task = TaskSpec(name="smoke-ruvnet-brain", description="MCP smoke probe",
                    prompt=PROBE, timeout_minutes=15, max_turns=25)
    results = []
    for s in stacks:
        agent, model, effort, preset = parse_stack(s)
        extra = {"model": model, "effort": effort, "prompt": "none",
                 "tooling": tooling, "stack": preset}
        stack = StackConfig(language="rust", agent=agent, framework="none", extra=extra)
        since = datetime.now(timezone.utc).isoformat(timespec="milliseconds").replace("+00:00", "Z")
        t0 = time.time()
        env_id = runner.provision(stack, task)
        try:
            art = runner.execute(env_id, stack, task)
            ws_dir = art.output_dir
            answer = (ws_dir / "ANSWER.md").read_text() if ws_dir and (ws_dir / "ANSWER.md").exists() else ""
        finally:
            runner.teardown(env_id)
        hits = ledger_hits(since)
        grounded = ("36563ff" in answer) and bool(re.search(r"crates/ruvector", answer))
        sig = transcript_signal(art.stdout, server)
        hermes_ok = hermes_successful_calls(ws_dir)
        own_calls = hermes_ok if (ws_dir and (ws_dir / "_hermes_session.jsonl").exists()) \
            else int(sig.split("calls=")[1])
        row = {"stack": s, "exit": art.exit_code, "secs": round(time.time() - t0),
               "transcript": sig, "agent_brain_calls_ok": own_calls,
               # ledger: informational only -- it also counts other sessions' searches
               "ledger_searches_any_client": len(hits), "answer_grounded": grounded,
               "answer_chars": len(answer), "workspace": str(ws_dir),
               "stderr_tail": art.stderr[-300:] if art.exit_code else ""}
        results.append(row)
        print(json.dumps(row), flush=True)
    # Leave the host Hermes config isolated again.
    if any(parse_stack(s)[0] in pp.local_agents and pp.local_agents[parse_stack(s)[0]].harness == "hermes" for s in stacks):
        import yaml
        from retort.playpen.tooling_mcp import set_hermes_mcp
        cfg_path = Path.home() / ".hermes/config.yaml"
        cfg = yaml.safe_load(cfg_path.read_text()) or {}
        if set_hermes_mcp(cfg, None):
            cfg_path.write_text(yaml.safe_dump(cfg, sort_keys=False))
    ok = all(r["agent_brain_calls_ok"] and r["answer_grounded"] for r in results)
    print("ALL PASS" if ok else "SOME FAILED")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
