(ns brazilian-soccer.query-test
  "Feature: Answer match, team, standings, statistic and player questions.

  Most scenarios run against a small hand-built fixture whose expected answers were worked out by hand.
  The last section runs the same kinds of questions against the real datasets."
  (:require [brazilian-soccer.data :as data]
            [brazilian-soccer.format :as fmt]
            [brazilian-soccer.normalize :as n]
            [brazilian-soccer.players :as players]
            [brazilian-soccer.query :as q]
            [clojure.test :refer [deftest is testing use-fixtures]])
  (:import [java.time LocalDate]))

(defn- mt [date home hg away ag comp round]
  {:date (LocalDate/parse date) :competition comp :round round
   :home (n/parse-team home) :away (n/parse-team away)
   :home-goals hg :away-goals ag :source "fixture"})

(def fixture-matches
  [(mt "2020-03-01" "Flamengo-RJ" 2 "Fluminense-RJ" 1 "brasileirao-a" "1")
   (mt "2020-03-08" "Fluminense-RJ" 0 "Flamengo-RJ" 0 "brasileirao-a" "2")
   (mt "2020-04-01" "Palmeiras-SP" 3 "Corinthians-SP" 0 "brasileirao-a" "3")
   (mt "2020-04-08" "Corinthians-SP" 1 "Palmeiras-SP" 1 "brasileirao-a" "4")
   (mt "2020-05-01" "Flamengo-RJ" 0 "Palmeiras-SP" 1 "brasileirao-a" "5")
   (mt "2020-06-10" "Flamengo-RJ" 3 "Corinthians-SP" 1 "copa-do-brasil" "Final")
   (mt "2021-02-01" "Palmeiras-SP" 2 "Flamengo-RJ" 2 "brasileirao-a" "1")])

(def fixture-players
  [{:name "Neymar Jr" :nationality "Brazil" :club "Paris Saint-Germain" :position "LW" :overall 92 :age 29}
   {:name "Gabriel Barbosa" :nationality "Brazil" :club "Flamengo" :position "ST" :overall 85 :age 25}
   {:name "Alisson" :nationality "Brazil" :club "Liverpool" :position "GK" :overall 89 :age 28}
   {:name "Thiago Silva" :nationality "Brazil" :club "Chelsea" :position "CB" :overall 86 :age 35}
   {:name "Lionel Messi" :nationality "Argentina" :club "Inter Miami" :position "RW" :overall 90 :age 36}])

(def fixture-db {:matches (data/build-matches fixture-matches) :players fixture-players})

(deftest resolving-competitions
  (testing "Scenario: free text names map to competition keys"
    (is (= "brasileirao-a" (q/resolve-competition "Brasileirão")))
    (is (= "brasileirao-b" (q/resolve-competition "serie b")))
    (is (= "copa-do-brasil" (q/resolve-competition "Copa do Brasil")))
    (is (= "libertadores" (q/resolve-competition "Copa Libertadores")))
    (is (nil? (q/resolve-competition "Premier League")))))

(deftest match-queries
  (testing "Scenario: find matches for a team, most recent first"
    (let [res (q/find-matches fixture-db {:team "Flamengo"})]
      (is (= 5 (:total res)))
      (is (= "2021-02-01" (str (:date (first (:matches res))))))))

  (testing "Scenario: find matches for a team in one season and competition"
    (let [res (q/find-matches fixture-db {:team "Flamengo" :season 2020 :competition "Brasileirão"})]
      (is (= 3 (:total res)))))

  (testing "Scenario: a team's matches can be limited to home games"
    (is (= 2 (:total (q/find-matches fixture-db {:team "Flamengo" :season 2020 :competition "Brasileirão" :venue "home"})))))

  (testing "Scenario: a date range is inclusive"
    (is (= 2 (:total (q/find-matches fixture-db {:team "Flamengo" :from (LocalDate/of 2020 3 8) :to (LocalDate/of 2020 5 1)})))))

  (testing "Scenario: a team name variation matches the same team"
    (is (= 3 (:total (q/find-matches fixture-db {:team "Flamengo-RJ" :season 2020 :competition "brasileirao"})))))

  (testing "Scenario: an unknown team gives no matches"
    (is (zero? (:total (q/find-matches fixture-db {:team "Nonexistent FC"}))))))

