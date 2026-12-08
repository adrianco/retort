(ns brazilian-soccer.queries-test
  "Behaviour of the query layer, checked against the hand-built synthetic dataset
  in `brazilian-soccer.support` so every expected value can be worked out by hand."
  (:require [clojure.test :refer [deftest is testing]]
            [brazilian-soccer.queries :as q]
            [brazilian-soccer.support :refer [synthetic-dataset real-dataset]]))

(def ^:private ds synthetic-dataset)

(deftest given-team-in-two-competitions_when-team-record-then-totals-cover-both
  ;; Given Alpha-SP plays 3 league games and 2 cup ties in 2023
  ;; When the 2023 record is requested without a competition
  ;; Then all 5 games are counted: 2 wins, 2 draws, 1 loss, 7 scored, 3 conceded
  (let [r (q/team-record ds {:team "Alpha-SP" :season "2023"})]
    (is (= "Alpha-SP" (:team r)))
    (is (= 5 (:matches r)))
    (is (= 2 (:wins r)))
    (is (= 2 (:draws r)))
    (is (= 1 (:losses r)))
    (is (= 7 (:goals-for r)))
    (is (= 3 (:goals-against r)))
    (is (= 40.0 (:win-rate r)))))

(deftest given-competition-filter_when-team-record-then-only-that-competition-counts
  ;; Given the same team
  ;; When restricted to Brasileirão Série A (the spec's "serie a" alias)
  ;; Then only the 3 league games count
  (let [r (q/team-record ds {:team "Alpha" :season "2023" :competition "serie a"})]
    (is (= 3 (:matches r)))
    (is (= 1 (:wins r)))
    (is (= 1 (:draws r)))
    (is (= 1 (:losses r)))
    (is (= 33.3 (:win-rate r)))))

(deftest given-venue-filter_when-team-record-then-only-home-games_count
  ;; Given Alpha-SP's home games across all seasons (4: two league, one cup, one 2022)
  (let [r (q/team-record ds {:team "Alpha-SP" :venue "home"})]
    (is (= 4 (:matches r)))
    (is (= 2 (:wins r)))
    (is (= 1 (:draws r)))
    (is (= 1 (:losses r)))
    (is (= 50.0 (:win-rate r)))))

(deftest given-team-without-matches_when-team-record-then-nil
  (is (nil? (q/team-record ds {:team "Nobody FC" :season "2023"}))))

(deftest given-two-teams_when-head-to-head-then-record-and-goals-from-both_sides
  ;; Given Alpha-SP and Beta-RJ met in 2023 and 2022
  ;; Then Alpha won once (2-0), drew twice; goals are summed per side
  (let [h (q/head-to-head ds {:team-a "Alpha" :team-b "Beta"})]
    (is (= 3 (count (:matches h))))
    (is (= 1 (:a-wins h)))
    (is (= 0 (:b-wins h)))
    (is (= 2 (:draws h)))
    (is (= 4 (:a-goals h)))
    (is (= 2 (:b-goals h)))
    (is (= "Alpha" (:team-a h)))
    (is (= "Beta" (:team-b h)))))

(deftest given-head-to-head-in-one-season_when-queried-then-season-scope-applies
  ;; Given Alpha and Gamma met three times in 2023 across league and cup
  (let [h (q/head-to-head ds {:team-a "Alpha" :team-b "Gamma" :season "2023"})]
    (is (= 3 (count (:matches h))))
    (is (= 1 (:a-wins h)))
    (is (= 1 (:b-wins h)))
    (is (= 1 (:draws h)))))

(deftest given-pair-who-never_met_when-head-to-head-then-nil
  (is (nil? (q/head-to-head ds {:team-a "Alpha" :team-b "Delta"}))))

(deftest given-league-season_when-standings-then-sorted-by-points-then-goal-difference
  ;; Alpha: 4 pts, GD +1. Beta: 4 pts, GD 0. Gamma: 3 pts, GD -1.
  (let [table (q/standings ds {:season "2023"})]
    (is (= ["Alpha-SP" "Beta-RJ" "Gamma-MG"] (map :team table)))
    (is (= [4 4 3] (map :points table)))
    (is (= [1 2 3] (map :position table)))
    (is (= [1 0 -1] (map :gd table)))
    (is (= {:played 3 :wins 1 :draws 1 :losses 1} (select-keys (first table) [:played :wins :draws :losses])))))

(deftest given-no-competition_when-standings-then-league-is-the-default
  ;; The Copa do Brasil ties must not appear in the league table
  (is (= 3 (count (q/standings ds {:season "2023"})))))

(deftest given-season-with-matches_when-league-stats-then-averages-and-percentages
  ;; 4 league matches in 2023, 9 goals in total
  (let [s (q/league-stats ds {:season "2023"})]
    (is (= 4 (:matches s)))
    (is (= 9 (:goals s)))
    (is (= 2.25 (:goals-per-match s)))
    (is (= 50.0 (:home-win-pct s)))
    (is (= 25.0 (:draw-pct s)))
    (is (= 25.0 (:away-win-pct s)))
    (is (= 2 (let [m (:biggest-win s)] (Math/abs (long (- (:home-goals m) (:away-goals m)))))))))

(deftest given-two-seasons_when-compare-by-team-then-each-record-returned
  (let [c (q/compare-seasons ds {:season-a "2022" :season-b "2023" :team "Alpha"})]
    (is (= 1 (get-in c [:a :matches])))
    (is (= 1 (get-in c [:a :draws])))
    (is (= 5 (get-in c [:b :matches])))))

(deftest given-two-seasons_when-compare-league-then-stats-returned
  (let [c (q/compare-seasons ds {:season-a "2022" :season-b "2023"})]
    (is (= 1 (get-in c [:a :matches])))
    (is (= 4 (get-in c [:b :matches])))))

(deftest given-many-matches_when-find-then-newest-first-with-total-and-limit
  ;; Alpha appears in 6 matches; the limit returns only the 2 newest
  (let [r (q/find-matches ds {:team "Alpha" :limit 2})]
    (is (= 6 (:total r)))
    (is (= ["2023-08-01" "2023-06-01"] (map (comp str :date) (:matches r))))))

(deftest given-venue_when-find-then-only-that_side_is_returned
  (is (= 4 (:total (q/find-matches ds {:team "Alpha" :venue "home"})))))

(deftest given-date-range_when-find-then-inclusive-of-bounds-only
  ;; From 2023-05-01 onwards Alpha has 2 league matches and the 2 cup ties from March are excluded
  (is (= 2 (:total (q/find-matches ds {:team "Alpha" :date-from "2023-05-01"})))))

(deftest given-opponent_when-find-then-head-to-head-matches_only
  (is (= 3 (:total (q/find-matches ds {:team "Alpha" :opponent "Gamma"})))))

(deftest given-unknown-stage_when-find-then-no-matches
  (is (zero? (:total (q/find-matches ds {:team "Alpha" :stage "final"})))))

(deftest given-invalid-competition_when-queried-then-error-not-silent-widening
  ;; An unknown competition must not fall back to "all competitions"
  (is (thrown-with-msg? clojure.lang.ExceptionInfo #"Invalid competition"
                        (q/find-matches ds {:competition "Premier League"}))))

(deftest given-invalid-season_when-queried-then-error
  (is (thrown-with-msg? clojure.lang.ExceptionInfo #"Invalid season"
                        (q/find-matches ds {:season "twenty"}))))

(deftest given-brazilian-players_when-searched-then-filters-combine
  ;; Given Brazilian players with overall at least 70
  (let [r (q/search-players ds {:nationality "Brazil" :min-overall 70})]
    (is (= 2 (:total r)))
    (is (= ["Ana Silva" "Bruno Costa"] (map :name (:players r))))))

(deftest given-club_when-searched-then-accent-and-case-insensitive-substring
  (is (= 2 (:total (q/search-players ds {:club "ALPHA"})))))

(deftest given-position_when-searched-then-exact-match
  (is (= ["Ana Silva" "Dani Oliveira"]
         (map :name (:players (q/search-players ds {:position "st"}))))))

(deftest given-player-name_when-searched-then-partial-match
  (is (= ["Ana Silva"] (map :name (:players (q/search-players ds {:name "silva"}))))))

(deftest given-limit_when-searched-then-total-still-reported
  (let [r (q/search-players ds {:limit 1})]
    (is (= 4 (:total r)))
    (is (= 1 (count (:players r))))
    (is (= "Carlos Diaz" (:name (first (:players r)))) "highest overall first")))

(deftest given-real-dataset_when-standings-2023-then-table-is-populated
  ;; Smoke test on the real data: a full Série A season has 20 clubs
  (let [table (q/standings @real-dataset {:season "2023"})]
    (is (= 20 (count table)))
    (is (apply >= (map :points table)))))

(deftest given-real-dataset_when-head-to-head-fla-flu-then-matches-found
  (let [h (q/head-to-head @real-dataset {:team-a "Flamengo" :team-b "Fluminense"})]
    (is (pos? (count (:matches h))))
    (is (= (count (:matches h)) (+ (:a-wins h) (:b-wins h) (:draws h))))))

(deftest given-real-dataset_when-cup-finals-then-known-two-legged-tie-is-found
  ;; Palmeiras beat Grêmio over two legs in the 2020-edition Copa do Brasil final
  ;; (the cup file labels that edition season 2020; the final was played in 2021)
  (let [finals (:matches (q/find-matches @real-dataset {:competition "Copa do Brasil"
                                                        :season "2020" :stage "final"
                                                        :limit 10}))]
    (is (= 2 (count finals)))
    (is (= #{"2021-02-28" "2021-03-07"} (set (map (comp str :date) finals))))))
