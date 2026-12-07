(ns brazilian-soccer.data-test
  "Feature: Load every provided dataset into one consistent match and player store."
  (:require [brazilian-soccer.data :as data]
            [brazilian-soccer.normalize :as n]
            [clojure.test :refer [deftest is testing use-fixtures]])
  (:import [java.time LocalDate]))

(def ^:private dir "data/kaggle")

(def ^:private db (atom nil))

(defn- load-once [f]
  (reset! db (data/load-db dir))
  (f))

(use-fixtures :once load-once)

(defn- m [date home hg away ag comp]
  {:date (LocalDate/parse date)
   :competition comp
   :home (n/parse-team home)
   :away (n/parse-team away)
   :home-goals hg :away-goals ag
   :source "test"})

(deftest duplicate-results-across-files-are-counted-once
  (testing "Scenario: the same result reported with dates one day apart is kept once"
    (let [a (m "2021-01-06" "Flamengo-RJ" 1 "Fluminense-RJ" 2 "brasileirao-a")
          b (m "2021-01-07" "Flamengo" 1 "Fluminense" 2 "brasileirao-a")]
      (is (= 1 (count (data/dedupe-matches [a b])))))
    (testing "Scenario: a different score on the same day is a different result"
      (let [a (m "2021-01-06" "Flamengo" 1 "Fluminense" 2 "brasileirao-a")
            b (m "2021-01-06" "Flamengo" 0 "Fluminense" 0 "brasileirao-a")]
        (is (= 2 (count (data/dedupe-matches [a b]))))))
    (testing "Scenario: the same result with home and away swapped in another source is still one match"
      (let [a (m "2021-01-06" "Flamengo" 1 "Fluminense" 2 "brasileirao-a")
            b (m "2021-01-06" "Fluminense" 2 "Flamengo" 1 "brasileirao-a")]
        (is (= 1 (count (data/dedupe-matches [a b]))))))))

(deftest stateless-teams-take-their-dominant-state
  (testing "Scenario: a team name seen mostly with one state gets that state"
    (let [suffixed (repeat 9 (m "2020-01-01" "Flamengo-RJ" 1 "Santos-SP" 0 "brasileirao-a"))
          bare (m "2020-02-01" "Flamengo" 1 "Santos-SP" 0 "copa-do-brasil")
          filled (data/fill-states (concat suffixed [bare]))]
      (is (= "RJ" (get-in (last filled) [:home :state])))))
  (testing "Scenario: an ambiguous name keeps no state rather than picking one"
    (let [ms [(m "2020-01-01" "Atletico-MG" 1 "X" 0 "brasileirao-a")
              (m "2020-01-02" "Atletico-GO" 1 "X" 0 "brasileirao-a")
              (m "2020-01-03" "Atletico" 1 "X" 0 "brasileirao-a")]
          filled (data/fill-states ms)]
      (is (nil? (get-in (last filled) [:home :state]))))))

(deftest every-dataset-file-is-loadable
  (testing "Scenario: all six CSV files contribute rows"
    (let [sources (set (map :source (:matches @db)))]
      (is (contains? sources "Brasileirao_Matches.csv"))
      (is (contains? sources "Brazilian_Cup_Matches.csv"))
      (is (contains? sources "Libertadores_Matches.csv"))
      (is (contains? sources "novo_campeonato_brasileiro.csv"))
      (is (contains? sources "BR-Football-Dataset.csv"))))

  (testing "Scenario: the player file loads all rated players"
    (is (= 18207 (count (:players @db))))
    (is (every? #(and (:name %) (:overall %)) (:players @db)))))

(deftest matches-are-well-formed-and-sorted
  (testing "Scenario: every match has two teams, a date, scores and a known competition"
    (is (pos? (count (:matches @db))))
    (is (every? (fn [mt] (and (:date mt) (:competition mt)
                              (seq (get-in mt [:home :base])) (seq (get-in mt [:away :base]))
                              (number? (:home-goals mt)) (number? (:away-goals mt))))
                (:matches @db))))
  (testing "Scenario: matches are ordered by date"
    (let [ds (map :date (:matches @db))]
      (is (= ds (sort ds))))))

(deftest real-dataset-counts-are-plausible
  (testing "Scenario: the Brasileirão 2019 season is not double counted"
    (let [s2019 (filter #(and (= "brasileirao-a" (:competition %)) (= 2019 (:season %))) (:matches @db))]
      (is (<= 370 (count s2019) 380) "a 20-team double round robin has 380 matches")))
  (testing "Scenario: Brazilian Cup and Libertadores both appear"
    (is (some #(= "copa-do-brasil" (:competition %)) (:matches @db)))
    (is (some #(= "libertadores" (:competition %)) (:matches @db)))))