(deftest team-records
  (testing "Scenario: Flamengo's 2020 Brasileirão record"
    (let [r (q/team-record fixture-db {:team "Flamengo" :season 2020 :competition "brasileirao"})]
      (is (= 3 (:matches r)))
      (is (= 1 (:wins r)))
      (is (= 1 (:draws r)))
      (is (= 1 (:losses r)))
      (is (= 2 (:goals-for r)))
      (is (= 2 (:goals-against r)))
      (is (= 33.3 (:win-rate r)))))

  (testing "Scenario: Flamengo's home record counts only home games"
    (let [r (q/team-record fixture-db {:team "Flamengo" :season 2020 :competition "brasileirao" :venue "home"})]
      (is (= 2 (:matches r)))
      (is (= 1 (:wins r)))
      (is (= 0 (:draws r)))
      (is (= 1 (:losses r)))
      (is (= 50.0 (:win-rate r)))))

  (testing "Scenario: a team with no matches reports zero and no win rate"
    (let [r (q/team-record fixture-db {:team "Santos" :season 2020})]
      (is (zero? (:matches r)))
      (is (nil? (:win-rate r))))))

(deftest head-to-head
  (testing "Scenario: Flamengo against Fluminense across the fixture"
    (let [{:keys [matches record]} (q/head-to-head fixture-db "Flamengo" "Fluminense")]
      (is (= 2 (count matches)))
      (is (= 1 (:wins record)))
      (is (= 1 (:draws record)))
      (is (= 0 (:losses record)))))

  (testing "Scenario: Flamengo against Palmeiras includes the 2021 meeting"
    (let [{:keys [matches record]} (q/head-to-head fixture-db "Flamengo" "Palmeiras")]
      (is (= 2 (count matches)))
      (is (= 0 (:wins record)))
      (is (= 1 (:draws record)))
      (is (= 1 (:losses record))))))

