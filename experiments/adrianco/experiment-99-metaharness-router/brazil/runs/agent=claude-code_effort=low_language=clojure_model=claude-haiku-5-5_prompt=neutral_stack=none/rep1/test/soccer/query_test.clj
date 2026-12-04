;; Context block
;; File:    test/soccer/query_test.clj
;; Purpose: BDD-style scenarios for the query layer. Exact-value checks use the
;;          hand-written fixture in soccer.test-support; real-data checks use the
;;          bundled CSVs and assert on facts the spec gives.
(ns soccer.query-test
  (:require [clojure.test :refer [deftest is testing]]
            [soccer.query :as q]
            [soccer.test-support :refer [small-db real-db]]))

(def db @real-db)

;; ----------------------------------------------------------- fixture scenarios

(deftest scenario-find-matches-between-two-teams
  ;; Given the fixture has two Flamengo-Fluminense games in 2023
  ;; When I search for Flamengo matches against Fluminense
  ;; Then I receive both, newest first, each with date, score and competition
  (let [r (q/search-matches small-db {:team "Flamengo" :opponent "Fluminense" :season 2023})]
    (is (= 2 (:total r)))
    (is (= "2023-09-03" (:date (first (:matches r)))))
    (is (= "Flamengo 2-1 Fluminense (Brasileirao Serie A)"
           (:summary (first (:matches r)))))))

(deftest scenario-summary-omits-missing-round
  (let [r (q/search-matches small-db {:team "Flamengo" :competition "Copa do Brasil"})]
    (is (= 1 (:total r)))
    (is (= "Flamengo 1-1 Palmeiras (Copa do Brasil)" (:summary (first (:matches r)))))))

(deftest scenario-search-respects-venue-and-limit
  (let [home (q/search-matches small-db {:team "Palmeiras" :venue "home" :season 2023})
        away (q/search-matches small-db {:team "palmeiras" :venue :away :season 2023})
        lim  (q/search-matches small-db {:team "Palmeiras" :limit 1})]
    (is (= 2 (:total home)))
    (is (= 2 (:total away)))
    (is (= 1 (count (:matches lim))))
    ;; 4 Palmeiras games in 2023 + 1 Copa do Brasil game in 2019
    (is (= 5 (:total lim)))))

(deftest scenario-team-record-for-a-season
  ;; Given Palmeiras played four 2023 Brasileirão games (2W 2D 0L, 7 scored, 3 conceded)
  ;; When I request the team record
  ;; Then the record and win rate are correct
  (let [r (q/team-record small-db {:team "Palmeiras" :season 2023 :competition "Brasileirao"})]
    (is (= 4 (:matches r)))
    (is (= 2 (:wins r)))
    (is (= 2 (:draws r)))
    (is (= 0 (:losses r)))
    (is (= 7 (:goals-for r)))
    (is (= 3 (:goals-against r)))
    (is (= 50.0 (:win-rate r)))))

(deftest scenario-team-record-by-venue
  (let [home (q/team-record small-db {:team "Palmeiras" :season 2023 :venue :home})
        away (q/team-record small-db {:team "Palmeiras" :season 2023 :venue :away})]
    (is (= 2 (:matches home)))
    (is (= 1 (:wins home)))
    (is (= 1 (:wins away)))
    (is (= 0 (:losses away)))))

(deftest scenario-team-record-with-no-games-has-no-win-rate
  (let [r (q/team-record small-db {:team "Corinthians" :season 1999})]
    (is (= 0 (:matches r)))
    (is (nil? (:win-rate r)))))

(deftest scenario-head-to-head-summary
  ;; Given Flamengo won 2-1 at home and lost 0-1 away to Fluminense in 2023
  (let [r (q/head-to-head small-db {:team-a "Flamengo" :team-b "Fluminense" :season 2023})]
    (is (= 2 (:matches r)))
    (is (= 1 (:a-wins r)))
    (is (= 1 (:b-wins r)))
    (is (= 0 (:draws r)))
    (is (= 2 (:a-goals r)))
    (is (= 2 (:b-goals r)))
    (is (= 2 (count (:recent r))))))

