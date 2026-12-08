"""Unit tests for name/date/competition normalisation.

Covers the data-quality requirements from TASK.md: team name variations
(state suffixes, accents, official long names), multiple date formats and
UTF-8 handling.
"""

from datetime import date

import pytest

from soccer_mcp.normalization import (
    parse_date,
    parse_goals,
    parse_int,
    parse_team_name,
    normalize_competition,
    normalize_text,
    strip_accents,
)


class TestTextHelpers:
    def test_strip_accents(self):
        assert strip_accents("São Paulo Grêmio Ceará Avaí") == \
            "Sao Paulo Gremio Ceara Avai"

    def test_normalize_text(self):
        assert normalize_text("  Grêmio   Foot-Ball  ") == "gremio foot ball"


class TestTeamNameParsing:
    @pytest.mark.parametrize("raw,expected_key,expected_state", [
        ("Palmeiras-SP", "palmeiras", "SP"),
        ("Palmeiras - SP", "palmeiras", "SP"),
        ("Palmeiras", "palmeiras", None),
        ("Flamengo-RJ", "flamengo", "RJ"),
        ("América - MG", "america", "MG"),
        ("Vasco Da Gama RJ", "vasco da gama", "RJ"),
        ("Nacional (URU)", "nacional", None),
        ("Barcelona-EQU", "barcelona", "EQU"),
        ("Boavista Sport Club (antigo Esporte Clube Barreira) - RJ",
         "boavista sport", "RJ"),
        ("Sport Club Corinthians Paulista", "sport corinthians paulista", None),
        ("4 de Julho - PI", "4 de julho", "PI"),
        ("A.s.a. - AL", "asa", "AL"),
        ("Athletico Paranaense", "athletico paranaense", None),
    ])
    def test_parse(self, raw, expected_key, expected_state):
        parsed = parse_team_name(raw)
        assert parsed.key == expected_key
        assert parsed.state == expected_state

    def test_display_keeps_accents_and_drops_suffix(self):
        parsed = parse_team_name("Grêmio Foot-Ball Porto Alegrense - RS")
        assert parsed.display == "Grêmio Foot-Ball Porto Alegrense"
        assert parsed.key == "gremio foot ball porto alegrense"
        assert parsed.state == "RS"


class TestRegistryResolution:
    """Team-name variations must resolve to one canonical club."""

    @pytest.mark.parametrize("query,expected_id,expected_display", [
        ("Palmeiras-SP", "palmeiras", "Palmeiras"),
        ("palmeiras - sp", "palmeiras", "Palmeiras"),
        ("PALMEIRAS", "palmeiras", "Palmeiras"),
        ("São Paulo FC", "sao-paulo", "São Paulo"),
        ("Sao Paulo-SP", "sao-paulo", "São Paulo"),
        ("Sport Club Corinthians Paulista", "corinthians", "Corinthians"),
        ("Corinthians-SP", "corinthians", "Corinthians"),
        ("Vasco Da Gama RJ", "vasco-da-gama", "Vasco da Gama"),
        ("Vasco", "vasco-da-gama", "Vasco da Gama"),
        ("Grêmio", "gremio", "Grêmio"),
        ("Gremio-RS", "gremio", "Grêmio"),
        ("Sport Club do Recife", "sport-recife", "Sport"),
        ("Sport-PE", "sport-recife", "Sport"),
        ("Atlético-MG", "atletico-mg", "Atlético-MG"),
        ("Atletico Mineiro", "atletico-mg", "Atlético-MG"),
        ("Atlético-PR", "athletico-pr", "Athletico-PR"),
        ("Athletico Paranaense", "athletico-pr", "Athletico-PR"),
        ("Atlético-GO", "atletico-go", "Atlético-GO"),
        ("América - MG", "america-mg", "América-MG"),
        ("America FC Natal", "america-rn", "América-RN"),
        ("América-RN", "america-rn", "América-RN"),
        ("Ceará Sporting Club", "ceara", "Ceará"),
    ])
    def test_resolve_variants(self, store, query, expected_id,
                              expected_display):
        match = store.registry.resolve(query)
        assert match is not None and match.exact
        assert match.id == expected_id
        assert match.display == expected_display

    def test_ambiguous_base_returns_candidates(self, store):
        for query in ("Atlético", "América"):
            match = store.registry.resolve(query)
            assert match is not None
            assert not match.exact
            assert len(match.candidates) >= 2

    def test_state_suffix_keeps_clubs_apart(self, store):
        mg = store.registry.resolve("Atlético-MG")
        pr = store.registry.resolve("Atlético-PR")
        go = store.registry.resolve("Atlético-GO")
        assert len({mg.id, pr.id, go.id}) == 3
        amg = store.registry.resolve("América-MG")
        arn = store.registry.resolve("América-RN")
        assert amg.id != arn.id

    def test_unknown_team(self, store):
        assert store.registry.resolve("Team Nobody FC ZZ") is None

    def test_resolve_or_raise(self, store):
        from soccer_mcp.normalization import TeamRegistry
        with pytest.raises(ValueError):
            store.registry.resolve_or_raise("Atlético")


