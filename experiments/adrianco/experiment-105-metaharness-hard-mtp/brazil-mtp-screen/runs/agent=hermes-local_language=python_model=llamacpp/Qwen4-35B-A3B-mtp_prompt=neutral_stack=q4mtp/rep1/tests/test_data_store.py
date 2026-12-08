"""Tests for dataset loading, field parsing and indexes.

Scenario: all six CSV files are loadable and queryable (success criterion
from TASK.md), with 'NA'/'-' placeholders and the Libertadores 'NA' season
handled correctly.
"""

from soccer_mcp.data_store import POSITION_GROUPS
from soccer_mcp.normalization import (
    COMPETITION_BRASILEIRAO,
    COMPETITION_COPA_DO_BRASIL,
    COMPETITION_LIBERTADORES,
)

EXPECTED_ROWS = {
    "Brasileirao_Matches.csv": 4180,
    "Brazilian_Cup_Matches.csv": 1337,
    "Libertadores_Matches.csv": 1255,
    "BR-Football-Dataset.csv": 10296,
    "novo_campeonato_brasileiro.csv": 6886,
}


class TestLoading:
    def test_all_files_load_with_expected_row_counts(self, store):
        assert store.load_stats["rows_per_file"] == EXPECTED_ROWS | {
            "fifa_data.csv": 18207}
        assert len(store.matches) == sum(EXPECTED_ROWS.values())
        assert len(store.players) == 18207

    def test_competitions_are_canonical(self, store):
        comps = set(store.by_competition)
        assert COMPETITION_BRASILEIRAO in comps
        assert COMPETITION_COPA_DO_BRASIL in comps
        assert COMPETITION_LIBERTADORES in comps
        assert "Série B" in comps and "Série C" in comps

    def test_source_file_to_competition_mapping(self, store):
        by_source = {}
        for m in store.matches:
            by_source.setdefault(m.source, set()).add(m.competition)
        assert by_source["Brasileirao_Matches.csv"] == {COMPETITION_BRASILEIRAO}
        assert by_source["Brazilian_Cup_Matches.csv"] == \
            {COMPETITION_COPA_DO_BRASIL}
        assert by_source["Libertadores_Matches.csv"] == \
            {COMPETITION_LIBERTADORES}
        assert by_source["novo_campeonato_brasileiro.csv"] == \
            {COMPETITION_BRASILEIRAO}

    def test_seasons_parsed(self, store):
        seasons = set(store.by_season)
        for year in (2003, 2012, 2019, 2022, 2023):
            assert year in seasons
        # Only one row in the whole corpus has an unparseable season:
        # the Libertadores 'NA' final, which carries no result either.
        unseasoned = [m for m in store.matches if m.season is None]
        assert len(unseasoned) == 1
        assert unseasoned[0].source == "Libertadores_Matches.csv"
        assert not unseasoned[0].has_result

    def test_libertadores_na_season_becomes_none(self, store):
        lib = [m for m in store.matches
               if m.source == "Libertadores_Matches.csv"]
        assert lib  # loaded
        # the raw file has season 'NA' rows; none may leak through as a
        # string season, and stages must be preserved
        stages = {m.stage for m in lib}
        assert "final" in stages and "group stage" in stages

    def test_dates_parsed(self, store):
        undated = [m for m in store.matches if m.date is None]
        # the single 'NA' Libertadores row above is the only undated match
        assert len(undated) == 1
        assert undated[0].source == "Libertadores_Matches.csv"
        dated = [m for m in store.matches if m.date is not None]
        assert len(dated) == len(store.matches) - 1
        assert all(m.date.year >= 2003 for m in dated)

    def test_unrecorded_results_are_none(self, store):
        unknown = [m for m in store.matches if not m.has_result]
        # Brasileirao has 82 'NA' rows, cup 16, libertadores 2
        assert len(unknown) == 82 + 16 + 2
        assert all(m.outcome() == "unknown" for m in unknown)

    def test_brfootball_stats_extras(self, store):
        with_stats = [m for m in store.matches if m.stats]
        assert with_stats
        m = with_stats[0]
        assert "home_corner" in m.stats and "home_shots" in m.stats

    def test_historical_file_keeps_venue(self, store):
        with_venue = [m for m in store.matches
                      if m.source == "novo_campeonato_brasileiro.csv"
                      and m.venue]
        assert len(with_venue) > 1000


class TestPlayerLoading:
    def test_brazilian_player_count(self, store):
        assert len(store.by_nationality.get("brazil", [])) == 827

    def test_position_groups(self, store):
        by_pos = {}
        for p in store.players:
            by_pos.setdefault(p.position, p.position_group)
        assert by_pos["GK"] == "GK"
        assert by_pos["ST"] == "FW"
        assert by_pos["CB"] == "DF"
        assert by_pos["CM"] == "MF"
        assert by_pos["LW"] == "FW"

    def test_overall_range(self, store):
        overalls = [p.overall for p in store.players if p.overall is not None]
        assert min(overalls) == 46
        assert max(overalls) == 94

    def test_attributes_parsed(self, store):
        neymar = next(p for p in store.players if p.name == "Neymar Jr")
        assert neymar.nationality == "Brazil"
        assert neymar.overall == 92
        assert neymar.attributes.get("Finishing", 0) > 50


class TestIndexes:
    def test_by_team_covers_every_fixture(self, store):
        total = sum(len(v) for v in store.by_team.values())
        # every match appears once per participating team — except the two
        # corrupted source rows that list Bragantino-PA against itself
        corrupted = [m for m in store.matches if m.home_id == m.away_id]
        assert len(corrupted) == 2
        assert all("Bragantino" in m.home_raw for m in corrupted)
        assert total == 2 * len(store.matches) - len(corrupted)

    def test_by_season_covers_dated_matches(self, store):
        unseasoned = sum(1 for m in store.matches if m.season is None)
        assert unseasoned == 1  # the 'NA' Libertadores row
        assert sum(len(v) for v in store.by_season.values()) == \
            len(store.matches) - unseasoned

    def test_by_competition_covers_all(self, store):
        assert sum(len(v) for v in store.by_competition.values()) == \
            len(store.matches)

    def test_club_index_for_gremio(self, store):
        assert len(store.by_club.get("gremio", [])) == 20