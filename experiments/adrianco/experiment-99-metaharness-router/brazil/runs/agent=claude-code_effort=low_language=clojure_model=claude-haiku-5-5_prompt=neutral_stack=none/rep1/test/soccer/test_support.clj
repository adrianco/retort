;; Context block
;; File:    test/soccer/test_support.clj
;; Purpose: Shared fixtures. `real-db` loads the bundled Kaggle data once;
;;          `small-db` is a hand-written dataset for exact-value assertions.
(ns soccer.test-support
  (:require [soccer.data :as data]
            [soccer.normalize :as n])
  (:import [java.time LocalDate]))

(def real-db
  "Full dataset from data/kaggle (run tests from the project root)."
  (delay (data/load-db "data/kaggle")))

(defn- m [y mo d season comp home hg away ag]
  {:source "fixture" :competition comp
   :date (LocalDate/of y mo d) :season season :round nil
   :home (n/team-key home) :home-goals hg
   :away (n/team-key away) :away-goals ag})

(def small-db
  {:players [{:id 1 :name "Gabriel Barbosa" :age 22 :nationality "Brazil"
              :club "Flamengo" :position "ST" :overall 80 :potential 85
              :jersey 9 :height "5'10" :weight "150lbs"}
             {:id 2 :name "Neymar Jr" :age 26 :nationality "Brazil"
              :club "Paris Saint-Germain" :position "LW" :overall 92 :potential 93
              :jersey 10 :height "5'9" :weight "150lbs"}
             {:id 3 :name "Alisson" :age 25 :nationality "Brazil"
              :club "Liverpool" :position "GK" :overall 89 :potential 91
              :jersey 1 :height "6'3" :weight "176lbs"}
             {:id 4 :name "Lionel Messi" :age 31 :nationality "Argentina"
              :club "FC Barcelona" :position "RF" :overall 94 :potential 94
              :jersey 10 :height "5'7" :weight "159lbs"}]
   :matches
   [(m 2023 5 28 2023 "Brasileirao Serie A" "Fluminense-RJ" 1 "Flamengo-RJ" 0)
    (m 2023 9 3 2023 "Brasileirao Serie A" "Flamengo-RJ" 2 "Fluminense-RJ" 1)
    (m 2023 3 1 2023 "Brasileirao Serie A" "Palmeiras-SP" 3 "Santos-SP" 0)
    (m 2023 4 1 2023 "Brasileirao Serie A" "Santos-SP" 1 "Palmeiras-SP" 1)
    (m 2023 5 1 2023 "Brasileirao Serie A" "Palmeiras-SP" 2 "Corinthians-SP" 2)
    (m 2023 6 1 2023 "Brasileirao Serie A" "Corinthians-SP" 0 "Palmeiras-SP" 1)
    (m 2022 7 1 2022 "Brasileirao Serie A" "Corinthians-SP" 2 "Flamengo-RJ" 1)
    (m 2019 10 27 2019 "Brasileirao Serie A" "Flamengo-RJ" 5 "Gremio-RS" 0)
    (m 2019 11 1 2019 "Copa do Brasil" "Flamengo-RJ" 1 "Palmeiras-SP" 1)
    (m 2012 5 27 2012 "Libertadores" "Santos-SP" 8 "Bolivar" 0)]})
