#!/usr/bin/env python3
"""Checks the Lean model against the golden corpus (ADR 9, ADR 4).

For every corpus/<scenario>/input.jsonl this runs the Lean executable `plausibility-lean` on the
input and compares its records with the Rust reference's corpus/<scenario>/expected.jsonl:
kind, series, sequence numbers, times, the bit pattern of value, min, max and sum, the verdict
fields, the bucket sketch of runs and summaries, and the 16 wire bytes.

Floats are compared bit for bit. The Rust reference writes shortest round-trip decimals, which
Python reads back to the same binary64 value; the Lean model writes the bit pattern itself.
NaN compares equal to NaN.

Usage (from the repository root or any directory):
    python3 -I spec/lean/scripts/check_corpus.py [--no-build] [--corpus DIR] [--only NAME]

Exit status: 0 when every scenario agrees, 1 on any mismatch or error.
"""

import json
import os
import struct
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
LEAN_DIR = os.path.dirname(HERE)
DEFAULT_CORPUS = os.path.join(os.path.dirname(os.path.dirname(LEAN_DIR)), "corpus")
EXE = os.path.join(LEAN_DIR, ".lake", "build", "bin", "plausibility-lean")
FLOAT_FIELDS = ("value", "min", "max", "sum")
INT_FIELDS = ("series", "seq_first", "seq_last", "t_first_ns", "t_last_ns")


def float_bits(x):
    """Bit pattern of a Python float, with every NaN mapped to one token."""
    if x != x:
        return "NaN"
    return struct.unpack(">Q", struct.pack(">d", x))[0]


def rust_float(v):
    """A float field of the Rust expected output: a JSON number or a non-finite string."""
    if isinstance(v, str):
        table = {"NaN": float("nan"), "+Inf": float("inf"), "-Inf": float("-inf")}
        if v not in table:
            raise ValueError(f"unknown float token {v!r}")
        v = table[v]
    return float_bits(float(v))


def lean_float(v):
    """A float field of the Lean output: `0x` plus 16 hex digits, or the token NaN."""
    if v == "NaN":
        return "NaN"
    if not (isinstance(v, str) and v.startswith("0x") and len(v) == 18):
        raise ValueError(f"bad Lean float {v!r}")
    return int(v[2:], 16)


def normalise(rec, is_lean):
    """Reduces one record to comparable values."""
    conv = lean_float if is_lean else rust_float
    out = {"kind": rec["kind"]}
    for k in INT_FIELDS:
        out[k] = int(rec[k])
    for k in FLOAT_FIELDS:
        out[k] = conv(rec[k])
    out["verdict"] = {k: int(v) for k, v in rec["verdict"].items()}
    out["wire"] = rec["wire"]
    if "sketch" in rec:
        out["sketch"] = [[int(k), int(c)] for k, c in rec["sketch"]]
    return out


def load_lines(text):
    return [json.loads(line) for line in text.splitlines() if line.strip()]


def run_lean(input_path):
    with open(input_path, "rb") as f:
        data = f.read()
    proc = subprocess.run([EXE], input=data, capture_output=True, check=False)
    if proc.returncode != 0:
        raise RuntimeError(f"plausibility-lean failed: {proc.stderr.decode(errors='replace').strip()}")
    return proc.stdout.decode()


def compare(name, lean_text, rust_text):
    lean = load_lines(lean_text)
    rust = load_lines(rust_text)
    if len(lean) != len(rust):
        return f"{name}: record counts differ: lean {len(lean)}, rust {len(rust)}"
    for i, (a, b) in enumerate(zip(lean, rust)):
        na = normalise(a, True)
        nb = normalise(b, False)
        if na != nb:
            keys = sorted(k for k in set(na) | set(nb) if na.get(k) != nb.get(k))
            return f"{name}: record {i + 1} differs in {keys}\n  lean: {a}\n  rust: {b}"
    return None


def main(argv):
    build = "--no-build" not in argv
    corpus = DEFAULT_CORPUS
    only = None
    if "--corpus" in argv:
        corpus = argv[argv.index("--corpus") + 1]
    if "--only" in argv:
        only = argv[argv.index("--only") + 1]
    if build:
        subprocess.run(["lake", "build", "plausibility-lean"], cwd=LEAN_DIR, check=True)
    if not os.path.isfile(EXE):
        print(f"missing executable {EXE}; run `lake build` in spec/lean", file=sys.stderr)
        return 1

    scenarios = sorted(
        d for d in os.listdir(corpus)
        if os.path.isfile(os.path.join(corpus, d, "input.jsonl"))
    )
    if only:
        scenarios = [s for s in scenarios if s == only]
    if not scenarios:
        print(f"no golden corpus under {corpus}; run `cargo run -q -p plausibility-sim -- corpus update`",
              file=sys.stderr)
        return 1

    failures = []
    total = 0
    for name in scenarios:
        base = os.path.join(corpus, name)
        try:
            lean_text = run_lean(os.path.join(base, "input.jsonl"))
            with open(os.path.join(base, "expected.jsonl")) as f:
                rust_text = f.read()
            problem = compare(name, lean_text, rust_text)
            n = len(load_lines(rust_text))
        except (RuntimeError, ValueError, KeyError, OSError) as e:
            problem, n = f"{name}: {e}", 0
        total += n
        if problem:
            failures.append(problem)
            print(f"FAIL {name}")
        else:
            print(f"ok   {name}: {n} records agree bit for bit")
    if failures:
        print("\n".join(failures), file=sys.stderr)
        return 1
    print(f"all {len(scenarios)} scenarios agree with the Rust reference ({total} records)")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
