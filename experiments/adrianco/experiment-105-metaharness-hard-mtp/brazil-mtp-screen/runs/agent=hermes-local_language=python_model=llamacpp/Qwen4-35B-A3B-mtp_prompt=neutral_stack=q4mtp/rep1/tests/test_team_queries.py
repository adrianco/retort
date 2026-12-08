"""BDD-style tests for team queries (TASK.md capability #2).

Scenario: Get team statistics
  Given the match data is loaded
  When I request statistics for "Palmeiras" in season "2023"
  Then I should receive wins, losses, draws, and goals
"""

import csv

from soccer_mcp import queries
from soccer_mcp.normalization import COMPETITION_BRASILEIRAO


class TestTeamRecord:
    def test_scenario_palmeiras_2023(self, store):
        # Given the match data is loaded ...
        # When I request statistics for Palmeiras in season 2023
        rec = queries.get_team_record(store, "Palmeiras", season=2023)
        # Then I should receive wins, losses, draws and goals
        overall = rec["overall"]
        assert overall["matches"] > 20
        assert overall["wins"] + overall["draws"] + overall["losses"] <= \
            overall["matches"]
        assert overall["goals_for"] >= 0 and overall["goals_against"] >= 0
        assert 0 <= overall["win_rate"] <= 100

    def test_corinthians_home_2022_matches_raw_csv(self, store):
        """Independently recompute the 2022 Brasileirão home record from
        the raw CSV and compare with the query engine."""
        path = store.data_dir / "Brasileirao_Matches.csv"
        wins = draws = losses = gf = ga = matches = 0
        with open(path, newline="", encoding="utf-8-sig") as fh:
            for row in csv.DictReader(fh):
                if row["season"] != "2022":
                    continue
                if not row["home_team"].startswith("Corinthians"):
                    continue
                matches += 1
                try:
                    hg, ag = int(row["home_goal"]), int(row["away_goal"])
                except ValueError:
                    continue  # 'NA' rows: counted, no result
                gf += hg
                ga += ag
                if hg > ag:
                    wins += 1
                elif hg < ag:
                    losses += 1
                else:
                    draws += 1
        rec = queries.get_team_record(store, "Corinthians",
                                      competition=COMPETITION_BRASILEIRAO,
                                      season=2022, venue="home")
        assert rec["overall"]["matches"] == matches
        assert rec["overall"]["wins"] == wins
        assert rec["overall"]["draws"] == draws
        assert rec["overall"]["losses"] == losses
        assert rec["overall"]["goals_for"] == gf
        assert rec["overall"]["goals_against"] == ga
        played = wins + draws + losses
        expected_rate = round(100.0 * wins / played, 1) if played else 0.0
        assert rec["overall"]["win_rate"] == expected_rate

    def test_home_away_split(self, store):
        rec = queries.get_team_record(store, "Flamengo", season=2019)
        assert rec["home"]["matches"] + rec["away"]["matches"] == \
            rec["overall"]["matches"]
        assert rec["home"]["wins"] + rec["away"]["wins"] + \
            rec["home"]["draws"] + rec["away"]["draws"] + \
            rec["home"]["losses"] + rec["away"]["losses"] <= \
            rec["overall"]["matches"]

    def test_by_competition_breakdown(self, store):
        rec = queries.get_team_record(store, "Palmeiras")
        by_comp = rec["by_competition"]
        assert COMPETITION_BRASILEIRAO in by_comp
        assert len(by_comp) >= 2  # league + at least one cup competition

    def test_by_season_breakdown(self, store):
        rec = queries.get_team_record(store, "Santos")
        assert "2015" in rec["by_season"]

    def test_venue_filter(self, store):
        rec = queries.get_team_record(store, "São Paulo", season=2023,
                                      venue="away")
        assert rec["overall"]["matches"] > 0
        # every counted fixture was away for São Paulo
        assert rec["away"]["matches"] == rec["overall"]["matches"]

    def test_unknown_result_excluded_from_record(self, store):
        rec = queries.get_team_record(store, "Chapecoense", season=2016)
        # 2016 had 'NA' rows in Brasileirao_Matches.csv
        assert rec["matches_without_result_excluded"] >= 0
        overall = rec["overall"]
        assert overall["wins"] + overall["draws"] + overall["losses"] <= \
            overall["matches"]


class TestTeamNetwork:
    def test_palmeiras_competitions(self, store):
        net = queries.team_network(store, "Palmeiras")
        comps = net["competitions"]
        assert COMPETITION_BRASILEIRAO in comps
        assert "Copa do Brasil" in comps
        assert net["total_matches"] > 100

    def test_rivals_from_graph(self, store):
        net = queries.team_network(store, "Palmeiras")
        rival_ids = {r["team_id"] for r in net["rivals"]}
        assert "corinthians" in rival_ids   # Derby Paulista
        assert "sao-paulo" in rival_ids     # Choque-Rei

    def test_flamengo_rivals(self, store):
        net = queries.team_network(store, "Flamengo")
        rival_ids = {r["team_id"] for r in net["rivals"]}
        assert {"fluminense", "vasco-da-gama"} <= rival_ids

    def test_fifa_players_in_network(self, store):
        net = queries.team_network(store, "Grêmio")
        assert net["fifa_players"]["count"] == 20
        assert net["fifa_players"]["top"][0]["overall"] >= 80