(deftest scenario-standings-are-calculated-from-results
  ;; Given the fixture 2023 Brasileirão results
  ;; Then Palmeiras top the table on 8 points, with Flamengo ahead of Fluminense on goal difference
  (let [t (q/standings small-db {:season 2023})
        rows (:teams t)
        at (fn [name] (first (filter #(= name (:team %)) rows)))]
    (is (= "Palmeiras" (:team (first rows))))
    (is (= 8 (:points (first rows))))
    (is (= 1 (:position (first rows))))
    (is (= 3 (:points (at "Flamengo"))))
    (is (= 3 (:points (at "Fluminense"))))
    (is (= 1 (:won (at "Flamengo"))))
    (is (= 5 (count rows)))))

(deftest scenario-standings-require-a-season
  (is (thrown-with-msg? clojure.lang.ExceptionInfo #"season is required"
                        (q/standings small-db {}))))

(deftest scenario-match-statistics
  ;; Given six 2023 Brasileirão games: 3 home wins, 1 away win, 2 draws, 14 goals
  (let [s (q/match-statistics small-db {:season 2023 :competition "Brasileirao Serie A"})]
    (is (= 6 (:matches s)))
    (is (= 2.33 (:avg_goals_per_match s)))
    (is (= 50.0 (:home_win_rate s)))
    (is (= 16.7 (:away_win_rate s)))
    (is (= 33.3 (:draw_rate s)))))

(deftest scenario-biggest-wins-are-ordered-by-margin
  (let [w (q/biggest-wins small-db {:competition "Brasileirao Serie A"})]
    (is (= 5 (:margin (first (:matches w)))))
    (is (= "Flamengo 5-0 Gremio (Brasileirao Serie A)" (:summary (first (:matches w)))))))

(deftest scenario-player-search-by-name-and-club
  (let [r (q/search-players small-db {:name "neymar"})]
    (is (= 1 (:total r)))
    (is (= 92 (:overall (first (:players r))))))
  (let [r (q/search-players small-db {:club "flamengo"})]
    (is (= ["Gabriel Barbosa"] (map :name (:players r))))))

(deftest scenario-player-filters-combine-and-sort-by-rating
  (let [r (q/search-players small-db {:nationality "Brazil" :min_overall 85})]
    (is (= ["Neymar Jr" "Alisson"] (map :name (:players r))))
    (is (= 90.5 (:average_overall r)))))

(deftest scenario-validation-errors-are-reported
  (testing "blank team"
    (is (thrown-with-msg? clojure.lang.ExceptionInfo #"team name is required"
                          (q/team-record small-db {:team "   "}))))
  (testing "team with no recognisable name"
    (is (thrown-with-msg? clojure.lang.ExceptionInfo #"unrecognised team"
                          (q/team-record small-db {:team "(-)"}))))
  (testing "bad date"
    (is (thrown-with-msg? clojure.lang.ExceptionInfo #"must be a date"
                          (q/search-matches small-db {:team "Flamengo" :from "yesterday"})))))

;; ----------------------------------------------------------- real-data scenarios

(deftest scenario-real-flamengo-fluminense-2023
  ;; Given the bundled dataset
  ;; When I search for Flamengo vs Fluminense in 2023
  ;; Then I get the dataset's games, each with a score and competition
  (let [r (q/search-matches db {:team "Flamengo" :opponent "Fluminense" :season 2023})]
    ;; 4 games in the bundled data: 2 Copa do Brasil + 2 Brasileirão (extended file)
    (is (= 4 (:total r)))
    (is (= 2 (count (filter #(= "Brasileirao Serie A" (:competition %)) (:matches r)))))
    (is (every? #(re-matches #"\d+-\d+" (str (:home_goals %) "-" (:away_goals %)))
                (:matches r)))
    (is (every? :competition (:matches r)))))

(deftest scenario-real-team-names-are-interchangeable
  ;; Given the spec's example "Palmeiras-SP" versus "Palmeiras"
  (let [a (q/team-record db {:team "Palmeiras-SP" :season 2023})
        b (q/team-record db {:team "Sociedade Esportiva Palmeiras" :season 2023})]
    (is (= (:matches a) (:matches b)))
    (is (pos? (:matches a)))))

(deftest scenario-real-2019-brasileirao-champion
  ;; Given the historical 2003-2019 file covers 2019
  ;; Then the calculated 2019 table has Flamengo as champion
  (let [rows (:teams (q/standings db {:season 2019}))]
    (is (= "Flamengo" (:team (first rows))))
    (is (= 90 (:points (first rows))))))

(deftest scenario-real-searches-are-fast
  ;; Spec: simple lookups < 2s, aggregates < 5s.
  (let [t0 (System/nanoTime)
        _  (q/search-matches db {:team "Flamengo"})
        _  (q/match-statistics db {})
        ms (/ (- (System/nanoTime) t0) 1e6)]
    (is (< ms 5000.0) (str "took " ms " ms"))))

(deftest scenario-real-player-lookup
  (let [r (q/search-players db {:nationality "Brazil" :min_overall 85})]
    (is (pos? (:total r)))
    (is (every? #(>= (:overall %) 85) (:players r)))))
