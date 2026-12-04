;; Context block
;; File:    test/soccer/data_test.clj
;; Purpose: BDD-style scenarios verifying every bundled CSV loads and is queryable
;;          through the unified model (matches and FIFA players).
(ns soccer.data-test
  (:require [clojure.test :refer [deftest is testing]]
            [soccer.test-support :refer [real-db]]
            [soccer.normalize :as n]))

(def db @real-db)

(deftest scenario-all-match-sources-are-loaded
  ;; Given the data directory has the six CSVs
  ;; When the dataset is loaded
  ;; Then matches come from every competition family
  (let [comps (set (map :competition (:matches db)))]
    (is (contains? comps "Brasileirao Serie A"))
    (is (contains? comps "Copa do Brasil"))
    (is (contains? comps "Libertadores")))
  (is (> (count (:matches db)) 10000)
      "several thousand games across the sources, after de-duplication"))

(deftest scenario-match-records-are-well-formed
  (doseq [m (take 500 (:matches db))]
    (is (some? (:date m)))
    (is (string? (:home m)))
    (is (string? (:away m)))
    (is (integer? (:home-goals m)))
    (is (integer? (:away-goals m)))
    (is (pos? (:season m)))))

(deftest scenario-overlapping-files-are-de-duplicated
  ;; Given Brasileirão games appear in more than one file
  ;; Then no game (date, teams, score) appears twice
  (let [ids (map (juxt :date :home :away :home-goals :away-goals) (:matches db))]
    (is (= (count ids) (count (set ids))))))

(deftest scenario-flamengo-fluminense-2023-is-present
  ;; Given the spec's example query
  ;; Then the 2023 Brasileirão Fla-Flu games are in the dataset
  (let [fla-flu (filter #(and (= 2023 (:season %))
                              (= "Brasileirao Serie A" (:competition %))
                              (= #{"flamengo" "fluminense"} #{(:home %) (:away %)}))
                        (:matches db))]
    (is (= 2 (count fla-flu)))))

(deftest scenario-players-are-loaded-past-the-bom
  ;; Given fifa_data.csv begins with a UTF-8 BOM
  ;; Then the first player is parsed and the count matches the file
  (is (= 18207 (count (:players db))))
  (is (some #(= "Neymar Jr" (:name %)) (:players db)))
  (let [neymar (first (filter #(= "Neymar Jr" (:name %)) (:players db)))]
    (is (= 92 (:overall neymar)))
    (is (= "Brazil" (:nationality neymar)))))

(deftest scenario-team-key-matches-across-files
  ;; Given "Palmeiras" is written with and without state in different files
  ;; Then both forms canonicalise to the same key present in the data
  (is (some #(= "palmeiras" (:home %)) (:matches db)))
  (is (= (n/team-key "Palmeiras-SP") (n/team-key "Palmeiras"))))

(deftest scenario-a-season-has-exactly-one-meeting-per-pair-per-venue
  ;; Given the 2019 Brasileirão is a double round-robin of 20 clubs (380 games)
  ;; When the dataset is loaded from all three Brasileirão-covering files
  ;; Then each ordered pairing appears once: no game is double-counted
  (let [m19 (filter #(and (= 2019 (:season %)) (= "Brasileirao Serie A" (:competition %)))
                    (:matches db))
        ordered (frequencies (map (juxt :home :away) m19))]
    (is (= 380 (count m19)))
    (is (every? #(= 1 %) (vals ordered)))))
