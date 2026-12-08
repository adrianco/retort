"""Ground-truth tests for the SoccerStore query engine.

Values asserted here were computed from the datasets in ``data/kaggle/`` and
cross-checked against known football history (e.g. Flamengo won the 2019
Brasileirão with 90 points; Palmeiras won 2022; River Plate won the 2018
Libertadores).
"""

import pytest

from brazilian_soccer_mcp.store import QueryError, SoccerStore


# ---------------------------------------------------------------------------
# Team resolution
# ---------------------------------------------------------------------------

class TestResolveTeam:
    @pytest.mark.parametrize("query,expected", [
        ("palmeiras", "Palmeiras"),
        ("Palmeiras-SP", "Palmeiras"),
        ("Sociedade Esportiva Palmeiras", "Palmeiras"),
        ("botafogo", "Botafogo"),            # defaults to the RJ club
        ("botafogo pb", "Botafogo (PB)"),    # the Paraíba club
        ("guarani", "Guarani"),              # Guarani FC (Campinas-SP)
        ("guarani par", "Guarani (PAR)"),    # Club Guaraní (Paraguay), Libertadores
        ("vasco", "Vasco da Gama"),
        ("vasco da gama", "Vasco da Gama"),
        ("Vasco Da Gama RJ", "Vasco da Gama"),
        ("santos", "Santos"),
        ("atletico mineiro", "Atlético-MG"),
        ("Atlético Mineiro", "Atlético-MG"),
        ("América FC (Minas Gerais)", "América-MG"),
        ("america mg", "América-MG"),
        ("Sport Club Corinthians Paulista", "Corinthians"),
        ("sport recife", "Sport"),
        ("cruzeiro", "Cruzeiro"),
    ])
    def test_resolves(self, store, query, expected):
        res = store.resolve_team(query)
        assert res.status == "ok", res.to_dict()
        assert res.team == expected

    def test_ambiguous(self, store):
        res = store.resolve_team("america")
        assert res.status == "ambiguous"
        assert "América-MG" in res.candidates
        assert "América-RN" in res.candidates

    def test_nacional_ambiguous(self, store):
        res = store.resolve_team("nacional")
        assert res.status == "ambiguous"
        assert len(res.candidates) >= 2

    def test_not_found_with_suggestions(self, store):
        res = store.resolve_team("Real Madrid")
        assert res.status == "not_found"
        assert res.team is None

    def test_strict_raises_query_error(self, store):
        with pytest.raises(QueryError) as exc_info:
            store.resolve_team_strict("america")
        assert "Ambiguous" in exc_info.value.payload["error"]

        with pytest.raises(QueryError) as exc_info:
            store.resolve_team_strict("Real Madrid")
        assert "not found" in exc_info.value.payload["error"]


# ---------------------------------------------------------------------------
# League tables
# ---------------------------------------------------------------------------

class TestLeagueTable:
    def test_brasileirao_2019(self, store):
        table = store.league_table("Brasileirão", season=2019)
        assert table["source_file"] == "Brasileirao_Matches.csv"
        assert table["matches_count"] == 380
        assert len(table["table"]) == 20
        champ = table["table"][0]
        assert champ["team"] == "Flamengo"
        assert champ["points"] == 90
        assert (champ["wins"], champ["draws"], champ["losses"]) == (28, 6, 4)
        assert (champ["goals_for"], champ["goals_against"]) == (86, 37)
        # Santos third on the tie-break with Palmeiras (both 74).
        santos = next(r for r in table["table"] if r["team"] == "Santos")
        assert santos["points"] == 74
        assert (santos["wins"], santos["draws"], santos["losses"]) == (22, 8, 8)

    def test_champions_2020_2021_2022(self, store):
        # Verified against the historical record: Flamengo 2020 (71 pts),
        # Atlético-MG 2021 (84 pts), Palmeiras 2022 (69 pts).
        t20 = store.league_table("Brasileirão", season=2020)
        assert t20["champion"]["team"] == "Flamengo"
        assert t20["champion"]["points"] == 71
        t21 = store.league_table("Brasileirão", season=2021)
        assert t21["champion"]["team"] == "Atlético-MG"
        assert t21["champion"]["points"] == 84
        assert (t21["champion"]["wins"], t21["champion"]["draws"], t21["champion"]["losses"]) == (26, 6, 6)
        t22 = store.league_table("Brasileirão", season=2022)
        assert t22["champion"]["team"] == "Palmeiras"
        assert t22["champion"]["points"] == 69

    def test_2022_backfill(self, store):
        # 81 of the 380 rows of the 2022 season have NA goals in
        # Brasileirao_Matches.csv; the loader backfills 56 of them from
        # BR-Football-Dataset.csv by (date, teams) match.
        t = store.league_table("Brasileirão", season=2022)
        assert t["source_file"] == "Brasileirao_Matches.csv"
        assert t["backfilled_matches"] == 56
        assert t["matches_count"] == 355

    def test_2023_falls_back_to_brfootball(self, store):
        # No dedicated 2023 file exists; the table is computed from
        # BR-Football-Dataset.csv and the response says so.
        t = store.league_table("Brasileirão", season=2023)
        assert t["source_file"] == "BR-Football-Dataset.csv"
        assert t["champion"]["team"] == "Grêmio"
        assert t["champion"]["points"] == 68

    def test_default_season_is_latest(self, store):
        t = store.league_table("Brasileirão")
        assert t["season"] == 2023

    def test_cup_has_no_table(self, store):
        # Cup competitions have no standings; the store answers with an error
        # payload pointing at the finals tool instead of crashing.
        res = store.league_table("Copa do Brasil", season=2019)
        assert "not a league" in res["error"]
        assert "find_finals" in res["hint"]

    def test_serie_b_table(self, store):
        t = store.league_table("Série B", season=2023)
        assert len(t["table"]) == 20
        assert t["champion"]["points"] >= t["table"][1]["points"]


