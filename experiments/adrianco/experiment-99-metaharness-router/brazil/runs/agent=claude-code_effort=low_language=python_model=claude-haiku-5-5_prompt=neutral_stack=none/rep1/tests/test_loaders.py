"""Scenarios: every provided CSV is loadable and converted into consistent records."""

from datetime import date

import pytest

from soccer_mcp.loaders import load_all, load_players
from soccer_mcp.normalize import normalize_key


@pytest.fixture(scope="module")
def loaded(fixture_dir):
    return load_all(fixture_dir)


def test_given_all_six_files_when_loaded_then_matches_are_deduplicated(loaded):
    matches, _ = loaded
    # 6 Brasileirão + 2 cup + 2 Libertadores + 2 extended (1 duplicate dropped) + 4 historical
    assert len(matches) == 16


def test_given_overlapping_sources_when_loaded_then_first_source_is_kept(loaded):
    matches, _ = loaded
    fla_flu_2023 = [m for m in matches if m.date == date(2023, 9, 3)]
    assert len(fla_flu_2023) == 1
    assert fla_flu_2023[0].source == "brasileirao"


def test_given_suffixed_team_names_when_loaded_then_names_are_base_names(loaded):
    matches, _ = loaded
    names = {m.home for m in matches} | {m.away for m in matches}
    assert "Flamengo" in names and "Fluminense" in names
    assert not any(n.endswith("-RJ") or n.endswith("-SP") for n in names)


def test_given_cup_file_when_loaded_then_competition_and_stage_set(loaded):
    matches, _ = loaded
    final = next(m for m in matches if m.competition == "Copa do Brasil" and m.season == 2019)
    assert final.home == "Flamengo" and final.away == "Athletico"
    assert final.stage == "Round 8"


def test_given_libertadores_string_scores_when_loaded_then_integers(loaded):
    matches, _ = loaded
    group = next(m for m in matches if m.competition == "Copa Libertadores" and m.season == 2013)
    assert (group.home_goals, group.away_goals) == (2, 2)
    assert group.home == "Nacional" and group.away == "Barcelona"
    assert group.stage == "group stage"


def test_given_historical_file_when_loaded_then_dates_are_brazilian_format(loaded):
    matches, _ = loaded
    assert any(m.date == date(2003, 3, 29) and m.season == 2003 for m in matches)


def test_given_extended_serie_b_row_when_loaded_then_competition_is_serie_b(loaded):
    matches, _ = loaded
    assert any(m.competition == "Brasileirão Série B" and normalize_key(m.home) == "ceara"
               for m in matches)


def test_given_fifa_file_with_bom_when_loaded_then_players_parsed(fixture_dir):
    players = load_players(fixture_dir / "fifa_data.csv")
    messi = players[0]
    assert messi.name == "L. Messi"
    assert messi.overall == 94 and messi.nationality == "Argentina"


def test_given_missing_file_when_loading_all_then_clear_error(tmp_path):
    with pytest.raises(FileNotFoundError, match="Brasileirao_Matches.csv"):
        load_all(tmp_path)
