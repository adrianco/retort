"""Tests for dataset loading: all six CSV files loadable and queryable.

Covers the specification's data-coverage success criteria: every file
loads with the expected row count, UTF-8/BOM handling works, canonical
competition groups and primary-record de-duplication are correct.
"""

from soccer_mcp.data_store import (
    BRASILEIRAO_FILE,
    CUP_FILE,
    DATA_DIR,
    EXTENDED_FILE,
    FIFA_FILE,
    HISTORICAL_FILE,
    LIBERTADORES_FILE,
    DataStore,
)


class TestFileLoading:
    """Feature: data coverage.

    Scenario: all six CSV files are loadable
    """

    def test_all_files_load_with_expected_counts(self, store):
        assert store.file_counts[BRASILEIRAO_FILE] == 4180
        assert store.file_counts[CUP_FILE] == 1337
        assert store.file_counts[LIBERTADORES_FILE] == 1255
        assert store.file_counts[EXTENDED_FILE] == 10296
        assert store.file_counts[HISTORICAL_FILE] == 6886
        assert store.file_counts[FIFA_FILE] == 18207
        assert len(store.matches) == 4180 + 1337 + 1255 + 10296 + 6886
        assert len(store.players) == 18207

    def test_utf8_special_characters_survive(self, store):
        # "Avaí-SC", "Grêmio-RS", "Ceará" etc. must be present and normalised
        keys = set(store.team_index)
        assert "avai" in keys
        assert "gremio" in keys
        assert "ceara" in keys

    def test_fifa_bom_and_columns(self, store):
        neymar = [p for p in store.players if p["Name"] == "Neymar Jr"]
        assert len(neymar) == 1
        p = neymar[0]
        assert p["Nationality"] == "Brazil"
        assert p["Overall"] == 92
        assert p["Position"] == "LW"
        assert p["height_cm"] == 175
        assert p["weight_kg"] == 68

    def test_fifa_numeric_conversions(self, store):
        cr7 = [p for p in store.players if p["Name"] == "Cristiano Ronaldo"]
        assert cr7 and cr7[0]["Overall"] == 94
        assert isinstance(cr7[0]["Age"], int)


class TestCompetitionGroups:
    """Feature: unified competition model across source files."""

    def test_competitions(self, store):
        assert set(store.competitions) == {
            "Brasileirao", "Copa do Brasil", "Libertadores", "Serie B", "Serie C",
        }

    def test_seasons_span_all_sources(self, store):
        assert store.seasons[0] == "2003"
        assert store.seasons[-1] == "2023"

    def test_brf_serie_a_maps_to_brasileirao(self, store):
        m2023 = [m for m in store.matches
                 if m.source == EXTENDED_FILE and m.competition_raw == "Serie A"
                 and m.season == "2023"]
        assert m2023
        assert all(m.competition == "Brasileirao" for m in m2023)

    def test_primary_flags(self, store):
        # historical file is authoritative only before 2012
        hist = [m for m in store.matches if m.source == HISTORICAL_FILE]
        assert all(m.primary for m in hist if m.season <= "2011")
        assert not any(m.primary for m in hist if m.season >= "2012")
        # BR-Football is authoritative only for 2023+ and Serie B/C
        ext = [m for m in store.matches if m.source == EXTENDED_FILE]
        assert all(m.primary for m in ext if m.season >= "2023")
        assert all(m.primary for m in ext if m.competition in ("Serie B", "Serie C"))
        assert not any(m.primary for m in ext
                       if m.season and "2014" <= m.season <= "2022"
                       and m.competition in ("Brasileirao", "Copa do Brasil"))

    def test_dedup_no_double_count_2019(self, store):
        # 2019 Brasileirão: exactly 380 primary matches (20 teams, double round robin)
        primary_2019 = [m for m in store.matches
                        if m.competition == "Brasileirao" and m.season == "2019" and m.primary]
        assert len(primary_2019) == 380

    def test_goals_are_integers(self, store):
        scored = [m for m in store.matches if m.home_goal is not None]
        assert scored
        assert all(isinstance(m.home_goal, int) and isinstance(m.away_goal, int) for m in scored)


class TestFreshStore:
    def test_store_can_be_built_from_directory(self):
        s = DataStore(DATA_DIR).load()
        assert len(s.matches) > 20000
        assert s.team_index  # index built