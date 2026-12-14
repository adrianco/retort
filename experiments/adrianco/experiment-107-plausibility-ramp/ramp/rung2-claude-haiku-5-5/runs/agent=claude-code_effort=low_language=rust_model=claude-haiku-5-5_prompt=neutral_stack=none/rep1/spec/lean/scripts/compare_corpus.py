#!/usr/bin/env python3
"""Run the Lean model over every golden-corpus scenario and compare with expected.jsonl.

Usage: python3 -I spec/lean/scripts/compare_corpus.py [scenario ...]

Comparison (ADR 4): records are parsed and compared field by field; f64 values are
compared by IEEE bit pattern (all NaNs equal). Byte identity and the SHA-256 recorded
in corpus/manifest.tsv are reported as well.
"""
import hashlib
import json
import os
import struct
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
LEAN_DIR = os.path.dirname(HERE)
REPO = os.path.dirname(os.path.dirname(LEAN_DIR))
CORPUS = os.path.join(REPO, "corpus")
EXE = os.path.join(LEAN_DIR, ".lake", "build", "bin", "plausmodel")
INT_FIELDS = ("series", "time_ns", "end_ns", "count")
FLOAT_FIELDS = ("value", "sum", "min", "max")


def float_key(x):
    """Bit pattern of a float value; all NaNs map to one key."""
    if isinstance(x, str):
        x = {"NaN": float("nan"), "+Inf": float("inf"), "-Inf": float("-inf")}[x]
    if x != x:
        return "NaN"
    return struct.unpack(">q", struct.pack(">d", float(x)))[0]


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        h.update(f.read())
    return h.hexdigest()


def manifest_expected_sha():
    out = {}
    with open(os.path.join(CORPUS, "manifest.tsv")) as f:
        next(f)
        for line in f:
            cols = line.rstrip("\n").split("\t")
            if len(cols) == 6:
                out[cols[0]] = (cols[4], int(cols[5]))
    return out


def compare(expected_path, actual_path):
    """Return (records_expected, records_matched, first_mismatch_description).

    Every record is checked; `first_mismatch_description` names the first bad one."""
    with open(expected_path) as f:
        exp = [json.loads(l, parse_float=float) for l in f if l.strip()]
    with open(actual_path) as f:
        act = [json.loads(l, parse_float=float) for l in f if l.strip()]
    matched = 0
    first = None
    for i in range(max(len(exp), len(act))):
        if i >= len(exp) or i >= len(act):
            first = first or f"record {i}: count differs ({len(exp)} expected, {len(act)} actual)"
            break
        e, a = exp[i], act[i]
        bad = []
        if set(e) != set(a):
            bad.append(f"keys {sorted(set(e) ^ set(a))}")
        for k in INT_FIELDS:
            if e.get(k) != a.get(k):
                bad.append(f"{k} {e.get(k)} != {a.get(k)}")
        for k in FLOAT_FIELDS:
            if float_key(e.get(k)) != float_key(a.get(k)):
                bad.append(f"{k} {e.get(k)!r} != {a.get(k)!r}")
        if e.get("verdict") != a.get("verdict"):
            bad.append(f"verdict {e.get('verdict')} != {a.get('verdict')}")
        if bad:
            first = first or f"record {i}: " + "; ".join(bad)
            continue
        matched += 1
    return len(exp), matched, first


def main(argv):
    if not os.path.exists(EXE):
        print(f"missing {EXE}; run `lake build` in spec/lean first", file=sys.stderr)
        return 2
    manifest = manifest_expected_sha()
    scenarios = argv or sorted(
        d for d in os.listdir(CORPUS) if os.path.isfile(os.path.join(CORPUS, d, "input.jsonl"))
    )
    outdir = tempfile.mkdtemp(prefix="plausmodel-out-")
    total_ok = 0
    print(f"{'scenario':<14}{'records':>9}{'matched':>9}  byte-identical  manifest-sha  status")
    for name in scenarios:
        inp = os.path.join(CORPUS, name, "input.jsonl")
        exp = os.path.join(CORPUS, name, "expected.jsonl")
        act = os.path.join(outdir, name + ".jsonl")
        with open(act, "w") as out:
            rc = subprocess.run([EXE, inp], stdout=out, stderr=subprocess.PIPE, text=True)
        if rc.returncode != 0:
            print(f"{name:<14} lean exited {rc.returncode}: {rc.stderr.strip()}")
            continue
        n, m, first = compare(exp, act)
        same_bytes = sha256(exp) == sha256(act)
        man = manifest.get(name)
        man_ok = "n/a" if man is None else ("yes" if man[0] == sha256(act) else "no")
        ok = first is None and n == m
        total_ok += ok
        status = "MATCH" if ok else f"DIFF ({n - m} records): {first}"
        print(f"{name:<14}{n:>9}{m:>9}  {str(same_bytes):<15}{man_ok:<13} {status}")
    print(f"\n{total_ok}/{len(scenarios)} scenarios match field by field (f64 by bit pattern)")
    print(f"outputs in {outdir}")
    return 0 if total_ok == len(scenarios) else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
