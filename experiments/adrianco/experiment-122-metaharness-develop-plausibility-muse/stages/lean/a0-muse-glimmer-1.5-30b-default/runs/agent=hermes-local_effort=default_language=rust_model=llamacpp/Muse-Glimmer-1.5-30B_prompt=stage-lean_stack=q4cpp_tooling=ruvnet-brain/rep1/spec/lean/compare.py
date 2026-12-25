#!/usr/bin/env python3
"""Differential check: Lean exe vs Rust golden corpus.

Usage: python3 spec/lean/compare.py [scenario ...]   (default: all in corpus/)
Exit non-zero on any mismatch; exit 0 with a skip message if corpus/ is absent.
"""
import importlib.util
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
EXE = HERE / ".lake" / "build" / "bin" / "plausibility-lean"


def load_convert():
    spec = importlib.util.spec_from_file_location("convert", HERE / "convert.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def read_lines(path):
    return Path(path).read_text(encoding="utf-8").splitlines()


def main(argv):
    corpus = ROOT / "corpus"
    if not corpus.is_dir():
        print("skip: corpus/ absent (clean checkout)")
        return 0
    scenarios = argv[1:] or sorted(
        d.name for d in corpus.iterdir()
        if d.is_dir() and (d / "input.jsonl").exists() and (d / "expected.jsonl").exists())
    if not scenarios:
        print("skip: no scenarios with input.jsonl+expected.jsonl")
        return 0
    if not EXE.exists():
        print("building Lean exe ...")
        r = subprocess.run(["lake", "build"], cwd=HERE, capture_output=True, text=True)
        if r.returncode != 0 or not EXE.exists():
            print(r.stdout)
            print(r.stderr, file=sys.stderr)
            print("error: lake build failed")
            return 1
    conv = load_convert()
    failures = 0
    for name in scenarios:
        d = corpus / name
        if not (d / "input.jsonl").exists() or not (d / "expected.jsonl").exists():
            print(f"{name}: skip (missing input/expected)")
            continue
        with tempfile.TemporaryDirectory() as td:
            td = Path(td)
            mid, lean_out, exp_out = td / "in.txt", td / "lean.txt", td / "exp.txt"
            conv.convert_file(d / "input.jsonl", mid, "input")
            r = subprocess.run([str(EXE), str(mid), str(lean_out)], capture_output=True, text=True)
            if r.returncode != 0:
                print(f"{name}: FAIL exe exit {r.returncode}: {r.stderr.strip()}")
                failures += 1
                continue
            conv.convert_file(d / "expected.jsonl", exp_out, "expected")
            got, want = read_lines(lean_out), read_lines(exp_out)
            if got == want:
                print(f"{name}: ok ({len(want)} records)")
            else:
                failures += 1
                print(f"{name}: FAIL got {len(got)} lines, expected {len(want)} lines")
                shown = 0
                for i in range(max(len(got), len(want))):
                    g = got[i] if i < len(got) else "<missing>"
                    w = want[i] if i < len(want) else "<missing>"
                    if g != w:
                        print(f"  line {i + 1}:\n    lean: {g}\n    want: {w}")
                        shown += 1
                        if shown >= 5:
                            print("  ... (further mismatches omitted)")
                            break
    print(f"{'FAILURES: ' + str(failures) if failures else 'all scenarios ok'}")
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
