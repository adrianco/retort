"""Behavior scenarios exercised through the public MCP stdio transport."""

import csv
import json
from pathlib import Path
import select
import subprocess
import time
import unittest

ROOT = Path(__file__).resolve().parent


class SoccerScenarios(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        # Given the server has loaded all supplied datasets.
        cls.server = subprocess.Popen(
            [str(ROOT / "soccer-mcp"), str(ROOT / "data/kaggle")],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, cwd=ROOT,
        )
        cls.addClassCleanup(cls.stop_server)
        cls.sequence = 0
        cls.initialize = cls.request("initialize", {"protocolVersion": "2025-06-18"})
        cls.send({"jsonrpc": "2.0", "method": "notifications/initialized"})

    @classmethod
    def stop_server(cls):
        cls.server.stdin.close()
        try:
            cls.server.wait(timeout=5)
        finally:
            if cls.server.poll() is None:
                cls.server.kill()
                cls.server.wait()
            cls.server.stdout.close()

    @classmethod
    def send(cls, message):
        cls.server.stdin.write(json.dumps(message).encode() + b"\n")
        cls.server.stdin.flush()

    @classmethod
    def receive(cls, timeout):
        if not select.select([cls.server.stdout], [], [], timeout)[0]:
            raise AssertionError("MCP response exceeded the scenario time limit")
        return json.loads(cls.server.stdout.readline())

    @classmethod
    def request(cls, method, params=None, timeout=2):
        cls.sequence += 1
        cls.send({"jsonrpc": "2.0", "id": cls.sequence, "method": method, "params": params})
        response = cls.receive(timeout)
        if response["id"] != cls.sequence or response["jsonrpc"] != "2.0":
            raise AssertionError(response)
        return response

    def call(self, tool, *, aggregate=False, **args):
        timeout = 5 if aggregate else 2
        start = time.monotonic()
        response = self.request("tools/call", {"name": tool, "arguments": args}, timeout)
        self.assertLess(time.monotonic() - start, timeout)
        result = response["result"]
        self.assertFalse(result.get("isError"), result)
        self.assertEqual(json.loads(result["content"][0]["text"]), result["structuredContent"])
        return result["structuredContent"]

    def test_client_initializes_and_discovers_tools(self):
        self.assertEqual(self.initialize["result"]["protocolVersion"], "2025-06-18")
        self.assertIn("tools", self.initialize["result"]["capabilities"])
        tools = self.request("tools/list")["result"]["tools"]
        self.assertEqual(len(tools), 8)
        self.assertTrue(all(t["inputSchema"]["type"] == "object" for t in tools))
        self.assertEqual(self.request("ping")["result"], {})

    def test_csv_coverage_and_individual_source_queries(self):
        counts = self.call("data_coverage")
        self.assertIn("cannot be inferred", counts["scorer_coverage"])
        self.assertEqual({r["source"]: r["rows"] for r in counts["sources"]}, {
            "Brasileirao_Matches.csv": 4180, "Brazilian_Cup_Matches.csv": 1337,
            "Libertadores_Matches.csv": 1255, "BR-Football-Dataset.csv": 10296,
            "novo_campeonato_brasileiro.csv": 6886, "fifa_data.csv": 18207,
        })
        for item in counts["sources"]:
            source = item["source"]
            if source == "fifa_data.csv":
                continue
            with self.subTest(source=source):
                row, = self.call("search_matches", source=source, limit=1)["matches"]
                self.assertEqual((row["source"], row["total"]), (source, item["rows"]))
                self.assertIsNotNone(row["date"])
                if source == "novo_campeonato_brasileiro.csv":
                    self.assertTrue(row["stadium"])
                if source == "BR-Football-Dataset.csv":
                    self.assertIsInstance(row["total_corners"], int)

    def test_fla_flu_matches_and_latest_flamengo_corinthians_score(self):
        rows = self.call("search_matches", team="Flamengo-RJ", opponent="Fluminense")["matches"]
        self.assertGreater(len(rows), 2)
        for row in rows:
            self.assertIn("Flamengo", row["home"] + row["away"])
            self.assertIn("Fluminense", row["home"] + row["away"])
            self.assertRegex(row["date"], r"^\d{4}-\d{2}-\d{2}$")
            self.assertTrue(row["competition"])
            self.assertIsInstance(row["home_goals"], int)
            self.assertIsInstance(row["away_goals"], int)
        latest, = self.call("search_matches", team="Flamengo", opponent="Corinthians", limit=1)["matches"]
        self.assertEqual(latest["date"], "2023-10-08")
        self.assertEqual((latest["home_goals"], latest["away_goals"]), (1, 1))

    def test_palmeiras_matches_have_pages_and_venue_filters(self):
        args = dict(team="Sociedade Esportiva Palmeiras", season=2023, competition="Serie A", side="away", limit=2)
        rows = self.call("search_matches", **args)["matches"]
        next_rows = self.call("search_matches", **args, offset=2)["matches"]
        self.assertEqual(len(next_rows), 2)
        self.assertGreater(rows[0]["total"], 15)
        self.assertTrue(all(r["away"] == "Palmeiras" for r in rows + next_rows))
        self.assertGreater(rows[-1]["date"], next_rows[0]["date"])

    def test_date_formats_and_state_distinctions(self):
        rows = self.call("search_matches", team="Grêmio-RS", **{
            "from": "29/03/2003", "to": "2003-03-29",
        })["matches"]
        self.assertEqual(rows[0]["date"], "2003-03-29")
        self.assertEqual((rows[0]["home_goals"], rows[0]["away_goals"]), (2, 0))
        rows = self.call("search_matches", team="Santos-AP", source="Brazilian_Cup_Matches.csv")["matches"]
        self.assertTrue(rows)
        self.assertTrue(all("Santos - AP" in (r["home"], r["away"]) for r in rows))
        rows = self.call("search_matches", team="Sa\u0303o Paulo FC", season=2023, limit=1)["matches"]
        self.assertIn("Sao Paulo", (rows[0]["home"], rows[0]["away"]))

    def test_cup_finals_libertadores_bracket_and_derbies(self):
        finals = self.call("search_matches", competition="Copa do Brasil", stage="finals", limit=100)["matches"]
        self.assertEqual(len(finals), 24)
        self.assertEqual({r["season"] for r in finals}, set(range(2012, 2024)))
        bracket = self.call("search_matches", competition="Copa Libertadores", season=2018,
                            stage="knockout", sort="earliest", limit=50)["matches"]
        self.assertEqual(len(bracket), 30)
        self.assertEqual(bracket[0]["stage"], "round of 16")
        self.assertEqual(bracket[-1]["stage"], "final")
        self.assertEqual((bracket[-1]["home"], bracket[-1]["away"]), ("River Plate", "Boca Juniors"))
        derby = self.call("search_matches", team="Flamengo", derby=True, season=2023)["matches"]
        ordinary = self.call("search_matches", team="Flamengo", derby=False, season=2023)["matches"]
        self.assertTrue(derby and ordinary)
        self.assertTrue(all({"Flamengo", r["home"], r["away"]} &
                            {"Fluminense", "Vasco Da Gama RJ", "Botafogo RJ"} for r in derby))
        self.assertFalse({(r["date"], r["home"], r["away"]) for r in derby} &
                         {(r["date"], r["home"], r["away"]) for r in ordinary})

    def test_team_records_trends_and_head_to_head(self):
        home, = self.call("team_stats", team="Sport Club Corinthians Paulista", season=2022,
                          side="home", competition="Brasileirão")["team_stats"]
        self.assertEqual([home[k] for k in ("matches", "wins", "draws", "losses", "goals_for", "goals_against")],
                         [19, 12, 4, 3, 24, 11])
        matchup = dict(team="Palmeiras", opponent="Santos", season=2022)
        pal, = self.call("team_stats", **matchup)["team_stats"]
        san, = self.call("team_stats", team="Santos", opponent="Palmeiras", season=2022)["team_stats"]
        self.assertEqual(pal["matches"], 2)
        self.assertEqual((pal["wins"], pal["goals_for"]), (san["losses"], san["goals_against"]))
        groups = self.call("team_stats", team="Palmeiras", season=2019, group_by="competition")["team_stats"]
        self.assertEqual({g["category"] for g in groups}, {"brasileirao", "copa do brasil", "libertadores"})
        trend = self.call("team_stats", team="Palmeiras", group_by="season")["team_stats"]
        self.assertGreater(len(trend), 10)
        venues = self.call("team_stats", team="Palmeiras", season=2023, group_by="venue")["team_stats"]
        self.assertEqual({v["category"] for v in venues}, {"home", "away"})

    def test_player_lookups_attributes_positions_and_missing_rosters(self):
        neymar, = self.call("search_players", name="Neymar Jr")["players"]
        self.assertEqual((neymar["overall"], neymar["attributes"]["Club"]), (92, "Paris Saint-Germain"))
        self.assertIsInstance(neymar["attributes"]["Finishing"], int)
        self.assertIsInstance(neymar["attributes"]["Height"], str)
        self.assertEqual(self.call("search_players", id=neymar["id"])["players"], [neymar])
        brazil = self.call("search_players", nationality="Brazilian", limit=5)["players"]
        self.assertEqual([p["attributes"]["Nationality"] for p in brazil], ["Brazil"] * 5)
        self.assertEqual(brazil[0]["id"], neymar["id"])
        forwards = self.call("search_players", club="Grêmio", position="forwards")["players"]
        self.assertTrue(forwards)
        self.assertTrue(all(p["attributes"]["Position"] in {"ST","CF","LF","RF","LW","RW","LS","RS"} for p in forwards))
        for args in ({"club": "Flamengo"}, {"name": "Gabriel Barbosa"}, {"club": "São Paulo FC", "position":"forward"}):
            with self.subTest(args=args):
                absent = self.call("search_players", **args)
                self.assertEqual(absent["players"], [])
                self.assertIn("snapshot", absent["player_note"])

    def test_club_join_and_domestic_player_statistics(self):
        club = self.call("club_profile", team="Grêmio-RS", season=2019, limit=2)
        self.assertGreater(club["team_stats"][0]["wins"], 1)
        self.assertEqual([p["attributes"]["Club"] for p in club["players"]], ["Grêmio", "Grêmio"])
        groups = self.call("player_clubs", nationality="Brazil", domestic=True, limit=200)["clubs"]
        gremio, = [g for g in groups if g["club_name"] == "Grêmio"]
        with (ROOT / "data/kaggle/fifa_data.csv").open(encoding="utf-8-sig", newline="") as file:
            ratings = [int(p["Overall"]) for p in csv.DictReader(file)
                       if p["Club"] == "Grêmio" and p["Nationality"] == "Brazil"]
        self.assertEqual(gremio["players"], len(ratings))
        self.assertAlmostEqual(gremio["average_rating"], sum(ratings) / len(ratings), places=2)
        self.assertNotIn("Paris Saint-Germain", [g["club_name"] for g in groups])

    def test_standings_relegation_goals_and_venue_leaders(self):
        top = self.call("standings", aggregate=True, season=2019, limit=3)["standings"]
        self.assertEqual([(x["team"], x["points"]) for x in top],
                         [("flamengo", 90), ("santos", 74), ("palmeiras", 74)])
        bottom = self.call("standings", season=2020, sort="bottom", limit=4)["standings"]
        self.assertEqual({r["team"] for r in bottom}, {"vasco", "goias", "coritiba", "botafogo"})
        goals = self.call("standings", season=2023, sort="goals", limit=4)
        values = [row["goals_for"] for row in goals["standings"]]
        self.assertEqual(values, sorted(values, reverse=True))
        self.assertEqual(goals["coverage"][0], {"fixtures":377, "played":377, "expected_top_flight_matches":380})
        for side in ("home", "away"):
            ranks = self.call("standings", season=2022, sort=side, limit=5)["standings"]
            self.assertTrue(all(row["matches"] == 19 for row in ranks))
            rates = [row["win_rate"] for row in ranks]
            self.assertEqual(rates, sorted(rates, reverse=True))
        self.assertTrue(self.call("standings", aggregate=True, sort="away", limit=1)["standings"])

    def test_goal_average_season_comparison_and_biggest_wins(self):
        stats = self.call("match_statistics", aggregate=True, competition="Brasileirão",
                          group_by="season")["statistics"]
        by_year = {r["season"]: r for r in stats}
        self.assertEqual(by_year[2016]["matches"], 379)
        self.assertEqual(by_year[2018]["matches"], 380)
        self.assertEqual(by_year[2019]["matches"], 380)
        for year in (2018, 2019):
            row = by_year[year]
            self.assertAlmostEqual(row["average_goals"], row["goals"] / row["matches"], places=3)
            self.assertAlmostEqual(row["home_win_rate"] + row["away_win_rate"] + row["draw_rate"], 100, places=1)
        biggest = self.call("search_matches", sort="margin", limit=10)["matches"]
        margins = [abs(r["home_goals"] - r["away_goals"]) for r in biggest]
        self.assertEqual(margins, sorted(margins, reverse=True))
        self.assertGreaterEqual(margins[0], 8)

    def test_input_errors_are_recoverable(self):
        for tool, args in (
            ("search_matches", {"from":"2023-02-29"}),
            ("search_matches", {"from":"2023-05-01","to":"10/04/2023"}),
            ("search_matches", {"opponent":"Palmeiras"}),
            ("search_matches", {"limit":0}),
            ("search_matches", {"derby":"true"}),
            ("standings", {"competition":"Libertadores","season":2020}),
            ("team_stats", {}),
        ):
            with self.subTest(tool=tool, args=args):
                result = self.request("tools/call", {"name":tool,"arguments":args})["result"]
                self.assertTrue(result["isError"])
        self.server.stdin.write(b"{not-json}\n")
        self.server.stdin.flush()
        self.assertEqual(self.receive(2)["error"]["code"], -32700)
        self.assertEqual(self.request("ping")["result"], {})


if __name__ == "__main__":
    unittest.main(verbosity=2)