class TestStateQualifiedTeams:
    """Clubs sharing a base name must stay distinct across states.

    The datasets list "Botafogo - PB", "Botafogo - RJ" and "Botafogo SP"
    (three different clubs), "Santos - AP" vs "Santos - SP", Operário
    MS/MT/PR and Bragantino PA/SP. Only the main/most famous club keeps
    the bare canonical id.
    """

    @pytest.mark.parametrize("raw,expected_id", [
        ("Botafogo - RJ", "botafogo"),
        ("Botafogo RJ", "botafogo"),
        ("Botafogo-RJ", "botafogo"),
        ("Botafogo - PB", "botafogo-pb"),
        ("Botafogo PB", "botafogo-pb"),
        ("Botafogo SP", "botafogo-sp"),
        ("Santos - SP", "santos"),
        ("Santos", "santos"),
        ("Santos - AP", "santos-ap"),
        ("Santos AP", "santos-ap"),
        ("Bragantino - SP", "bragantino"),
        ("Bragantino", "bragantino"),
        ("Red Bull Bragantino - SP", "bragantino"),
        ("Red Bull Bragantino-SP", "bragantino"),
        ("Bragantino - PA", "bragantino-pa"),
        ("Bragantino PA", "bragantino-pa"),
        ("Operario - PR", "operario-pr"),
        ("Operario PR", "operario-pr"),
        ("Operario Ferroviario Esporte C - PR", "operario-pr"),
        ("Operario MS", "operario-ms"),
        ("Operario FC MS", "operario-ms"),
        ("Operario MT", "operario-mt"),
    ])
    def test_registration(self, store, raw, expected_id):
        assert store.registry.register_raw(raw) == expected_id

    @pytest.mark.parametrize("query,expected_id", [
        ("Botafogo", "botafogo"),
        ("Botafogo-PB", "botafogo-pb"),
        ("Botafogo SP", "botafogo-sp"),
        ("Santos", "santos"),
        ("Santos AP", "santos-ap"),
        ("Bragantino-PA", "bragantino-pa"),
        ("Operário-PR", "operario-pr"),
        ("Operario MS", "operario-ms"),
    ])
    def test_resolution(self, store, query, expected_id):
        match = store.registry.resolve(query)
        assert match is not None and match.exact
        assert match.id == expected_id

    def test_displays_are_state_qualified(self, store):
        assert store.registry.display("botafogo-pb") == "Botafogo PB"
        assert store.registry.display("santos-ap") == "Santos AP"
        # accents from the source data are preserved
        assert store.registry.display("operario-ms") == "Operário MS"
        assert store.registry.display("bragantino-pa") == "Bragantino PA"
        # the main clubs keep their canonical displays
        assert store.registry.display("botafogo") == "Botafogo"
        assert store.registry.display("santos") == "Santos"

    def test_no_self_play_matches(self, store):
        corrupted = [m for m in store.matches if m.home_id == m.away_id]
        # only the two genuinely broken source rows remain (the same club
        # literally listed on both sides)
        assert len(corrupted) == 2
        assert all(m.home_raw == "Bragantino - PA" for m in corrupted)

    def test_state_qualified_clubs_have_separate_records(self, store):
        from soccer_mcp import queries
        pb = queries.get_team_record(store, "Botafogo-PB")
        rj = queries.get_team_record(store, "Botafogo-RJ")
        assert pb["team"]["id"] != rj["team"]["id"]
        assert pb["overall"]["matches"] > 0
        assert rj["overall"]["matches"] > 100


class TestDateParsing:
    @pytest.mark.parametrize("raw,expected", [
        ("2023-09-24", date(2023, 9, 24)),
        ("2012-05-19 18:30:00", date(2012, 5, 19)),
        ("29/03/2003", date(2003, 3, 29)),
        ("08/12/2019", date(2019, 12, 8)),
        ("", None),
        ("NA", None),
        ("not a date", None),
    ])
    def test_parse_date(self, raw, expected):
        assert parse_date(raw) == expected

    def test_parse_time(self):
        from soccer_mcp.normalization import parse_time
        assert parse_time("20:00:00") == "20:00:00"
        assert parse_time("8:00") == "08:00:00"
        assert parse_time("") is None


class TestGoalParsing:
    @pytest.mark.parametrize("raw,expected", [
        ("3", 3),
        ("1.0", 1),
        ("0", 0),
        ("NA", None),
        ("-", None),
        ("", None),
        (None, None),
    ])
    def test_parse_goals(self, raw, expected):
        assert parse_goals(raw) == expected

    def test_parse_int(self):
        assert parse_int("38") == 38
        assert parse_int("") is None
        assert parse_int("NA") is None


class TestCompetitionNormalization:
    @pytest.mark.parametrize("query,expected", [
        ("Brasileirão", "Brasileirão (Série A)"),
        ("brasileirao", "Brasileirão (Série A)"),
        ("Campeonato Brasileiro", "Brasileirão (Série A)"),
        ("Serie A", "Brasileirão (Série A)"),
        ("Copa do Brasil", "Copa do Brasil"),
        ("copa do brasil", "Copa do Brasil"),
        ("Libertadores", "Copa Libertadores"),
        ("Copa Libertadores", "Copa Libertadores"),
        ("Série B", "Série B"),
        ("Serie C", "Série C"),
        ("Euro League", None),
    ])
    def test_normalize(self, query, expected):
        assert normalize_competition(query) == expected

    def test_substring_extraction(self):
        assert normalize_competition(
            "Show the 2018 Copa Libertadores bracket") == "Copa Libertadores"