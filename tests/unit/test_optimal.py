"""Tests for optimal-stack selection (`retort report optimal`)."""

from __future__ import annotations

import sqlite3


from retort.reporting import optimal as opt

# Columns the module reads. Kept minimal but faithful to master.db's flat schema.
_COLS = (
    "experiment, task, language, model, prompt, requirement_coverage, "
    "cost_usd, duration_seconds, max_context_tokens, test_coverage, tokens"
)


def _db(rows: list[tuple]) -> sqlite3.Connection:
    conn = sqlite3.connect(":memory:")
    conn.execute(
        "CREATE TABLE runs (experiment TEXT, task TEXT, language TEXT, model TEXT, "
        "prompt TEXT, requirement_coverage REAL, cost_usd REAL, duration_seconds REAL, "
        "max_context_tokens REAL, test_coverage REAL, tokens REAL)"
    )
    conn.executemany(
        f"INSERT INTO runs ({_COLS}) VALUES (?,?,?,?,?,?,?,?,?,?,?)", rows
    )
    conn.commit()
    return conn


def _cloud_row(lang, model, cov, cost, exp="experiment-6"):
    return (exp, "rest-api-crud", lang, model, "none", cov, cost, 200.0, None, cov, 1e6)


def _local_row(lang, cov, exp="experiment-27-sampling-ff-bookshop"):
    # blank model, tuned-sampling experiment -> attributed to the local stack by slug
    return (exp, "rest-api-crud", lang, "", "none", cov, 0.0, 300.0, None, cov, 1e6)


def test_leading_stacks_table_reports_per_task_reliability():
    conn = _db([
        _cloud_row("python", "claude-fable-5", 1.0, 1.0),
        ("experiment-10-brazil", "brazil-soccer-mcp", "python", "claude-fable-5",
         "BDD", 1.0, 9.0, 1000.0, None, 1.0, 1e6),
        _cloud_row("python", "claude-opus-4-8", 1.0, 0.9),
        # A local (80B) hard-task run — the leading table shows the measured hard
        # number (0.00 here), not a blanket "n/q". Uses the featured 0.9 hard
        # experiment (exp-39; the featured 80B where is exp-38 routine + exp-39 hard).
        ("experiment-39-brazil-80b-fullctx", "brazil-soccer-mcp", "go",
         "mlxlocal/mlx-community--Qwen3-Coder-Next-4bit", "none",
         0.83, 0.0, 1600.0, None, 0.6, 5e6),
    ])
    out = opt.leading_stacks_table(conn)
    assert "Claude Fable 5" in out
    assert "Qwen3-Coder-Next 80B (local" in out
    assert "1.00 · 1.00" in out
    # 80B has one hard run scoring < 1.0 -> hard column shows 0.00 (measured), not n/q.
    assert "0.00" in out
    # The 35B has no hard run here -> its hard column is "—", never "n/q".
    assert "n/q" not in out


def test_routine_scope_limits_leading_aggregate_not_matrix(monkeypatch):
    """A local stack's leading-table headline is scoped to its recommended languages,
    but the per-language matrix stays unscoped (still shows the failing languages)."""
    # A local stack that aces python but flunks a niche language it shouldn't be used for.
    stack = {
        "name": "Local Test 80B",
        "short": "Local 80B",
        "where": "experiment LIKE '%exp-test%'",
        "kind": "local",
        "pass_bar": 0.50,
        "cost_override": 0.0,
        "routine_scope": ["python"],
    }
    monkeypatch.setattr(opt, "FEATURED_STACKS", [stack])
    conn = _db([
        ("exp-test", "rest-api-crud", "python", "", "none", 1.0, 0.0, 300.0, None, 1.0, 1e6),
        ("exp-test", "rest-api-crud", "python", "", "none", 1.0, 0.0, 300.0, None, 1.0, 1e6),
        ("exp-test", "rest-api-crud", "clojure", "", "none", 0.0, 0.0, 300.0, None, 0.0, 1e6),
        ("exp-test", "rest-api-crud", "clojure", "", "none", 0.0, 0.0, 300.0, None, 0.0, 1e6),
    ])
    # Leading table: scoped to python only -> 1.00, NOT the 0.50 all-language blend.
    lead = opt.leading_stacks_table(conn)
    assert "1.00 ·" in lead
    assert "0.50 ·" not in lead
    # Matrix: unscoped -> the clojure 0.00 row is still visible.
    matrix = opt.per_language_matrix(conn)
    assert "| **clojure** | 0.00 (2) |" in matrix
    assert "| **python** | 1.00 (2) |" in matrix


def test_per_language_matrix_shows_pass_and_n_per_cell():
    conn = _db([
        _cloud_row("python", "claude-opus-4-8", 1.0, 0.5),
        _cloud_row("python", "claude-opus-4-8", 1.0, 0.5),
        _local_row("python", 1.0),
        _local_row("python", 0.0),   # one local miss -> pass 0.50 over n=2
    ])
    out = opt.per_language_matrix(conn)
    assert "| **python** |" in out
    assert "1.00 (2)" in out   # Opus 4.8 python: 2/2
    assert "0.50 (2)" in out   # local python: 1/2


