(ns brazilian-soccer.queries
  "Pure query functions over a dataset produced by `brazilian-soccer.data`.

  Each function takes the dataset first and an options map second. Team,
  competition and date options are raw strings as typed by a user (\"Palmeiras\",
  \"Atlético-MG\", \"Copa do Brasil\", \"2023-05-01\"). Invalid competition, season
  or date values throw ex-info rather than silently widening the filter.
  Where a league is required the default is the Brasileirão Série A."
  (:require [clojure.string :as str]
            [brazilian-soccer.normalize :as n]))

(def ^:private default-league "brasileirao")

;; --- option parsing ----------------------------------------------------------

(defn- parse-or-throw
  "Parses a non-blank option with `parse-fn`, throwing when it is unparseable.
  Blank or missing options return nil (no constraint)."
  [label parse-fn raw]
  (let [s (n/blank->nil (some-> raw str))]
    (when s
      (or (parse-fn s)
          (throw (ex-info (str "Invalid " label ": " s) {:field label :value s}))))))

(defn- scope-of
  "Parses the scope options shared by match-level queries."
  [{:keys [competition season date-from date-to stage]}]
  {:competition (parse-or-throw "competition" n/parse-competition competition)
   :season      (parse-or-throw "season" parse-long season)
   :date-from   (parse-or-throw "date" n/parse-date date-from)
   :date-to     (parse-or-throw "date" n/parse-date date-to)
   :stage       (n/blank->nil stage)})

;; --- matching helpers --------------------------------------------------------

(defn- team-query-match?
  "True when the parsed query team names `team`. A query without a state
  matches every state; a row without a state (cup, Libertadores) matches any
  query state because the source cannot disprove it."
  [q team]
  (boolean
   (and q team
        (= (:base q) (:base team))
        (or (nil? (:state q)) (nil? (:state team))
            (= (:state q) (:state team))))))

(defn- other-side [side] (if (= side :home) :away :home))

(defn- roles-for [venue]
  (case venue
    "home" [:home]
    "away" [:away]
    [:home :away]))

(defn- teams-ok?
  "Checks team, opponent and venue constraints against a match. The venue applies
  to `t` only; `o` may be on either side."
  [m t o venue]
  (cond
    (and t o) (boolean (some (fn [r]
                               (and (team-query-match? t (m r))
                                    (team-query-match? o (m (other-side r)))))
                             (roles-for venue)))
    t (boolean (some #(team-query-match? t (m %)) (roles-for venue)))
    o (boolean (or (team-query-match? o (:home m)) (team-query-match? o (:away m))))
    :else true))

(defn- scoped?
  [m {:keys [competition season date-from date-to stage]}]
  (and (or (nil? competition) (= competition (:competition m)))
       (or (nil? season) (= season (:season m)))
       (or (nil? date-from) (not (.isBefore (:date m) date-from)))
       (or (nil? date-to) (not (.isAfter (:date m) date-to)))
       (or (nil? stage) (= (n/fold stage) (n/fold (:round m))))))

(defn- scoped-matches [ds opts]
  (let [s (scope-of opts)]
    (filter #(scoped? % s) (:matches ds))))

(defn- goals-of [m side]
  (get m (if (= side :home) :home-goals :away-goals)))

(defn- side-of
  "Which side the parsed query `q` occupies in match `m`."
  [m q]
  (if (team-query-match? q (:home m)) :home :away))

(defn- newest-first [ms] (vec (reverse (sort-by :date ms))))

(defn- pct
  "Percentage rounded to one decimal place, or nil when `whole` is zero."
  [part whole]
  (when (pos? whole)
    (/ (Math/round (* 1000.0 (/ part whole))) 10.0)))

;; --- match and team queries --------------------------------------------------

(defn find-matches
  "Matches filtered by team, opponent, venue, competition, season, date range and
  stage/round, newest first.

  Options: :team :opponent :venue (\"home\"|\"away\") :competition :season
  :date-from :date-to :stage :limit (default 20).
  Returns {:total n :matches [...]}: :total counts every match that satisfies the
  filter, :matches holds at most :limit of them."
  [ds {:keys [team opponent venue limit] :or {limit 20} :as opts}]
  (let [t (some-> team n/parse-team)
        o (some-> opponent n/parse-team)
        hits (newest-first (filter #(teams-ok? % t o venue) (scoped-matches ds opts)))]
    {:total (count hits)
     :matches (vec (take limit hits))}))

(defn team-record
  "Win/draw/loss and goal record for `team` within the scope. :venue restricts to
  \"home\" or \"away\" matches. Returns nil when the team has no matches in scope."
  [ds {:keys [team venue] :as opts}]
  (when-let [q (n/parse-team team)]
    (let [hits (filter #(teams-ok? % q nil venue) (scoped-matches ds opts))]
      (when (seq hits)
        (let [sides (map #(side-of % q) hits)
              gf (map goals-of hits sides)
              ga (map #(goals-of %1 (other-side %2)) hits sides)
              outcomes (map #(cond (> %1 %2) :win (= %1 %2) :draw :else :loss) gf ga)
              freq (frequencies outcomes)
              played (count hits)
              wins (get freq :win 0)]
          {:team          (n/team-label q)
           :venue         (or venue "any")
           :matches       played
           :wins          wins
           :draws         (get freq :draw 0)
           :losses        (get freq :loss 0)
           :goals-for     (reduce + gf)
           :goals-against (reduce + ga)
           :win-rate      (pct wins played)})))))

(defn head-to-head
  "Record between two teams, newest first in :matches.
  Returns {:team-a :team-b :matches :a-wins :b-wins :draws :a-goals :b-goals},
  or nil when the pairing has no matches in scope."
  [ds {:keys [team-a team-b] :as opts}]
  (let [a (n/parse-team team-a)
        b (n/parse-team team-b)]
    (when (and a b)
      (let [hits (newest-first (filter #(teams-ok? % a b nil) (scoped-matches ds opts)))]
        (when (seq hits)
          (let [first-match (first hits)
                a-side (side-of first-match a)
                a-goals (map #(goals-of % (side-of % a)) hits)
                b-goals (map #(goals-of % (other-side (side-of % a))) hits)
                outcomes (map #(cond (> %1 %2) :a (< %1 %2) :b :else :draw) a-goals b-goals)
                freq (frequencies outcomes)]
            {:team-a  (n/team-label a)
             :team-b  (n/team-label b)
             :matches (vec hits)
             :a-wins  (get freq :a 0)
             :b-wins  (get freq :b 0)
             :draws   (get freq :draw 0)
             :a-goals (reduce + a-goals)
             :b-goals (reduce + b-goals)}))))))

;; --- league-level queries ----------------------------------------------------

(defn- table-entries [m]
  [{:key  (n/team-key (:home m))
    :team (n/team-label (:home m))
    :gf   (:home-goals m)
    :ga   (:away-goals m)}
   {:key  (n/team-key (:away m))
    :team (n/team-label (:away m))
    :gf   (:away-goals m)
    :ga   (:home-goals m)}])

(defn- most-common
  "Most frequent value; ties go to the alphabetically first."
  [xs]
  (->> (frequencies xs)
       (sort-by (fn [[v n]] [(- n) v]))
       ffirst))

(defn- table-row [[_ entries]]
  (let [wins (count (filter #(> (:gf %) (:ga %)) entries))
        draws (count (filter #(= (:gf %) (:ga %)) entries))
        gf (reduce + (map :gf entries))
        ga (reduce + (map :ga entries))]
    {:team   (most-common (map :team entries))
     :played (count entries)
     :wins   wins
     :draws  draws
     :losses (- (count entries) wins draws)
     :gf     gf
     :ga     ga
     :gd     (- gf ga)
     :points (+ (* 3 wins) draws)}))

(defn standings
  "League table for one season and competition (default Brasileirão Série A).
  Win = 3 points, draw = 1. Sorted by points, goal difference, goals for, name.
  This is a simplified tie-break and does not model official regulations."
  [ds {:keys [season competition]}]
  (->> (scoped-matches ds {:season season
                           :competition (or competition default-league)})
       (mapcat table-entries)
       (group-by :key)
       (map table-row)
       (sort-by (fn [r] [(- (:points r)) (- (:gd r)) (- (:gf r)) (:team r)]))
       (map-indexed (fn [i r] (assoc r :position (inc i))))
       vec))

(defn- margin [m] (Math/abs (long (- (:home-goals m) (:away-goals m)))))

(defn league-stats
  "Aggregate statistics for a competition and season (default Brasileirão Série A)."
  [ds {:keys [season competition]}]
  (let [comp (or competition default-league)
        ms (vec (scoped-matches ds {:season season :competition comp}))
        total (count ms)
        goals (reduce + (map #(+ (:home-goals %) (:away-goals %)) ms))
        home-wins (filter #(> (:home-goals %) (:away-goals %)) ms)
        away-wins (filter #(< (:home-goals %) (:away-goals %)) ms)
        draws (filter #(= (:home-goals %) (:away-goals %)) ms)]
    {:competition      (n/competition-label (n/parse-competition comp))
     :season           (some-> season str parse-long)
     :matches          total
     :goals            goals
     :goals-per-match  (when (pos? total) (/ (Math/round (* 100.0 (/ goals total))) 100.0))
     :home-win-pct     (pct (count home-wins) total)
     :draw-pct         (pct (count draws) total)
     :away-win-pct     (pct (count away-wins) total)
     :biggest-home-win (when (seq home-wins) (apply max-key margin home-wins))
     :biggest-away-win (when (seq away-wins) (apply max-key margin away-wins))
     :biggest-win      (when (seq ms) (apply max-key margin ms))}))

(defn compare-seasons
  "Compares two seasons. With :team, returns that team's record for each season;
  otherwise returns the league statistics for each season."
  [ds {:keys [season-a season-b team competition venue]}]
  (let [for-season (fn [season]
                     (let [opts {:season season :competition competition}]
                       (if team
                         (team-record ds (assoc opts :team team :venue venue))
                         (league-stats ds opts))))]
    {:a (for-season season-a)
     :b (for-season season-b)}))

;; --- players -----------------------------------------------------------------

(defn- contains-fold? [hay needle]
  (or (nil? needle) (str/includes? (n/fold hay) (n/fold needle))))

(defn search-players
  "FIFA players filtered by name, nationality and club (accent-insensitive
  substring), exact position and minimum overall. Highest overall first.
  Returns {:total n :players [...]} with at most :limit players (default 20)."
  [ds {:keys [name nationality club position min-overall limit] :or {limit 20}}]
  (let [hits (->> (:players ds)
                  (filter #(contains-fold? (:name %) name))
                  (filter #(contains-fold? (:nationality %) nationality))
                  (filter #(contains-fold? (:club %) club))
                  (filter #(or (nil? position) (= (n/fold position) (n/fold (:position %)))))
                  (filter #(or (nil? min-overall) (>= (or (:overall %) 0) min-overall)))
                  (sort-by (fn [p] [(- (or (:overall p) 0)) (:name p)]))
                  vec)]
    {:total (count hits)
     :players (vec (take limit hits))}))
