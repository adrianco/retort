"""Tests for team-name normalization, date parsing and number coercion."""

import doctest
from datetime import datetime

import pytest

import soccer_mcp.normalize as normalize_module
from soccer_mcp.normalize import (
    normalize_season,
    normalize_team_name,
    parse_date_arg,
    parse_datetime,
    safe_int,
    strip_accents,
)


class TestTeamNameNormalization:
    """The datasets use different naming conventions; all variants of one
    club must resolve to a single canonical key."""

    @pytest.mark.parametrize("raw,expected", [
        # State suffixes with and without dash.
        ("Palmeiras-SP", "palmeiras"),
        ("Bragantino - SP", "bragantino"),
        ("Corinthians-SP", "corinthians"),
        # Accents / cedillas.
        ("Grêmio", "gremio"),
        ("Gremio-RS", "gremio"),
        ("São Paulo", "sao paulo"),
        ("Sao Paulo-SP", "sao paulo"),
        ("Ceará", "ceara"),
        ("Ceara-CE", "ceara"),
        ("Criciúma", "criciuma"),
        ("Náutico", "nautico"),
        ("Avaí", "avai"),
        ("Goiás", "goias"),
        # Ambiguous bases keep their state identity.
        ("Atletico-MG", "atletico-mg"),
        ("Atlético-MG", "atletico-mg"),
        ("Atletico-PR", "atletico-pr"),
        ("Athletico-PR", "atletico-pr"),
        ("Atlético-GO", "atletico-go"),
        ("America-MG", "america-mg"),
        ("America-RN", "america-rn"),
        ("Botafogo-RJ", "botafogo-rj"),
        ("Botafogo-SP", "botafogo-sp"),
        # Space-separated state codes (extended dataset style).
        ("Botafogo RJ", "botafogo-rj"),
        ("America MG", "america-mg"),
        ("Atletico MG", "atletico-mg"),
        ("Atletico Paranaense", "atletico-pr"),
        # Full / official names via aliases.
        ("Sport Club Corinthians Paulista", "corinthians"),
        ("Santos FC", "santos"),
        ("Vasco da Gama-RJ", "vasco"),
        ("Vasco", "vasco"),
        ("Clube de Regatas do Flamengo", "flamengo"),
        ("Atlético Mineiro", "atletico-mg"),
        ("Atlético Paranaense", "atletico-pr"),
        ("Atletico Goianiense", "atletico-go"),
        ("América FC (Minas Gerais)", "america-mg"),
        ("Sport Club do Recife", "sport"),
        ("Ceará Sporting Club", "ceara"),
        ("Red Bull Bragantino-SP", "bragantino"),
        ("Fortaleza FC", "fortaleza"),
        # Parentheticals (country tags, cup qualifiers).
        ("Nacional (URU)", "nacional"),
        ("Guaraní (PAR)", "guarani"),
        ("Guaraní-PAR", "guarani"),
        ("Boavista Sport Club (antigo Esporte Clube Barreira) - RJ",
         "boavista sport club"),
        # Bare "Botafogo" in Brazilian datasets means the Rio club.
        ("Botafogo", "botafogo-rj"),
        # Different clubs that share a first word must NOT merge.
        ("Goias-GO", "goias"),  # Goiás EC != Atlético-GO
        ("Grêmio Prudente", "gremio prudente"),  # != Grêmio (POR)
        ("Bahia de Feira", "bahia de feira"),  # != Bahia
        ("Botafogo-PB", "botafogo-pb"),
    ])
    def test_variants_map_to_canonical_key(self, raw, expected):
        assert normalize_team_name(raw) == expected

    @pytest.mark.parametrize("raw", [
        "Palmeiras-SP", "Grêmio", "Atletico-MG", "São Paulo", "Nacional (URU)",
        "Botafogo RJ", "Sport Club Corinthians Paulista", "",
    ])
    def test_idempotent(self, raw):
        once = normalize_team_name(raw)
        assert normalize_team_name(once) == once

    def test_case_insensitive(self):
        assert normalize_team_name("FLAMENGO-RJ") == normalize_team_name("flamengo")

    def test_empty(self):
        assert normalize_team_name("") == ""
        assert normalize_team_name(None) == ""


class TestDateParsing:
    @pytest.mark.parametrize("raw,expected", [
        ("2023-09-24", datetime(2023, 9, 24)),
        ("2012-05-19 18:30:00", datetime(2012, 5, 19, 18, 30, 0)),
        ("2012-05-19T18:30:00", datetime(2012, 5, 19, 18, 30, 0)),
        ("29/03/2003", datetime(2003, 3, 29)),
        ("29/03/2003 16:00:00", datetime(2003, 3, 29, 16, 0)),
    ])
    def test_known_formats(self, raw, expected):
        assert parse_datetime(raw) == expected

    @pytest.mark.parametrize("raw", ["NA", "", None, "-", "not a date", "31/02/2023"])
    def test_invalid_returns_none(self, raw):
        assert parse_datetime(raw) is None

    def test_parse_date_arg(self):
        iso = parse_date_arg("2019-05-01")
        br = parse_date_arg("01/05/2019")
        assert iso is not None and iso.year == 2019
        assert br is not None and br.month == 5
        assert parse_date_arg("garbage") is None


class TestScalars:
    @pytest.mark.parametrize("raw,expected", [
        ("2019", "2019"),
        (2019, "2019"),
        (" 2019 ", "2019"),
        ("NA", "NA"),
        (None, ""),
    ])
    def test_normalize_season(self, raw, expected):
        assert normalize_season(raw) == expected

    @pytest.mark.parametrize("raw,expected", [
        ("3", 3),
        ("3.0", 3),
        (5, 5),
        ("-", None),
        ("NA", None),
        ("", None),
        (None, None),
    ])
    def test_safe_int(self, raw, expected):
        assert safe_int(raw) == expected

    def test_strip_accents(self):
        assert strip_accents("São Pauloação") == "Sao Pauloacao"


def test_module_doctests():
    results = doctest.testmod(normalize_module, verbose=False)
    assert results.failed == 0
    assert results.attempted > 0