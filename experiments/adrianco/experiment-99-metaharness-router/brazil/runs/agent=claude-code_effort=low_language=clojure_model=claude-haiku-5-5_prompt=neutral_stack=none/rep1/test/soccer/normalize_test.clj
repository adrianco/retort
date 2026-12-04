;; Context block
;; File:    test/soccer/normalize_test.clj
;; Purpose: BDD-style scenarios for team-name canonicalisation and date/number parsing.
(ns soccer.normalize-test
  (:require [clojure.test :refer [deftest is testing]]
            [soccer.normalize :as n])
  (:import [java.time LocalDate]))

(deftest scenario-team-name-variations-resolve-to-one-key
  ;; Given the datasets name the same club differently
  ;; When each variant is canonicalised
  ;; Then they all produce the same key
  (testing "state suffixes are stripped"
    (is (= "palmeiras" (n/team-key "Palmeiras-SP")))
    (is (= "palmeiras" (n/team-key "Palmeiras"))))
  (testing "full official names map to the short name"
    (is (= "corinthians" (n/team-key "Sport Club Corinthians Paulista")))
    (is (= "palmeiras" (n/team-key "Sociedade Esportiva Palmeiras")))
    (is (= "flamengo" (n/team-key "Clube de Regatas do Flamengo"))))
  (testing "accents are folded and case is ignored"
    (is (= "sao paulo" (n/team-key "São Paulo")))
    (is (= "sao paulo" (n/team-key "Sao Paulo-SP")))
    (is (= "gremio" (n/team-key "Grêmio-RS"))))
  (testing "parenthetical country or notes are dropped"
    (is (= "nacional" (n/team-key "Nacional (URU)")))
    (is (= "boavista sport club" (n/team-key "Boavista Sport Club (antigo Esporte Clube Barreira) - RJ")))))

(deftest scenario-ambiguous-clubs-keep-their-state
  ;; Given two clubs share the base name "Atlético"
  ;; When both are canonicalised
  ;; Then the keys differ
  (is (= "atletico-mg" (n/team-key "Atlético-MG")))
  (is (= "athletico" (n/team-key "Atletico-PR")))
  (is (= "athletico" (n/team-key "Atletico Paranaense")))
  (is (= "atletico-mg" (n/team-key "Atletico Mineiro"))))

(deftest scenario-blank-team-names-have-no-key
  (is (nil? (n/team-key nil)))
  (is (nil? (n/team-key "   "))))

(deftest scenario-team-display-is-readable
  (is (= "Sao Paulo" (n/team-display "sao paulo")))
  (is (= "Atletico-MG" (n/team-display "atletico-mg"))))

(deftest scenario-multiple-date-formats-are-parsed
  ;; Given the three date formats in the datasets
  ;; Then each yields the same LocalDate where they describe the same day
  (is (= (LocalDate/of 2023 9 24) (n/parse-date "2023-09-24")))
  (is (= (LocalDate/of 2012 5 19) (n/parse-date "2012-05-19 18:30:00")))
  (is (= (LocalDate/of 2003 3 29) (n/parse-date "29/03/2003"))))

(deftest scenario-unparseable-dates-are-rejected
  (is (nil? (n/parse-date "not a date")))
  (is (nil? (n/parse-date "2023-13-45")))
  (is (nil? (n/parse-date ""))))

(deftest scenario-numbers-accept-float-formatting
  (is (= 3 (n/parse-int "3")))
  (is (= 3 (n/parse-int "3.0")))
  (is (nil? (n/parse-int "")))
  (is (nil? (n/parse-int "x"))))

(deftest scenario-search-key-ignores-accents-and-punctuation
  (is (= "fluminense fc" (n/search-key "Fluminense FC")))
  (is (= "sao paulo" (n/search-key "São Paulo!"))))
