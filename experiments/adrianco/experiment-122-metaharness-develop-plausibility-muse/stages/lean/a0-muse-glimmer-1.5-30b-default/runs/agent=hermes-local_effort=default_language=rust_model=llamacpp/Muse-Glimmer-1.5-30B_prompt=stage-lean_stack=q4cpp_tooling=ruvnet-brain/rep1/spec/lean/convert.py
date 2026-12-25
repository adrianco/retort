#!/usr/bin/env python3
"""Convert corpus JSONL (input streams / expected records) to the Lean
pipe-delimited intermediate format. Stdlib only."""
import json
import struct
import sys


def int_val(v):
    if isinstance(v, bool):
        raise ValueError(f"bool is not an int: {v!r}")
    if isinstance(v, int):
        return v
    if isinstance(v, str):
        return int(v)
    if isinstance(v, float):
        return int(v)
    raise ValueError(f"not an int: {v!r}")


_POW10 = [float(f"1e{i}") for i in range(309)]
_U64_MAX = (1 << 64) - 1
_I32_MAX = (1 << 31) - 1


def _f64_from_parts(significand, exponent, positive):
    f = float(significand)
    while True:
        if abs(exponent) < len(_POW10):
            if exponent >= 0:
                f *= _POW10[exponent]
            else:
                f /= _POW10[-exponent]
            break
        if f == 0.0:
            break
        if exponent >= 0:
            break  # out of range; corpus values never hit this
        f /= 1e308
        exponent += 308
    return f if positive else -f


def _parse_exponent_str(s, positive, significand, starting_exp):
    # s is the exponent part after 'e'/'E' (may include sign)
    exp_positive = True
    if s[:1] in ("+", "-"):
        exp_positive = s[0] == "+"
        s = s[1:]
    exp = 0
    for ch in s:
        digit = ord(ch) - 48
        if exp * 10 + digit > _I32_MAX:
            return 0.0 if positive else -0.0
        exp = exp * 10 + digit
    final = starting_exp + exp if exp_positive else starting_exp - exp
    final = max(-_I32_MAX - 1, min(_I32_MAX, final))
    return _f64_from_parts(significand, final, positive)


def rust_parse_float(s):
    """Replicate serde_json 1.0.157 (no float_roundtrip) float parsing:
    u64 significand, then multiply/divide by the POW10 table. This is
    intentionally *not* correctly rounded in the same places Python's
    float() is -- the golden corpus was produced by this parser."""
    positive = True
    if s[:1] == "-":
        positive = False
        s = s[1:]
    elif s[:1] == "+":
        s = s[1:]
    mant, _, exp_part = s.partition("e")
    if not _:
        mant, _, exp_part = s.partition("E")
    int_part, dot, frac_part = mant.partition(".")
    significand = 0
    bump = 0
    overflowed = False
    for ch in int_part:
        digit = ord(ch) - 48
        if overflowed:
            bump += 1
        elif significand * 10 + digit > _U64_MAX:
            overflowed = True
            bump += 1
        else:
            significand = significand * 10 + digit
    if dot:
        frac_overflow = False
        frac_consumed = 0
        for ch in frac_part:
            digit = ord(ch) - 48
            if not frac_overflow and significand * 10 + digit > _U64_MAX:
                frac_overflow = True
                break
            significand = significand * 10 + digit
            frac_consumed += 1
        if frac_overflow:
            # parse_decimal_overflow: ignore remaining fraction digits,
            # exponent = bump + (-frac_consumed), then exponent part.
            starting = bump - frac_consumed
            return _parse_exponent_str(exp_part, positive, significand, starting) if exp_part or ("e" in s or "E" in s) else _f64_from_parts(significand, starting, positive)
        starting = bump - len(frac_part)
    else:
        starting = bump
    if exp_part or ("e" in s or "E" in s):
        return _parse_exponent_str(exp_part, positive, significand, starting)
    return _f64_from_parts(significand, starting, positive)


def float_bits(v, rust=False):
    if isinstance(v, str):
        if v == "NaN":
            f = float("nan")
        elif v in ("+Inf", "Inf"):
            f = float("inf")
        elif v == "-Inf":
            f = float("-inf")
        else:
            f = rust_parse_float(v) if rust else float(v)
    elif isinstance(v, (int, float)):
        f = float(v)
    else:
        raise ValueError(f"not a float: {v!r}")
    return format(int.from_bytes(struct.pack("<d", f), "little"), "016x")


def _get(d, key, default=None):
    v = d.get(key, default)
    return default if v is None else v


