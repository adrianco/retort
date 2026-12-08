"""Tests for the query engine: matches, head-to-head, records, standings,
statistics and players."""

import pytest

from soccer_mcp.queries import (
    QueryError,
    biggest_wins,
    club_report,
    count_players,
    head_to_head,
    iter_matches,
    league_stats,
    player_details,
    search_players,
    standings,
    team_record,
    top_scorers_note,
)


class TestMatchSearch:
    def test_search_by_team(self, store):
        matches = iter_matches(store, team="Flamengo")
        assert matches
        assert all("flamengo" in m.teams for m in matches)

    def test_results_sorted_newest_first(self, store):
        matches = iter_matches(store, team="Palmeiras", season="2015")
        dates = [m.date for m in matches if m.date]
        assert dates == sorted(dates, reverse=True)

    def test_search_by_team_and_opponent(self, store):
        matches = iter_matches(store, team="Flamengo", opponent="Fluminense")
        assert matches
        assert all({"flamengo", "fluminense"} == set(m.teams) for m in matches)
        # Both venues are included.
        assert any(m.home_team == "flamengo" for m in matches)
        assert any(m.away_team == "flamengo" for m in matches)

    def test_search_by_season(self, store):
        matches = iter_matches(store, team="Palmeiras", season="2012")
        assert matches
        assert all(m.season == "2012" for m in matches)

    def test_search_by_date_range(self, store):
        matches = iter_matches(store, team="Flamengo",
                               date_from="2019-01-01", date_to="2019-12-31")
        assert matches
        assert all(m.date and m.date.year == 2019 for m in matches)

    def test_date_range_accepts_brazilian_format(self, store):
        a = iter_matches(store, team="Flamengo", date_from="01/01/2019",
                         date_to="31/12/2019")
        b = iter_matches(store, team="Flamengo", date_from="2019-01-01",
                         date_to="2019-12-31")
        assert len(a) == len(b)

    def test_search_by_competition(self, store):
        cup = iter_matches(store, competition="copa_do_brasil")
        assert cup
        assert all(m.competition == "copa_do_brasil" for m in cup)
        lib = iter_matches(store, competition="libertadores")
        assert lib
        assert all(m.competition == "libertadores" for m in lib)
        assert any(m.stage for m in lib)

    def test_search_by_round_and_stage(self, store):
        finals = iter_matches(store, competition="libertadores", stage="final")
        assert finals
        assert all(m.stage == "final" for m in finals)
        # 2019 final: Flamengo beat River Plate (real-world fact in the data).
        assert any(m.season == "2019" and m.home_team == "flamengo" for m in finals)
        cup_r8 = iter_matches(store, competition="copa_do_brasil", round="8")
        assert cup_r8
        assert all(m.round == "8" for m in cup_r8)

    def test_venue_filter(self, store):
        home = iter_matches(store, team="Palmeiras", season="2012", venue="home")
        assert home
        assert all(m.home_team == "palmeiras" for m in home)
        away = iter_matches(store, team="Palmeiras", season="2012", venue="away")
        assert all(m.away_team == "palmeiras" for m in away)

    def test_extended_dataset_opt_in(self, store):
        native = iter_matches(store, team="Palmeiras", season="2023")
        assert native == []  # native files end at 2022
        extended = iter_matches(store, team="Palmeiras", season="2023",
                                include_extended=True)
        assert extended
        assert all(m.source == "br_football" for m in extended)

    def test_unknown_team_raises(self, store):
        with pytest.raises(QueryError):
            iter_matches(store, team="Atléticofcxyz")

    def test_invalid_competition_raises(self, store):
        with pytest.raises(QueryError):
            iter_matches(store, competition="world_cup")

    def test_invalid_date_raises(self, store):
        with pytest.raises(QueryError):
            iter_matches(store, date_from="yesterday")

    def test_venue_without_team_raises(self, store):
        with pytest.raises(QueryError):
            iter_matches(store, venue="home")


class TestHeadToHead:
    def test_flamengo_fluminense(self, store):
        h2h = head_to_head(store, "Flamengo", "Fluminense")
        # 22 meetings in Brasileirao_Matches (2012-2022) + 18 in the
        # historical file (<=2011), deduplicated.
        assert h2h["total_matches"] == 40
        assert h2h["team_a_wins"] + h2h["team_b_wins"] + h2h["draws"] == 40
        assert h2h["team_a_wins"] == 17
        assert h2h["team_b_wins"] == 14
        assert h2h["draws"] == 9

    def test_totals_match_listed_matches(self, store):
        h2h = head_to_head(store, "Palmeiras", "Santos", limit=5)
        assert h2h["total_matches"] >= 5
        assert len(h2h["matches"]) == 5
        assert h2h["truncated"] is True
        assert h2h["team_a_wins"] + h2h["team_b_wins"] + h2h["draws"] \
            + h2h["unknown_score_matches"] == h2h["total_matches"]

    def test_symmetry(self, store):
        ab = head_to_head(store, "Corinthians", "São Paulo")
        ba = head_to_head(store, "São Paulo", "Corinthians")
        assert ab["total_matches"] == ba["total_matches"]
        assert ab["team_a_wins"] == ba["team_b_wins"]
        assert ab["draws"] == ba["draws"]

    def test_matches_carry_required_fields(self, store):
        h2h = head_to_head(store, "Grêmio", "Internacional")
        for m in h2h["matches"]:
            assert m["date"] and m["score"] and m["competition"]
            assert m["home_team"] and m["away_team"]

    def test_same_team_raises(self, store):
        with pytest.raises(QueryError):
            head_to_head(store, "Flamengo", "FLAMENGO-RJ")

    def test_unknown_team_raises(self, store):
        with pytest.raises(QueryError):
            head_to_head(store, "Flamengo", "No Such Team FC")


