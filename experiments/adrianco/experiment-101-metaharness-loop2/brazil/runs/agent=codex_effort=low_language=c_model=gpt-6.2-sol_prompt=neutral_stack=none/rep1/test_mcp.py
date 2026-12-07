"""Behavior tests against the C server and the bundled datasets over MCP stdio."""
import csv
import json
import subprocess
import time
import unittest
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parent
DATA = ROOT / "data" / "kaggle"


class SoccerMCP(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.server = subprocess.Popen(
            [ROOT / "brazilian-soccer-mcp", DATA],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
            encoding="utf-8",
        )
        cls.addClassCleanup(cls.close_server)
        cls.request_id = 0
        started = cls.rpc("initialize", {
            "protocolVersion": "2025-11-25",
            "capabilities": {},
            "clientInfo": {"name": "soccer-test", "version": "1"},
        })
        assert started["result"]["protocolVersion"] == "2025-11-25", started
        cls.send({"jsonrpc": "2.0", "method": "notifications/initialized"})

    @classmethod
    def close_server(cls):
        cls.server.stdin.close()
        try:
            cls.server.wait(timeout=5)
        except subprocess.TimeoutExpired:
            cls.server.kill()
            cls.server.wait()
            raise
        finally:
            cls.server.stdout.close()
            stderr = cls.server.stderr.read()
            cls.server.stderr.close()
        if cls.server.returncode or stderr:
            raise AssertionError(f"Server exit {cls.server.returncode}: {stderr}")

    @classmethod
    def send(cls, message):
        cls.server.stdin.write(json.dumps(message, ensure_ascii=False) + "\n")
        cls.server.stdin.flush()

    @classmethod
    def rpc(cls, method, params=None):
        cls.request_id += 1
        cls.send({"jsonrpc": "2.0", "id": cls.request_id, "method": method, "params": params or {}})
        response = json.loads(cls.server.stdout.readline())
        assert response["id"] == cls.request_id, response
        assert response["jsonrpc"] == "2.0", response
        return response

    def tool(self, tool_name, **arguments):
        response = self.rpc("tools/call", {"name": tool_name, "arguments": arguments})
        result = response["result"]
        self.assertFalse(result["isError"], result)
        return json.loads(result["content"][0]["text"])

    def test_protocol_discovers_tools_and_handles_errors(self):
        tools = self.rpc("tools/list")["result"]["tools"]
        self.assertEqual({t["name"] for t in tools}, {
            "find_matches", "team_stats", "standings", "competition_stats",
            "find_players", "team_profile", "data_sources",
        })
        self.assertTrue(all(t["inputSchema"]["type"] == "object" for t in tools))
        self.assertEqual(self.rpc("ping")["result"], {})
        self.assertEqual(self.rpc("does/not/exist")["error"]["code"], -32601)
        self.server.stdin.write("bad json\n")
        self.server.stdin.flush()
        self.assertEqual(json.loads(self.server.stdout.readline())["error"]["code"], -32700)

    def test_all_six_csvs_are_queryable(self):
        counts = {row["source"]: row["rows"] for row in self.tool("data_sources")}
        self.assertEqual(counts, {
            "Brasileirao_Matches.csv": 4180, "Brazilian_Cup_Matches.csv": 1337,
            "Libertadores_Matches.csv": 1255, "BR-Football-Dataset.csv": 10296,
            "novo_campeonato_brasileiro.csv": 6886, "fifa_data.csv": 18207,
        })
        for filename, count in counts.items():
            if filename != "fifa_data.csv":
                with self.subTest(filename=filename):
                    result = self.tool("find_matches", source=filename, limit=1)
                    self.assertEqual(result["total"], count)
                    self.assertEqual(result["rows"][0]["source"], filename)
        self.assertEqual(self.tool("find_players", limit=1)["source"], "fifa_data.csv")

    def test_fla_flu_match_history(self):
        result = self.tool("find_matches", team="Flamengo-RJ", opponent="Fluminense", limit=100)
        self.assertGreater(result["total"], 20)
        dates = [row["date"] for row in result["rows"]]
        self.assertEqual(dates, sorted(dates, reverse=True))
        for row in result["rows"]:
            self.assertEqual({row["home_key"], row["away_key"]}, {"flamengo", "fluminense"})
            self.assertIsInstance(row["home_goals"], int)
            self.assertIsInstance(row["away_goals"], int)
            self.assertTrue(row["competition"])

    def test_latest_flamengo_corinthians_score(self):
        row, = self.tool("find_matches", team="Flamengo", opponent="Corinthians", limit=1)["rows"]
        self.assertEqual((row["date"], row["home_goals"], row["away_goals"]),
                         ("2023-10-08", 1, 1))

    def test_palmeiras_2023_schedule_and_pagination(self):
        criteria = dict(team="Palmeiras-SP", season=2023, competition="Brasileirão", limit=4)
        first = self.tool("find_matches", **criteria)
        second = self.tool("find_matches", offset=first["next_offset"], **criteria)
        self.assertEqual(first["total"], 37)
        self.assertEqual(second["offset"], 4)
        self.assertNotEqual(first["rows"][-1]["date"], second["rows"][0]["date"])
        self.assertTrue(all(row["season"] == 2023 for row in second["rows"]))

    def test_date_range_and_accents(self):
        filters = dict(competition="Copa do Brasil", start_date="17/09/2023", end_date="2023-09-24")
        rows = self.tool("find_matches", team="São Paulo FC", **filters)["rows"]
        self.assertEqual(rows, self.tool("find_matches", team="Sao Paulo-SP", **filters)["rows"])
        self.assertEqual(len(rows), 2)
        self.assertEqual(rows[0]["date"], "2023-09-24")
        self.assertEqual(rows[0]["total_corners"], 6)
        self.assertEqual(rows[0]["home_shots"], 8)

    def test_every_copa_do_brasil_final_in_the_data(self):
        rows = self.tool("find_matches", competition="Copa do Brasil", stage="finals", limit=50)["rows"]
        self.assertEqual(Counter(row["season"] for row in rows),
                         {season: 2 for season in range(2012, 2024)})
        self.assertTrue(all(row["date"].startswith("2021") for row in rows if row["season"] == 2020))

    def test_libertadores_2018_knockout_bracket(self):
        criteria = dict(competition="Libertadores", season=2018, sort="stage", limit=150)
        rows = self.tool("find_matches", **criteria)["rows"]
        self.assertEqual(Counter(row["stage"] for row in rows), {
            "group stage": 96, "round of 16": 16, "quarterfinals": 8, "semifinals": 4, "final": 2,
        })
        final = rows[-1]
        self.assertEqual((final["home_key"], final["away_key"]), ("river plate", "boca juniors"))
        self.assertEqual((final["home_goals"], final["away_goals"]), (3, 1))

    def test_historical_match_has_score_date_and_stadium(self):
        row, = self.tool("find_matches", source="novo_campeonato_brasileiro.csv",
                         team="Guarani", opponent="Vasco da Gama", start_date="29/03/2003",
                         end_date="2003-03-29", venue="home")["rows"]
        self.assertEqual((row["date"], row["home_goals"], row["away_goals"], row["stadium"]),
                         ("2003-03-29", 4, 2, "Brinco de Ouro"))

    def test_derbies_include_fla_flu_but_exclude_other_flamengo_matches(self):
        rows = self.tool("find_matches", team="Flamengo", season=2023, derby=True, limit=100)["rows"]
        self.assertIn("fluminense", {row["home_key"] for row in rows})
        self.assertTrue(all({row["home_key"], row["away_key"]} <=
                            {"flamengo", "fluminense", "botafogo", "vasco"} for row in rows))

    def test_biggest_victories_are_ranked_by_margin(self):
        rows = self.tool("find_matches", sort="margin", limit=10)["rows"]
        margins = [row["margin"] for row in rows]
        self.assertEqual(margins, sorted(margins, reverse=True))
        self.assertGreaterEqual(margins[0], 8)
        self.assertTrue(all(r["margin"] == abs(r["home_goals"] - r["away_goals"]) for r in rows))

    def test_unplayed_fixture_keeps_null_goals(self):
        row, = self.tool("find_matches", competition="Serie A", team="Chapecoense",
                         opponent="Atlético-MG", venue="home", season=2016)["rows"]
        self.assertIsNone(row["home_goals"])
        self.assertIsNone(row["away_goals"])

    def test_corinthians_home_record_and_formal_name_alias(self):
        row, = self.tool("team_stats", team="Sport Club Corinthians Paulista",
                         season=2022, venue="home", competition="Serie A")["rows"]
        self.assertEqual(tuple(row[key] for key in (
            "played", "wins", "draws", "losses", "goals_for", "goals_against")),
            (19, 12, 4, 3, 24, 11))
        self.assertAlmostEqual(row["win_rate"], 100 * 12 / 19, places=2)

    def test_palmeiras_santos_head_to_head_is_reciprocal(self):
        one, = self.tool("team_stats", team="Palmeiras", opponent="Santos FC")["rows"]
        two, = self.tool("team_stats", team="Santos", opponent="SE Palmeiras")["rows"]
        self.assertEqual(one["played"], two["played"])
        self.assertEqual((one["wins"], one["draws"], one["losses"]),
                         (two["losses"], two["draws"], two["wins"]))
        self.assertEqual(one["goals_for"], two["goals_against"])

    def test_competitions_palmeiras_has_played_in(self):
        rows = self.tool("team_stats", team="Palmeiras", group_by="competition")["rows"]
        self.assertTrue({"Brasileirão Série A", "Copa do Brasil", "Copa Libertadores"} <=
                        {row["competition"] for row in rows})

    def test_most_goals_in_2023_serie_a(self):
        row, = self.tool("team_stats", season=2023, competition="Serie A",
                         sort="goals_for", limit=1)["rows"]
        self.assertEqual((row["team"], row["goals_for"]), ("gremio", 63))

    def test_best_home_and_away_records(self):
        for venue in ("home", "away"):
            with self.subTest(venue=venue):
                rows = self.tool("team_stats", competition="Serie A", season=2019,
                                 venue=venue, sort="win_rate", min_matches=19)["rows"]
                self.assertEqual(len(rows), 20)
                self.assertTrue(all(row["played"] == 19 for row in rows))
                rates = [row["win_rate"] for row in rows]
                self.assertEqual(rates, sorted(rates, reverse=True))

    def test_2019_champion_and_unduplicated_standings(self):
        table = self.tool("standings", season=2019)
        self.assertTrue(table["coverage"]["full_double_round_robin"])
        self.assertEqual(table["coverage"]["fixture_count"], 380)
        self.assertEqual(len(table["rows"]), 20)
        self.assertTrue(all(row["played"] == 38 for row in table["rows"]))
        winner = table["rows"][0]
        self.assertEqual(tuple(winner[key] for key in ("team", "points", "wins", "draws", "losses")),
                         ("flamengo", 90, 28, 6, 4))

    def test_2020_relegation_and_incomplete_2023_standings(self):
        table = self.tool("standings", season=2020, offset=16)
        self.assertTrue(table["coverage"]["four_relegation_places"])
        self.assertEqual([row["team"] for row in table["rows"]],
                         ["vasco", "goias", "coritiba", "botafogo"])
        partial = self.tool("standings", season=2023)
        self.assertFalse(partial["coverage"]["full_double_round_robin"])
        self.assertEqual(partial["coverage"]["played"], 377)
        self.assertNotIn("position_note", partial["rows"][0])

    def test_league_goal_average_matches_original_scores(self):
        with (DATA / "Brasileirao_Matches.csv").open(encoding="utf-8") as file:
            rows = [row for row in csv.DictReader(file) if row["season"] == "2019"]
        goals = sum(int(row["home_goal"]) + int(row["away_goal"]) for row in rows)
        summary, = self.tool("competition_stats", competition="Brasileirão", season=2019)["rows"]
        self.assertEqual((summary["played"], summary["goals"]), (len(rows), goals))
        self.assertAlmostEqual(summary["goals_per_match"], goals / len(rows), places=3)
        self.assertEqual(summary["played"], sum(summary[k] for k in ("home_wins", "draws", "away_wins")))

    def test_compares_two_seasons(self):
        rows = self.tool("competition_stats", competition="Serie A", season=2018,
                         end_season=2019, group_by="season")["rows"]
        self.assertEqual([row["season"] for row in rows], [2018, 2019])
        self.assertTrue(all(row["played"] == 380 for row in rows))
        self.assertNotEqual(rows[0]["goals"], rows[1]["goals"])

    def test_top_scorers_response_explains_dataset_coverage(self):
        result = self.tool("competition_stats", competition="Brasileirão", metric="top_scorers")
        self.assertFalse(result["available"])
        self.assertIn("scorers", result["reason"])

    def test_player_by_name_returns_ratings_physical_attributes_and_skills(self):
        player, = self.tool("find_players", name="Neymar Jr")["rows"]
        self.assertEqual((player["ID"], player["Name"], player["Nationality"], player["Overall"]),
                         (190871, "Neymar Jr", "Brazil", 92))
        self.assertEqual(player["Club"], "Paris Saint-Germain")
        self.assertTrue(all(player[key] for key in ("Height", "Weight", "Dribbling", "Finishing")))
        self.assertEqual(self.tool("find_players", name="Gabriel Barbosa")["rows"], [])

    def test_brazilian_players_are_ranked_and_paginated(self):
        first = self.tool("find_players", nationality="Brazilian", limit=3)
        second = self.tool("find_players", nationality="Brazil", offset=first["next_offset"], limit=3)
        rows = first["rows"] + second["rows"]
        self.assertEqual(rows[0]["Name"], "Neymar Jr")
        self.assertEqual(len({row["ID"] for row in rows}), 6)
        self.assertTrue(all(row["Nationality"] == "Brazil" for row in rows))
        self.assertEqual([r["Overall"] for r in rows], sorted((r["Overall"] for r in rows), reverse=True))

    def test_club_position_and_brazilian_club_counts(self):
        forwards = self.tool("find_players", club="Santos FC", position="forwards")["rows"]
        self.assertTrue(forwards)
        self.assertTrue(all(row["Club"] == "Santos" for row in forwards))
        self.assertTrue(all(row["Position"] in {"ST", "CF", "LF", "RF", "LS", "RS", "LW", "RW"}
                            for row in forwards))
        clubs = self.tool("find_players", nationality="Brazil", brazilian_club=True, group_by="club")["rows"]
        santos, = [row for row in clubs if row["club"] == "santos"]
        self.assertEqual(santos["players"], 20)
        self.assertGreater(santos["average_overall"], 0)
        self.assertEqual(self.tool("find_players", club="Flamengo")["rows"], [])

    def test_team_profile_joins_match_and_player_data(self):
        profile = self.tool("team_profile", team="Santos Futebol Clube", season=2019, limit=2)
        self.assertEqual(profile["team"], "santos")
        self.assertTrue(any(row["played"] == 38 for row in profile["competition_records"]["rows"]))
        self.assertEqual(len(profile["fifa_roster"]["rows"]), 2)
        self.assertTrue(all(row["Club"] == "Santos" for row in profile["fifa_roster"]["rows"]))

    def test_validation_rejects_invalid_filters(self):
        for arguments in ({"start_date": "2023-02-29"}, {"limit": 0}, {"venue": "sideways"},
                          {"source": "missing.csv"}, {"season": 2.5}, {"bogus": True}):
            with self.subTest(arguments=arguments):
                reply = self.rpc("tools/call", {"name": "find_matches", "arguments": arguments})
                self.assertTrue(reply["result"]["isError"])

    def test_queries_meet_latency_targets(self):
        started = time.monotonic()
        self.tool("find_matches", team="Flamengo", opponent="Corinthians", limit=1)
        self.assertLess(time.monotonic() - started, 2)
        started = time.monotonic()
        self.tool("team_stats", sort="win_rate", min_matches=20, venue="away")
        self.assertLess(time.monotonic() - started, 5)


if __name__ == "__main__":
    unittest.main(verbosity=2)
