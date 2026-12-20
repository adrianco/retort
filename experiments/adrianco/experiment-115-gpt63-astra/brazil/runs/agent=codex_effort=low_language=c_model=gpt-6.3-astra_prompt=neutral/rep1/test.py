"""Given the bundled CSVs, exercise questions through the actual stdio transport."""
import json
import subprocess
import time

server = subprocess.Popen(["./soccer"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          text=True, encoding="utf8")

def rpc(method, **params):
    req = dict(jsonrpc="2.0", method=method, params=params)
    if not method.startswith("notifications/"):
        req["id"] = "request"
    print(json.dumps(req), file=server.stdin, flush=True)
    if "id" in req:
        reply = json.loads(server.stdout.readline())
        assert reply["id"] == req["id"]
        return reply

def ask(sql, limit=2, error=False):
    start = time.monotonic()
    result = rpc("tools/call", name="soccer_query", arguments={"sql":sql})["result"]
    assert time.monotonic()-start < limit, sql
    assert result["isError"] == error, result
    if not error:
        return json.loads(result["content"][0]["text"])

assert rpc("initialize", protocolVersion="2025-06-18")["result"]["capabilities"] == {"tools":{}}
rpc("notifications/initialized")
assert rpc("tools/list")["result"]["tools"][0]["name"] == "soccer_query"
assert rpc("ping")["result"] == {}
assert rpc("tools/call", name="bad")["error"]["code"] == -32602
ask("delete from players", error=True)
ask("select bogus from games", error=True)
assert sorted(r["n"] for r in ask("select source,count(*) n from raw group by source")) == [1255,1337,4180,6886,10296]
assert ask("select count(*) n from players") == [{"n":18207}]

# When looking up rivals, then every returned match has both teams and a score.
derby = ask("select date,competition,h,a,hg,ag from derbies where h in ('flamengo','fluminense') and a in ('flamengo','fluminense') and hg is not null")
assert len(derby)>20 and all({r["h"],r["a"]}=={"flamengo","fluminense"} and
    r["date"] and r["competition"] and isinstance(r["ag"],int) for r in derby)
assert ask("select key('Flamengo-RJ') f,key('São Paulo FC') s,key('Grêmio - RS') g,key('Sport Club Corinthians Paulista') c") == [
    dict(f="flamengo",s="saopaulo",g="gremio",c="corinthians")]
assert ask("select date from raw where source='novo_campeonato_brasileiro' order by id limit 1")[0]["date"]=="2003-03-29"
assert ask("select * from matches where date between '2023-09-01' and '2023-09-30' and stage='final' and competition='Copa do Brasil'")[0]["hg"]==1
assert ask("select count(*) n from matches where competition='Copa do Brasil' and stage='final'")[0]["n"]==24
assert len(ask("select * from matches where competition='Libertadores' and season=2018 and stage='final'"))==2
assert ask("select date,hg,ag from matches where h='flamengo' and a='corinthians' order by date desc limit 1")
assert ask("select count(*) n from games where team='corinthians' and venue='home' and season=2022 and competition='Serie A' and gf is not null")[0]["n"]==19
assert len(ask("select distinct competition from games where team='palmeiras'"))>=3

# When calculating records, then the totals reconcile and the ranking reflects results.
p=ask("select * from records where team='palmeiras' and season=2023 and competition='Serie A'",5)[0]
assert p["played"]==p["wins"]+p["draws"]+p["losses"] and p["gd"]==p["scored"]-p["conceded"]
table=ask("select * from standings where season=2019 and competition='Serie A' order by rank",5)
assert len(table)==20 and all(r["played"]==38 for r in table)
assert [(r["team"],r["points"]) for r in table[:3]]==[("flamengo",90),("santos",74),("palmeiras",74)]
assert len(ask("select team from standings where season=2020 and competition='Serie A' and rank>16",5))==4
assert len(ask("select season,avg(hg+ag) from matches where season in (2018,2019) group by season"))==2
assert ask("select max(abs(hg-ag)) margin from matches")[0]["margin"]>=7
assert ask("select team,avg(gf>ga) rate from games where venue='away' group by team having count(*)>=100 order by rate desc limit 1")[0]["rate"]>0
assert ask("select avg(hg+ag) goals from matches where competition='Serie A'")[0]["goals"]>2
assert ask("select sum(gf>ga) wins from games where team='palmeiras' and opponent='santos'")[0]["wins"]>0

# When filtering the FIFA snapshot, then attributes and club links survive import.
assert ask("select name,overall from players where nationality='Brazil' order by overall desc limit 1")==[dict(name="Neymar Jr",overall=92)]
assert int(ask("select json_extract(data,'$.Finishing') skill from players where normalized like '%neymar%'")[0]["skill"])>80
assert ask("select name from players where club_key=key('Grêmio') and position in ('ST','RW','LW','CF')")
assert ask("select name from players where club like '%Flamengo%'")==[]
assert ask("select distinct name from players join games on club_key=team where opponent='flamengo' and team='santos'")
assert ask("select name from players")[-1]=={"truncated":True}
assert ask("select key('Atlético Paranaense - PR') t")[0]['t']=='atleticopr'
server.stdin.close()
assert server.wait(timeout=5)==0
print("MCP and soccer scenarios passed")
