(ns brazilian-soccer.data
  "Loads the six Kaggle CSV files into one match list and one player list.

  Match competitions use these keys:
    brasileirao-a, brasileirao-b, brasileirao-c, copa-do-brasil, libertadores

  Matches are de-duplicated across files by (date, unordered pair of teams),
  with files loaded in priority order, so overlapping Brasileirão seasons are
  counted once."
  (:require [brazilian-soccer.normalize :as n]
            [clojure.data.csv :as csv]
            [clojure.java.io :as io]
            [clojure.string :as str])
  (:import [java.time LocalDate]))

(def default-data-dir
  (or (System/getenv "BRAZIL_SOCCER_DATA") "data/kaggle"))

(defn read-csv-maps
  "Reads a UTF-8 CSV file (optionally with a BOM) into a vector of maps keyed by header keyword."
  [dir file]
  (with-open [r (io/reader (io/file dir file) :encoding "UTF-8")]
    (let [[header & rows] (csv/read-csv r)
          ks (map #(keyword (str/trim (str/replace % "﻿" ""))) header)]
      (into [] (map #(zipmap ks %)) rows))))

(defn- team [raw uf]
  (let [t (n/parse-team raw)]
    (update t :state #(or % (some-> uf str/trim not-empty str/upper-case)))))

(defn- build-match
  "Returns the match map when it has everything needed for queries, else nil."
  [m]
  (when (and (:date m) (:competition m)
             (seq (get-in m [:home :base])) (seq (get-in m [:away :base]))
             (some? (:home-goals m)) (some? (:away-goals m)))
    m))

(defn- row->match [{:keys [date competition round home away hg ag source]}]
  {:date date :competition competition :round round
   :home home :away away :home-goals hg :away-goals ag :source source})

(defn- load-rows [dir file f]
  (into [] (comp (map f) (keep build-match)) (read-csv-maps dir file)))

(defn load-brasileirao [dir]
  (load-rows dir "Brasileirao_Matches.csv"
             (fn [r] (row->match
                      {:date (n/parse-date (:datetime r)) :competition "brasileirao-a"
                       :round (:round r)
                       :home (team (:home_team r) (:home_team_state r))
                       :away (team (:away_team r) (:away_team_state r))
                       :hg (n/parse-int (:home_goal r)) :ag (n/parse-int (:away_goal r))
                       :source "Brasileirao_Matches.csv"}))))

(defn load-cup [dir]
  (load-rows dir "Brazilian_Cup_Matches.csv"
             (fn [r] (row->match
                      {:date (n/parse-date (:datetime r)) :competition "copa-do-brasil"
                       :round (:round r)
                       :home (team (:home_team r) nil) :away (team (:away_team r) nil)
                       :hg (n/parse-int (:home_goal r)) :ag (n/parse-int (:away_goal r))
                       :source "Brazilian_Cup_Matches.csv"}))))

(defn load-libertadores [dir]
  (load-rows dir "Libertadores_Matches.csv"
             (fn [r] (row->match
                      {:date (n/parse-date (:datetime r)) :competition "libertadores"
                       :round (:stage r)
                       :home (team (:home_team r) nil) :away (team (:away_team r) nil)
                       :hg (n/parse-int (:home_goal r)) :ag (n/parse-int (:away_goal r))
                       :source "Libertadores_Matches.csv"}))))

(defn load-historical [dir]
  (load-rows dir "novo_campeonato_brasileiro.csv"
             (fn [r] (row->match
                      {:date (n/parse-date (:Data r)) :competition "brasileirao-a"
                       :round (:Rodada r)
                       :home (team (:Equipe_mandante r) (:Mandante_UF r))
                       :away (team (:Equipe_visitante r) (:Visitante_UF r))
                       :hg (n/parse-int (:Gols_mandante r)) :ag (n/parse-int (:Gols_visitante r))
                       :source "novo_campeonato_brasileiro.csv"}))))

(def ^:private tournament->competition
  {"Serie A" "brasileirao-a" "Serie B" "brasileirao-b"
   "Serie C" "brasileirao-c" "Copa do Brasil" "copa-do-brasil"})

(defn load-extended [dir]
  (load-rows dir "BR-Football-Dataset.csv"
             (fn [r] (row->match
                      {:date (n/parse-date (:date r))
                       :competition (get tournament->competition (str/trim (:tournament r)))
                       :round nil
                       :home (team (:home r) nil) :away (team (:away r) nil)
                       :hg (n/parse-int (:home_goal r)) :ag (n/parse-int (:away_goal r))
                       :source "BR-Football-Dataset.csv"}))))

(def ^:private dedupe-window-days
  "Sources disagree on kick-off dates by up to a day (time-zone conversion), so duplicates may be a day apart."
  3)

(defn- match-key
  "Orientation-independent identity of a result: the two teams with their goals, sorted."
  [m]
  (vec (sort [[(get-in m [:home :base]) (:home-goals m)]
              [(get-in m [:away :base]) (:away-goals m)]])))

(defn dedupe-matches
  "Keeps the first match seen for each result: same two teams and goals, with dates within
  `dedupe-window-days` of an already-kept match."
  [matches]
  (loop [ms (seq matches) kept [] seen {}]
    (if-let [m (first ms)]
      (let [k (match-key m)
            dates (get seen k [])
            day (.toEpochDay ^LocalDate (:date m))
            dup? (some #(<= (Math/abs (- (.toEpochDay ^LocalDate %) day)) dedupe-window-days) dates)]
        (if dup?
          (recur (next ms) kept seen)
          (recur (next ms) (conj kept m) (update seen k (fnil conj []) (:date m)))))
      kept)))

(def ^:private dominant-state-share
  "A stateless team takes the state its name is usually given with, when that state covers at least this share."
  0.8)

(defn- dominant-state
  "Most common state among explicit uses of a base name, if it is dominant enough; else nil.
  Ambiguous names (e.g. Atlético-MG vs Atlético-PR, roughly equal use) yield nil."
  [freqs]
  (let [total (reduce + 0 (vals freqs))
        [st n] (when (seq freqs) (apply max-key val freqs))]
    (when (and st (>= (/ n (double total)) dominant-state-share))
      st)))

(defn fill-states
  "Gives teams without a state the dominant state seen for their base name across all sources.
  Ambiguous names are left without a state, so they never merge two different clubs."
  [matches]
  (let [freqs (reduce (fn [acc m]
                        (reduce (fn [a t] (if (:state t) (update a (:base t) (fnil update {}) (:state t) (fnil inc 0)) a))
                                acc [(:home m) (:away m)]))
                      {} matches)
        resolve-team (fn [t]
                       (if (nil? (:state t))
                         (assoc t :state (dominant-state (get freqs (:base t))))
                         t))]
    (mapv #(-> % (update :home resolve-team) (update :away resolve-team)) matches)))

(defn build-matches
  "Combines all match sources, de-duplicates and fills states, and sets :season from the match date.
  Pure: takes the per-file match vectors."
  [& sources]
  (->> sources
       (apply concat)
       dedupe-matches
       fill-states
       (map #(assoc % :season (.getYear ^LocalDate (:date %))))
       (sort-by :date)
       vec))

(defn load-players
  "Loads FIFA player rows. Rows without a name or overall rating are skipped."
  [dir]
  (let [jersey (keyword "Jersey Number")]
    (into []
          (keep (fn [r]
                  (let [ov (n/parse-int (:Overall r))
                        nm (str/trim (str (:Name r)))]
                    (when (and ov (seq nm))
                      {:name nm
                       :age (n/parse-int (:Age r))
                       :nationality (not-empty (str/trim (str (:Nationality r))))
                       :overall ov
                       :potential (n/parse-int (:Potential r))
                       :club (not-empty (str/trim (str (:Club r))))
                       :position (not-empty (str/trim (str (:Position r))))
                       :jersey (n/parse-int (get r jersey))}))))
          (read-csv-maps dir "fifa_data.csv"))))

(defn load-db
  "Loads every dataset file under `dir` into {:matches [...] :players [...]}."
  ([] (load-db default-data-dir))
  ([dir]
   (let [matches (build-matches (load-brasileirao dir)
                                (load-cup dir)
                                (load-libertadores dir)
                                (load-historical dir)
                                (load-extended dir))]
     {:matches matches
      :players (load-players dir)})))
