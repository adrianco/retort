;; CSV loaders: converts every dataset in data/kaggle into unified match and
;; player records. Missing files are skipped (with a warning on stderr) so a
;; partial data directory still serves queries.
(ns bsoccer.loader
  (:require [clojure.data.csv :as csv]
            [clojure.java.io :as io]
            [clojure.string :as str]
            [bsoccer.normalize :as norm])
  (:import [java.io File]))

(defn- read-csv [^File f]
  (with-open [r (io/reader f :encoding "UTF-8")]
    (let [rows (doall (csv/read-csv r))]
      (if (empty? rows)
        []
        (let [header (mapv #(keyword (str/replace (str/replace (str/trim (str %)) #"^\uFEFF" "") #" " "-")) (first rows))]
          (keep (fn [row]
                  (when (seq row)
                    (into {} (map vector header row))))
                (rest rows)))))))

(defn- match [competition home away hg ag date season extra]
  (when (and home away (not (str/blank? home)) (not (str/blank? away)))
    (merge {:competition competition
            :home (norm/display-name home) :home-key (norm/team-key home)
            :away (norm/display-name away) :away-key (norm/team-key away)
            :home-goals (norm/parse-int hg) :away-goals (norm/parse-int ag)
            :date date :season (or season (some-> date .getYear))}
           extra)))

(defn- load-brasileirao [f]
  (mapv #(match "Brasileirao Serie A" (:home_team %) (:away_team %)
                (:home_goal %) (:away_goal %) (norm/parse-date (:datetime %))
                (norm/parse-int (:season %)) {:round (norm/parse-int (:round %))
                                              :home-state (:home_team_state %)
                                              :away-state (:away_team_state %)})
        (read-csv f)))

(defn- load-cup [f]
  (mapv #(match "Copa do Brasil" (:home_team %) (:away_team %)
                (:home_goal %) (:away_goal %) (norm/parse-date (:datetime %))
                (norm/parse-int (:season %)) {:round (:round %)})
        (read-csv f)))

(defn- load-libertadores [f]
  (mapv #(match "Copa Libertadores" (:home_team %) (:away_team %)
                (:home_goal %) (:away_goal %) (norm/parse-date (:datetime %))
                (norm/parse-int (:season %)) {:stage (:stage %)})
        (read-csv f)))

(defn- load-br-football [f]
  (mapv #(match (if (= (:tournament %) "Serie A") "Brasileirao Serie A" (or (:tournament %) "Unknown")) (:home %) (:away %)
                (:home_goal %) (:away_goal %) (norm/parse-date (:date %))
                (some-> (:date %) norm/parse-date .getYear)
                {:home-corners (norm/parse-int (:home_corner %))
                 :away-corners (norm/parse-int (:away_corner %))
                 :home-shots (norm/parse-int (:home_shots %))
                 :away-shots (norm/parse-int (:away_shots %))})
        (read-csv f)))

(defn- load-historical [f]
  (mapv #(match "Brasileirao Serie A" (:Equipe_mandante %) (:Equipe_visitante %)
                (:Gols_mandante %) (:Gols_visitante %) (norm/parse-date (:Data %))
                (norm/parse-int (:Ano %)) {:round (norm/parse-int (:Rodada %))
                                           :venue (:Arena %)
                                           :winner (:Vencedor %)})
        (read-csv f)))

(defn- load-players [f]
  (mapv (fn [r]
          (when (and (:Name r) (not (str/blank? (:Name r))))
            {:id (norm/parse-int (:ID r)) :name (:Name r)
             :age (norm/parse-int (:Age r)) :nationality (:Nationality r)
             :overall (norm/parse-int (:Overall r))
             :potential (norm/parse-int (:Potential r))
             :club (:Club r) :club-key (norm/team-key (:Club r))
             :position (:Position r) :jersey (norm/parse-int (:Jersey-Number r))
             :height (:Height r) :weight (:Weight r)
             :preferred-foot (:Preferred-Foot r)}))
        (read-csv f)))

(def ^:private loaders
  {"Brasileirao_Matches.csv" load-brasileirao
   "Brazilian_Cup_Matches.csv" load-cup
   "Libertadores_Matches.csv" load-libertadores
   "BR-Football-Dataset.csv" load-br-football
   "novo_campeonato_brasileiro.csv" load-historical
   "fifa_data.csv" load-players})

(defn load-all
  "Loads all present CSVs in data-dir. Returns {:matches [...] :players [...]}."
  [data-dir]
  (let [dir (io/file data-dir)
        loaded (for [[fname loader] loaders
                     :let [f (io/file dir fname)]
                     :when (.exists ^File f)]
                 [fname (loader f)])]
    (doseq [[fname _] loaders :when (not (.exists ^File (io/file dir fname)))]
      (binding [*out* *err*] (println "warning: missing" (str dir "/" fname))))
    {:matches (vec (mapcat (fn [[f rows]] (if (= f "fifa_data.csv") [] rows)) loaded))
     :players (vec (mapcat (fn [[f rows]] (if (= f "fifa_data.csv") rows [])) loaded))
     :sources (into {} (map (fn [[f rows]] [f (count rows)]) loaded))}))
