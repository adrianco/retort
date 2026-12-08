(ns brazilian-soccer.data
  "Loads the Kaggle CSV files in data/kaggle into an in-memory dataset.

  The dataset is a plain map:
    {:matches [match ...]   ; unified across all six sources, sorted by date
     :players [player ...]  ; FIFA player rows
     :sources {file-name row-count}}

  A match is {:competition :date :season :round :home :away :home-goals
  :away-goals :source}, where :home and :away are parsed teams (see
  `brazilian-soccer.normalize/parse-team`)."
  (:require [clojure.data.csv :as csv]
            [clojure.java.io :as io]
            [clojure.string :as str]
            [brazilian-soccer.normalize :as n]))

(def default-data-dir "data/kaggle")

(defn- read-records
  "Reads a CSV file into a vector of maps keyed by its header row."
  [path]
  (let [f (io/file path)]
    (when-not (.isFile f)
      (throw (ex-info (str "Data file not found: " path) {:path path})))
    (with-open [r (io/reader f :encoding "UTF-8")]
      (let [[header & rows] (csv/read-csv r)
            ks (map #(-> % (str/replace #"^\uFEFF" "") str/trim) header)]
        (mapv #(zipmap ks %) rows)))))

(defn- match-record
  "Builds a unified match from source-specific fields. Returns nil when the
  date, teams or scores are missing or unparseable."
  [{:keys [competition season date home away home-goals away-goals round source]}]
  (when (and date home away home-goals away-goals)
    {:competition competition
     :date        date
     :season      (or season (.getYear date))
     :round       (n/blank->nil round)
     :home        home
     :away        away
     :home-goals  home-goals
     :away-goals  away-goals
     :source      source}))

(defn- brasileirao-matches [row]
  (match-record
   {:competition :brasileirao-a
    :season      (n/parse-integer (row "season"))
    :date        (n/parse-date (row "datetime"))
    :home        (n/parse-team (row "home_team"))
    :away        (n/parse-team (row "away_team"))
    :home-goals  (n/parse-integer (row "home_goal"))
    :away-goals  (n/parse-integer (row "away_goal"))
    :round       (row "round")}))

(defn- cup-matches [row]
  (match-record
   {:competition :copa-do-brasil
    :season      (n/parse-integer (row "season"))
    :date        (n/parse-date (row "datetime"))
    :home        (n/parse-team (row "home_team"))
    :away        (n/parse-team (row "away_team"))
    :home-goals  (n/parse-integer (row "home_goal"))
    :away-goals  (n/parse-integer (row "away_goal"))
    :round       (row "round")}))

(defn- libertadores-matches [row]
  (match-record
   {:competition :libertadores
    :season      (n/parse-integer (row "season"))
    :date        (n/parse-date (row "datetime"))
    :home        (n/parse-team (row "home_team"))
    :away        (n/parse-team (row "away_team"))
    :home-goals  (n/parse-integer (row "home_goal"))
    :away-goals  (n/parse-integer (row "away_goal"))
    :round       (row "stage")}))

(defn- br-football-matches [row]
  (match-record
   {:competition (n/parse-competition (row "tournament"))
    :date        (n/parse-date (row "date"))
    :home        (n/parse-team (row "home"))
    :away        (n/parse-team (row "away"))
    :home-goals  (n/parse-integer (row "home_goal"))
    :away-goals  (n/parse-integer (row "away_goal"))}))

(defn- historical-matches [row]
  (match-record
   {:competition :brasileirao-a
    :season      (n/parse-integer (row "Ano"))
    :date        (n/parse-date (row "Data"))
    :home        (some-> (n/parse-team (row "Equipe_mandante")) (n/with-state (row "Mandante_UF")))
    :away        (some-> (n/parse-team (row "Equipe_visitante")) (n/with-state (row "Visitante_UF")))
    :home-goals  (n/parse-integer (row "Gols_mandante"))
    :away-goals  (n/parse-integer (row "Gols_visitante"))
    :round       (row "Rodada")}))

(def ^:private match-sources
  "Ordered so that the curated Brasileirão file wins when rows are duplicated."
  [["Brasileirao_Matches.csv" brasileirao-matches]
   ["Brazilian_Cup_Matches.csv" cup-matches]
   ["Libertadores_Matches.csv" libertadores-matches]
   ["BR-Football-Dataset.csv" br-football-matches]
   ["novo_campeonato_brasileiro.csv" historical-matches]])

(def ^:private dominant-share
  "A state must account for at least this share of a club name's stated rows
  before missing states are filled from it. Tolerates stray rows for a different
  club with the same name (Flamengo-PI, Santos-AP) while leaving genuinely split
  names such as Atlético-MG / Atlético-GO alone."
  0.9)

(defn- dominant-state [state-counts]
  (let [total (reduce + (vals state-counts))
        [st n] (when (seq state-counts) (apply max-key val state-counts))]
    (when (and st (>= (/ n (double total)) dominant-share))
      st)))

(defn- infer-states
  "Fills a missing state from the club's dominant state. BR-Football rows carry no
  state, so without this \"Flamengo\" and \"Flamengo-RJ\" would be two clubs in a
  league table."
  [matches]
  (let [counts (reduce (fn [acc m]
                         (reduce (fn [acc t]
                                   (if-let [st (:state t)]
                                     (update-in acc [(:base t) st] (fnil inc 0))
                                     acc))
                                 acc
                                 [(:home m) (:away m)]))
                       {}
                       matches)
        dominant (into {} (keep (fn [[base sc]]
                                  (when-let [st (dominant-state sc)]
                                    [base st])))
                       counts)
        fill (fn [t]
               (if (and (nil? (:state t)) (dominant (:base t)))
                 (assoc t :state (dominant (:base t)))
                 t))]
    (map #(-> % (update :home fill) (update :away fill)) matches)))

(defn- cup-round-no [m]
  (when (= :copa-do-brasil (:competition m))
    (n/parse-integer (:round m))))

(defn- cup-final-rounds
  "Season -> round number for seasons whose highest cup round is a single
  two-legged tie (at most two matches, both between the same clubs). Seasons
  whose top round does not look like a final are left out rather than guessed."
  [matches]
  (->> matches
       (keep (fn [m] (when-let [r (cup-round-no m)] {:season (:season m) :round r :match m})))
       (group-by :season)
       (keep (fn [[season entries]]
               (let [top (apply max (map :round entries))
                     top-rows (filter #(= top (:round %)) entries)
                     pairings (set (map (fn [{:keys [match]}]
                                          (sort [(get-in match [:home :base])
                                                 (get-in match [:away :base])]))
                                        top-rows))]
                 (when (and (<= (count top-rows) 2) (= 1 (count pairings)))
                   [season top]))))
       (into {})))

(defn- label-cup-finals
  "The Copa do Brasil is a knockout cup and the source numbers rounds 1..N per
  season. Where a season's last round is a two-legged tie, its matches are labelled
  \"final\" so \"Copa do Brasil finals\" can be answered. Other rows keep their round."
  [matches]
  (let [matches (vec matches)
        finals (cup-final-rounds matches)]
    (map (fn [m]
           (if (and (cup-round-no m) (= (cup-round-no m) (finals (:season m))))
             (assoc m :round "final")
             m))
         matches)))

(defn- dedupe-key [m]
  [(:competition m) (get-in m [:home :base]) (get-in m [:away :base])])

(defn- near-duplicate-date?
  "The BR-Football file records some dates one day off from the Brasileirão files,
  so a date within one day of a kept match counts as the same fixture."
  [kept m]
  (some #(<= (Math/abs (.between java.time.temporal.ChronoUnit/DAYS (:date %) (:date m))) 1)
        kept))

(defn- dedupe-group
  "Within one competition/ordered pairing, keeps the first fixture in
  source order and any later fixture on a different date (a genuine rematch)."
  [ms]
  (reduce (fn [kept m]
            (if (near-duplicate-date? kept m) kept (conj kept m)))
          []
          ms))

(defn- dedupe-matches
  "Some files overlap (the 2012-2019 Brasileirão appears in two of them, and the
  BR-Football file repeats the top division). Earlier files in `match-sources`
  win, so the curated Brasileirão rows keep their round numbers."
  [matches]
  (->> matches
       (group-by dedupe-key)
       vals
       (mapcat dedupe-group)
       (sort-by (juxt :date :competition))
       vec))

(defn- parse-player [row]
  {:id           (n/parse-integer (row "ID"))
   :name         (n/blank->nil (row "Name"))
   :age          (n/parse-integer (row "Age"))
   :nationality  (n/blank->nil (row "Nationality"))
   :overall      (n/parse-integer (row "Overall"))
   :potential    (n/parse-integer (row "Potential"))
   :club         (n/blank->nil (row "Club"))
   :position     (n/blank->nil (row "Position"))
   :jersey       (n/parse-integer (row "Jersey Number"))
   :value        (n/blank->nil (row "Value"))
   :wage         (n/blank->nil (row "Wage"))
   :foot         (n/blank->nil (row "Preferred Foot"))})

(defn load-dataset
  "Loads every match file and the player file from `dir`.
  Throws ex-info when a required file is missing."
  ([] (load-dataset default-data-dir))
  ([dir]
   (let [file #(str dir "/" %)
         per-file (vec (for [[fname parse-fn] match-sources]
                         [fname (vec (for [row (read-records (file fname))
                                           :let [m (parse-fn row)]
                                           :when m]
                                       (assoc m :source fname)))]))
         players (vec (filter :name (map parse-player (read-records (file "fifa_data.csv")))))]
     {:matches (dedupe-matches (infer-states (label-cup-finals (mapcat second per-file))))
      :players players
      :sources (assoc (into {} (map (fn [[f ms]] [f (count ms)]) per-file))
                      "fifa_data.csv" (count players))})))