def cfg_str(c, rust=False):
    c = c or {}
    return "|".join([]) or ",".join([
        str(int_val(_get(c, "expected_interval_ns", 1000000000))),
        float_bits(_get(c, "lo", float("-inf")), rust),
        float_bits(_get(c, "hi", float("inf")), rust),
        float_bits(_get(c, "type_min", float("-inf")), rust),
        float_bits(_get(c, "type_max", float("inf")), rust),
        "1" if bool(_get(c, "monotonic", False)) else "0",
        float_bits(_get(c, "max_step", float("inf")), rust),
        str(int_val(_get(c, "budget", 20))),
    ])


def entries(mapping, val_str):
    if not mapping:
        return "-"
    return ";".join(f"{k}={val_str(v)}" for k, v in sorted(mapping.items(), key=lambda kv: int_val(kv[0])))


def convert_table(o):
    p = o.get("params") or {}
    fields = [
        "TABLE",
        str(int_val(o.get("version", 0))),
        str(int_val(_get(p, "window_ns", 1000000000))),
        str(int_val(_get(p, "global_budget", 1000))),
        str(int_val(_get(p, "sample_keep", 8))),
        str(int_val(_get(p, "missing_factor", 6))),
        str(int_val(_get(p, "infrequent_factor", 3))),
        str(int_val(_get(p, "delayed_factor", 2))),
        str(int_val(_get(p, "lag_margin_ns", 200000000))),
        str(int_val(_get(p, "warmup", 4))),
        str(int_val(_get(p, "infreq_relearn", 4))),
        cfg_str(o.get("default") or {}, rust=True),
        entries(o.get("classes") or {}, lambda v: cfg_str(v, rust=True)),
        entries(o.get("members") or {}, lambda v: str(int_val(v))),
        entries(o.get("series") or {}, lambda v: cfg_str(v, rust=True)),
        entries(o.get("clusters") or {}, lambda v: str(int_val(v))),
        # cold
        ("-" if not o.get("cold") or o["cold"].get("valid_until_ns") is None
         else str(int_val(o["cold"]["valid_until_ns"]))),
        entries((o.get("cold") or {}).get("flags") or {}, lambda v: str(int_val(v))),
    ]
    return "|".join(fields)


def convert_input_line(o):
    t = o.get("type")
    if t == "table":
        return convert_table(o)
    if t == "sample":
        return "|".join(["SAMPLE", str(int_val(o["series"])), str(int_val(o["seq"])),
                         str(int_val(o["event_ns"])), str(int_val(o["arrival_ns"])),
                         float_bits(o["value"], rust=True)])
    if t == "tick":
        return f"TICK|{int_val(o['now_ns'])}"
    if t == "retire":
        return f"RETIRE|{int_val(o['series'])}"
    if t == "flush":
        return "FLUSH"
    raise ValueError(f"unknown input type: {t!r}")


def convert_expected_line(o):
    sketch = o.get("sketch") or []
    sk = "-" if not sketch else ",".join(f"{int_val(k)}:{int_val(c)}" for k, c in sketch)
    return "|".join([
        str(o["record"]), str(int_val(o["series"])), str(int_val(o["first_seq"])),
        str(int_val(o["last_seq"])), str(int_val(o["first_event_ns"])),
        str(int_val(o["last_event_ns"])), str(int_val(o["first_arrival_ns"])),
        str(int_val(o["last_arrival_ns"])), float_bits(o["value"]), str(int_val(o["count"])),
        float_bits(o["sum"]), float_bits(o["min"]), float_bits(o["max"]), sk,
        str(int_val(o["confidence"])), str(int_val(o["action"])), str(int_val(o["flags"])),
        str(int_val(o["suppressed"])), str(int_val(o["lag_ms"])),
        str(int_val(o["format_version"])), str(int_val(o["rung"])),
        str(int_val(o["threshold_version"])),
    ])


def convert_file(in_path, out_path, mode):
    conv = convert_input_line if mode == "input" else convert_expected_line
    with open(in_path, encoding="utf-8") as fh, open(out_path, "w", encoding="utf-8") as out:
        for line in fh:
            line = line.strip()
            if not line or line.startswith("#"):
                continue
            out.write(conv(json.loads(line, parse_float=str)) + "\n")


def main(argv):
    if len(argv) != 4 or argv[1] not in ("input", "expected"):
        print("usage: convert.py input|expected <in.jsonl> <out.txt>", file=sys.stderr)
        return 2
    convert_file(argv[2], argv[3], argv[1])
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
