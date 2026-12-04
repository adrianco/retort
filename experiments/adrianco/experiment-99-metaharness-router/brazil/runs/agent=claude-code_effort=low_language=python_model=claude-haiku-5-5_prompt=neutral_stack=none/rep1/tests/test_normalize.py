"""Scenarios: team names, competitions and dates are normalised consistently."""

from datetime import date

import pytest

from soccer_mcp.normalize import base_team_name, canonical_competition, parse_date, parse_int, team_key


@pytest.mark.parametrize("raw, expected", [
    ("Palmeiras-SP", "Palmeiras"),
    ("América - MG", "América"),
    ("Nacional (URU)", "Nacional"),
    ("Boavista Sport Club (antigo Esporte Clube Barreira) - RJ", "Boavista Sport Club"),
    ("Flamengo", "Flamengo"),
])
def test_given_suffixed_name_when_base_name_taken_then_suffix_removed(raw, expected):
    assert base_team_name(raw) == expected


def test_given_accent_and_suffix_variants_when_keyed_then_they_match():
    assert team_key("São Paulo") == team_key("Sao Paulo") == team_key("Sao Paulo-SP") == "sao paulo"


def test_given_different_clubs_when_keyed_then_keys_differ():
    assert team_key("Sport-PE") != team_key("Sport Club do Recife")


@pytest.mark.parametrize("text, expected", [
    ("2023-09-24", date(2023, 9, 24)),
    ("2012-05-19 18:30:00", date(2012, 5, 19)),
    ("29/03/2003", date(2003, 3, 29)),
])
def test_given_supported_date_format_when_parsed_then_date_returned(text, expected):
    assert parse_date(text) == expected


def test_given_unsupported_date_when_parsed_then_error_raised():
    with pytest.raises(ValueError):
        parse_date("not a date")


@pytest.mark.parametrize("text, expected", [
    ("Brasileirão", "Brasileirão"),
    ("serie a", "Brasileirão"),
    ("Copa do Brasil", "Copa do Brasil"),
    ("libertadores", "Copa Libertadores"),
    ("Serie B", "Brasileirão Série B"),
    ("Premier League", None),
])
def test_given_competition_alias_when_canonicalised_then_canonical_name_returned(text, expected):
    assert canonical_competition(text) == expected


@pytest.mark.parametrize("text, expected", [("2", 2), ("2.0", 2), ("1,0", 1), ("", None), (None, None), ("x", None)])
def test_given_score_text_when_parsed_then_int_or_none(text, expected):
    assert parse_int(text) == expected
