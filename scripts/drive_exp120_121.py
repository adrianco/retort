#!/usr/bin/env python3
"""Driver for exp-120 (Muse Glimmer 1.5 brazil replicas, four main languages) then exp-121 (rust rep 3 + four new
languages), 240-min wall,
ONE CELL AT A TIME (CLAUDE.md). Runs scripts/netwatch.py alongside, recording every internet socket the
local stack (llama-server, Hermes, the agent's child commands) holds, to answer "does it call home?".

- Refuses to start while another retort run / agent / local server is alive.
- Runs each design row with `retort run --rows N --resume`, so a cell is never started if it
  could still be running when the ~08:06 daily scan fires (memory: daily-scan-overlap).
- A cell left unrecorded (codex quota exhausted, server death) is retried after a pause.
- Reaps the llama-server it leaves behind.
"""
from __future__ import annotations

import datetime as dt
import sqlite3
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path.home() / "code/retort"
X = ROOT / "experiments/adrianco"
RETORT = str(ROOT / ".venv/bin/retort")
LOG = X / "drive-exp120-121.log"

# (dir, number of design rows, worst-case minutes for one cell incl. judge)
PHASES = [
    ("experiment-120-muse-brazil-reps/brazil", 4, 255),
    ("experiment-121-muse-brazil-morelang/brazil", 5, 255),
]
SCAN_START = dt.time(7, 55)   # keep clear from here ...
SCAN_CLEAR = dt.time(8, 30)   # ... until here
RETRY_PAUSE_S = 30 * 60
MAX_TRIES = 6


def log(msg: str) -> None:
    line = f"{dt.datetime.now(dt.timezone.utc):%FT%TZ} {msg}"
    print(line, flush=True)
    with LOG.open("a") as f:
        f.write(line + "\n")


def busy() -> str:
    r = subprocess.run(
        ["pgrep", "-fl", "retort run|retort metaharness|claude -p|codex exec|llama-server|omlx-cli|hermes chat"],
        capture_output=True, text=True)
    return "\n".join(l for l in r.stdout.splitlines() if "pgrep" not in l)


def wait_idle() -> None:
    for _ in range(120):
        b = busy()
        if not b:
            return
        log(f"waiting, busy: {b!r}")
        time.sleep(60)
    log("STOP: machine still busy")
    sys.exit(2)


def wait_clear_of_scan(cell_minutes: int) -> None:
    """Sleep until a cell of `cell_minutes` started now cannot overlap 07:55-08:30."""
    while True:
        now = dt.datetime.now()
        start = now.replace(hour=SCAN_START.hour, minute=SCAN_START.minute, second=0, microsecond=0)
        clear = now.replace(hour=SCAN_CLEAR.hour, minute=SCAN_CLEAR.minute, second=0, microsecond=0)
        if now >= clear:            # today's window is past: the next one is tomorrow
            start += dt.timedelta(days=1)
            clear += dt.timedelta(days=1)
        if now >= start:            # inside the window
            wait = (clear - now).total_seconds()
        elif now + dt.timedelta(minutes=cell_minutes) > start:
            wait = (clear - now).total_seconds()
        else:
            return
        log(f"holding {wait/60:.0f} min to keep clear of the daily scan")
        time.sleep(wait + 5)


def recorded(d: Path) -> int:
    db = d / "retort.db"
    if not db.exists():
        return 0
    con = sqlite3.connect(db)
    try:
        return con.execute("SELECT COUNT(*) FROM experiment_runs").fetchone()[0]
    except sqlite3.Error:
        return 0
    finally:
        con.close()


def passed(d: Path) -> int:
    con = sqlite3.connect(d / "retort.db")
    try:
        return con.execute(
            "SELECT COUNT(*) FROM experiment_runs WHERE status='completed'").fetchone()[0]
    finally:
        con.close()


def run_phase(rel: str, rows: int, cell_minutes: int) -> None:
    d = X / rel
    log(f"PHASE {rel}: {rows} rows")
    for row in range(rows):
        for attempt in range(1, MAX_TRIES + 1):
            before = recorded(d)
            wait_clear_of_scan(cell_minutes)
            wait_idle()
            log(f"START {rel} row {row} (try {attempt})")
            with (d / "run.log").open("a") as out:
                rc = subprocess.run(
                    [RETORT, "run", "--phase", "screening", "--config", "workspace.yaml",
                     "--design", "design.csv", "--rows", str(row), "--resume"],
                    cwd=d, stdout=out, stderr=subprocess.STDOUT).returncode
            subprocess.run(["pkill", "-f", "llama-server -m .*Muse-Glimmer"], check=False)
            after = recorded(d)
            log(f"END {rel} row {row} exit={rc} recorded {before}->{after}")
            if after > before:
                break
            # A --resume of an already-recorded completed/failed row records nothing new: that is done.
            if rc == 0 and "skip (resume)" in (d / "run.log").read_text()[-4000:]:
                break
            log(f"row {row} not recorded; pausing {RETRY_PAUSE_S//60} min before retry")
            time.sleep(RETRY_PAUSE_S)
        else:
            log(f"STOP: row {row} of {rel} never recorded after {MAX_TRIES} tries")
            sys.exit(3)


def main() -> None:
    log("DRIVER START")
    for rel, rows, mins in PHASES:
        # one netwatch per experiment, written beside its workspace dir
        nw = subprocess.Popen([sys.executable, str(ROOT / "scripts/netwatch.py"),
                               str((X / rel).parent / "netwatch.jsonl")], start_new_session=True)
        try:
            run_phase(rel, rows, mins)
        finally:
            nw.terminate()
            nw.wait(timeout=30)
        log(f"PHASE DONE {rel}: {passed(X / rel)} completed of {recorded(X / rel)}")
    log("ALL DONE")


if __name__ == "__main__":
    main()