def test_repair_runs_excluded_from_headline():
    """Self-repair second attempts (prompt=repair) must not inflate pass rates."""
    conn = _db([
        ("experiment-21-repair-lcm-bookshop", "rest-api-crud", "go", "", "repair",
         1.0, 0.0, 300.0, None, 1.0, 1e6),
        _local_row("go", 0.0),
    ])
    out = opt.per_language_matrix(conn)
    # only the non-repair miss counts -> 0.00 (1), not 0.50 (2)
    assert "0.00 (1)" in out


def test_health_flags_blank_model_and_missing_columns(tmp_path):
    conn = _db([_local_row("python", 1.0)])
    report = opt.health_report(conn, repo_root=tmp_path)
    assert "blank model" in report
    assert "No sampling columns" in report
    # tmp_path has no experiments/ dir -> the orphan check simply doesn't fire
    assert "Data health" in report


def test_health_flags_unmapped_model(tmp_path):
    conn = _db([_cloud_row("python", "brand-new-model-9", 1.0, 1.0)])
    report = opt.health_report(conn, repo_root=tmp_path)
    assert "Unmapped model strings" in report
    assert "brand-new-model-9" in report


def test_splice_is_idempotent(tmp_path):
    conn = _db([
        _cloud_row("python", "claude-opus-4-8", 1.0, 0.5),
        _local_row("python", 1.0),
    ])
    blog = tmp_path / "blog.md"
    blog.write_text(
        "intro\n"
        "<!-- GEN:per-language-matrix START -->\nOLD\n<!-- GEN:per-language-matrix END -->\n"
        "outro\n"
    )
    changed1, skipped1 = opt.splice(blog, conn)
    assert changed1 == 1
    # the other keys have no markers here -> reported as skipped, not an error
    assert set(skipped1) == {
        "leading-stacks", "per-language", "per-language-routing", "prompt-method",
        "model-board",
    }
    first = blog.read_text()
    assert "OLD" not in first and "| Language |" in first

    changed2, _ = opt.splice(blog, conn)
    assert blog.read_text() == first   # second run is a no-op


def test_featured_stack_predicates_are_mutually_exclusive():
    """No run may be claimed by two featured stacks.

    Regression: the 35B's predicate was "any mlxlocal model except the 80B", so it
    silently adopted every NEW local model. exp-47's 15 gpt-oss-20b runs landed in
    the 35B's published per-language figures, and masked the fact that the 35B
    scores 0.00 on TypeScript (the blended number read 0.33). Enumerate local
    stacks by matching the model, never by excluding the other ones.
    """
    rows = [
        # One run per distinct local model, plus a cloud model, all same cell.
        ("experiment-47-gptoss20b-bookshop", "rest-api-crud", "typescript",
         "mlxlocal/mlx-community--gpt-oss-20b-MXFP4-Q8", "neutral", 1.0, 0.0, 100.0, None, 1.0, 1e6),
        ("experiment-28-rebaseline-sampling-bookshop", "rest-api-crud", "typescript",
         "mlxlocal/Qwen3.6-35B-A3B", "neutral", 0.0, 0.0, 100.0, None, 0.0, 1e6),
        ("experiment-38-alllang-80b-fullctx-bookshop", "rest-api-crud", "typescript",
         "mlxlocal/mlx-community--Qwen3-Coder-Next-4bit", "neutral", 1.0, 0.0, 100.0, None, 1.0, 1e6),
    ]
    conn = _db(rows)
    claimed: dict[int, list[str]] = {}
    for stack in opt.FEATURED_STACKS:
        where = stack.get("where")
        if not where:
            where = "model IN (%s)" % ",".join(
                "'%s'" % m for m in stack.get("models", ["\x00"])
            )
        for (rowid,) in conn.execute(f"SELECT rowid FROM runs WHERE {where}"):
            claimed.setdefault(rowid, []).append(stack["short"])

    overlaps = {r: s for r, s in claimed.items() if len(s) > 1}
    assert not overlaps, f"runs claimed by multiple featured stacks: {overlaps}"


def test_gptoss_runs_are_not_counted_as_the_35b():
    """The specific regression, pinned: gpt-oss must not fall into the 35B stack."""
    stack = next(s for s in opt.FEATURED_STACKS if s["short"] == "Qwen 35B local")
    conn = _db([
        ("experiment-47-gptoss20b-bookshop", "rest-api-crud", "go",
         "mlxlocal/mlx-community--gpt-oss-20b-MXFP4-Q8", "neutral", 1.0, 0.0, 100.0, None, 1.0, 1e6),
    ])
    n = conn.execute(f"SELECT count(*) FROM runs WHERE {stack['where']}").fetchone()[0]
    assert n == 0, "gpt-oss-20b runs are being attributed to the Qwen 35B stack"


