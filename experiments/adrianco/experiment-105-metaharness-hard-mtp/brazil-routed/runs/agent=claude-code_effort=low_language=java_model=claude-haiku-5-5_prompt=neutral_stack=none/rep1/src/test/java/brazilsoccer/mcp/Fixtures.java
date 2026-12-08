package brazilsoccer.mcp;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;

/** Writes a small, hand-checked copy of all six data files so scenarios are deterministic. */
final class Fixtures {

    private Fixtures() {
    }

    static Path writeDataset(Path dir) throws IOException {
        write(dir, SoccerData.FILE_BRASILEIRAO, """
                "datetime","home_team","home_team_state","away_team","away_team_state","home_goal","away_goal","season","round"
                2019-09-03 16:00:00,"Flamengo-RJ","RJ","Fluminense-RJ","RJ",2,1,2019,22
                2019-05-28 16:00:00,"Fluminense-RJ","RJ","Flamengo-RJ","RJ",1,0,2019,8
                2019-06-01 16:00:00,"Palmeiras-SP","SP","Santos-SP","SP",3,0,2019,9
                2019-06-02 16:00:00,"Atlético-MG","MG","Flamengo-RJ","RJ",1,1,2019,9
                2019-06-03 16:00:00,"Atlético-PR","PR","Palmeiras-SP","SP",0,2,2019,9
                2022-08-01 16:00:00,"Corinthians-SP","SP","Palmeiras-SP","SP",0,1,2022,20
                2022-08-05 16:00:00,"Corinthians-SP","SP","Flamengo-RJ","RJ",2,2,2022,21
                """);
        // Overlaps Flamengo-Fluminense 2019 Round 22 above; must be de-duplicated.
        write(dir, SoccerData.FILE_NOVO_BRASILEIRAO, """
                "ID","Data","Ano","Rodada","Equipe_mandante","Equipe_visitante","Gols_mandante","Gols_visitante","Mandante_UF","Visitante_UF","Vencedor","Arena","OBS"
                2019.01.0001,03/09/2019,2019,22,Flamengo,Fluminense,2,1,RJ,RJ,Mandante,Maracanã,
                2003.01.0001,29/03/2003,2003,1,Guarani,Vasco,4,2,SP,RJ,Mandante,Brinco de Ouro,
                """);
        write(dir, SoccerData.FILE_CUP, """
                "round","datetime","home_team","away_team","home_goal","away_goal","season"
                "1",2012-03-07 16:00:00,"Boavista Sport Club (antigo Esporte Clube Barreira) - RJ","América - MG",0,0,2012
                "8",2019-12-08 16:00:00,"Flamengo-RJ","Athletico-PR",1,0,2019
                "7",2019-11-20 16:00:00,"Flamengo-RJ","Sao Paulo",2,1,2019
                "8",2019-12-09 16:00:00,"Grêmio","Palmeiras-SP",0,3,2019
                """);
        write(dir, SoccerData.FILE_LIBERTADORES, """
                "datetime","home_team","away_team","home_goal","away_goal","season","stage"
                2019-02-13 22:00:00,"Nacional (URU)","Flamengo-RJ","2","2",2019,"group stage"
                2019-11-23 18:00:00,"Flamengo-RJ","River Plate (ARG)","1","0",2019,"final"
                """);
        write(dir, SoccerData.FILE_BR_FOOTBALL, """
                tournament,home,home_goal,away_goal,away,home_corner,away_corner,home_attack,away_attack,home_shots,away_shots,time,date,ht_diff,at_diff,ht_result,at_result,total_corners
                Serie A,Flamengo,3.0,0.0,Santos,5.0,4.0,1.0,1.0,1.0,1.0,20:00:00,2019-10-27,0.0,0.0,DRAW,DRAW,9.0
                Serie B,Sport,1.0,0.0,Avai,1.0,1.0,1.0,1.0,1.0,1.0,20:00:00,2019-10-27,0.0,0.0,DRAW,DRAW,2.0
                Serie A,Sao Paulo,0.0,0.0,Corinthians,1.0,1.0,1.0,1.0,1.0,1.0,20:00:00,2019-10-28,0.0,0.0,DRAW,DRAW,2.0
                """);
        write(dir, SoccerData.FILE_FIFA, """
                ﻿,ID,Name,Age,Photo,Nationality,Flag,Overall,Potential,Club,Club Logo,Value,Wage,Special,Preferred Foot,International Reputation,Weak Foot,Skill Moves,Work Rate,Body Type,Real Face,Position,Jersey Number,Joined,Loaned From,Contract Valid Until,Height,Weight
                0,158023,L. Messi,31,x,Argentina,x,94,94,FC Barcelona,x,€110.5M,€565K,2202,Left,5,4,4,Medium/ Medium,Messi,Yes,RF,10,"Jul 1, 2004",,2021,5'7,159lbs
                1,1,Gabriel Barbosa,22,x,Brazil,x,82,84,CR Flamengo,x,€20M,€100K,1500,Right,3,3,3,High/ Low,Gabigol,Yes,ST,9,"Jul 1, 2016",,2021,5'9,150lbs
                2,2,Diego Ribas,33,x,Brazil,x,80,80,CR Flamengo,x,€5M,€50K,1400,Right,3,3,3,High/ Low,Diego,Yes,CAM,10,"Jul 1, 2016",,2021,5'8,150lbs
                3,3,Arrascaeta,25,x,Uruguay,x,79,81,CR Flamengo,x,€3M,€40K,1300,Right,3,3,3,High/ Low,Arrascaeta,Yes,LM,14,"Jul 1, 2016",,2021,5'8,150lbs
                4,4,Alisson,26,x,Brazil,x,89,93,Liverpool,x,€60M,€150K,2000,Right,4,3,1,Medium/ Medium,Alisson,Yes,GK,1,"Jul 1, 2018",,2023,6'3,176lbs
                5,5,Fabinho,25,x,Brazil,x,86,88,Liverpool,x,€50M,€120K,1900,Right,3,2,2,Medium/ Medium,Fabinho,Yes,CDM,3,"Jul 1, 2018",,2023,6'0,168lbs
                """);
        return dir;
    }

    private static void write(Path dir, String name, String content) throws IOException {
        Files.createDirectories(dir);
        Files.writeString(dir.resolve(name), content, StandardCharsets.UTF_8);
    }
}
