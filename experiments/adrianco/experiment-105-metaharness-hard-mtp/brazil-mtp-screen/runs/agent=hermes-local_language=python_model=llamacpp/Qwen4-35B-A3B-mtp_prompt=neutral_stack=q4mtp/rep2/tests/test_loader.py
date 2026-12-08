"""Tests for CSV loading: coverage, dedup policy, parsing and indexes."""

from datetime import datetime

import pytest

from soccer_mcp.loader import DataStore, Match


EXPECTED_ROWS = {
    "brasileirao": 4180,
    "historical": 6886,
    "copa_do_brasil": 1337,
    "libertadores": 1255,
    "br_football": 10296,
    "fifa": 18207,
}


class TestLoading:
    def test_all_six_files_load(self, store):
        assert set(store.source_row_counts) == set(EXPECTED_ROWS)
        for source, expected in EXPECTED_ROWS.items():
            assert store.source_row_counts[source] == expected, source

    def test_data_summary_covers_all_sources(self, store):
        summary = store.data_summary()
        assert len(summary["sources"]) == 6
        assert summary["totals"]["matches_all_sources"] == sum(EXPECTED_ROWS.values()) - 18207

    def test_utf8_names_preserved(self, store):
        # The historical file uses accented names ("Grêmio", "São Paulo").
        raw_names = {m.home_name_raw for m in store.matches if m.source == "historical"}
        assert any("êmio" in name for name in raw_names)
        assert any("ão Paulo" in name or " Paulo" in name for name in raw_names)

    def test_bom_handled_in_fifa_file(self, store):
        # utf-8-sig strips the BOM; the first column must not leak into fields.
        neymar = next(p for p in store.players if p.name == "Neymar Jr")
        assert neymar.id == "190871"
        assert neymar.overall == 92
        assert neymar.nationality == "Brazil"


class TestDedupPolicy:
    """Brasileirao_Matches.csv (2012-2022) and novo_campeonato_brasileiro.csv
    (2003-2019) describe the same matches for 2012-2019; the primary corpus
    must not double count them, and the extended file stays out of it."""

    def test_primary_excludes_extended(self, store):
        assert all(m.source != "br_football" for m in store.primary_matches)

    def test_primary_excludes_overlapping_historical_seasons(self, store):
        for m in store.primary_matches:
            if m.source == "historical":
                assert not m.season.isdigit() or int(m.season) < 2012

    def test_primary_keeps_early_historical_seasons(self, store):
        early = [m for m in store.primary_matches if m.source == "historical"]
        assert early
        assert {m.season for m in early} >= {"2003", "2011"}

    def test_no_duplicate_championship_rows_for_overlapping_season(self, store):
        # 2015 exists in both files; the primary corpus must contain exactly
        # one row per (season, round, home, away) — i.e. the 38-round table.
        rows = [m for m in store.primary_matches
                if m.competition == "brasileirao" and m.season == "2015"]
        assert len(rows) == 380
        assert all(m.source == "brasileirao" for m in rows)
        keys = {(m.season, m.round, m.home_team, m.away_team) for m in rows}
        assert len(keys) == len(rows)

    def test_extended_corpus_size(self, store):
        assert len(store.extended_matches) == EXPECTED_ROWS["br_football"]


class TestMatchParsing:
    def test_goals_are_int_or_none(self, store):
        for m in store.matches:
            assert m.home_goals is None or isinstance(m.home_goals, int)
            assert m.away_goals is None or isinstance(m.away_goals, int)

    def test_unknown_scores_become_none(self, store):
        # 82 Brasileirão rows and 2 Libertadores rows carry "-" instead of scores.
        unknown = [m for m in store.matches if m.home_goals is None]
        assert len(unknown) >= 80
        assert any(m.source == "libertadores" for m in unknown)

    def test_dates_parsed_across_formats(self, store):
        historical = [m for m in store.matches if m.source == "historical"]
        parsed = [m for m in historical if m.date is not None]
        assert len(parsed) / len(historical) > 0.99
        assert min(m.date for m in parsed) >= datetime(2003, 3, 29)

        extended = [m for m in store.matches if m.source == "br_football"]
        assert all(m.date is not None for m in extended)
        # BR-Football combines a date column and a separate time column.
        sample = next(m for m in extended if m.date.hour or m.date.minute)
        assert sample.date.year >= 2014

    def test_libertadores_na_placeholders(self, store):
        na_season = [m for m in store.matches
                     if m.source == "libertadores" and m.season == "NA"]
        assert na_season  # spec-documented "NA" rows must survive loading
        assert all(m.date is None for m in na_season)

    def test_team_keys_normalized(self, store):
        for m in store.matches:
            assert m.home_team == m.home_team.strip().lower()
            assert "-" not in m.home_team or m.home_team.count("-") <= 2
        # Variant spellings collapse onto one key.
        keys = {m.home_team for m in store.matches} | {m.away_team for m in store.matches}
        assert "flamengo" in keys
        assert "gremio" in keys
        assert "palmeiras" in keys
        assert "atletico-mg" in keys and "atletico-pr" in keys
        assert "atletico-mg" != "atletico-pr"

    def test_score_and_result(self, store):
        m = next(m for m in store.matches
                 if m.home_goals is not None and m.home_goals > m.away_goals)
        assert m.result() == "home"
        assert m.score() == f"{m.home_goals}-{m.away_goals}"
        unknown = next(m for m in store.matches if m.home_goals is None)
        assert unknown.score() == "–"
        assert unknown.result() is None


class TestPlayers:
    def test_player_counts(self, store):
        assert len(store.players) == EXPECTED_ROWS["fifa"]
        brazilians = [p for p in store.players if p.nationality == "Brazil"]
        assert len(brazilians) == 827

    def test_player_fields(self, store):
        neymar = next(p for p in store.players if p.name == "Neymar Jr")
        assert neymar.overall == 92
        assert neymar.potential == 93
        assert neymar.position == "LW"
        assert neymar.club == "Paris Saint-Germain"
        assert neymar.club_key == "paris saint germain"

    def test_unlicensed_brazilian_clubs_absent(self, store):
        # FIFA 19 had no licence for Flamengo/Palmeiras; document the gap.
        club_keys = {p.club_key for p in store.players}
        assert "flamengo" not in club_keys
        assert "palmeiras" not in club_keys
        # ...but licensed Brazilian clubs are present.
        assert "santos" in club_keys
        assert "gremio" in club_keys


class TestIndexes:
    def test_matches_for_team(self, store):
        flam = store.matches_for_team("flamengo")
        assert flam
        assert all("flamengo" in m.teams for m in flam)

    def test_matches_for_team_include_extended(self, store):
        primary = store.matches_for_team("flamengo")
        extended = store.matches_for_team("flamengo", include_extended=True)
        assert len(extended) >= len(primary)
        extra = [m for m in extended if m.source == "br_football"]
        assert extra  # 2023 coverage only exists in the extended dataset

    def test_players_for_club_key(self, store):
        santos_players = store.players_for_club_key("santos")
        assert len(santos_players) == 20
        assert all("santos" in p.club.lower() for p in santos_players)

    def test_display_names(self, store):
        assert store.display_name("flamengo") == "Flamengo"
        assert store.display_name("botafogo-rj") == "Botafogo"
        assert store.display_name("sao paulo") == "São Paulo"
        assert store.display_name("gremio") == "Grêmio"

    def test_name_variants(self, store):
        variants = store.name_variants("santos")
        assert variants
        assert any(v["name"] == "Santos" for v in variants)