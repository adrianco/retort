(ns brazilian-soccer.normalize-test
  "Feature: Normalise team names, dates and numbers from mixed-format datasets."
  (:require [brazilian-soccer.normalize :as n]
            [clojure.test :refer [deftest is testing]])
  (:import [java.time LocalDate]))

(deftest team-name-variations
  (testing "Scenario: a state suffix is split off the team name"
    (let [t (n/parse-team "Palmeiras-SP")]
      (is (= "palmeiras" (:base t)))
      (is (= "SP" (:state t)))
      (is (= "Palmeiras" (:name t)))))

  (testing "Scenario: plain and suffixed spellings match the same base"
    (is (= (:base (n/parse-team "Palmeiras")) (:base (n/parse-team "Palmeiras-SP")))))

  (testing "Scenario: accents and case are ignored"
    (is (= (:base (n/parse-team "São Paulo")) (:base (n/parse-team "Sao Paulo")))))

  (testing "Scenario: long official names resolve to the short name"
    (is (= "corinthians" (:base (n/parse-team "Sport Club Corinthians Paulista")))))

  (testing "Scenario: parenthetical notes are removed, a country code is kept as state"
    (is (= "Nacional" (:name (n/parse-team "Nacional (URU)"))))
    (is (= "URU" (:state (n/parse-team "Nacional (URU)"))))
    (is (= "RJ" (:state (n/parse-team "Boavista Sport Club (antigo Esporte Clube Barreira) - RJ")))))

  (testing "Scenario: club-type prefixes and FC suffixes do not change identity"
    (is (= "bahia" (:base (n/parse-team "EC Bahia"))))
    (is (= "fortaleza" (:base (n/parse-team "Fortaleza FC"))))
    (is (nil? (:state (n/parse-team "Fortaleza FC")))))

  (testing "Scenario: Athletico-PR is one club however it is spelled"
    (is (= "athletico" (:base (n/parse-team "Athletico-PR"))))
    (is (= "athletico" (:base (n/parse-team "Atletico-PR"))))
    (is (= "athletico" (:base (n/parse-team "Atletico Paranaense")))))

  (testing "Scenario: Atlético-MG and Atlético-PR stay distinct through their states"
    (is (not= (:state (n/parse-team "Atletico-MG")) (:state (n/parse-team "Atletico-PR"))))))

(deftest date-formats
  (testing "Scenario: ISO timestamp, ISO date and Brazilian dd/MM/yyyy all parse"
    (is (= (LocalDate/of 2012 5 19) (n/parse-date "2012-05-19 18:30:00")))
    (is (= (LocalDate/of 2023 9 24) (n/parse-date "2023-09-24")))
    (is (= (LocalDate/of 2003 3 29) (n/parse-date "29/03/2003"))))

  (testing "Scenario: garbage and blanks give nil rather than an exception"
    (is (nil? (n/parse-date "not a date")))
    (is (nil? (n/parse-date "")))
    (is (nil? (n/parse-date nil)))))

(deftest numbers
  (testing "Scenario: integers and decimal strings both give integers"
    (is (= 2 (n/parse-int "2")))
    (is (= 1 (n/parse-int "1.0"))))
  (testing "Scenario: missing or non-numeric goals give nil"
    (is (nil? (n/parse-int "NA")))
    (is (nil? (n/parse-int "")))
    (is (nil? (n/parse-int nil)))))