# ---------------------------------------------------------------------------
# Match queries
# ---------------------------------------------------------------------------

class TestMatchQueries:
    def test_search_by_team_and_season(self, store):
        r = store.search_matches(team="Palmeiras", season=2023, limit=100)
        assert r["total"] == 43

    def test_search_home_away(self, store):
        r = store.search_matches(home="Flamengo", away="Fluminense", limit=200)
        assert r["total"] > 0
        for m in r["matches"]:
            assert m["home_team"] == "Flamengo"
            assert m["away_team"] == "Fluminense"

    def test_search_by_date_range(self, store):
        r = store.search_matches(
            competition="Brasileirão", date_from="2019-12-01", date_to="2019-12-31", limit=100
        )
        assert r["total"] > 0
        for m in r["matches"]:
            assert "2019-12-01" <= m["date"] <= "2019-12-31"

    def test_opponent_search(self, store):
        r = store.search_matches(team="Flamengo", opponent="Vasco da Gama", season=2019, limit=50)
        assert r["total"] > 0
        for m in r["matches"]:
            assert {m["home_team"], m["away_team"]} == {"Flamengo", "Vasco da Gama"}

    def test_invalid_date_raises(self, store):
        with pytest.raises(ValueError):
            store.search_matches(date_from="not-a-date")

    def test_head_to_head(self, store):
        r = store.head_to_head("Flamengo", "Fluminense")
        assert r["total_matches"] == 45
        s = r["summary"]
        assert s["Flamengo wins"] == 18
        assert s["Fluminense wins"] == 14
        assert s["draws"] == 13
        assert s["Flamengo goals"] == 62
        assert s["Fluminense goals"] == 50

    def test_head_to_head_symmetric(self, store):
        a = store.head_to_head("Palmeiras", "Santos")
        b = store.head_to_head("Santos", "Palmeiras")
        assert a["total_matches"] == b["total_matches"] == 41

    def test_head_to_head_unknown_team(self, store):
        with pytest.raises(QueryError):
            store.head_to_head("Flamengo", "Real Madrid")

    def test_team_record_with_filters(self, store):
        r = store.team_record("Corinthians", season=2022, competition="Brasileirão", venue="home")
        rec = r["record"]
        assert rec["matches"] == 19
        assert (rec["wins"], rec["draws"], rec["losses"]) == (12, 4, 3)
        assert (rec["goals_for"], rec["goals_against"]) == (24, 11)
        assert rec["points"] == 40

    def test_team_record_ambiguous(self, store):
        with pytest.raises(QueryError) as exc_info:
            store.team_record("america")
        assert exc_info.value.payload["candidates"]

    def test_list_teams(self, store):
        r = store.list_teams(competition="Brasileirão", season=2019)
        assert r["total"] == 20
        names = {t["team"] for t in r["teams"]}
        assert {"Flamengo", "Palmeiras", "Santos", "Grêmio"} <= names

    def test_team_competitions(self, store):
        r = store.team_competitions("Palmeiras")
        comps = {c["competition"]: c for c in r["competitions"]}
        assert "Brasileirão Série A" in comps
        assert "Copa Libertadores" in comps
        assert "Copa do Brasil" in comps
        # Palmeiras played Série B in 2013 (relegated end of 2012, promoted
        # end of 2013) - the datasets correctly lack a 2013 Série A season.
        assert 2013 not in comps["Brasileirão Série A"]["seasons"]
        assert 2012 in comps["Brasileirão Série A"]["seasons"]
        assert 2019 in comps["Brasileirão Série A"]["seasons"]


