"""Demonstration script: answer the specification's sample questions.

Runs 24 representative natural-language questions from TASK.md against the
query engine (the same engine the MCP tools expose) and prints each answer.
Exits non-zero if any question fails, which doubles as an integration test
(the pytest suite imports ``SAMPLE_QUESTIONS`` from this module).

Run with::

    python -m brazilian_soccer_mcp.demo
"""

from __future__ import annotations

import json
import sys
import time
from typing import Callable

from .store import SoccerStore


def _fmt_matches(matches: list[dict], max_rows: int = 6) -> str:
    lines = []
    for m in matches[:max_rows]:
        comp = m.get("competition", "?")
        extra = []
        if m.get("round"):
            extra.append(f"Round {m['round']}")
        if m.get("stage"):
            extra.append(str(m["stage"]))
        suffix = f" ({', '.join(extra)})" if extra else ""
        lines.append(
            f"- {m['date']}: {m['home_team']} {m['score']} {m['away_team']} [{comp}]{suffix}"
        )
    if len(matches) > max_rows:
        lines.append(f"- ... ({len(matches) - max_rows} more in dataset)")
    return "\n".join(lines)


Question = Callable[[SoccerStore], dict]

SAMPLE_QUESTIONS: list[tuple[str, Question]] = [
    # --- Match queries -------------------------------------------------
    (
        "Show me all Flamengo vs Fluminense matches",
        lambda s: s.search_matches(home="Flamengo", away="Fluminense", limit=100),
    ),
    (
        "What matches did Palmeiras play in 2023?",
        lambda s: s.search_matches(team="Palmeiras", season=2023, limit=100),
    ),
    (
        "Find all Copa do Brasil finals",
        lambda s: s.find_finals("Copa do Brasil"),
    ),
    (
        "When did Flamengo last play Corinthians?",
        lambda s: s.head_to_head("Flamengo", "Corinthians", limit=1),
    ),
    (
        "Show me matches between Santos and São Paulo in 2015",
        lambda s: s.search_matches(
            home="Santos", away="São Paulo", season=2015, limit=50
        ),
    ),
    (
        "What matches were played on 2019-12-08 in the Brasileirão?",
        lambda s: s.search_matches(
            competition="Brasileirão", date_from="2019-12-08", date_to="2019-12-08", limit=50
        ),
    ),
    # --- Team queries --------------------------------------------------
    (
        "What is Corinthians' home record in 2022 (Brasileirão)?",
        lambda s: s.team_record(
            "Corinthians", season=2022, competition="Brasileirão", venue="home"
        ),
    ),
    (
        "Which team scored the most goals in Serie A 2023?",
        lambda s: s.league_table("Brasileirão", season=2023),
    ),
    (
        "Compare Palmeiras and Santos head-to-head",
        lambda s: s.head_to_head("Palmeiras", "Santos", limit=5),
    ),
    (
        "What competitions has Palmeiras played in?",
        lambda s: s.team_competitions("Palmeiras"),
    ),
    (
        "List all teams in the 2019 Brasileirão",
        lambda s: s.list_teams(competition="Brasileirão", season=2019),
    ),
    # --- Player queries ------------------------------------------------
    (
        "Find all Brazilian players in the dataset",
        lambda s: s.search_players(nationality="Brazil", limit=10),
    ),
    (
        "Who are the highest-rated Brazilian players?",
        lambda s: s.top_players(nationality="Brazil", limit=10),
    ),
    (
        "Who is Neymar Jr?",
        lambda s: s.get_player("Neymar"),
    ),
    (
        "Which players play for Grêmio?",
        lambda s: s.search_players(club="Grêmio", limit=25),
    ),
    (
        "Show me all forwards (ST) rated 85+",
        lambda s: s.search_players(position="ST", min_overall=85, limit=10),
    ),
    (
        "Brazilian players at Brazilian clubs",
        lambda s: s.players_at_brazilian_clubs(nationality="Brazil"),
    ),
    # --- Competition queries -------------------------------------------
    (
        "Who won the 2019 Brasileirão?",
        lambda s: s.league_table("Brasileirão", season=2019),
    ),
    (
        "Show the 2018 Copa Libertadores final",
        lambda s: s.find_finals("Libertadores", season=2018),
    ),
    (
        "Compare the 2018 and 2019 Brasileirão seasons",
        lambda s: s.compare_seasons("Brasileirão", 2018, 2019),
    ),
    (
        "What happened in the 2020 Copa do Brasil final?",
        lambda s: s.find_finals("Copa do Brasil", season=2020),
    ),
    # --- Statistical analysis -------------------------------------------
    (
        "What's the average goals per match in the Brasileirão?",
        lambda s: s.goal_statistics(competition="Brasileirão"),
    ),
    (
        "Which team has the best away record in the 2019 Brasileirão?",
        lambda s: s.best_records(
            venue="away", competition="Brasileirão", season=2019, limit=5
        ),
    ),
    (
        "Show me the biggest wins in the dataset",
        lambda s: s.biggest_wins(limit=10),
    ),
    (
        "Show me all derbies in the 2019 Brasileirão",
        lambda s: s.derby_matches(season=2019, competition="Brasileirão", limit=100),
    ),
]


def answer_question(store: SoccerStore, question: str, fn: Question) -> dict:
    """Run one sample question; raises nothing, returns the result dict."""
    return fn(store)


def main() -> int:
    store = SoccerStore()
    failures = 0
    print("=" * 78)
    print("Brazilian Soccer MCP - sample question demonstration")
    print(f"datasets: {len(store.matches)} unique matches, {len(store.players)} players")
    print("=" * 78)
    for i, (question, fn) in enumerate(SAMPLE_QUESTIONS, start=1):
        t0 = time.time()
        try:
            result = answer_question(store, question, fn)
        except Exception as exc:  # noqa: BLE001 - demo must not crash
            result = {"error": f"{type(exc).__name__}: {exc}"}
        elapsed = time.time() - t0
        status = "ERROR" if isinstance(result, dict) and "error" in result else "OK"
        if status == "ERROR":
            failures += 1
        print(f"\n[{i:02d}] {question}  ({status}, {elapsed:.2f}s)")
        preview = json.dumps(result, ensure_ascii=False, default=str)
        if len(preview) > 700:
            preview = preview[:700] + " ..."
        print("    " + preview.replace("\n", "\n    "))
    print("\n" + "=" * 78)
    print(f"{len(SAMPLE_QUESTIONS) - failures}/{len(SAMPLE_QUESTIONS)} questions answered successfully")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())