import json
import subprocess
import sys
import unittest

import soccer as s


class Scenarios(unittest.TestCase):
    def test_sources(self):
        for file, rows in s.sources.items():
            self.assertEqual(s.matches(source=file)["total"], len(rows))
            self.assertTrue(rows)
        self.assertEqual(s.search_players()["total"],18207)

    def test_derby(self):
        games = s.matches("Flamengo-RJ","Fluminense",derby=True,season=2023)["results"]
        self.assertTrue(games)
        for m in games:
            self.assertEqual({m["home"],m["away"]},{"Flamengo","Fluminense"})
            self.assertTrue(s.played(m))
        self.assertEqual(s.statistics("Flamengo","Fluminense",2023)["all"]["matches"],len(games))

    def test_season(self):
        table = s.statistics(competition="Serie A",season=2019)["all"]
        self.assertEqual(table["matches"],380)
        top = table["teams"][0]
        self.assertEqual((top["team"],top["points"]),("Flamengo",90))
        r = s.statistics("Sport Club Corinthians Paulista",season=2022,competition=s.A,venue="home")["all"]["teams"][0]
        self.assertEqual(r["wins"]+r["losses"]+r["draws"],19)
        self.assertEqual(s.club("Sao Paulo-SP"),s.club("São Paulo FC"))

    def test_filters(self):
        self.assertEqual(s.matches(competition=s.CUP,stage="finals")["total"],24)
        self.assertTrue(s.matches(start="29/03/2003",end="2003-03-29")["total"])
        self.assertTrue(s.matches(competition=s.LIB,stage="quarterfinals",season=2018)["total"])
        self.assertIn("away",s.statistics("Palmeiras",group_by="venue"))
        self.assertIn(s.CUP,s.statistics("Palmeiras",group_by="competition"))
        self.assertIn("2018",s.statistics(group_by="season"))
        self.assertGreater(s.matches(biggest=True)["total"],100)
        self.assertTrue(s.search_players(team="Santos")["latest_match"])
        self.assertEqual(s.search_players(name="Neymar",nationality="Brazil",details=True)["results"][0]["Overall"],"92")

    def test_relationships(self):
        roster = s.search_players(team="Santos",limit=100)
        self.assertEqual({p["Club"] for p in roster["results"]},{"Santos"})
        self.assertEqual(len(s.standings(2020)["relegated"]),4)
        self.assertIsNone(s.standings(2023)["champion"])

    def test_stdio(self):
        requests = [{"id":1,"method":"initialize"},{"method":"notifications/initialized"},
                    {"id":2,"method":"tools/list"},{"id":3,"method":"tools/call",
                    "params":{"name":"matches","arguments":{"team":"Palmeiras","limit":1}}}]
        data = "".join(json.dumps(dict(r,jsonrpc="2.0"))+"\n" for r in requests)
        out = subprocess.check_output([sys.executable,"server.py"],input=data,text=True,timeout=5)
        init, listing, call = map(json.loads,out.splitlines())
        self.assertIn("tools",init["result"]["capabilities"])
        self.assertEqual(len(listing["result"]["tools"]),4)
        self.assertEqual(len(json.loads(call["result"]["content"][0]["text"])["results"]),1)
