"""What does it cost to run a whole benchmark — fixed frontier stack vs metaharness-routed?

For each task, every FIXED (model, effort) stack measured in all of the task's languages
is priced as "run the benchmark once in every language on this one stack": the sum over
languages of that cell's mean USD/run, with the mean per-language pass-proportion and the
summed wall-clock beside it. The metaharness-ROUTED stack (exp-99 onward: experiments whose
slug contains ``metaharness-router``) is priced the same way from its own measured runs.

Routed runs are excluded from the fixed rows: a routed Haiku cell is a genuine Haiku run, but
counting it twice would let the router's own experiment move its comparators.

Rendered into the blogs as ``<!-- GEN:metaharness-cost -->`` by ``optimal.splice``.
"""
from __future__ import annotations

from retort.reporting import optimal

# Every metaharness-routed experiment: exp-99 (`metaharness-router`) and later turns of the loop
# (exp-101 `metaharness-loop2`, ...). Each one is its own row, so turns can be compared.
# An arm whose slug ends `-screen` is an EVIDENCE screen run for the router to learn from (exp-105a:
# Qwen4+MTP on three hard languages), not a routed benchmark -- it must not appear as a routed row.
ROUTED = "(experiment LIKE '%metaharness-%' AND experiment NOT LIKE '%-screen')"


def routed_experiments(conn, task: str) -> list[str]:
    """Routed experiment labels for ``task``, oldest first (by experiment number)."""
    import re
    names = [r[0] for r in optimal.q(
        conn, f"SELECT DISTINCT experiment FROM runs WHERE task = ? AND {ROUTED}", (task,))]
    def num(name: str) -> int:
        m = re.search(r"experiment-(\d+)", name)
        return int(m.group(1)) if m else 0
    return sorted(names, key=num)
# Fixed rows are FRONTIER (cloud) stacks. A local model's rows span many serving
# configs (context, sampling, compaction) that model+effort does not capture --
# optimal.py curates the qualified local configs instead -- so a model-level local
# row would blend good and bad configs into a number no one could reproduce.
LOCAL = "(model LIKE 'mlxlocal/%' OR model LIKE 'llamacpp/%' OR model LIKE 'lmlocal/%')"
TASKS = [(optimal.ROUTINE_TASK, "rest-api-crud (routine)"),
         (optimal.HARD_TASK, "brazil-soccer-mcp (hard)")]

# Extra comparisons with an outlier language left out, each with its reason. Every
# stack (fixed and routed) is priced over the SAME remaining languages.
EXCLUSIONS = [
    (optimal.ROUTINE_TASK, ["csharp"],
     "csharp is the one routine language no cheap stack clears unattended (Haiku 5.5 `low` "
     "is 0.83 there), so the router sends it to a far dearer cloud stack, and that one cell "
     "dominates the routed total"),
]


def task_languages(conn, task: str) -> list[str]:
    return [r[0] for r in optimal.q(
        conn, f"SELECT DISTINCT language FROM runs WHERE task = ? AND language IS NOT NULL "
              f"AND {optimal.BASE_FILTER} AND NOT ({ROUTED}) ORDER BY language", (task,))]


def benchmark_cost(conn, where: str, task: str, languages: list[str]) -> dict:
    """Sum of per-language mean cost/time, mean pass, over the languages measured."""
    cost = sec = 0.0
    passes, full, n, measured, priced = [], 0, 0, 0, 0
    for lang in languages:
        m = optimal.metrics(conn, where, task, language=lang)
        if not m["n"]:
            continue
        measured += 1
        n += m["n"]
        passes.append(m["pass"] or 0.0)
        full += (m["pass"] or 0.0) >= 1.0
        if m["cost"] is not None:
            cost += m["cost"]
            priced += 1
        elif not optimal.q(conn, f"SELECT 1 FROM runs WHERE ({where}) AND task = ? AND language = ? "
                                 f"AND NOT {LOCAL} LIMIT 1", (task, lang)):
            priced += 1          # every run local: $0 by definition, not "unpriced"
        sec += m["sec"] or 0.0
    return {"measured": measured, "n": n, "cost": cost, "priced": priced, "sec": sec,
            "pass": sum(passes) / len(passes) if passes else None, "full": full}


def fixed_stacks(conn, task: str, languages: list[str]) -> list[dict]:
    """Every cloud (model, effort) measured in ALL the task's languages, outside routed runs."""
    rows = optimal.q(
        conn,
        f"SELECT model, COALESCE(effort,'default'), COUNT(DISTINCT language) FROM runs "
        f"WHERE task = ? AND {optimal.BASE_FILTER} AND NOT ({ROUTED}) "
        f"AND coalesce(model,'') <> '' AND NOT {LOCAL} GROUP BY 1, 2", (task,))
    out = []
    for model, effort, nlang in rows:
        if nlang < len(languages):
            continue
        where = (f"model = '{model}' AND COALESCE(effort,'default') = '{effort}' "
                 f"AND NOT ({ROUTED})")
        r = benchmark_cost(conn, where, task, languages)
        r.update(label=f"{model} @ {effort}", routed=False)
        out.append(r)
    return out


def _row(r: dict, total: int) -> str:
    label = f"**{r['label']}**" if r["routed"] else r["label"]
    cover = f"{r['full']}/{total}" if r["measured"] == total else \
        f"{r['full']}/{r['measured']} (of {total} measured)"
    pas = "—" if r["pass"] is None else f"{r['pass']:.2f}"
    cost = f"${r['cost']:.2f}" + ("" if r["priced"] == r["measured"] else " (partly unpriced)")
    return f"| {label} | {cover} | {pas} | {cost} | {r['sec'] / 60:.0f} | {r['n']} |"


def _table(conn, task: str, title: str, langs: list[str]) -> str:
    import re
    rows = fixed_stacks(conn, task, langs)
    for exp in routed_experiments(conn, task):
        routed = benchmark_cost(conn, f"experiment = '{exp}'", task, langs)
        if routed["measured"]:
            m = re.search(r"experiment-(\d+)", exp)
            routed.update(label=f"metaharness-routed, exp-{m.group(1) if m else '?'}", routed=True)
            rows.append(routed)
    rows.sort(key=lambda r: r["cost"])
    return "\n".join([
        f"**{title}** — one run in each of {len(langs)} languages",
        "",
        "| stack | languages fully passed | mean pass | cost to run the benchmark "
        "| wall-clock (min) | runs behind it |",
        "|---|---|---|---|---|---|",
        *[_row(r, len(langs)) for r in rows]])


def metaharness_cost_table(conn) -> str:
    parts = []
    for task, title in TASKS:
        langs = task_languages(conn, task)
        if langs:
            parts.append(_table(conn, task, title, langs))
    for task, drop, why in EXCLUSIONS:
        langs = [lang for lang in task_languages(conn, task) if lang not in drop]
        if langs:
            title = dict(TASKS)[task] + f", without {', '.join(drop)}"
            parts.append(_table(conn, task, title, langs) + f"\n\n_Left out because {why}._")
    parts.append("_Cost = sum over languages of the cell's mean USD/run (list price; local "
                 "stacks $0). Fixed stacks are every frontier (cloud) model@effort measured in "
                 "all languages of the task; routed runs are excluded from them. Generated by `retort "
                 "report optimal --write`._")
    return "\n\n".join(parts)
