"""Unit tests for team-name normalisation, date parsing and helpers.

Covers the "Data Quality Notes" from the specification: team name
variations (state suffixes, full names, accents), multiple date formats
and UTF-8 handling.
"""

from datetime import date, datetime

import pytest

from soccer_mcp.normalize import (
    normalize_team_name,
    parse_datetime,
    parse_date,
    parse_height_cm,
    parse_weight_kg,
    position_family,
    strip_accents,
    team_matches,
)


class TestNormalizeTeamName:
    """Feature: team name normalisation.

    Scenario: state suffixes are removed for unambiguous clubs
    """

    @pytest.mark.parametrize("variant", [
        "Palmeiras-SP", "Palmeiras - SP", "SE Palmeiras", "Palmeiras",
        "Sociedade Esportiva Palmeiras", "palmeiras",
    ])
    def test_palmeiras_variants(self, variant):
        assert normalize_team_name(variant) == "palmeiras"

    def test_state_suffix_removed(self):
        assert normalize_team_name("Flamengo-RJ") == "flamengo rj"
        assert normalize_team_name("Corinthians-SP") == "corinthians"
        assert normalize_team_name("São Paulo-SP") == "sao paulo"

    def test_accents_stripped(self):
        assert normalize_team_name("São Paulo") == "sao paulo"
        assert normalize_team_name("Grêmio") == "gremio"
        assert normalize_team_name("Avaí") == "avai"
        assert normalize_team_name("Fortaleza Esporte Clube") == "fortaleza"

    def test_full_names_and_aliases(self):
        assert normalize_team_name("Sport Club Corinthians Paulista") == "corinthians"
        assert normalize_team_name("Vasco da Gama-RJ") == "vasco"
        assert normalize_team_name("Vasco") == "vasco"
        assert normalize_team_name("Atlético Mineiro") == "atletico mg"
        assert normalize_team_name("Atletico-MG") == "atletico mg"
        assert normalize_team_name("America MG") == "america mg"
        assert normalize_team_name("América FC (Minas Gerais)") == "america mg"
        assert normalize_team_name("Sport Club do Recife") == "sport recife"
        assert normalize_team_name("Ceará Sporting Club") == "ceara"

    def test_ambiguous_bases_keep_state(self):
        # Different clubs sharing a base name must not collapse together
        assert normalize_team_name("Flamengo-RJ") == "flamengo rj"
        assert normalize_team_name("Flamengo do Piauí - PI") == "flamengo do piaui"
        assert normalize_team_name("Santos-SP") == "santos sp"
        assert normalize_team_name("Santos-AP") == "santos ap"
        assert normalize_team_name("Atletico-PR") == "atletico pr"
        assert normalize_team_name("Atletico-GO") == "atletico go"

    def test_parenthetical_noise_removed(self):
        assert normalize_team_name(
            "Boavista Sport Club (antigo Esporte Clube Barreira) - RJ"
        ) == "boavista"  # parenthetical, state suffix and club phrase all dropped

    def test_empty(self):
        assert normalize_team_name("") == ""


class TestTeamMatches:
    """Feature: fuzzy team matching for queries.

    Scenario: a plain-language team name matches every recorded variant
    """

    @pytest.mark.parametrize("recorded", [
        "Palmeiras-SP", "Palmeiras", "SE Palmeiras", "Sociedade Esportiva Palmeiras",
    ])
    def test_palmeiras_query(self, recorded):
        assert team_matches(recorded, "Palmeiras") is True

    def test_flamengo_does_not_match_piaui(self):
        assert team_matches("Flamengo-RJ", "Flamengo") is True
        assert team_matches("Flamengo do Piauí - PI", "Flamengo") is False

    def test_vasco_da_gama(self):
        assert team_matches("Vasco da Gama-RJ", "Vasco") is True
        assert team_matches("Vasco", "Vasco da Gama") is True

    def test_multiword_prefix(self):
        assert team_matches("Atlético-MG", "atletico mineiro") is True
        assert team_matches("Atlético-MG", "Atlético Mineiro") is True

    def test_family_prefix(self):
        # single-word family query matches all atletico clubs
        assert team_matches("Atletico-MG", "atletico") is True
        assert team_matches("Atletico-PR", "Atletico") is True
        assert team_matches("Flamengo-RJ", "atletico") is False

    def test_case_insensitive(self):
        assert team_matches("FLAMENGO-RJ", "flamengo") is True


class TestDateParsing:
    """Feature: multiple date formats.

    Scenario: ISO, ISO-with-time and Brazilian DD/MM/YYYY all parse
    """

    def test_iso_datetime(self):
        assert parse_datetime("2012-05-19 18:30:00") == datetime(2012, 5, 19, 18, 30)

    def test_iso_date(self):
        assert parse_datetime("2023-09-24") == datetime(2023, 9, 24)

    def test_brazilian_format(self):
        assert parse_datetime("29/03/2003") == datetime(2003, 3, 29)
        assert parse_date("29/03/2003") == date(2003, 3, 29)

    def test_iso_with_T(self):
        assert parse_datetime("2023-09-24T20:00:00") == datetime(2023, 9, 24, 20, 0)

    def test_unparseable(self):
        assert parse_datetime("not a date") is None
        assert parse_datetime("") is None
        assert parse_datetime("   ") is None


class TestHelpers:
    def test_strip_accents(self):
        assert strip_accents("Grêmio Avaí São Paulo") == "Gremio Avai Sao Paulo"

    def test_position_family(self):
        assert position_family("LW") == "FW"
        assert position_family("ST") == "FW"
        assert position_family("FW") == "FW"  # family names accepted too
        assert position_family("GK") == "GK"
        assert position_family("CM") == "MF"
        assert position_family("CB") == "DF"
        assert position_family("") is None
        assert position_family("XYZ") is None

    def test_parse_height_weight(self):
        assert parse_height_cm("6'2") == round(74 * 2.54)
        assert parse_height_cm("5'7") == 170
        assert parse_weight_kg("159lbs") == 72
        assert parse_height_cm("") is None
        assert parse_weight_kg("n/a") is None