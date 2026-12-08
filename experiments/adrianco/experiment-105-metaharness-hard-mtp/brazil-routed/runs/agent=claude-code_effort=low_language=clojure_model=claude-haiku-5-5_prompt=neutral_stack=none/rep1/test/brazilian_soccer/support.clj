(ns brazilian-soccer.support
  "Shared fixtures: the real Kaggle dataset (loaded once, lazily) and a small
  hand-built dataset whose expected answers can be worked out by hand."
  (:require [brazilian-soccer.data :as data]
            [brazilian-soccer.normalize :as n]))

(def real-dataset
  "The full dataset from data/kaggle, relative to the project root."
  (delay (data/load-dataset data/default-data-dir)))

(defn- match [comp date home hg away ag]
  {:competition comp
   :date        (n/parse-date date)
   :season      (.getYear (n/parse-date date))
   :round       nil
   :home        (n/parse-team home)
   :away        (n/parse-team away)
   :home-goals  hg
   :away-goals  ag
   :source      "synthetic"})

(def synthetic-dataset
  "Four Brasileirão 2023 matches and two Copa do Brasil ties.

  Alpha-SP beat Beta-RJ 2-0 at home (2023-04-01), lost 0-1 at home to Gamma-MG
  (2023-06-01), drew 1-1 away at Beta-RJ (2023-08-01).
  Beta-RJ beat Gamma-MG 3-1 at home (2023-05-01).
  Copa do Brasil: Alpha-SP 3-0 Gamma-MG (2023-03-01, away-team Gamma), then a
  2023-03-15 Gamma-MG 1-1 Alpha-SP."
  {:matches
   [(match :brasileirao-a "2023-04-01" "Alpha-SP" 2 "Beta-RJ" 0)
    (match :brasileirao-a "2023-05-01" "Beta-RJ" 3 "Gamma-MG" 1)
    (match :brasileirao-a "2023-06-01" "Alpha-SP" 0 "Gamma-MG" 1)
    (match :brasileirao-a "2023-08-01" "Beta-RJ" 1 "Alpha-SP" 1)
    (match :copa-do-brasil "2023-03-01" "Alpha-SP" 3 "Gamma-MG" 0)
    (match :copa-do-brasil "2023-03-15" "Gamma-MG" 1 "Alpha-SP" 1)
    (match :brasileirao-a "2022-05-01" "Alpha-SP" 1 "Beta-RJ" 1)]
   :players
   [{:id 1 :name "Ana Silva" :age 24 :nationality "Brazil" :overall 88 :club "Alpha FC"
     :position "ST" :jersey 9 :value nil :wage nil :foot "Right" :potential 90}
    {:id 2 :name "Bruno Costa" :age 30 :nationality "Brazil" :overall 75 :club "Alpha FC"
     :position "GK" :jersey 1 :value nil :wage nil :foot "Right" :potential 75}
    {:id 3 :name "Carlos Diaz" :age 27 :nationality "Argentina" :overall 91 :club "Beta Club"
     :position "CM" :jersey 8 :value nil :wage nil :foot "Left" :potential 91}
    {:id 4 :name "Dani Oliveira" :age 21 :nationality "Brazil" :overall 62 :club "Gamma"
     :position "ST" :jersey 11 :value nil :wage nil :foot "Left" :potential 80}]
   :sources {"synthetic" 7}})
