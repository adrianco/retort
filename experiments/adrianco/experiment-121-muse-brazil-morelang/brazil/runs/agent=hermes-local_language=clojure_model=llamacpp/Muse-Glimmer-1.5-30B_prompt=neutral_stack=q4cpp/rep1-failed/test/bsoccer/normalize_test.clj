(ns bsoccer.normalize-test
  (:require [clojure.test :refer [deftest is testing]]
            [bsoccer.normalize :as norm]))

(deftest team-key-normalizes-variants
  (testing "state suffix, accents and full names map to one key"
    (is (= "palmeiras" (norm/team-key "Palmeiras-SP")))
    (is (= "palmeiras" (norm/team-key "Sociedade Esportiva Palmeiras")))
    (is (= "sao paulo" (norm/team-key "São Paulo")))
    (is (= "gremio" (norm/team-key "Grêmio")))
    (is (= "corinthians" (norm/team-key "Sport Club Corinthians Paulista")))
    (is (= "atletico-mg" (norm/team-key "Atlético Mineiro")))
    (is (= "atletico-pr" (norm/team-key "Athletico Paranaense")))
    (is (= "flamengo" (norm/team-key "Flamengo (RJ)")))))

(deftest parse-date-handles-formats
  (is (= (java.time.LocalDate/of 2023 9 3) (norm/parse-date "2023-09-03 18:30:00")))
  (is (= (java.time.LocalDate/of 2003 3 29) (norm/parse-date "29/03/2003")))
  (is (nil? (norm/parse-date "not a date"))))

(deftest parse-int-is-tolerant
  (is (= 3 (norm/parse-int "3.0"))) (is (= 3 (norm/parse-int " 3 ")))
  (is (nil? (norm/parse-int "x"))) (is (nil? (norm/parse-int ""))))
