"""Shared fixtures: a small, hand-checked copy of every provided dataset.

The fixture files mirror the real column layouts (including the UTF-8 BOM in
the FIFA file and the differing team-name conventions per source), so the
loaders are exercised exactly as they are on the real data.
"""

from pathlib import Path

import pytest

from soccer_mcp.dataset import Dataset

BRASILEIRAO = """\
datetime,home_team,home_team_state,away_team,away_team_state,home_goal,away_goal,season,round
2023-09-03 16:00:00,"Flamengo-RJ","RJ","Fluminense-RJ","RJ",2,1,2023,22
2023-05-28 16:00:00,"Fluminense-RJ","RJ","Flamengo-RJ","RJ",1,0,2023,8
2023-06-04 16:00:00,"Palmeiras-SP","SP","Corinthians-SP","SP",2,2,2023,10
2022-10-01 16:00:00,"Corinthians-SP","SP","Palmeiras-SP","SP",0,1,2022,30
2022-04-10 16:00:00,"Corinthians-SP","SP","Santos-SP","SP",3,0,2022,5
2022-04-17 16:00:00,"Corinthians-SP","SP","Flamengo-RJ","RJ",1,0,2022,6
"""

CUP = """\
"round","datetime","home_team","away_team","home_goal","away_goal","season"
"8",2019-12-18 19:00:00,"Flamengo - RJ","Athletico-PR",1,0,2019
"1",2012-03-07 16:00:00,"Boavista Sport Club (antigo Esporte Clube Barreira) - RJ","América - MG",0,0,2012
"""

LIBERTADORES = """\
"datetime","home_team","away_team","home_goal","away_goal","season","stage"
2019-05-08 21:30:00,"Flamengo","River Plate (ARG)","1","0",2019,"knockout"
2013-02-12 20:15:00,"Nacional (URU)","Barcelona-EQU","2","2",2013,"group stage"
"""

EXTENDED = """\
tournament,home,home_goal,away_goal,away,home_corner,away_corner,home_attack,away_attack,home_shots,away_shots,time,date,ht_diff,at_diff,ht_result,at_result,total_corners
Serie A,Flamengo,2.0,1.0,Fluminense,5.0,3.0,80.0,70.0,10.0,8.0,16:00:00,2023-09-03,0.0,0.0,WON,WON,8.0
Copa do Brasil,Sao Paulo,1.0,0.0,Flamengo,4.0,2.0,75.0,60.0,6.0,3.0,20:00:00,2023-09-24,1.0,0.0,WON,DRAW,6.0
Serie B,Ceara,0.0,0.0,Avai,3.0,3.0,70.0,70.0,5.0,5.0,18:00:00,2023-08-01,0.0,0.0,DRAW,DRAW,6.0
"""

HISTORICAL = """\
ID,Data,Ano,Rodada,Equipe_mandante,Equipe_visitante,Gols_mandante,Gols_visitante,Mandante_UF,Visitante_UF,Vencedor,Arena,OBS
2003.01.0001,29/03/2003,2003,1,Guarani,Vasco,4,2,SP,RJ,Mandante,Brinco de Ouro,
2019.01.0001,28/04/2019,2019,1,Flamengo,Santos,2,1,RJ,SP,Mandante,Maracanã,
2019.01.0002,05/05/2019,2019,2,Palmeiras,Santos,1,1,SP,SP,Empate,Allianz Parque,
2019.02.0001,15/09/2019,2019,25,Flamengo,Palmeiras,3,0,RJ,SP,Mandante,Maracanã,
"""

PLAYERS = """\
ID,Name,Age,Nationality,Overall,Potential,Club,Position,Jersey Number,Value,Wage,Preferred Foot,Contract Valid Until
158023,L. Messi,31,Argentina,94,94,FC Barcelona,RF,10,€110.5M,€565K,Left,2021
1,Alisson,25,Brazil,89,91,Liverpool,GK,1,€60M,€120K,Right,2023
2,Casemiro,27,Brazil,89,89,Real Madrid,CDM,14,€70M,€310K,Right,2022
3,Gabriel Barbosa,22,Brazil,80,84,CR Flamengo,ST,9,€20M,€40K,Right,2021
4,Diego Ribas,33,Brazil,78,78,São Paulo FC,CAM,10,€8M,€50K,Right,2020
5,Rodrigo Caio,26,Brazil,75,78,São Paulo FC,CB,3,€9M,€35K,Right,2022
6,Neymar Jr,27,Brazil,92,92,Paris Saint-Germain,LW,10,€100M,€200K,Right,2022
"""

FILES = {
    "Brasileirao_Matches.csv": BRASILEIRAO,
    "Brazilian_Cup_Matches.csv": CUP,
    "Libertadores_Matches.csv": LIBERTADORES,
    "BR-Football-Dataset.csv": EXTENDED,
    "novo_campeonato_brasileiro.csv": HISTORICAL,
    "fifa_data.csv": "﻿" + PLAYERS,
}


@pytest.fixture(scope="session")
def fixture_dir(tmp_path_factory) -> Path:
    directory = tmp_path_factory.mktemp("kaggle")
    for name, content in FILES.items():
        (directory / name).write_text(content, encoding="utf-8")
    return directory


@pytest.fixture(scope="session")
def ds(fixture_dir) -> Dataset:
    return Dataset.load(fixture_dir)
