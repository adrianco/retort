"""Executable scenarios against the MCP stdio interface."""
import json
import subprocess
import time

server = subprocess.Popen(['./soccer'], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)

def rpc(method, **params):
    request = dict(jsonrpc='2.0', method=method, params=params, id=42)
    print(json.dumps(request), file=server.stdin, flush=True)
    reply = json.loads(server.stdout.readline())
    assert reply['id'] == 42
    return reply

def search(tool='matches', **args):
    start = time.monotonic()
    reply = rpc('tools/call', name=tool, arguments=args)
    assert time.monotonic()-start < (5 if tool=='statistics' else 2)
    return json.loads(reply['result']['content'][0]['text'])

# Given a client, when initialized, then it can discover all three tools.
assert rpc('initialize', protocolVersion='2025-06-18')['result']['capabilities']['tools'] == {}
print('{"jsonrpc":"2.0","method":"notifications/initialized"}',file=server.stdin,flush=True)
assert len(rpc('tools/list')['result']['tools']) == 3
assert 'error' in rpc('tools/call', name='matches', arguments={'limit':-1})

# Given each original source, when queried alone, then every row is represented.
for source, size in zip(['Brasileirao_Matches','Brazilian_Cup_Matches','Libertadores_Matches',
                         'BR-Football-Dataset','novo_campeonato_brasileiro'],[4180,1337,1255,10296,6886]):
    result = search(source=source, details=True, limit=1)
    assert result['total']==size and result['rows'][0]['original']
assert search('players')['total']==18207

# When searching for a derby, then both home and away meetings count.
args=dict(team='Flamengo-RJ',opponent='Fluminense',derby=True,played_only=True)
games=search(**args)
assert games['total']>10
for row in games['rows']:
    assert {row['home'],row['away']}=={'flamengo','fluminense'}
    assert row['date'] and row['competition'] and row['home_goal'] is not None
assert search(**args,offset=1,limit=1)['rows'][0]==games['rows'][1]
record=search('statistics',**{k:v for k,v in args.items() if k!='played_only'})['rows'][0]
assert record['matches']==games['total']==record['wins']+record['draws']+record['losses']
assert search(team='São Paulo FC')['total']==search(team='Sao Paulo-SP')['total']>0
assert search(team='Sport Club Corinthians Paulista',venue='home',season=2022,competition='Serie A')['total']==19
assert search(**{'from':'29/03/2003','to':'2003-03-29'})['rows'][0]['date']=='2003-03-29'
assert search(competition='Copa do Brasil',stage='final')['total']==24
assert search(competition='Libertadores',season=2018,stage='semifinals')['total']==4
assert search(sort='margin')['rows'][0]['home_goal'] is not None

# When ranking completed league results, then overlapping CSVs count once.
league=dict(competition='Brasileirão',season=2019)
table=search('statistics',**league)
assert table['total']==20 and table['fixtures']==380
assert (table['rows'][0]['team'], table['rows'][0]['points'])==('flamengo',90)
assert search('statistics',**league,venue='away')['home']['goals_per_match']==876/380
assert search('statistics',team='Palmeiras',season=2023)['rows'][0]['goals_for']>0
assert search('statistics',team='Palmeiras',group_by='competition')['total']>=3
assert search('statistics',team='Santos',group_by='venue')['total']==2
assert search('statistics',team='Grêmio',group_by='season')['total']>10
assert search('statistics',**league,sort='goals')['rows'][0]['goals_for']==86
assert search('statistics',**league,sort='win_rate')['rows'][0]['wins']==28

# When filtering FIFA, then ratings and attributes belong to matching players.
best=search('players',nationality='Brazilian',details=True,limit=1)['rows'][0]
assert 'Neymar' in best['Name'] and best['attributes']['Finishing']
assert search('players',name='Messi')['rows'][0]['Overall']=='94'
assert search('players',club='Liverpool',position='forward')['total']>0
club=search('players',club='Grêmio')['rows'][0]['Club']
assert search(team=club)['total']>0
server.stdin.close()
assert server.wait()==0
print('All MCP scenarios passed')
