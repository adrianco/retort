"""Tests for the CSV loaders and the cross-source deduplication pipeline."""

from pathlib import Path

import pytest

from brazilian_soccer_mcp.loaders import (
    DEFAULT_DATA_DIR,
    load_all,
    load_brfootball_file,
    load_brasileirao_file,
    load_cup_file,
    load_libertadores_file,
    load_novo_file,
    load_players,
)


@pytest.fixture(scope="module")
def loaded():
    return load_all()


class TestBrasileiraoFile:
    def test_counts_and_skips(self):
        matches, skipped = load_brasileirao_file(DEFAULT_DATA_DIR / "Brasileirao_Matches.csv")
        # 4180 rows; 82 have NA goals (2016 abandoned match + 81 rows of the
        # truncated 2022 season) and are reported as skipped, not loaded.
        assert len(matches) == 4098
        assert len(skipped) == 82

    def test_team_labels_normalized(self):
        matches, _ = load_brasileirao_file(DEFAULT_DATA_DIR / "Brasileirao_Matches.csv")
        labels = {m.home_label for m in matches} | {m.away_label for m in matches}
        assert "Palmeiras" in labels
        assert "Flamengo" in labels
        # No raw suffixes leak into canonical labels.
        assert not any(label.endswith("-SP") or label.endswith("-RJ") for label in labels)

    def test_scores_parsed(self):
        matches, _ = load_brasileirao_file(DEFAULT_DATA_DIR / "Brasileirao_Matches.csv")
        fla = [m for m in matches if m.season == 2019 and {m.home_label, m.away_label} == {"Flamengo", "Palmeiras"}]
        assert fla
        for m in fla:
            assert m.has_score


class TestNovoFile:
    def test_row_count(self):
        matches, skipped, mismatches = load_novo_file(DEFAULT_DATA_DIR / "novo_campeonato_brasileiro.csv")
        assert len(matches) == 6886
        assert len(skipped) == 0

    def test_vencedor_column_consistent(self):
        # The dataset ships a Vencedor (winner) column; it must agree with the
        # parsed scores on every single row - a strong data-quality signal.
        _, _, mismatches = load_novo_file(DEFAULT_DATA_DIR / "novo_campeonato_brasileiro.csv")
        assert mismatches == 0

    def test_brazilian_dates_parsed(self):
        matches, _, _ = load_novo_file(DEFAULT_DATA_DIR / "novo_campeonato_brasileiro.csv")
        dates = [m.date for m in matches]
        assert all(d is not None for d in dates)
        years = [d.year for d in dates if d is not None]
        assert min(years) == 2003
        assert max(years) == 2019


class TestBrFootballFile:
    def test_float_goals_parsed_as_int(self):
        matches, _ = load_brfootball_file(DEFAULT_DATA_DIR / "BR-Football-Dataset.csv")
        assert len(matches) == 10296
        assert all(isinstance(m.home_goals, int) and isinstance(m.away_goals, int) for m in matches)

    def test_season_derived_from_date(self):
        matches, _ = load_brfootball_file(DEFAULT_DATA_DIR / "BR-Football-Dataset.csv")
        for m in matches:
            assert m.date is not None
            assert m.season == m.date.year

    def test_tournaments_mapped(self):
        matches, _ = load_brfootball_file(DEFAULT_DATA_DIR / "BR-Football-Dataset.csv")
        comps = {m.competition for m in matches}
        assert comps == {"brasileirao", "serie_b", "serie_c", "copa_do_brasil"}


class TestCupFile:
    def test_counts(self):
        matches, skipped = load_cup_file(DEFAULT_DATA_DIR / "Brazilian_Cup_Matches.csv")
        assert len(matches) == 1321
        assert len(skipped) == 16  # NA goals

    def test_final_round_preserved(self):
        matches, _ = load_cup_file(DEFAULT_DATA_DIR / "Brazilian_Cup_Matches.csv")
        finals = [m for m in matches if m.round == "8"]
        assert finals  # round 8 = final


class TestLibertadoresFile:
    def test_counts(self):
        matches, skipped = load_libertadores_file(DEFAULT_DATA_DIR / "Libertadores_Matches.csv")
        assert len(matches) == 1253
        assert len(skipped) == 2  # junk row + '-' scored row

    def test_final_stage_preserved(self):
        matches, _ = load_libertadores_file(DEFAULT_DATA_DIR / "Libertadores_Matches.csv")
        assert any(m.stage == "final" for m in matches)


class TestPlayers:
    def test_count_and_neymar(self):
        players, skipped = load_players(DEFAULT_DATA_DIR / "fifa_data.csv")
        assert len(players) == 18207
        neymar = next(p for p in players if p.name == "Neymar Jr")
        assert neymar.nationality == "Brazil"
        assert neymar.overall == 92
        assert neymar.position == "LW"
        assert neymar.club == "Paris Saint-Germain"


class TestDeduplication:
    def test_total_unique_matches(self):
        result = load_all()
        # Raw rows: 4180 + 6886 + 10296 + 1337 + 1255 = 23954 (minus skipped).
        # Exact + fuzzy cross-source dedup brings this down to ~17.1k unique
        # matches. Assert a tight band so regressions in dedup are caught.
        assert 16900 <= len(result.matches) <= 17300

    def test_no_duplicate_keys(self):
        result = load_all()
        keys = [m.dedup_key() for m in result.matches]
        assert len(keys) == len(set(keys))

    def test_every_match_has_a_date(self):
        result = load_all()
        assert all(m.date is not None for m in result.matches)

    def test_duplicates_reported_per_source(self):
        result = load_all()
        # novo_campeonato overlaps heavily with Brasileirao_Matches (2012-2019)
        # and BR-Football overlaps with both; both must report removals.
        assert result.reports["novo_campeonato_brasileiro.csv"].duplicates_removed > 2000
        assert result.reports["BR-Football-Dataset.csv"].duplicates_removed > 2000
        assert result.reports["Brasileirao_Matches.csv"].duplicates_removed >= 0

    def test_vencedor_mismatches_zero(self):
        result = load_all()
        assert result.novo_vencedor_mismatches == 0

    def test_row_counts_reported(self):
        result = load_all()
        assert result.reports["Brasileirao_Matches.csv"].rows_read == 4180
        assert result.reports["novo_campeonato_brasileiro.csv"].rows_read == 6886
        assert result.reports["BR-Football-Dataset.csv"].rows_read == 10296
        assert result.reports["Brazilian_Cup_Matches.csv"].rows_read == 1337
        assert result.reports["Libertadores_Matches.csv"].rows_read == 1255
        assert result.reports["fifa_data.csv"].rows_read == 18207