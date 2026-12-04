"""Behavior scenarios for the C server, exercised through its MCP stdio transport."""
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
        # Given all six CSVs are available, start and initialize one MCP session.
        cls.server = subprocess.Popen(
            [str(ROOT / "soccer-mcp"), str(ROOT / "data/kaggle")],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
        )
        cls.addClassCleanup(cls.close_server)
        result = cls.rpc("initialize", {
            "protocolVersion": "2025-11-25", "capabilities": {},
            "clientInfo": {"name": "scenario-tests", "version": "1.0"},
        }, timeout=2)["result"]
        assert result["protocolVersion"] == "2025-11-25"
        assert "tools" in result["capabilities"]
        cls.send({"jsonrpc": "2.0", "method": "notifications/initialized"})

    @classmethod
    def close_server(cls):
        cls.server.stdin.close()
        try:
            status = cls.server.wait(timeout=2)
        except subprocess.TimeoutExpired:
            cls.server.kill()
            status = cls.server.wait()
        diagnostics = cls.server.stderr.read().decode()
        cls.server.stdout.close()
        cls.server.stderr.close()
        if status != 0:
            raise AssertionError(diagnostics)

    @classmethod
    def send(cls, message):
        cls.server.stdin.write((json.dumps(message, ensure_ascii=False) + "\n").encode())
        cls.server.stdin.flush()

    @classmethod
    def read(cls, timeout):
        assert select.select([cls.server.stdout], [], [], timeout)[0], "MCP request timed out"
        return json.loads(cls.server.stdout.readline())

    @classmethod
    def rpc(cls, method, params=None, timeout=2):
        request = {"jsonrpc": "2.0", "id": "scenario", "method": method}
        if params is not None:
            request["params"] = params
        cls.send(request)
        answer = cls.read(timeout)
        assert answer["jsonrpc"] == "2.0" and answer["id"] == request["id"]
        return answer

    def query(self, tool, **arguments):
        timeout = 5 if tool in {"team_stats", "standings", "match_statistics", "club_profile"} else 2
        started = time.monotonic()
        result = self.rpc("tools/call", {"name": tool, "arguments": arguments}, timeout)["result"]
        self.assertLess(time.monotonic() - started, timeout)
        self.assertFalse(result["isError"], result)
        self.assertEqual(json.loads(result["content"][0]["text"]), result["structuredContent"])
        return result["structuredContent"]

    def rows(self, tool, **arguments):
        return self.query(tool, **arguments)["rows"]

    def test_tool_discovery_and_ping(self):
        tools = self.rpc("tools/list")["result"]["tools"]
        self.assertEqual(len(tools), 8)
        self.assertTrue(all(tool["inputSchema"]["type"] == "object" for tool in tools))
        self.assertEqual(self.rpc("ping")["result"], {})

    def test_all_six_sources_are_imported_and_queryable(self):
        counts = {
            "Brasileirao_Matches.csv": 4180, "Brazilian_Cup_Matches.csv": 1337,
            "Libertadores_Matches.csv": 1255, "BR-Football-Dataset.csv": 10296,
            "novo_campeonato_brasileiro.csv": 6886, "fifa_data.csv": 18207,
        }
        self.assertEqual({r["source"]: r["rows"] for r in self.rows("data_coverage")}, counts)
        for source in counts.keys() - {"fifa_data.csv"}:
            with self.subTest(source=source):
                match, = self.rows("search_matches", source=source, limit=1)
                self.assertEqual(match["source"], source)
                self.assertIsInstance(match["source_fields"], dict)
        self.assertTrue(self.rows("search_players", limit=1))

    def test_fla_flu_returns_scores_dates_and_competitions(self):
        matches = self.rows("search_matches", team="Flamengo-RJ", opponent="Fluminense", limit=5)
        self.assertEqual(len(matches), 5)
        for match in matches:
            self.assertEqual({match["home_key"], match["away_key"]}, {"flamengo", "fluminense"})
            self.assertRegex(match["date"], r"^\d{4}-\d{2}-\d{2}$")
            self.assertIsInstance(match["home_goal"], int)
            self.assertIsInstance(match["away_goal"], int)
            self.assertTrue(match["competition"])

    def test_last_flamengo_corinthians_match_and_score(self):
        match, = self.rows("search_matches", team="Flamengo", opponent="Corinthians", limit=1)
        self.assertEqual((match["date"], match["home_goal"], match["away_goal"]), ("2023-10-08", 1, 1))

    def test_palmeiras_2023_matches(self):
        matches = self.rows("search_matches", team="Palmeiras", season=2023, limit=250)
        self.assertGreaterEqual(len(matches), 37)
        self.assertTrue(all(m["season"] == 2023 for m in matches))

    def test_cup_finals_cover_all_supplied_seasons(self):
        matches = self.rows("search_matches", competition="Copa do Brasil", stage="finals", limit=100)
        self.assertEqual({m["season"] for m in matches}, set(range(2012, 2024)))
        self.assertEqual(len(matches), 24)
        self.assertTrue(all(m["stage"] == "final" for m in matches))

    def test_corinthians_2022_home_record(self):
        record, = self.rows("team_stats", team="Sport Club Corinthians Paulista", venue="home",
                            competition="Brasileirão", season=2022)
        self.assertEqual([record[k] for k in ("matches", "wins", "draws", "losses",
                                               "goals_for", "goals_against")], [19, 12, 4, 3, 24, 11])

    def test_palmeiras_2023_team_statistics(self):
        record, = self.rows("team_stats", team="Palmeiras", season=2023, competition="Serie A")
        self.assertEqual(record["matches"], 37)
        self.assertEqual(record["wins"] + record["draws"] + record["losses"], record["matches"])
        self.assertGreater(record["goals_for"], record["goals_against"])

    def test_top_scoring_team_in_2023_recorded_results(self):
        row, = self.rows("team_stats", competition="Serie A", season=2023, order="goals_for", limit=1)
        self.assertEqual((row["team"], row["goals_for"]), ("gremio", 63))

    def test_palmeiras_santos_head_to_head_has_reciprocal_totals(self):
        records = {r["team"]: r for r in self.rows("team_stats", team="Palmeiras", opponent="Santos")}
        a, b = records["palmeiras"], records["santos"]
        self.assertGreater(a["matches"], 20)
        self.assertEqual((a["matches"], a["wins"], a["draws"], a["goals_for"]),
                         (b["matches"], b["losses"], b["draws"], b["goals_against"]))

    def test_fifa_name_lookup_and_attributes(self):
        player, = self.rows("search_players", name="Neymar Jr")
        self.assertEqual((player["nationality"], player["overall"], player["position"]), ("Brazil", 92, "LW"))
        self.assertEqual(player["attributes"]["Finishing"], "87")
        self.assertEqual(self.rows("search_players", name="Gabriel Barbosa"), [])

    def test_top_brazilian_players_and_pagination(self):
        first = self.query("search_players", nationality="Brazilian", limit=2)
        second = self.query("search_players", nationality="Brazil", offset=first["next_offset"], limit=2)
        players = first["rows"] + second["rows"]
        self.assertEqual(len({p["id"] for p in players}), 4)
        self.assertTrue(all(p["nationality"] == "Brazil" for p in players))
        self.assertEqual([p["overall"] for p in players], sorted((p["overall"] for p in players), reverse=True))
        self.assertEqual(players[0]["name"], "Neymar Jr")

    def test_fifa_club_and_forward_filters(self):
        players = self.rows("search_players", club="Grêmio", position="forward")
        self.assertTrue(players)
        self.assertTrue(all(p["club"] == "Grêmio" and p["position"] in
                            {"ST", "CF", "LW", "RW", "LF", "RF", "LS", "RS"} for p in players))
        self.assertEqual(self.rows("search_players", club="São Paulo FC", position="forward"), [])
        self.assertEqual(self.rows("search_players", club="Flamengo"), [])

    def test_brazilian_player_counts_by_domestic_club(self):
        rows = self.rows("search_players", nationality="Brazil", brazilian_clubs=True, group_by="club")
        gremio = next(r for r in rows if r["club"] == "Grêmio")
        self.assertEqual(gremio["players"], 20)
        self.assertFalse(any(r["club"] == "Paris Saint-Germain" for r in rows))

    def test_2019_brasileirao_winner(self):
        row, = self.rows("standings", season=2019, limit=1)
        self.assertEqual((row["team"], row["points"], row["status"]), ("flamengo", 90, "first_place"))
        self.assertEqual((row["wins"], row["draws"], row["losses"]), (28, 6, 4))

    def test_2018_libertadores_knockout_bracket(self):
        rows = self.rows("search_matches", competition="Copa Libertadores", season=2018,
                         order="bracket", limit=100)
        self.assertEqual(len(rows), 30)
        self.assertEqual([row["stage"] for row in rows[-2:]], ["final", "final"])
        self.assertEqual({row["tie_home"] for row in rows[-2:]}, {"boca juniors"})
        self.assertEqual({row["tie_away"] for row in rows[-2:]}, {"river plate"})

    def test_2020_relegation_zone_uses_season_not_calendar_year(self):
        rows = self.rows("standings", season=2020)
        self.assertTrue(all(r["complete"] and r["matches"] == 38 for r in rows))
        self.assertEqual({r["team"] for r in rows if r["status"] == "relegation_zone"},
                         {"vasco da gama", "goias", "coritiba", "botafogo"})

    def test_2023_table_is_provisional(self):
        rows = self.rows("standings", season=2023)
        self.assertEqual(len(rows), 20)
        self.assertTrue(all(not r["complete"] and r["status"] is None for r in rows))
        self.assertEqual(sum(r["matches"] for r in rows) // 2, 377)

    def test_average_goals_and_rates(self):
        row, = self.rows("match_statistics", competition="Serie A", season=2019)
        self.assertEqual(row["matches"], 380)
        self.assertAlmostEqual(row["goals_per_match"], row["goals"] / 380, places=3)
        self.assertAlmostEqual(row["home_win_rate"] + row["away_win_rate"] + row["draw_rate"], 100, places=1)

    def test_best_home_and_away_records(self):
        for venue in ("home", "away"):
            with self.subTest(venue=venue):
                rows = self.rows("team_stats", competition="Serie A", season=2019, venue=venue,
                                 min_matches=19, limit=3)
                self.assertEqual(len(rows), 3)
                self.assertEqual(rows[0]["team"], "flamengo")
                self.assertTrue(all(row["matches"] == 19 for row in rows))

    def test_biggest_wins_are_sorted_by_margin(self):
        rows = self.rows("search_matches", order="margin", limit=10)
        margins = [abs(r["home_goal"] - r["away_goal"]) for r in rows]
        self.assertEqual(margins, sorted(margins, reverse=True))
        self.assertGreaterEqual(margins[0], 8)

    def test_derbies_in_2023(self):
        rows = self.rows("search_matches", season=2023, derby=True, limit=250)
        pairs = [{r["home_key"], r["away_key"]} for r in rows]
        self.assertIn({"palmeiras", "corinthians"}, pairs)
        self.assertIn({"flamengo", "fluminense"}, pairs)
        self.assertNotIn({"palmeiras", "flamengo"}, pairs)

    def test_palmeiras_competition_history(self):
        rows = self.rows("list_competitions", team="Sociedade Esportiva Palmeiras")
        self.assertTrue({"Serie A", "Copa do Brasil", "Libertadores"} <=
                        {r["competition"] for r in rows})

    def test_compare_2018_and_2019_and_team_trend(self):
        rows = self.rows("match_statistics", group_by="season", competition="Serie A",
                         date_from="01/01/2018", date_to="2019-12-31")
        self.assertEqual([(r["season"], r["matches"]) for r in rows], [(2018, 380), (2019, 380)])
        trend = self.rows("team_stats", team="Palmeiras", group_by="season", competition="Serie A",
                          date_from="01/01/2018", date_to="2019-12-31")
        self.assertEqual([(r["season"], r["matches"]) for r in trend], [(2018, 38), (2019, 38)])

    def test_date_range_and_home_away_switch(self):
        rows = self.rows("search_matches", team="Grêmio", venue="away",
                         date_from="29/03/2003", date_to="2003-03-29")
        match, = rows
        self.assertEqual((match["home_key"], match["away_key"]), ("athletico pr", "gremio"))
        self.assertEqual((match["home_goal"], match["away_goal"]), (2, 0))
        self.assertEqual(match["stadium"], "Arena da Baixada")

    def test_join_roster_with_club_results(self):
        profile = self.query("club_profile", team="Gremio-RS", season=2022, limit=5)
        self.assertTrue(all(p["club"] == "Grêmio" for p in profile["fifa_snapshot_roster"]["rows"]))
        self.assertEqual(profile["fifa_snapshot_roster"]["returned"], 5)
        self.assertIn("Serie B", {r["competition"] for r in profile["competition_records"]["rows"]})

    def test_extended_observation_preserves_shots_and_corners(self):
        match, = self.rows("search_matches", source="BR-Football-Dataset.csv", competition="Copa do Brasil",
                           date_from="2023-09-24", date_to="2023-09-24")
        self.assertEqual((match["home_goal"], match["away_goal"]), (1, 1))
        self.assertEqual(match["source_fields"]["away_shots"], "13.0")
        self.assertEqual(match["source_fields"]["total_corners"], "6.0")

    def test_bad_arguments_and_parse_errors_are_reported(self):
        for arguments in ({"limit": -1}, {"season": "2022"}, {"opponent": "Santos"},
                          {"date_from": "2023-02-29"}, {"competition": "Unknown"}, {"venue": "x"}):
            with self.subTest(arguments=arguments):
                result = self.rpc("tools/call", {"name": "search_matches", "arguments": arguments})["result"]
                self.assertTrue(result["isError"])
        self.server.stdin.write(b"{broken json\n")
        self.server.stdin.flush()
        self.assertEqual(self.read(2)["error"]["code"], -32700)
        self.assertEqual(self.rpc("made/up")["error"]["code"], -32601)


if __name__ == "__main__":
    unittest.main(verbosity=2)
