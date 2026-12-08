"""Unit tests for the text normalisation layer (brazilian_soccer_mcp.normalize)."""

from datetime import date

from brazilian_soccer_mcp.normalize import (
    akey,
    competition_suggestions,
    fold,
    label_for_raw,
    parse_date_time,
    resolve_competition,
    split_qualifier,
)


class TestFold:
    def test_strips_accents_and_lowercases(self):
        assert fold("Atlético-MG") == "atletico-mg"
        assert fold("Guaraní") == "guarani"
        assert fold("Grêmio") == "gremio"
        assert fold("Corinthians") == "corinthians"

    def test_preserves_punctuation_and_whitespace(self):
        assert fold("  Vasco da Gama - RJ ") == "vasco da gama - rj"
        assert fold("Náutico/PE") == "nautico/pe"

    def test_idempotent(self):
        assert fold(fold("Sport Club do Recife")) == fold("Sport Club do Recife")


class TestAkey:
    def test_variants_collapse(self):
        assert akey("Palmeiras-SP") == akey("Palmeiras SP") == akey("palmeiras  sp")
        assert akey("Athletico-PR") == akey("athletico pr")

    def test_punctuation_becomes_spaces(self):
        assert akey("Vasco da Gama - RJ") == "vasco da gama rj"
        assert akey("win_rate") == "win rate"


class TestSplitQualifier:
    def test_uf_suffix(self):
        assert split_qualifier("vasco da gama rj") == ("vasco da gama", "rj")

    def test_country_suffix(self):
        assert split_qualifier("guarani par") == ("guarani", "par")

    def test_no_qualifier(self):
        assert split_qualifier("palmeiras") == ("palmeiras", None)

    def test_single_word_not_split(self):
        assert split_qualifier("rj") == ("rj", None)


class TestLabelForRaw:
    def test_famous_clubs(self):
        assert label_for_raw("Palmeiras-SP") == "Palmeiras"
        assert label_for_raw("Santos-SP") == "Santos"
        assert label_for_raw("Sport Club Corinthians Paulista") == "Corinthians"
        assert label_for_raw("Vasco Da Gama RJ") == "Vasco da Gama"
        assert label_for_raw("Atlético Mineiro") == "Atlético-MG"
        assert label_for_raw("América FC (Minas Gerais)") == "América-MG"

    def test_qualified_small_clubs_keep_qualifier(self):
        # Guarani-SP (Campinas) collapses to the bare alias ...
        assert label_for_raw("Guarani - SP") == "Guarani"
        # ... but Guarani-CE is a different club and keeps its qualifier.
        assert label_for_raw("Guarani - CE") == "Guarani (CE)"

    def test_country_qualified_never_collapses(self):
        assert label_for_raw("Guaraní-PAR") == "Guarani (PAR)"
        assert label_for_raw("Guaraní (PAR)") == "Guarani (PAR)"
        assert label_for_raw("Nacional-URU") == "Nacional (URU)"

    def test_empty(self):
        assert label_for_raw("") == ""
        assert label_for_raw("   ") == ""


class TestParseDateTime:
    def test_iso_date(self):
        assert parse_date_time("2019-12-08") == (date(2019, 12, 8), None)

    def test_iso_datetime(self):
        parsed, t = parse_date_time("2019-12-08 21:00:00")
        assert parsed == date(2019, 12, 8)
        assert t == "21:00:00"  # time is kept as a string

    def test_brazilian_format(self):
        assert parse_date_time("29/03/2003") == (date(2003, 3, 29), None)

    def test_na_and_junk(self):
        assert parse_date_time("NA") == (None, None)
        assert parse_date_time("") == (None, None)
        assert parse_date_time("not a date") == (None, None)


class TestCompetitions:
    def test_known_names(self):
        assert resolve_competition("Brasileirão") == "brasileirao"
        assert resolve_competition("Serie A") == "brasileirao"
        assert resolve_competition("Copa do Brasil") == "copa_do_brasil"
        assert resolve_competition("Libertadores") == "libertadores"
        assert resolve_competition("Série B") == "serie_b"

    def test_unknown(self):
        assert resolve_competition("World Cup") is None
        assert resolve_competition("") is None

    def test_suggestions_for_unknown(self):
        sugg = competition_suggestions("Copa do Brazill")
        assert sugg  # non-empty, close matches offered
        assert any("Copa do Brasil" in s for s in sugg)