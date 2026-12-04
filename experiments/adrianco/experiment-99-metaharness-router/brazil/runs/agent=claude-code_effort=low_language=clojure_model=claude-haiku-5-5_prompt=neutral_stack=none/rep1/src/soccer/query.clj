;; Context block
;; File:    src/soccer/query.clj
;; Purpose: Pure query functions over the in-memory db {:matches :players}.
;;          Match search, team records, head-to-head, standings, league
;;          statistics, biggest wins and player search. Input is plain maps
;;          (string team names are canonicalised here); errors are ex-info.
;; Used by: soccer.mcp (tool handlers), soccer.query-test
(ns soccer.query
  (:require [clojure.string :as str]
            [soccer.normalize :as n])
  (:import [java.time LocalDate]))

(def default-competition "Brasileirao Serie A")

(defn- require-arg [v msg]
  (when (str/blank? (str v))
    (throw (ex-info msg {:type :invalid-argument})))
  v)

(defn- team-key-or-throw [raw]
  (or (n/team-key (require-arg raw "team name is required"))
      (throw (ex-info (str "unrecognised team name: " raw) {:type :invalid-argument}))))

(defn- parse-date-arg [raw label]
  (when (some? raw)
    (or (n/parse-date raw)
        (throw (ex-info (str label " must be a date (YYYY-MM-DD or DD/MM/YYYY): " raw)
                        {:type :invalid-argument})))))

(defn- clamp-limit [x default]
  (-> (or x default) (max 1) (min 100)))

(defn- round-to [dp x]
  (let [f (Math/pow 10 dp)]
    (/ (Math/round (* f (double x))) f)))

(defn- pct [part whole]
  (when (pos? whole)
    (round-to 1 (* 100.0 (/ part whole)))))

(defn- involves? [m k]
  (or (= k (:home m)) (= k (:away m))))

(defn- competition-match? [m comp]
  (str/includes? (n/search-key (:competition m)) (n/search-key comp)))

