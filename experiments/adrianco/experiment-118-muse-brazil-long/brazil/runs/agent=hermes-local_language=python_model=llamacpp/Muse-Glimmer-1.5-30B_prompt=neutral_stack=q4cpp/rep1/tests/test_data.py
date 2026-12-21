"""Feature: data loading and normalization.

Scenario: all six CSV files are loadable and queryable
Scenario: team-name variations resolve to one team
Scenario: multiple date formats parse
"""
from brazil_soccer.normalize import TeamNormalizer, fold, parse_date, to_int


def test_all_six_files_load(data):
    assert len(data.files_loaded) == 6
    assert set(data.files_loaded) == {
        "Brasileirao_Matches.csv", "Brazilian_Cup_Matches.csv",
        "Libertadores_Matches.csv", "BR-Football-Dataset.csv",
        "novo_campeonato_brasileiro.csv", "fifa_data.csv"}
    assert len(data.matches) > 15000
    assert len(data.players) == 18207
    comps = {c["competition"] for c in data.competitions()}
    assert {"Brasileirão", "Copa do Brasil", "Copa Libertadores", "Série B", "Série C"} <= comps


def test_no_unplayed_na_rows(data):
    # 82 Brasileirao_Matches rows have home_goal/away_goal "NA" and must be skipped.
    assert all(m.home_goals >= 0 and m.away_goals >= 0 for m in data.matches)


def test_atletico_clubs_stay_distinct(data):
    keys = data.team_display.keys()
    assert "atletico-mg" in keys and "atletico-pr" in keys and "atletico-go" in keys
    assert "atletico-mg" != "atletico-pr"


def test_normalizer_resolves_variants():
    norm = TeamNormalizer.from_raw_names(
        ["Palmeiras-SP", "Palmeiras", "Atlético-MG", "Atlético-PR", "Flamengo-RJ", "Flamengo"])
    assert norm.key("Palmeiras-SP") == norm.key("Palmeiras") == "palmeiras-sp"
    assert norm.key("Atlético-MG") != norm.key("Atlético-PR")
    assert norm.key("Atlético Mineiro") == norm.key("Atlético-MG")
    assert norm.key("Athletico Paranaense") == norm.key("Atlético-PR")
    assert norm.key("Sport Club Corinthians Paulista") == norm.key("Corinthians-SP")
    assert norm.key("São Paulo") == norm.key("Sao Paulo")


def test_parse_date_formats():
    assert str(parse_date("2023-09-24")) == "2023-09-24"
    assert str(parse_date("2012-05-19 18:30:00")) == "2012-05-19"
    assert str(parse_date("29/03/2003")) == "2003-03-29"
    assert parse_date("not a date") is None


def test_to_int_and_fold():
    assert to_int("2.0") == 2 and to_int("NA") is None and to_int("") is None
    assert fold("São Paulo") == "sao paulo" and fold("Grêmio") == "gremio"
