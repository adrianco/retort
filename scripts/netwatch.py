#!/usr/bin/env python3
"""Passive network observer for local-model runs: does anything in the stack call out?

Every INTERVAL seconds, finds the local stack's processes -- llama-server, Hermes (and its gateway), and every
descendant of those (the shell commands the agent runs) -- and records each internet socket they hold
(`lsof -nP -i`), with the owning command line. Writes one JSON line per NEW (process, remote endpoint) pair to OUT,
so the file is the full set of distinct connections seen, with first-seen time.

Read-only and cheap (one `ps` and one `lsof` per tick). It samples, so a connection that opens and closes
between ticks can be missed; a long-lived or repeated one cannot. Pair it with the agent's own session log
(which records every command the model asked for) for the complete picture.

    python3 scripts/netwatch.py OUT.jsonl [--interval 2]      # runs until killed
    python3 scripts/netwatch.py --summary OUT.jsonl           # group what was seen, by process kind
"""
from __future__ import annotations

import datetime as dt
import json
import re
import socket
import subprocess
import sys
import time
from pathlib import Path

ROOTS = re.compile(r"llama-server|/hermes(\s|$)|hermes_cli|hermes-agent/.venv/bin/python")


def _ps() -> dict[int, tuple[int, str]]:
    out = subprocess.run(["ps", "-axo", "pid=,ppid=,command="], capture_output=True, text=True).stdout
    procs = {}
    for line in out.splitlines():
        parts = line.strip().split(None, 2)
        if len(parts) == 3 and parts[0].isdigit():
            procs[int(parts[0])] = (int(parts[1]), parts[2])
    return procs


def stack_pids(procs: dict[int, tuple[int, str]]) -> dict[int, str]:
    roots = {p for p, (_, cmd) in procs.items() if ROOTS.search(cmd) and "netwatch" not in cmd}
    keep = set(roots)
    changed = True
    while changed:
        changed = False
        for p, (pp, _) in procs.items():
            if pp in keep and p not in keep:
                keep.add(p)
                changed = True
    return {p: procs[p][1] for p in keep}


def kind(cmd: str) -> str:
    if "llama-server" in cmd:
        return "llama-server"
    if "hermes" in cmd and ("python" in cmd or cmd.split()[0].endswith("hermes")):
        return "hermes"
    return "agent-child"


def sockets(pids: dict[int, str]) -> list[dict]:
    if not pids:
        return []
    out = subprocess.run(["lsof", "-nP", "-i", "-a", "-p", ",".join(map(str, pids))],
                         capture_output=True, text=True).stdout
    rows = []
    for line in out.splitlines()[1:]:
        f = line.split()
        if len(f) < 9:
            continue
        pid, proto, name = int(f[1]), f[7], " ".join(f[8:])
        state = ""
        m = re.search(r"\((\w+)\)$", name)
        if m:
            state, name = m.group(1), name[: m.start()].strip()
        local, _, remote = name.partition("->")
        rows.append({"pid": pid, "proto": proto, "local": local, "remote": remote, "state": state,
                     "kind": kind(pids.get(pid, "")), "cmd": pids.get(pid, "")[:200]})
    return rows


def is_loopback(addr: str) -> bool:
    host = addr.rsplit(":", 1)[0].strip("[]")
    return host in ("127.0.0.1", "::1", "localhost", "*") or host.startswith("127.")


def watch(out: Path, interval: float) -> None:
    seen: set[tuple] = set()
    while True:
        for r in sockets(stack_pids(_ps())):
            key = (r["kind"], r["cmd"][:80], r["remote"] or ("LISTEN " + r["local"]))
            if key in seen:
                continue
            seen.add(key)
            r["first_seen"] = f"{dt.datetime.now(dt.timezone.utc):%FT%TZ}"
            with out.open("a") as fh:
                fh.write(json.dumps(r) + "\n")
        time.sleep(interval)


def summary(path: Path) -> None:
    rows = [json.loads(l) for l in path.read_text().splitlines() if l.strip()]
    names: dict[str, str] = {}

    def host(addr: str) -> str:
        ip = addr.rsplit(":", 1)[0].strip("[]")
        if ip not in names:
            try:
                names[ip] = socket.gethostbyaddr(ip)[0]
            except OSError:
                names[ip] = "?"
        return f"{addr} ({names[ip]})"

    for k in ("llama-server", "hermes", "agent-child"):
        rs = [r for r in rows if r["kind"] == k]
        ext = [r for r in rs if r["remote"] and not is_loopback(r["remote"])]
        listen = sorted({r["local"] for r in rs if not r["remote"]})
        print(f"== {k}: {len(rs)} distinct sockets, {len(ext)} to non-loopback addresses; listening on {listen}")
        for r in ext:
            print(f"   {r['first_seen']} {host(r['remote'])}  <- {r['cmd'][:110]}")


if __name__ == "__main__":
    if sys.argv[1] == "--summary":
        summary(Path(sys.argv[2]))
    else:
        iv = float(sys.argv[sys.argv.index("--interval") + 1]) if "--interval" in sys.argv else 2.0
        watch(Path(sys.argv[1]), iv)