(deftest standings-and-points
  (testing "Scenario: the 2020 table awards 3/1/0 points and sorts by points"
    (let [{:keys [rows]} (q/standings fixture-db {:season 2020})
          by-team (into {} (map (juxt :team identity)) rows)]
      (is (= ["Palmeiras" "Flamengo" "Fluminense" "Corinthians"] (map :team rows)))
      (is (= 7 (:points (by-team "Palmeiras"))))
      (is (= 4 (:points (by-team "Flamengo"))))
      (is (= 1 (:points (by-team "Corinthians"))))
      (is (= 1 (:points (by-team "Fluminense"))))))

  (testing "Scenario: the cup final is excluded from the league table"
    (let [{:keys [rows]} (q/standings fixture-db {:season 2020})]
      (is (= 3 (:played (first (filter #(= "Flamengo" (:team %)) rows))))))))

(deftest statistics
  (testing "Scenario: goals per match and result rates for the 2020 league"
    (let [s (q/match-statistics fixture-db {:season 2020 :competition "brasileirao"})]
      (is (= 5 (:matches s)))
      (is (= 1.8 (:goals-per-match s)))
      (is (= 40.0 (:home-win-rate s)))
      (is (= 40.0 (:draw-rate s)))
      (is (= 20.0 (:away-win-rate s)))))

  (testing "Scenario: biggest wins are ordered by margin"
    (let [[top] (q/biggest-wins fixture-db {:competition "brasileirao" :limit 1})]
      (is (= "Palmeiras" (get-in top [:home :name])))
      (is (= 3 (:home-goals top)))))

  (testing "Scenario: venue ranking for home teams"
    (let [rows (q/venue-ranking fixture-db {:venue "home" :season 2020 :competition "brasileirao" :limit 2})]
      (is (= ["Palmeiras" "Flamengo"] (map :team rows)))
      (is (= [100.0 50.0] (map :win-rate rows))))))

(deftest player-queries
  (testing "Scenario: Brazilian forwards, best first"
    (let [{:keys [total players]} (players/search-players fixture-db {:nationality "Brazil" :position "forward"})]
      (is (= 2 total))
      (is (= ["Neymar Jr" "Gabriel Barbosa"] (map :name players)))))

  (testing "Scenario: find a player by name fragment"
    (is (= ["Gabriel Barbosa"] (map :name (:players (players/search-players fixture-db {:name "gabriel"}))))))

  (testing "Scenario: filter by club substring and minimum rating"
    (is (= ["Gabriel Barbosa"] (map :name (:players (players/search-players fixture-db {:club "flamengo" :min-overall 80}))))))

  (testing "Scenario: Brazilian players grouped by club"
    (let [rows (players/club-summary fixture-db {})]
      (is (= 4 (count rows)))
      (is (every? #(= 1 (:players %)) rows))))

  (testing "Scenario: cross-file question joins a player's club to its match record"
    (let [{:keys [club record]} (players/player-club-record fixture-db "Gabriel Barbosa" {:season 2020 :competition "brasileirao"})]
      (is (= "Flamengo" club))
      (is (= 3 (:matches record)))))

  (testing "Scenario: an unknown player gives nil"
    (is (nil? (players/player-club-record fixture-db "Nobody Here" {})))))

(def ^:private real-db (atom nil))

(defn- load-real [f]
  (reset! real-db (data/load-db "data/kaggle"))
  (f))

(use-fixtures :once load-real)

(deftest real-data-questions
  (testing "Scenario: the 2019 Brasileirão champion in the dataset is Flamengo with 90 points"
    (let [{:keys [rows]} (q/standings @real-db {:season 2019})
          top (first rows)]
      (is (= "Flamengo" (:team top)))
      (is (= 90 (:points top)))
      (is (= 28 (:won top)))))

  (testing "Scenario: Flamengo against Fluminense has a substantial head-to-head history"
    (let [{:keys [matches record]} (q/head-to-head @real-db "Flamengo" "Fluminense")]
      (is (< 30 (count matches)))
      (is (pos? (+ (:wins record) (:draws record) (:losses record))))))

  (testing "Scenario: Palmeiras' 2023 matches are all in 2023 and sorted newest first"
    (let [{:keys [matches]} (q/find-matches @real-db {:team "Palmeiras" :season 2023 :limit 1000})]
      (is (seq matches))
      (is (every? #(= 2023 (.getYear ^LocalDate (:date %))) matches))
      (is (apply >= (map #(.toEpochDay ^LocalDate (:date %)) matches)))))

  (testing "Scenario: the average goals per Brasileirão match is in a sensible range"
    (let [s (q/match-statistics @real-db {:competition "brasileirao"})]
      (is (< 2.0 (:goals-per-match s) 3.5))))

  (testing "Scenario: a Brazilian player at a Brazilian club is found with that club's record"
    (let [p (first (for [club ["Palmeiras" "Santos" "Corinthians" "Sao Paulo" "Gremio" "Flamengo"]
                         player (:players (players/search-players @real-db {:nationality "Brazil" :club club :limit 1}))]
                     player))
          res (players/player-club-record @real-db (:name p) {:season 2019 :competition "brasileirao"})]
      (is (some? p) "the FIFA data should contain a Brazilian player at a Brazilian club")
      (is (= (:club p) (:club res)))
      (is (pos? (get-in res [:record :matches] 0)))))

  (testing "Scenario: the formatted answer contains the head-to-head summary line"
    (let [txt (fmt/head-to-head-text (q/head-to-head @real-db "Flamengo" "Fluminense"))]
      (is (re-find #"Head-to-head in dataset: Flamengo \d+ wins, Fluminense \d+ wins, \d+ draws" txt)))))
