(ns brazilian-soccer.normalize-test
  (:require [clojure.test :refer [deftest is testing]]
            [brazilian-soccer.normalize :as n]))

(deftest given-state-suffixed-team-name-when-parsed-then-state-is-split-off
  ;; Given "Palmeiras-SP" from the Brasileirão file
  ;; When parsed
  ;; Then the base is folded, the state is kept and the display name has no suffix
  (is (= {:base "palmeiras" :state "SP" :name "Palmeiras"}
         (n/parse-team "Palmeiras-SP"))))

(deftest given-spaced-state-suffix-when-parsed-then-state-is-recognised
  ;; Given "América - MG" from the cup file
  (is (= {:base "america" :state "MG" :name "América"}
         (n/parse-team "América - MG"))))

(deftest given-parenthetical-notes-when-parsed-then-notes-are-dropped
  ;; Given a long cup name with a parenthetical note and a state suffix
  (is (= {:base "boavista sport club" :state "RJ" :name "Boavista Sport Club"}
         (n/parse-team "Boavista Sport Club (antigo Esporte Clube Barreira) - RJ")))
  ;; Given a foreign club with a country code in brackets
  (is (= {:base "nacional" :state nil :name "Nacional"}
         (n/parse-team "Nacional (URU)"))))

(deftest given-accented-name-when-parsed-then-base-matches-unaccented-query
  ;; Given "São Paulo" and the unaccented "Sao Paulo" from different files
  ;; Then both produce the same matching base
  (is (= (:base (n/parse-team "São Paulo"))
         (:base (n/parse-team "Sao Paulo"))))
  (is (= "sao paulo" (:base (n/parse-team "Sao Paulo")))))

(deftest given-long-club-name-when-parsed-then-alias-maps-to-short-name
  ;; Given the full legal name used in some files
  (is (= "corinthians" (:base (n/parse-team "Sport Club Corinthians Paulista")))))

(deftest given-three-letter-suffix-when-parsed-then-it-is-not-a-state
  ;; Given "Barcelona-EQU", where EQU is part of the name, not a state
  (is (= {:base "barcelona-equ" :state nil :name "Barcelona-EQU"}
         (n/parse-team "Barcelona-EQU"))))

(deftest given-blank-team-when-parsed-then-nil
  (is (nil? (n/parse-team nil)))
  (is (nil? (n/parse-team "   "))))

(deftest given-same-club-in-two-states-when-keyed-then-keys-differ
  ;; Given Atlético-MG and Atlético-GO
  ;; Then their grouping keys differ, so league tables do not merge them
  (is (not= (n/team-key (n/parse-team "Atlético-MG"))
            (n/team-key (n/parse-team "Atlético-GO"))))
  (is (= "atletico-mg" (n/team-key (n/parse-team "Atlético-MG")))))

(deftest given-uf-column-when-with-state-then-state-is-filled
  ;; Given the historical file, where the state sits in a separate column
  (is (= "SP" (:state (n/with-state (n/parse-team "Guarani") "sp"))))
  (is (= "PR" (:state (n/with-state (n/parse-team "Athletico-PR") "RJ")))
      "an existing suffix wins over the UF column"))

(deftest given-competition-names-when-parsed-then-canonical-keyword-returned
  (testing "Brasileirão spellings"
    (is (= :brasileirao-a (n/parse-competition "Brasileirão Série A")))
    (is (= :brasileirao-a (n/parse-competition "serie a")))
    (is (= :brasileirao-a (n/parse-competition "Brasileirao"))))
  (testing "other competitions"
    (is (= :copa-do-brasil (n/parse-competition "Copa do Brasil")))
    (is (= :libertadores (n/parse-competition "Copa Libertadores")))
    (is (= :brasileirao-b (n/parse-competition "Serie B")))
    (is (= :brasileirao-c (n/parse-competition "Serie C")))))

(deftest given-unknown-competition-when-parsed-then-nil
  (is (nil? (n/parse-competition "Premier League")))
  (is (nil? (n/parse-competition ""))))

(deftest given-date-formats-when-parsed-then-local-date-returned
  (is (= "2023-09-24" (str (n/parse-date "2023-09-24"))))
  (is (= "2012-05-19" (str (n/parse-date "2012-05-19 18:30:00"))))
  (is (= "2003-03-29" (str (n/parse-date "29/03/2003")))))

(deftest given-invalid-date-when-parsed-then-nil
  (is (nil? (n/parse-date "2023-13-45")))
  (is (nil? (n/parse-date "not a date")))
  (is (nil? (n/parse-date ""))))

(deftest given-float-formatted-goals-when-parsed-then-integer
  (is (= 2 (n/parse-integer "2.0")))
  (is (= 2 (n/parse-integer "2")))
  (is (nil? (n/parse-integer "")))
  (is (nil? (n/parse-integer "n/a"))))

(deftest given-accents-when-folded-then-plain-lowercase
  (is (= "gremio avai" (n/fold "Grêmio Avaí")))
  (is (= "" (n/fold nil))))

(deftest given-same-club-spelled-differently-across-files_when-parsed-then-same-base
  ;; Given the spellings found in the Brasileirão, BR-Football and cup files
  (testing "trailing FC/EC noise is ignored"
    (is (= (:base (n/parse-team "Fortaleza-CE")) (:base (n/parse-team "Fortaleza FC")))))
  (testing "a trailing state code is recognised with or without a hyphen"
    (is (= (n/team-key (n/parse-team "Botafogo-RJ"))
           (n/team-key (n/parse-team "Botafogo RJ"))
           "botafogo-rj")))
  (testing "EC prefix is ignored"
    (is (= "bahia" (:base (n/parse-team "EC Bahia")))))
  (testing "sponsor prefix is dropped"
    (is (= "bragantino" (:base (n/parse-team "Red Bull Bragantino")))))
  (testing "short and long forms of Vasco da Gama match"
    (is (= (:base (n/parse-team "Vasco da Gama-RJ")) (:base (n/parse-team "Vasco-RJ")))))
  (testing "Athletico-PR is spelled Atletico-PR in some files"
    (is (= "athletico-pr" (n/team-key (n/parse-team "Athletico-PR"))))
    (is (= "athletico-pr" (n/team-key (n/parse-team "Atletico-PR")))))
  (testing "long names pin the state of Atlético Mineiro and Goianiense"
    (is (= "atletico-mg" (n/team-key (n/parse-team "Atletico Mineiro"))))
    (is (= "atletico-go" (n/team-key (n/parse-team "Atletico Goianiense")))))
  (testing "a club that is not a state code keeps its name"
    (is (= "barcelona-equ" (:base (n/parse-team "Barcelona-EQU"))))))