# ---------------------------------------------------------------------------
# Competitions, finals, comparisons
# ---------------------------------------------------------------------------

class TestFinals:
    def test_copa_do_brasil_finals(self, store):
        finals = {f["season"]: f for f in store.find_finals("Copa do Brasil")["finals"]}
        assert finals[2013]["winner"] == "Flamengo"
        assert finals[2014]["winner"] == "Atlético-MG"
        assert finals[2018]["winner"] == "Cruzeiro"
        assert finals[2019]["winner"] == "Atlético-PR"
        assert finals[2020]["winner"] == "Palmeiras"
        assert finals[2020]["aggregate"] == "Grêmio 0-1 Palmeiras"

    def test_undeterminable_finals_report_honestly(self, store):
        finals = {f["season"]: f for f in store.find_finals("Copa do Brasil")["finals"]}
        # 2015 and 2017 were level on aggregate; away-goals/order rules are
        # not in the data, so the winner must be None, not guessed.
        assert finals[2015]["winner"] is None
        assert finals[2015]["aggregate"] == "Santos 2-2 Palmeiras"
        assert finals[2017]["winner"] is None

    def test_libertadores_finals(self, store):
        finals = {f["season"]: f for f in store.find_finals("Libertadores")["finals"]}
        assert finals[2014]["winner"] == "San Lorenzo"
        assert finals[2015]["winner"] == "River Plate"
        assert finals[2017]["winner"] == "Grêmio"
        assert finals[2018]["winner"] == "River Plate"
        assert finals[2019]["winner"] == "Flamengo"
        assert finals[2020]["winner"] == "Palmeiras"

    def test_final_by_season(self, store):
        finals = store.find_finals("Libertadores", season=2019)["finals"]
        assert len(finals) == 1
        assert finals[0]["winner"] == "Flamengo"
        # The 2019 edition was decided in a single final at the Maracanã.
        assert len(finals[0]["legs"]) == 1
        assert finals[0]["aggregate"] == "Flamengo 2-1 River Plate"


class TestSeasonSummaries:
    def test_league_summary(self, store):
        s = store.season_summary("Brasileirão", 2019)
        assert s["matches"] == 380
        assert s["champion"]["team"] == "Flamengo"
        assert s["avg_goals_per_match"] > 2

    def test_cup_summary_includes_final(self, store):
        s = store.season_summary("Copa Libertadores", 2019)
        assert s["final"]["winner"] == "Flamengo"

    def test_compare_seasons(self, store):
        c = store.compare_seasons("Brasileirão", 2018, 2019)
        assert c["season_a"]["champion"] == "Palmeiras"
        assert c["season_b"]["champion"] == "Flamengo"
        assert c["season_a"]["matches"] == 380
        assert c["season_b"]["matches"] == 380


# ---------------------------------------------------------------------------
# Statistics
# ---------------------------------------------------------------------------

class TestStatistics:
    def test_goal_statistics_brasileirao(self, store):
        g = store.goal_statistics(competition="Brasileirão")
        assert g["matches"] == 8415
        assert g["avg_goals_per_match"] == 2.57
        assert g["home_win_rate_pct"] == 49.7
        assert g["highest_scoring_match"]["score"] == "4-7"

    def test_best_away_records(self, store):
        r = store.best_records(venue="away", competition="Brasileirão", season=2019, limit=5)
        top = r["ranking"][0]
        assert top["team"] == "Flamengo"
        assert top["win_rate_pct"] == 57.9

    def test_best_records_metric_validation(self, store):
        r = store.best_records(metric="nonexistent_metric")
        assert "error" in r
        assert r["allowed"]

    def test_biggest_wins(self, store):
        r = store.biggest_wins(limit=5)
        assert r["wins"][0]["margin"] >= 7

    def test_biggest_win_brasileirao(self, store):
        # Over the whole Brasileirão family (incl. novo_campeonato 2003-2011)
        # the biggest margin is 7, e.g. Bahia 0-7 Cruzeiro (2003-12-14).
        r = store.biggest_wins(competition="Brasileirão", limit=1)
        top = r["wins"][0]
        assert top["margin"] == 7
        assert top["score"] in ("0-7", "7-0")


