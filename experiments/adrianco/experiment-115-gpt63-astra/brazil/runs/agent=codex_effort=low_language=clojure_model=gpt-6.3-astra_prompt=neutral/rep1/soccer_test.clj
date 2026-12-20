(ns soccer-test
  (:require [clojure.test :refer :all] [soccer :as s] [clojure.data.json :as json]))

(defn ask [name args]
  (let [reply (s/respond {:id 7 :method "tools/call" :params {:name name :arguments args}})]
    (is (not (get-in reply [:result :isError])))
    (json/read-str (get-in reply [:result :content 0 :text]) :key-fn keyword)))

(deftest coverage
  (doseq [[src n] {"league" 4180 "history" 6886 "cup" 1337 "extended" 10296 "lib" 1255}]
    (is (= n (:total (ask "matches" {:source src :limit 1})))))
  (is (= 18207 (:total (ask "players" {:limit 1}))))
  (is (= "Brinco de Ouro" (-> (ask "matches" {:from "29/03/2003" :to "2003-03-29" :team "Guarani"}) :items first :arena))))

(deftest fixtures
  (testing "Fla-Flu in either direction, including scores and competition"
    (let [{:keys [items record total]} (ask "matches" {:team "Flamengo-RJ" :opponent "Fluminense"})]
      (is (> total 20))
      (is (= total (:played record)))
      (doseq [{:keys [home away competition date] :as m} items]
        (is (= #{"flamengo" "fluminense"} (set [home away])))
        (is (and date competition (s/played? m))))))
  (is (= 24 (:total (ask "matches" {:stage "final" :competition "Copa do Brasil"}))))
  (is (= 2 (:total (ask "matches" {:season 2018 :stage "final" :competition "Copa Libertadores"}))))
  (is (pos? (:total (ask "matches" {:season 2023 :derby true}))))
  (is (>= (-> (ask "matches" {:order "margin"}) :items first ((juxt :home_goal :away_goal)) (as-> scores (abs (apply - scores)))) 7)))

(deftest records
  (let [league {:competition "Brasileirão" :season 2019}
        winner (first (:items (ask "standings" league)))]
    (is (= ["flamengo" 90 28 6 4 86 37]
           ((juxt :team :points :wins :draws :losses :goalsFor :goalsAgainst) winner)))
    (is (= 380 (:played (:all (ask "analysis" league)))))
    (is (= 19 (get-in (ask "matches" (assoc league :venue "home" :team "Sport Club Corinthians Paulista")) [:record :played])))
    (is (= 81 (get-in (ask "matches" (assoc league :season 2022 :team "Palmeiras-SP")) [:record :points])))
    (is (= #{:home :away} (set (keys (ask "analysis" (assoc league :team "São Paulo FC" :groupBy "venue"))))))
    (is (contains? (ask "analysis" {:team "Palmeiras" :groupBy "competition"}) :Libertadores))
    (is (= 380 (get-in (ask "analysis" {:competition "Serie A" :groupBy "season"}) [(keyword "2018") :played])))
    (is (= 19 (:played (first (:items (ask "standings" (assoc league :venue "away" :order "rate")))))))))

(deftest fifa
  (is (= "Neymar Jr" (-> (ask "players" {:nationality "Brazil" :limit 1}) :items first :Name)))
  (is (= 94 (-> (ask "players" {:name "Messi" :position "RF"}) :items first :Overall)))
  (let [result (ask "club" {:team "Gremio-RS" :competition "Serie A" :season 2019})]
    (is (= 20 (get-in result [:players :total])))
    (is (= 38 (get-in result [:record :played])))))

(deftest protocol
  (is (nil? (s/respond {:method "notifications/initialized"})))
  (is (= 5 (count (get-in (s/respond {:method "tools/list" :id 1}) [:result :tools]))))
  (is (:isError (s/call-tool {:name "matches" :arguments {:limit -1}}))))

(defn -main [& _]
  (let [{:keys [fail error]} (run-tests 'soccer-test)]
    (when (pos? (+ fail error)) (System/exit 1))))