class TestTeamRecord:
    def test_palmeiras_2012(self, store):
        rec = team_record(store, "Palmeiras", season="2012", competition="brasileirao")
        o = rec["overall"]
        assert o["matches"] == 38
        assert o["wins"] + o["draws"] + o["losses"] == o["matches"]
        assert rec["played"] == o["matches"]
        assert 0 <= rec["win_rate"] <= 1
        # Home + away buckets sum to the overall record.
        assert rec["home"]["matches"] + rec["away"]["matches"] == o["matches"]
        assert rec["home"]["wins"] + rec["away"]["wins"] == o["wins"]

    def test_corinthians_2022_home(self, store):
        # Spec example: "What is Corinthians' home record in 2022?"
        rec = team_record(store, "Corinthians", season="2022",
                          competition="brasileirao", venue="home")
        o = rec["overall"]
        assert o["matches"] == 19  # 20-team league, home legs only
        assert rec["home"]["matches"] == o["matches"]  # venue filter applied
        assert o["wins"] + o["draws"] + o["losses"] + o["unknown_score"] == 19

    def test_team_name_variants_agree(self, store):
        a = team_record(store, "Palmeiras-SP", season="2012")
        b = team_record(store, "palmeiras", season="2012")
        c = team_record(store, "SE Palmeiras", season="2012")
        assert a["overall"] == b["overall"] == c["overall"]

    def test_by_season_breakdown(self, store):
        rec = team_record(store, "Santos")
        assert len(rec["by_season"]) > 5
        for season, bucket in rec["by_season"].items():
            assert bucket["wins"] + bucket["draws"] + bucket["losses"] <= bucket["matches"]

    def test_empty_result_for_unknown_filter(self, store):
        rec = team_record(store, "Flamengo", season="1990")
        assert rec["overall"]["matches"] == 0
        assert rec["win_rate"] is None

    def test_missing_team_raises(self, store):
        with pytest.raises(QueryError):
            team_record(store, "")


class TestStandings:
    def test_2019_champion(self, store):
        table = standings(store, "2019")
        assert table["champion"] == "Flamengo"
        top = table["teams"][0]
        assert top["points"] == 90
        assert (top["wins"], top["draws"], top["losses"]) == (28, 6, 4)
        assert top["played"] == 38

    def test_2019_order_matches_spec_example(self, store):
        # Spec: 1. Flamengo 90 pts; 2. Santos 74 (22W); 3. Palmeiras 74 (21W)
        table = standings(store, "2019")
        positions = {e["team"]: e["position"] for e in table["teams"]}
        assert positions["Flamengo"] == 1
        assert positions["Santos"] == 2
        assert positions["Palmeiras"] == 3
        assert table["teams"][1]["wins"] == 22
        assert table["teams"][2]["wins"] == 21

    def test_table_is_sorted_and_consistent(self, store):
        table = standings(store, "2015")
        rows = table["teams"]
        assert len(rows) == 20
        for a, b in zip(rows, rows[1:]):
            assert (a["points"], a["wins"], a["goal_difference"], a["goals_for"]) >= \
                   (b["points"], b["wins"], b["goal_difference"], b["goals_for"])
        for e in rows:
            assert e["played"] == e["wins"] + e["draws"] + e["losses"]
            assert e["points"] == 3 * e["wins"] + e["draws"]
            assert e["goal_difference"] == e["goals_for"] - e["goals_against"]
            assert e["position"] == rows.index(e) + 1

    def test_historical_season_2005(self, store):
        table = standings(store, "2005")
        assert table["teams"]
        assert table["champion"]
        assert table["matches_included"] > 300

    def test_2023_falls_back_to_extended(self, store):
        table = standings(store, "2023")
        assert "extended" in table["source"]
        assert len(table["teams"]) == 20
        assert table["champion"]

    def test_relegation_zone_inferred(self, store):
        table = standings(store, "2020")
        zone = table["relegation_zone"]
        assert zone is not None
        assert zone["positions"] == [17, 18, 19, 20]
        bottom = [e["team"] for e in table["teams"]][-4:]
        assert zone["teams"] == bottom
        assert "inferred" in zone["note"].lower()

    def test_unknown_season_empty(self, store):
        table = standings(store, "1999")
        assert table["teams"] == []
        assert table["champion"] is None

    def test_missing_season_raises(self, store):
        with pytest.raises(QueryError):
            standings(store, "")


