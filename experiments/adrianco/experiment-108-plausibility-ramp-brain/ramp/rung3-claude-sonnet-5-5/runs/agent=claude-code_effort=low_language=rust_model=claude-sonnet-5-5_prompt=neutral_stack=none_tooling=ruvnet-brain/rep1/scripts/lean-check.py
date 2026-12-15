import json, subprocess, sys, os, collections
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
exe = os.path.join(root, "spec/lean/.lake/build/bin/plausibility-model")
KEYS = ("series", "kind", "t0", "flags", "confidence", "lag_ms", "threshold_version")
bad = 0
for scn in sorted(os.listdir(os.path.join(root, "corpus"))):
    d = os.path.join(root, "corpus", scn)
    if not os.path.isdir(d): continue
    exp = [json.loads(l) for l in open(os.path.join(d, "expected.jsonl"))]
    if any(r["rung"] > 0 or r["kind"] in ("run", "summary") for r in exp):
        print(f"{scn}: skipped (spike ladder not modelled in Lean)"); continue
    out = subprocess.run([exe], stdin=open(os.path.join(d, "input.jsonl")), capture_output=True, text=True, check=True).stdout
    got = collections.Counter(tuple(json.loads(l)[k] for k in KEYS) for l in out.splitlines())
    want = collections.Counter(tuple(r[k] for k in KEYS) for r in exp)
    if got != want:
        bad += 1; print(f"{scn}: MISMATCH {sum((got-want).values())} extra, {sum((want-got).values())} missing")
        print("  e.g.", list((got - want).items())[:2], list((want - got).items())[:2])
    else:
        print(f"{scn}: ok ({len(exp)} records)")
sys.exit(1 if bad else 0)
