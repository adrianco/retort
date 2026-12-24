(ns bsoccer.fixtures
  (:require [clojure.java.io :as io])
  (:import [java.nio.file Files]
           [java.nio.file.attribute FileAttribute]))

(defn- write-csv [dir name lines]
  (spit (io/file dir name) (apply str lines)))

(defn make-fixture-dir []
  (let [dir (.toFile (Files/createTempDirectory "bsoccer-test" (into-array FileAttribute [])))]
    (write-csv dir "Brasileirao_Matches.csv"
               ["\"datetime\",\"home_team\",\"home_team_state\",\"away_team\",\"away_team_state\",\"home_goal\",\"away_goal\",\"season\",\"round\"\n"
                "2023-01-01 18:00:00,\"Flamengo-RJ\",\"RJ\",\"Palmeiras-SP\",\"SP\",2,1,2023,1\n"
                "2023-02-01 18:00:00,\"Palmeiras-SP\",\"SP\",\"Flamengo-RJ\",\"RJ\",0,0,2023,2\n"
                "2023-03-01 18:00:00,\"Flamengo-RJ\",\"RJ\",\"Santos-SP\",\"SP\",3,0,2023,3\n"])
    (write-csv dir "Brazilian_Cup_Matches.csv"
               ["\"round\",\"datetime\",\"home_team\",\"away_team\",\"home_goal\",\"away_goal\",\"season\"\n"
                "\"Final\",2023-04-01 20:00:00,\"Flamengo\",\"Palmeiras\",1,0,2023\n"])
    (write-csv dir "novo_campeonato_brasileiro.csv"
               ["ID,Data,Ano,Rodada,Equipe_mandante,Equipe_visitante,Gols_mandante,Gols_visitante,Mandante_UF,Visitante_UF,Vencedor,Arena,OBS\n"
                "2003.01.0001,01/05/2003,2003,1,Flamengo,Santos,4,1,SP,SP,Mandante,Maracana,\n"])
    (write-csv dir "fifa_data.csv"
               [",ID,Name,Age,Nationality,Overall,Potential,Club,Position,Jersey Number,Height,Weight,Preferred Foot\n"
                "0,1,Gabriel Barbosa,30,Brazil,85,88,Flamengo,ST,9,6'2,180lbs,Right\n"
                "1,2,Neymar Jr,31,Brazil,92,94,Paris Saint-Germain,LW,10,5'8,150lbs,Left\n"
                "2,3,L. Messi,31,Argentina,94,94,FC Barcelona,RF,10,5'7,159lbs,Left\n"])
    dir))
