"""Performance tests for the success criteria in TASK.md.

- Simple lookups respond in < 2 seconds
- Aggregate queries respond in < 5 seconds
- No timeout errors

The store is loaded once per session (fixture); these measure query
latency against the loaded indexes.
"""

import time

from soccer_mcp import queries


def _elapsed(fn, *args, **kwargs):
    started = time.perf_counter()
    result = fn(*args, **kwargs)
    return result, time.perf_counter() - started


class TestQueryPerformance:
    def test_data_loading_is_fast(self, store):
        assert store.load_stats["load_seconds"] < 15

    def test_simple_lookup_under_2s(self, store):
        _, seconds = _elapsed(queries.search_matches, store,
                              team="Palmeiras", season=2015, limit=100)
        assert seconds < 2.0, f"simple lookup took {seconds:.2f}s"

    def test_head_to_head_under_2s(self, store):
        _, seconds = _elapsed(queries.head_to_head, store, "Flamengo",
                              "Fluminense")
        assert seconds < 2.0

    def test_player_lookup_under_2s(self, store):
        _, seconds = _elapsed(queries.get_player, store, "Neymar Jr")
        assert seconds < 2.0

    def test_aggregates_under_5s(self, store):
        total = 0.0
        _, s = _elapsed(queries.standings, store, season=2019)
        total += s
        _, s = _elapsed(queries.competition_summary, store, "Brasileirão")
        total += s
        _, s = _elapsed(queries.record_rankings, store, venue="home")
        total += s
        _, s = _elapsed(queries.teams_by_goals, store, "Serie A", 2023)
        total += s
        assert total < 5.0, f"aggregate batch took {total:.2f}s"

    def test_all_season_standings_under_5s(self, store):
        _, seconds = _elapsed(queries.standings, store)
        assert seconds < 5.0

    def test_nl_query_under_2s(self, store):
        from soccer_mcp.nl_query import nl_query
        _, seconds = _elapsed(nl_query, store,
                              "Show me all derbies in 2023")
        assert seconds < 2.0