# ---------------------------------------------------------------------------
# Players
# ---------------------------------------------------------------------------

class TestPlayers:
    def test_search_brazilians(self, store):
        r = store.search_players(nationality="Brazil", limit=10)
        assert r["total_matched"] == 827
        assert r["players"][0]["name"] == "Neymar Jr"
        assert r["players"][0]["overall"] == 92

    def test_get_player_neymar(self, store):
        r = store.get_player("Neymar")
        p = r["player"]
        assert p["name"] == "Neymar Jr"
        assert p["overall"] == 92
        assert p["position"] == "LW"
        assert p["club"] == "Paris Saint-Germain"
        assert p["nationality"] == "Brazil"

    def test_get_player_not_found_suggests(self, store):
        # Gabriel Barbosa is not in the FIFA snapshot; the lookup must fail
        # honestly and offer the closest names instead.
        r = store.get_player("Gabriel Barbosa")
        assert "error" in r
        suggestions = [s["name"] for s in r.get("suggestions", [])]
        assert any("Gabriel" in s for s in suggestions)
        assert "L. Messi" not in suggestions  # no single-char token false hits

    def test_top_players_brazil(self, store):
        r = store.top_players(nationality="Brazil", limit=5)
        assert r["players"][0]["name"] == "Neymar Jr"
        assert all(p["nationality"] == "Brazil" for p in r["players"])

    def test_search_by_club(self, store):
        r = store.search_players(club="Grêmio", limit=50)
        assert r["total_matched"] == 20
        assert all(p["club"] == "Grêmio" for p in r["players"])

    def test_search_by_club_alias(self, store):
        # The FIFA file spells the club "América FC (Minas Gerais)"; the
        # Brazilian label "América-MG" must still find those players.
        r = store.search_players(club="América-MG", limit=50)
        assert r["total_matched"] == 20
        assert all(p["club"] == "América FC (Minas Gerais)" for p in r["players"])

    def test_club_search_no_false_positives(self, store):
        # "Santos" must not also match "Santos Laguna" (a Mexican club).
        r = store.search_players(club="Santos", limit=100)
        assert r["total_matched"] > 0
        assert all(p["club"] == "Santos" for p in r["players"])

    def test_position_and_rating_filter(self, store):
        r = store.search_players(position="ST", min_overall=85, limit=50)
        assert r["total_matched"] > 0
        assert all(p["position"] == "ST" and p["overall"] >= 85 for p in r["players"])

    def test_brazilians_at_brazilian_clubs(self, store):
        r = store.players_at_brazilian_clubs(nationality="Brazil")
        assert r["total_players"] == 300
        clubs = {c["club"] for c in r["clubs"]}
        assert "Flamengo" in clubs or "Atlético-MG" in clubs


# ---------------------------------------------------------------------------
# Rivalries
# ---------------------------------------------------------------------------

class TestRivalries:
    def test_list_rivalries(self, store):
        r = store.list_rivalries()
        names = {d["name"] for d in r["rivalries"]}
        assert {"Fla-Flu", "Gre-Nal", "Derby Paulista", "Ba-Vi"} <= names

    def test_derby_matches(self, store):
        r = store.derby_matches(season=2019, competition="Brasileirão", limit=100)
        assert r["total"] == 18
        for m in r["derby_matches"]:
            assert m["rivalry"]

    def test_derby_by_name(self, store):
        r = store.derby_matches(rivalry="Fla-Flu", limit=200)
        assert r["total"] > 0
        for m in r["derby_matches"]:
            assert {m["home_team"], m["away_team"]} == {"Flamengo", "Fluminense"}


# ---------------------------------------------------------------------------
# Metadata
# ---------------------------------------------------------------------------

class TestMetadata:
    def test_list_datasets(self, store):
        r = store.list_datasets()
        assert len(r["datasets"]) == 6
        names = {d["file"] for d in r["datasets"]}
        assert "Brasileirao_Matches.csv" in names
        assert "fifa_data.csv" in names

    def test_list_competitions(self, store):
        r = store.list_competitions()
        keys = {c["key"] for c in r["competitions"]}
        assert keys == {"brasileirao", "serie_b", "serie_c", "copa_do_brasil", "libertadores"}

    def test_competition_info(self, store):
        r = store.competition_info("Copa do Brasil")
        assert r["label"] == "Copa do Brasil"
        assert 2012 in r["seasons"]

    def test_competition_info_unknown(self, store):
        with pytest.raises(QueryError):
            store.competition_info("World Cup")