class TestLeagueStats:
    def test_brasileirao_aggregates(self, store):
        stats = league_stats(store, competition="brasileirao")
        assert stats["matches"] > 8000
        assert 2.0 <= stats["average_goals_per_match"] <= 3.0
        assert 0.3 <= stats["home_win_rate"] <= 0.6
        assert stats["home_wins"] + stats["draws"] + stats["away_wins"] \
            == stats["matches_counted"]
        assert stats["highest_scoring_match"] is not None

    def test_season_filter(self, store):
        stats = league_stats(store, competition="libertadores", season="2019")
        assert stats["matches"] > 0
        assert stats["season"] == "2019"

    def test_top_scorers_not_inferable(self):
        assert "cannot" in top_scorers_note().lower()


class TestBiggestWins:
    def test_ranked_by_margin(self, store):
        wins = biggest_wins(store, limit=10)
        assert len(wins) == 10
        margins = [abs(w["home_goals"] - w["away_goals"]) for w in wins]
        assert margins == sorted(margins, reverse=True)
        assert margins[0] >= 7

    def test_competition_filter(self, store):
        wins = biggest_wins(store, competition="libertadores", limit=5)
        assert all(w["competition"] == "libertadores" for w in wins)

    def test_limit_respected(self, store):
        assert len(biggest_wins(store, limit=3)) == 3


class TestPlayers:
    def test_all_brazilian_players(self, store):
        players = search_players(store, nationality="Brazil", limit=2000)
        assert len(players) == 827
        assert all(p["nationality"] == "Brazil" for p in players)

    def test_top_brazilian(self, store):
        players = search_players(store, nationality="Brazil", min_overall=90)
        assert players
        assert players[0]["name"] == "Neymar Jr"
        assert players[0]["overall"] == 92

    def test_name_search(self, store):
        players = search_players(store, name="neymar")
        assert players
        assert players[0]["name"] == "Neymar Jr"

    def test_club_filter(self, store):
        players = search_players(store, club="Santos", limit=100)
        assert players
        assert all("santos" in p["club"].lower() for p in players)

    def test_position_filter(self, store):
        players = search_players(store, nationality="Brazil", position="GK", limit=100)
        assert players
        assert all(p["position"] == "GK" for p in players)

    def test_sort_by_name(self, store):
        from soccer_mcp.normalize import strip_accents

        players = search_players(store, nationality="Brazil", sort_by="name", limit=50)
        # Sorting is accent-insensitive, so compare on normalized names.
        names = [strip_accents(p["name"]).lower() for p in players]
        assert names == sorted(names)

    def test_invalid_sort_raises(self, store):
        with pytest.raises(QueryError):
            search_players(store, sort_by="charisma")

    def test_count_players(self, store):
        assert count_players(store, nationality="Brazil") == 827

    def test_player_details(self, store):
        details = player_details(store, "Neymar Jr")
        assert details is not None
        assert details["overall"] == 92
        assert details["club"] == "Paris Saint-Germain"
        assert details["position"] == "LW"
        assert details.get("club_match_context") is None  # PSG not in match data

    def test_player_details_cross_file_context(self, store):
        # A Santos player: the club also appears in the match datasets.
        players = search_players(store, club="Santos", sort_by="overall", limit=1)
        name = players[0]["name"]
        details = player_details(store, name)
        assert details is not None
        ctx = details["club_match_context"]
        assert ctx is not None
        assert ctx["team"] == "Santos"
        assert ctx["matches"] > 0

    def test_player_details_unknown(self, store):
        assert player_details(store, "Zzzyxcvqw Notarealplayer") is None

    def test_player_details_gabriel_barbosa_graceful(self, store):
        # Not in FIFA 19 (Flamengo was unlicensed); must not crash.
        assert player_details(store, "Gabriel Barbosa") is None


class TestClubReport:
    def test_santos(self, store):
        report = club_report(store, "Santos")
        assert report["team"]["name"] == "Santos"
        assert report["record"]["overall"]["matches"] > 500
        assert "brasileirao" in report["competitions"]
        assert report["fifa_players"]["count"] == 20
        assert report["fifa_players"]["top"]
        assert report["known_name_variants"]

    def test_flamengo_no_fifa_players(self, store):
        report = club_report(store, "Flamengo")
        assert report["record"]["overall"]["matches"] > 100
        assert report["fifa_players"]["count"] == 0
        assert report["fifa_players"]["note"]  # explains the licensing gap

    def test_unknown_team_raises(self, store):
        with pytest.raises(QueryError):
            club_report(store, "Nothing FC")