(defn- team-pred
  "Predicate for a team key, respecting venue :home / :away / :any."
  [k venue]
  (case venue
    :home #(= k (:home %))
    :away #(= k (:away %))
    #(involves? % k)))

(defn- filter-matches
  "Applies the shared filter vocabulary used by all match-based queries."
  [db {:keys [team opponent competition season from to venue]}]
  (let [tk   (when team (team-key-or-throw team))
        ok   (when opponent (team-key-or-throw opponent))
        venue (some-> venue keyword)
        from (parse-date-arg from "from")
        to   (parse-date-arg to "to")
        preds (cond-> []
                competition (conj #(competition-match? % competition))
                season (conj #(= (long season) (:season %)))
                from   (conj #(not (.isBefore ^LocalDate (:date %) ^LocalDate from)))
                to     (conj #(not (.isAfter ^LocalDate (:date %) ^LocalDate to)))
                tk     (conj (team-pred tk (or venue :any)))
                ok     (conj #(involves? % ok)))]
    (filter (apply every-pred (conj preds (constantly true))) (:matches db))))

(defn- outcome-for
  "From the point of view of team key k: :win, :draw or :loss."
  [m k]
  (let [home? (= k (:home m))
        gf    (if home? (:home-goals m) (:away-goals m))
        ga    (if home? (:away-goals m) (:home-goals m))]
    (cond (> gf ga) :win (= gf ga) :draw :else :loss)))

(defn- summary [m]
  (str (n/team-display (:home m)) " " (:home-goals m) "-" (:away-goals m) " "
       (n/team-display (:away m))))

(defn present-match
  [m]
  {:date        (str (:date m))
   :competition (:competition m)
   :season      (:season m)
   :round       (:round m)
   :home        (n/team-display (:home m))
   :away        (n/team-display (:away m))
   :home_goals  (:home-goals m)
   :away_goals  (:away-goals m)
   :summary     (str (summary m) " (" (:competition m)
                     (when (:round m) (str ", round " (:round m))) ")")})

;; ---------------------------------------------------------------- matches

(defn search-matches
  "Matches involving `team` (optionally `opponent`, `venue` :home/:away/:any),
  filtered by competition, season and date range. Newest first."
  [db {:keys [limit] :as args}]
  (let [ms    (->> (filter-matches db args)
                   (sort-by :date #(compare %2 %1)))
        lim   (clamp-limit limit 20)]
    {:total   (count ms)
     :matches (mapv present-match (take lim ms))}))

;; ---------------------------------------------------------------- teams

(defn team-record
  "Win/draw/loss record and goals for one team, optionally by season/competition/venue."
  [db {:keys [team] :as args}]
  (let [tk (team-key-or-throw team)
        ms (filter-matches db (assoc args :team team))
        stats (reduce
               (fn [acc m]
                 (let [o  (outcome-for m tk)
                       gf (if (= tk (:home m)) (:home-goals m) (:away-goals m))
                       ga (if (= tk (:home m)) (:away-goals m) (:home-goals m))]
                   (-> acc
                       (update :matches inc)
                       (update (case o :win :wins :draw :draws :loss :losses) inc)
                       (update :goals-for + gf)
                       (update :goals-against + ga))))
               {:matches 0 :wins 0 :draws 0 :losses 0 :goals-for 0 :goals-against 0}
               ms)]
    (-> stats
        (assoc :team (n/team-display tk)
               :season (:season args)
               :competition (:competition args)
               :venue (name (or (:venue args) :any))
               :goal-difference (- (:goals-for stats) (:goals-against stats))
               :win-rate (pct (:wins stats) (:matches stats))))))

(defn head-to-head
  "Results between two teams (any venue), with a summary of recent meetings."
  [db {:keys [team-a team-b competition season]}]
  (let [ak (team-key-or-throw team-a)
        bk (team-key-or-throw team-b)
        ms (->> (filter-matches db {:team team-a :opponent team-b
                                    :competition competition :season season})
                (sort-by :date #(compare %2 %1)))
        res (reduce
             (fn [acc m]
               (let [o (outcome-for m ak)
                     ga (if (= ak (:home m)) (:home-goals m) (:away-goals m))
                     gb (if (= ak (:home m)) (:away-goals m) (:home-goals m))]
                 (-> acc
                     (update :matches inc)
                     (update (case o :win :a-wins :draw :draws :loss :b-wins) inc)
                     (update :a-goals + ga)
                     (update :b-goals + gb))))
             {:matches 0 :a-wins 0 :draws 0 :b-wins 0 :a-goals 0 :b-goals 0}
             ms)]
    (assoc res
           :team-a (n/team-display ak)
           :team-b (n/team-display bk)
           :recent (mapv present-match (take 5 ms)))))

;; ---------------------------------------------------------------- standings

(defn standings
  "League table for one season and competition (3 pts win, 1 draw). Requires a season."
  [db {:keys [season competition] :as args}]
  (when-not season
    (throw (ex-info "season is required for standings" {:type :invalid-argument})))
  (let [comp-name (or competition default-competition)
        ms   (filter-matches db (assoc args :competition comp-name :season season))
        table (reduce
               (fn [t m]
                 (let [add (fn [t k]
                             (let [o (outcome-for m k)
                                   gf (if (= k (:home m)) (:home-goals m) (:away-goals m))
                                   ga (if (= k (:home m)) (:away-goals m) (:home-goals m))
                                   pts (case o :win 3 :draw 1 :loss 0)]
                               (-> t
                                   (update-in [k :played] (fnil inc 0))
                                   (update-in [k (case o :win :won :draw :drawn :loss :lost)] (fnil inc 0))
                                   (update-in [k :gf] (fnil + 0) gf)
                                   (update-in [k :ga] (fnil + 0) ga)
                                   (update-in [k :points] (fnil + 0) pts))))]
                   (-> t (add (:home m)) (add (:away m)))))
               {}
               ms)
        rows (->> table
                  (map (fn [[k s]]
                         (merge {:won 0 :drawn 0 :lost 0} s
                                {:team k :gd (- (:gf s) (:ga s))})))
                  (sort-by (juxt (comp - :points) (comp - :gd) (comp - :gf) :team))
                  (map-indexed
                   (fn [i r]
                     {:position (inc i)
                      :team (n/team-display (:team r))
                      :played (:played r) :won (:won r) :drawn (:drawn r) :lost (:lost r)
                      :goals_for (:gf r) :goals_against (:ga r)
                      :goal_difference (:gd r) :points (:points r)})))]
    {:season season :competition comp-name :teams (vec rows)}))

;; ---------------------------------------------------------------- statistics

(defn match-statistics
  "Aggregate statistics: average goals, home/away/draw rates; optionally per season."
  [db {:keys [competition season] :as args}]
  (let [ms (filter-matches db args)
        n-m (count ms)
        goals (reduce + 0 (map #(+ (:home-goals %) (:away-goals %)) ms))
        results (frequencies (map #(cond (> (:home-goals %) (:away-goals %)) :home
                                         (< (:home-goals %) (:away-goals %)) :away
                                         :else :draw) ms))
        by-season (when (nil? season)
                    (->> (group-by :season ms)
                         (map (fn [[s xs]]
                                (let [g (reduce + 0 (map #(+ (:home-goals %) (:away-goals %)) xs))]
                                  {:season s :matches (count xs)
                                   :avg_goals_per_match (round-to 2 (/ g (count xs)))})))
                         (sort-by :season)
                         vec))]
    (cond-> {:competition (or competition "all")
             :season season
             :matches n-m
             :avg_goals_per_match (when (pos? n-m) (round-to 2 (/ goals n-m)))
             :home_win_rate (pct (get results :home 0) n-m)
             :away_win_rate (pct (get results :away 0) n-m)
             :draw_rate     (pct (get results :draw 0) n-m)}
      by-season (assoc :by_season by-season))))

(defn biggest-wins
  "Largest winning margins, biggest first (ties: most recent first)."
  [db {:keys [competition season limit] :as args}]
  (let [ms (->> (filter-matches db args)
                (filter #(not= (:home-goals %) (:away-goals %)))
                (map #(assoc % :margin (abs (- (:home-goals %) (:away-goals %)))))
                (sort-by (juxt (comp - :margin) (comp - (fn [m] (.toEpochDay ^LocalDate (:date m))))))
                (take (clamp-limit limit 10)))]
    {:matches (mapv #(assoc (present-match %) :margin (:margin %)) ms)}))

;; ---------------------------------------------------------------- players

(defn- player-view [p]
  {:id (:id p) :name (:name p) :age (:age p) :nationality (:nationality p)
   :club (:club p) :position (:position p) :jersey_number (:jersey p)
   :overall (:overall p) :potential (:potential p)
   :height (:height p) :weight (:weight p)})

(defn search-players
  "Players by name (substring), nationality, club (substring), position, min overall.
  Sorted by overall rating, highest first."
  [db {:keys [name nationality club position min_overall limit]}]
  (let [nk (some-> name n/search-key)
        natk (some-> nationality n/search-key)
        ck (some-> club n/search-key)
        pos (some-> position str/upper-case)
        preds (cond-> []
                nk (conj #(str/includes? (n/search-key (:name %)) nk))
                natk (conj #(= natk (n/search-key (:nationality %))))
                ck (conj #(str/includes? (n/search-key (:club %)) ck))
                pos (conj #(= pos (some-> (:position %) str/upper-case)))
                min_overall (conj #(>= (or (:overall %) 0) (long min_overall))))
        ps (->> (:players db)
                (filter (apply every-pred (conj preds (constantly true))))
                (sort-by (juxt (comp - #(or (:overall %) 0)) :name)))
        lim (clamp-limit limit 20)
        avg (when (seq ps)
              (round-to 1 (/ (reduce + 0 (map #(or (:overall %) 0) ps)) (count ps))))]
    {:total (count ps)
     :average_overall avg
     :players (mapv player-view (take lim ps))}))
