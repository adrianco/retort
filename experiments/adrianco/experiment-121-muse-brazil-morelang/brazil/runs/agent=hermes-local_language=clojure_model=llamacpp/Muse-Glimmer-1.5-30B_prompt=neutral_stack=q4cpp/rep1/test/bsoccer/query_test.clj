(ns bsoccer.query-test
  (:require [clojure.test :refer [deftest is testing use-fixtures]]
            [bsoccer.loader :as loader]
            [bsoccer.query :as q]
            [bsoccer.fixtures :as fx])
  (:import [java.io File]))

(def db (atom nil))

(use-fixtures :once (fn [f] (reset! db (loader/load-all (str (fx/make-fixture-dir)))) (f)))

(deftest loads-all-fixture-files
  (is (= 5 (count (:matches @db)))) (is (= 3 (count (:players @db))))
  (is (contains? (:sources @db) "novo_campeonato_brasileiro.csv")))

(deftest find-matches-by-team-any-spelling
  (testing "Given loaded data, When searching 'Palmeiras-SP' Then all 3 meetings with Flamengo appear"
    (is (= 3 (count (q/find-matches @db {:team "Palmeiras-SP"})))))
  (testing "date range and competition filters"
    (is (= 1 (count (q/find-matches @db {:from "2023-03-01" :to "2023-03-01"}))))
    (is (= 1 (count (q/find-matches @db {:competition "Copa do Brasil"}))))))

(deftest head-to-head-record
  (let [h (q/head-to-head @db "Flamengo" "Palmeiras")]
    (is (= 3 (count (:matches h)))) (is (= 2 (:a-wins h))) (is (= 1 (:draws h))) (is (= 0 (:b-wins h)))))

(deftest team-stats-home-only
  (let [s (q/team-stats @db "Flamengo" {:home-only? true})]
    (is (= 4 (:matches s))) (is (= 4 (:wins s))) (is (= 10 (:goals-for s))) (is (= 2 (:goals-against s)))))

(deftest standings-ordered-by-points
  (let [t (q/standings @db "Brasileirao" 2023)]
    (is (= "Flamengo" (:name (first t)))) (is (= 7 (:points (first t))))))

(deftest player-search
  (is (= 2 (count (q/search-players @db {:nationality "Brazil"}))))
  (is (= "Gabriel Barbosa" (:name (first (q/search-players @db {:name "gabriel"}))))))
(deftest top-brazilians (is (= "Neymar Jr" (:name (first (q/top-players @db {:nationality "Brazil"}))))))

(deftest biggest-wins-and-averages
  (is (= 3 (Math/abs (- (:home-goals (first (q/biggest-wins @db))) (:away-goals (first (q/biggest-wins @db)))))))
  (is (some? (:avg-goals-per-match (q/averages @db)))))

(deftest latest-and-derbies
  (is (= "2023-04-01" (str (:date (q/latest-match @db "Flamengo" "Palmeiras")))))
  (is (= 3 (count (q/derby-matches @db {:season 2023})))))

(deftest head-to-head-counts-away-wins-for-both-teams
  ;; Regression: previously :a-wins only counted home wins and :b-wins
  ;; actually counted :a's away wins. Fixtures must include away wins
  ;; for BOTH teams, plus a draw, and the swapped call must be symmetric.
  (let [db {:matches [{:home "Flamengo" :home-key "flamengo" :away "Palmeiras" :away-key "palmeiras"
                       :home-goals 2 :away-goals 1 :date (java.time.LocalDate/of 2023 1 1) :season 2023}
                      {:home "Palmeiras" :home-key "palmeiras" :away "Flamengo" :away-key "flamengo"
                       :home-goals 0 :away-goals 3 :date (java.time.LocalDate/of 2023 2 1) :season 2023}
                      {:home "Palmeiras" :home-key "palmeiras" :away "Flamengo" :away-key "flamengo"
                       :home-goals 1 :away-goals 0 :date (java.time.LocalDate/of 2023 3 1) :season 2023}
                      {:home "Flamengo" :home-key "flamengo" :away "Palmeiras" :away-key "palmeiras"
                       :home-goals 1 :away-goals 1 :date (java.time.LocalDate/of 2023 4 1) :season 2023}
                      {:home "Flamengo" :home-key "flamengo" :away "Santos" :away-key "santos"
                       :home-goals 5 :away-goals 0 :date (java.time.LocalDate/of 2023 5 1) :season 2023}]}
        h (q/head-to-head db "Flamengo" "Palmeiras")
        swapped (q/head-to-head db "Palmeiras" "Flamengo")]
    (is (= 4 (count (:matches h))))
    (is (= 2 (:a-wins h)))          ; 1 home win + 1 away win
    (is (= 1 (:b-wins h)))          ; 1 home win (Palmeiras at home)
    (is (= 1 (:draws h)))
    (is (= (+ (:a-wins h) (:b-wins h) (:draws h)) (count (:matches h))))
    (is (= (:b-wins h) (:a-wins swapped)))
    (is (= (:a-wins h) (:b-wins swapped)))
    (is (= (:draws h) (:draws swapped)))))

(deftest competition-accent-and-string-season
  (is (= 4 (count (q/find-matches @db {:competition "Brasileirão"}))))
  (is (= 4 (count (q/find-matches @db {:team "Flamengo" :season "2023"}))))
  (is (= "Flamengo" (:name (first (q/standings @db "Brasileirão" "2023"))))))

(deftest real-data-head-to-head-invariants
  (let [f (File. "data/kaggle/Brasileirao_Matches.csv")]
    (when (.exists f)
      (let [db (loader/load-all "data/kaggle")
            h (q/head-to-head db "Flamengo" "Fluminense")
            swapped (q/head-to-head db "Fluminense" "Flamengo")]
        (is (pos? (count (:matches h))))
        (is (= (+ (:a-wins h) (:b-wins h) (:draws h)) (count (:matches h))))
        (is (= (:a-wins h) (:b-wins swapped)))
        (is (= (:b-wins h) (:a-wins swapped)))))))

(deftest real-data-loads-when-present
  (let [f (File. "data/kaggle/Brasileirao_Matches.csv")]
    (when (.exists f)
      (let [db (loader/load-all "data/kaggle")]
        (is (> (count (:matches db)) 20000))
        (is (> (count (:players db)) 15000))
        (is (pos? (count (q/find-matches db {:team "Flamengo" :season 2019}))))
        (is (seq (q/standings db "Brasileirao" 2019)))))))
