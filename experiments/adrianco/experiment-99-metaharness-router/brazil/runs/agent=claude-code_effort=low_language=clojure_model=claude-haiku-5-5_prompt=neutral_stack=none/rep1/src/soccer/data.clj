;; Context block
;; File:    src/soccer/data.clj
;; Purpose: Loads the six Kaggle CSV files in data/kaggle into one unified,
;;          de-duplicated in-memory model: a vector of match maps and a vector
;;          of player maps. Read once at startup.
;; Inputs:  <data-dir>/{Brasileirao_Matches,Brazilian_Cup_Matches,
;;          Libertadores_Matches,BR-Football-Dataset,novo_campeonato_brasileiro,
;;          fifa_data}.csv   (UTF-8, some with a BOM)
;; Used by: soccer.core, soccer.test-support
(ns soccer.data
  (:require [clojure.data.csv :as csv]
            [clojure.java.io :as io]
            [clojure.string :as str]
            [soccer.normalize :as n])
  (:import [java.time LocalDate]))

(def competition-names
  "BR-Football 'tournament' values -> canonical competition names."
  {"Serie A"        "Brasileirao Serie A"
   "Serie B"        "Brasileirao Serie B"
   "Serie C"        "Brasileirao Serie C"
   "Copa do Brasil" "Copa do Brasil"})

(defn- read-rows
  "Reads a CSV with a header row into a vector of string-keyed maps."
  [path]
  (with-open [r (io/reader path :encoding "UTF-8")]
    (let [[header & rows] (csv/read-csv r)
          ks (mapv (comp n/strip-bom str/trim) header)]
      (mapv #(zipmap ks %) rows))))

(defn- make-match
  "Builds a canonical match map, or nil when the row lacks a usable date/team/score."
  [{:keys [source competition date season round home away hg ag]}]
  (let [hk (n/team-key home)
        ak (n/team-key away)]
    (when (and date hk ak hg ag)
      {:source      source
       :competition competition
       :date        date
       :season      (or (some-> season n/parse-int int) (.getYear date))
       :round       (n/blank->nil round)
       :home        hk
       :away        ak
       :home-goals  hg
       :away-goals  ag})))

(defn- brasileirao-row [row]
  (make-match {:source "Brasileirao_Matches.csv" :competition "Brasileirao Serie A"
               :date (n/parse-date (row "datetime"))
               :season (row "season") :round (row "round")
               :home (row "home_team") :away (row "away_team")
               :hg (n/parse-int (row "home_goal")) :ag (n/parse-int (row "away_goal"))}))

(defn- cup-row [row]
  (make-match {:source "Brazilian_Cup_Matches.csv" :competition "Copa do Brasil"
               :date (n/parse-date (row "datetime"))
               :season (row "season") :round (row "round")
               :home (row "home_team") :away (row "away_team")
               :hg (n/parse-int (row "home_goal")) :ag (n/parse-int (row "away_goal"))}))

(defn- libertadores-row [row]
  (make-match {:source "Libertadores_Matches.csv" :competition "Libertadores"
               :date (n/parse-date (row "datetime"))
               :season (row "season") :round (row "stage")
               :home (row "home_team") :away (row "away_team")
               :hg (n/parse-int (row "home_goal")) :ag (n/parse-int (row "away_goal"))}))

(defn- historical-row [row]
  (make-match {:source "novo_campeonato_brasileiro.csv" :competition "Brasileirao Serie A"
               :date (n/parse-date (row "Data"))
               :season (row "Ano") :round (row "Rodada")
               :home (row "Equipe_mandante") :away (row "Equipe_visitante")
               :hg (n/parse-int (row "Gols_mandante")) :ag (n/parse-int (row "Gols_visitante"))}))

(defn- extended-row [row]
  (when-let [comp (competition-names (row "tournament"))]
    (make-match {:source "BR-Football-Dataset.csv" :competition comp
                 :date (n/parse-date (row "date"))
                 :home (row "home") :away (row "away")
                 :hg (n/parse-int (row "home_goal")) :ag (n/parse-int (row "away_goal"))})))

(def ^:private dedupe-window-days
  "Sources disagree on kick-off dates by up to a day (time-zone shifts), so two rows
  with the same teams and score within this many days describe the same game."
  3)

(defn- distinct-matches
  "Keeps the first occurrence of each game; earlier sources take precedence.
  A game is identified by ordered teams and score, plus a date within the window."
  [ms]
  (let [seen (volatile! {})]
    (filterv (fn [m]
               (let [k    [(:home m) (:away m) (:home-goals m) (:away-goals m)]
                     days (get @seen k [])
                     dup? (some #(<= (Math/abs (- (.toEpochDay ^LocalDate %)
                                                  (.toEpochDay ^LocalDate (:date m))))
                                     dedupe-window-days)
                                days)]
                 (when-not dup?
                   (vswap! seen update k (fnil conj []) (:date m))
                   true)))
             ms)))

(defn- parse-player [row]
  (let [id (n/parse-int (row "ID"))
        name (n/blank->nil (row "Name"))]
    (when (and id name)
      {:id          id
       :name        name
       :age         (n/parse-int (row "Age"))
       :nationality (n/blank->nil (row "Nationality"))
       :club        (n/blank->nil (row "Club"))
       :position    (n/blank->nil (row "Position"))
       :jersey      (n/parse-int (row "Jersey Number"))
       :overall     (n/parse-int (row "Overall"))
       :potential   (n/parse-int (row "Potential"))
       :height      (n/blank->nil (row "Height"))
       :weight      (n/blank->nil (row "Weight"))
       :value       (n/blank->nil (row "Value"))
       :preferred-foot (n/blank->nil (row "Preferred Foot"))})))

(defn load-matches
  "All matches from the six sources (Brasileirão, Cup, Libertadores, extended stats,
  historical Brasileirão, BR-Football), normalised and de-duplicated, sorted by date."
  [data-dir]
  (let [f (fn [name] (str data-dir "/" name))
        from (fn [path row-fn] (keep row-fn (read-rows path)))
        all (concat (from (f "Brasileirao_Matches.csv") brasileirao-row)
                    (from (f "Brazilian_Cup_Matches.csv") cup-row)
                    (from (f "Libertadores_Matches.csv") libertadores-row)
                    (from (f "novo_campeonato_brasileiro.csv") historical-row)
                    (from (f "BR-Football-Dataset.csv") extended-row))]
    (->> all distinct-matches (sort-by :date) vec)))

(defn load-players
  "All FIFA player rows with usable IDs and names."
  [path]
  (into [] (keep parse-player) (read-rows path)))

(defn load-db
  "Loads the whole dataset from `data-dir`. Returns {:matches [...] :players [...]}."
  [data-dir]
  {:matches (load-matches data-dir)
   :players (load-players (str data-dir "/fifa_data.csv"))})