def _db_with_effort(rows: list[tuple]) -> sqlite3.Connection:
    """master.db shape INCLUDING `effort` — the routing table filters on it."""
    conn = sqlite3.connect(":memory:")
    conn.execute(
        "CREATE TABLE runs (experiment TEXT, task TEXT, language TEXT, model TEXT, "
        "prompt TEXT, requirement_coverage REAL, cost_usd REAL, duration_seconds REAL, "
        "max_context_tokens REAL, test_coverage REAL, tokens REAL, effort TEXT)"
    )
    conn.executemany(
        f"INSERT INTO runs ({_COLS}, effort) VALUES (?,?,?,?,?,?,?,?,?,?,?,?)", rows
    )
    conn.commit()
    return conn


def _effort_row(lang, model, cov, cost, effort, task="rest-api-crud", exp="experiment-6"):
    return (exp, task, lang, model, "none", cov, cost, 200.0, None, cov, 1e6, effort)


def test_single_measured_effort_is_reported_as_itself_not_default():
    """A cell measured at ONE level must name that level, not say 'default'.

    Regression: `efforts_for` used to collapse a single-level cell to None and the
    renderer printed "default" — which instructs the reader to pass NO --effort
    flag. Opus 5.5's whole hard-task column was published that way while every one
    of those runs had used `low`, an operating point exp-74 measured at ~1.5x the
    cost of `low` on the routine task. A wrong instruction, not a vague one.
    """
    conn = _db_with_effort([
        _effort_row("rust", "claude-opus-5-5", 1.0, 1.5, "low"),
        _effort_row("rust", "claude-opus-5-5", 1.0, 1.6, "low"),
    ])
    routing = opt.per_language_routing(conn, task="rest-api-crud")
    cell = routing["rust"]["cloud"]
    assert cell["effort"] == "low", cell
    assert cell["n"] == 2


def test_default_still_means_no_flag_for_rows_with_null_effort():
    """Rows that genuinely recorded no effort keep reading 'default'.

    The fix must not filter those out: 'default' is this project's name for
    "passed no flag", which most of the corpus stores as NULL. Filtering with a
    bare `effort = 'default'` would match none of them and empty the cell.
    """
    conn = _db_with_effort([
        _effort_row("rust", "claude-fable-5", 1.0, 1.0, None),
        _effort_row("rust", "claude-fable-5", 1.0, 1.1, None),
    ])
    cell = opt.per_language_routing(conn, task="rest-api-crud")["rust"]["cloud"]
    assert cell["effort"] == "default", cell
    assert cell["n"] == 2, "NULL-effort rows must survive the effort filter"


def test_swept_cell_still_picks_the_cheapest_level():
    """Where a stack HAS been swept, the cheapest qualifying level still wins."""
    conn = _db_with_effort([
        _effort_row("rust", "claude-opus-5-5", 1.0, 0.40, "low"),
        _effort_row("rust", "claude-opus-5-5", 1.0, 9.90, "max"),
    ])
    cell = opt.per_language_routing(conn, task="rest-api-crud")["rust"]["cloud"]
    assert cell["effort"] == "low"
    assert cell["cost"] < 1.0


def test_second_try_pass_counts_half_credit():
    """A pass that needed the self-repair second chance is half credit (#53)."""
    import sqlite3
    from retort.reporting.optimal import metrics
    con = sqlite3.connect(":memory:")
    con.execute("CREATE TABLE runs (model TEXT, task TEXT, language TEXT, prompt TEXT, "
                "requirement_coverage REAL, factual_accuracy REAL, second_try REAL, "
                "cost_usd REAL, duration_seconds REAL)")
    rows = [("m", "t", "ts", "neutral", 1.0, None, None, 0, 1),
            ("m", "t", "ts", "neutral", 1.0, None, 1.0, 0, 1),   # passed only on 2nd try
            ("m", "t", "ts", "neutral", 1.0, None, None, 0, 1)]
    con.executemany("INSERT INTO runs VALUES (?,?,?,?,?,?,?,?,?)", rows)
    m = metrics(con, "model = 'm'", "t")
    assert m["n"] == 3 and abs(m["pass"] - (2.5 / 3)) < 1e-9


def test_health_lists_develop_experiments_apart_from_lost_ones(tmp_path):
    """A `metaharness develop` dir has retort.dbs (one per stage attempt) that are
    kept out of master.db by design; health must not tell the reader to re-aggregate."""
    conn = _db([_local_row("python", 1.0)])
    dev = tmp_path / "experiments" / "alice" / "experiment-109-develop"
    (dev / "stages" / "lean" / "a1").mkdir(parents=True)
    (dev / "stages" / "lean" / "a1" / "retort.db").write_bytes(b"")
    (dev / "develop.json").write_text("{}")
    lost = tmp_path / "experiments" / "alice" / "experiment-110-lost"
    lost.mkdir(parents=True)
    (lost / "retort.db").write_bytes(b"")
    report = opt.health_report(conn, repo_root=tmp_path)
    lost_line = next(l for l in report.splitlines() if "NOT in master.db" in l)
    assert "experiment-110-lost" in lost_line and "experiment-109" not in lost_line
    assert "stage-scoped" in report and "experiment-109-develop" in report
