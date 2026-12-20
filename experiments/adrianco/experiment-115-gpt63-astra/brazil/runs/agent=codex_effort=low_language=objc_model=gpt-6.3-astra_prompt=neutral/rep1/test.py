"""Given the six real CSVs, exercise the server as a line-oriented MCP client."""
import json
import subprocess
import time

server = subprocess.Popen(["./soccer"], stdin=-1, stdout=-1, text=True)

def rpc(method, **params):
    print(json.dumps(dict(jsonrpc="2.0", id=1, method=method, params=params)),
          file=server.stdin, flush=True)
    reply = json.loads(server.stdout.readline())
    assert reply["id"] == 1
    return reply

def call(tool, **args):
    start = time.monotonic()
    reply = rpc("tools/call", name=tool, arguments=args)
    assert "result" in reply, reply
    assert time.monotonic()-start < (2 if tool in ("matches","players") else 5)
    return json.loads(reply["result"]["content"][0]["text"])

assert rpc("initialize", protocolVersion="2025-03-26")["result"]["protocolVersion"]=="2025-03-26"
print('{"jsonrpc":"2.0","method":"notifications/initialized"}',file=server.stdin)
assert len(rpc("tools/list")["result"]["tools"])==4
assert rpc("tools/call", name="standings")["error"]["code"]==-32602
assert rpc("tools/call", name="matches",arguments={"limit":-1})["error"]
for src,count in zip(["novo_campeonato_brasileiro","Brasileirao_Matches","Brazilian_Cup_Matches",
                      "Libertadores_Matches","BR-Football-Dataset"],[6886,4180,1337,1255,10296]):
    data=call("matches",source=src,details=True,limit=1)
    assert data["total"]==count and data["rows"][0]["raw"]

# When searching a rivalry, then both directions have dates and scores.
pair=dict(team="Flamengo-RJ",opponent="Fluminense",competition="Serie A")
games=call("matches",**pair,limit=100)
assert {m["home"] for m in games["rows"]}=={"flamengo","fluminense"}
assert all(m["date"] and "home_goal" in m and "away_goal" in m for m in games["rows"])
record=call("statistics",**pair)["rows"][0]
assert record["played"]==games["total"]==sum(record[k] for k in ("wins","losses","draws"))
assert call("matches",team="São Paulo FC",venue="away",**{"from":"07/12/2023","to":"2023-12-07"})["total"]==0
assert call("matches",team="São Paulo FC",venue="home",**{"from":"07/12/2023","to":"2023-12-07"})["total"]==1
assert call("matches",competition="Copa do Brasil",stage="final",season=2019)["total"]==2
assert call("matches",competition="Copa Libertadores",season=2018)["total"]>50
assert call("matches",derby=True,season=2023)["total"]>0
assert call("matches",sort="margin")["rows"][0]["margin"]>=8

# When aggregating seasons, then overlapping exports count once.
table=call("standings",season=2019)
assert table["matches"]==380 and table["rows"][0]["group"]=="flamengo"
assert table["rows"][0]["points"]==90
assert call("standings",season=2020)["rows"][-1]["rank"]==20
assert call("statistics",team="Sport Club Corinthians Paulista",season=2022,
            competition="Brasileirão",venue="home")["matches"]==19
assert call("matches",season=2022,competition="Serie A")["total"]==380
assert call("statistics",team="Palmeiras",season=2023,groupBy="competition")["total"]>=2
assert call("statistics",team="Palmeiras",groupBy="venue")["total"]==2
assert call("statistics",seasons=[2018,2019],groupBy="season",competition="Serie A")["matches"]==760
assert 1<call("statistics")["goalsPerMatch"]<5
assert call("statistics",venue="away",sort="winRate",minPlayed=50)["rows"][0]["played"]>=50

# When requesting FIFA attributes or joining on club, then results reflect the snapshot.
assert call("players")["total"]==18207
assert call("players",name="neymar",details=True)["rows"][0]["Dribbling"]
assert call("players",nationality="Brazilian",position="forward")["rows"][0]["Name"]=="Neymar Jr"
assert call("players",club="Flamengo")["total"]==0
assert call("statistics",team="Gremio-RS",includePlayers=True)["players"]["total"]>=20
server.stdin.close()
assert server.wait()==0
print("MCP scenarios passed")
