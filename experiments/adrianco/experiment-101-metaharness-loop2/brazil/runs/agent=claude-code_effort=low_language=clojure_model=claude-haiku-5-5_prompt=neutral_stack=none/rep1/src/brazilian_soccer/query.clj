(ns brazilian-soccer.query
  "Pure query functions over a db map {:matches [...] :players [...]}.

  Every function takes the db first and returns plain data; formatting lives in
  brazilian-soccer.format and the MCP tool layer in brazilian-soccer.mcp."
  (:require [brazilian-soccer.normalize :as n]
            [clojure.string :as str]))

(def competition-names
  {"brasileirao-a" "Brasileirão Série A"
   "brasileirao-b" "Brasileirão Série B"
   "brasileirao-c" "Brasileirão Série C"
   "copa-do-brasil" "Copa do Brasil"
   "libertadores" "Copa Libertadores"})

(defn resolve-competition
  "Maps free text such as \"Brasileirão\", \"serie b\", \"copa do brasil\" or \"libertadores\" to a competition key.
  Returns nil for blank input; unknown text is returned as nil too so the caller can report it."
  [s]
  (when-not (str/blank? s)
    (let [f (n/fold s)]
      (cond
        (contains? competition-names f) f
        (str/includes? f "libertador") "libertadores"
        (re-find #"copa (do )?brasil|cup" f) "copa-do-brasil"
        (re-find #"serie b" f) "brasileirao-b"
        (re-find #"serie c" f) "brasileirao-c"
        (re-find #"brasileir|serie a" f) "brasileirao-a"
        :else nil))))

(defn- team-matches?
  "True when query team `q` refers to team `t`. Names must share a base; states only
  disambiguate when both sides have one."
  [q t]
  (and (= (:base q) (:base t))
       (or (nil? (:state q)) (nil? (:state t)) (= (:state q) (:state t)))))

(defn- side-of
  "Returns :home or :away for the side query team `q` played in match `m`, or nil."
  [q m]
  (cond
    (team-matches? q (:home m)) :home
    (team-matches? q (:away m)) :away))

(defn- involves? [q m] (some? (side-of q m)))

(defn- opposite [side] (if (= side :home) :away :home))

(defn- result-for
  "Summarises match `m` from the perspective of `side`."
  [m side]
  (let [gf (get m (if (= side :home) :home-goals :away-goals))
        ga (get m (if (= side :home) :away-goals :home-goals))]
    {:gf gf :ga ga
     :result (cond (> gf ga) :win (< gf ga) :loss :else :draw)}))

(defn- ->team [raw] (n/parse-team raw))

(defn- ->season [v]
  (when-not (str/blank? (str v)) (parse-long (str/trim (str v)))))

(defn- filter-matches
  "Shared filter used by all match-based queries. Options:
  :team :opponent (strings), :competition (text or key), :season (int),
  :from :to (LocalDate, inclusive), :venue (:home or :away, relative to :team)."
  [db {:keys [team opponent competition season from to venue]}]
  (let [tq (some-> team ->team)
        oq (some-> opponent ->team)
        comp (some-> competition resolve-competition)
        season (->season season)]
    (->> (:matches db)
         (filter (fn [m]
                   (and (or (nil? tq) (involves? tq m))
                        (or (nil? oq) (involves? oq m))
                        (or (nil? tq) (nil? venue)
                            (= (keyword venue) (side-of tq m)))
                        (or (nil? comp) (= comp (:competition m)))
                        (or (nil? season) (= season (:season m)))
                        (or (nil? from) (not (.isBefore (:date m) from)))
                        (or (nil? to) (not (.isAfter (:date m) to)))))))))

(defn find-matches
  "Matches filtered by team/opponent/competition/season/date range, most recent first.
  Pass :limit to cap the result (default 50). Each result includes :total for the unlimited count."
  [db {:keys [limit] :or {limit 50} :as opts}]
  (let [ms (sort-by :date #(compare %2 %1) (filter-matches db opts))]
    {:total (count ms)
     :matches (vec (take limit ms))}))

(defn- record-of
  "Aggregates W/D/L and goals for query team `tq` over matches `ms`."
  [tq ms]
  (let [rs (for [m ms :let [side (side-of tq m)] :when side] (result-for m side))
        count-of (fn [k] (count (filter #(= k (:result %)) rs)))
        n-matches (count rs)]
    {:team (:name tq)
     :matches n-matches
     :wins (count-of :win)
     :draws (count-of :draw)
     :losses (count-of :loss)
     :goals-for (reduce + 0 (map :gf rs))
     :goals-against (reduce + 0 (map :ga rs))
     :win-rate (when (pos? n-matches)
                 (double (/ (Math/round (* 1000.0 (/ (count-of :win) n-matches))) 10)))}))

(defn team-record
  "W/D/L, goals and win rate for a team, optionally filtered by season, competition or venue."
  [db {:keys [team] :as opts}]
  (let [tq (->team team)
        ms (filter-matches db (dissoc opts :limit))]
    (record-of tq ms)))

(defn head-to-head
  "Matches between two teams (either venue), most recent first, plus the record from team `a`'s view."
  [db a b & [{:keys [competition season]}]]
  (let [aq (->team a) bq (->team b)
        ms (->> (filter-matches db {:competition competition :season season})
                (filter (fn [m] (and (involves? aq m) (involves? bq m)
                                     (not= (side-of aq m) (side-of bq m)))))
                (sort-by :date #(compare %2 %1))
                vec)]
    {:matches ms
     :record (record-of aq ms)
     :opponent (:name bq)}))

(defn- table-row [acc m]
  (reduce
   (fn [a side]
     (let [t (get m side)
           k [(:base t) (:state t)]
           {:keys [gf ga result]} (result-for m side)
           pts (case result :win 3 :draw 1 :loss 0)]
       (-> a
           (update-in [k :team] #(or % (:name t)))
           (update-in [k :played] (fnil inc 0))
           (update-in [k :won] (fnil + 0) (if (= result :win) 1 0))
           (update-in [k :drawn] (fnil + 0) (if (= result :draw) 1 0))
           (update-in [k :lost] (fnil + 0) (if (= result :loss) 1 0))
           (update-in [k :gf] (fnil + 0) gf)
           (update-in [k :ga] (fnil + 0) ga)
           (update-in [k :points] (fnil + 0) pts))))
   acc [:home :away]))

(defn standings
  "League table for a competition and season (defaults to Brasileirão Série A). Points are 3/1/0.
  Sorted by points, wins, goal difference, goals for, then name."
  [db {:keys [season competition]}]
  (let [comp-key (or (resolve-competition competition) "brasileirao-a")
        ms (filter-matches db {:competition comp-key :season season})
        rows (->> (vals (reduce table-row {} ms))
                  (map #(assoc % :gd (- (:gf %) (:ga %))))
                  (sort-by (juxt (comp - :points) (comp - :won) (comp - :gd) (comp - :gf) :team)))]
    {:competition comp-key
     :season (->season season)
     :rows (vec rows)}))

(defn biggest-wins
  "Matches with the largest winning margin, ties broken by total goals."
  [db {:keys [limit] :or {limit 10} :as opts}]
  (->> (filter-matches db opts)
       (sort-by (fn [m] [(- (abs (- (:home-goals m) (:away-goals m))))
                         (- (+ (:home-goals m) (:away-goals m)))
                         (:date m)]))
       (take limit)
       vec))

(defn match-statistics
  "Aggregate statistics over matches: goals per match and result rates (home/draw/away)."
  [db opts]
  (let [ms (filter-matches db opts)
        n (count ms)
        pct (fn [k] (when (pos? n)
                      (double (/ (Math/round (* 1000.0 (/ (count (filter k ms)) n))) 10))))]
    {:matches n
     :goals-per-match (when (pos? n)
                        (double (/ (Math/round (* 100.0 (/ (reduce + (map #(+ (:home-goals %) (:away-goals %)) ms)) n))) 100)))
     :home-win-rate (pct #(> (:home-goals %) (:away-goals %)))
     :draw-rate (pct #(= (:home-goals %) (:away-goals %)))
     :away-win-rate (pct #(< (:home-goals %) (:away-goals %)))}))

(defn venue-ranking
  "Teams ranked by win rate at one venue (:home or :away), counting only matches played at that venue.
  Requires :min-matches at the venue (default 1). Default :limit 5."
  [db {:keys [venue competition season min-matches limit] :or {min-matches 1 limit 5}}]
  (let [v (keyword (or venue "home"))
        ms (filter-matches db {:competition competition :season season})
        groups (group-by #(let [t (get % v)] [(:base t) (:state t)]) ms)
        rows (for [[_ group] groups
                   :let [sample (get (first group) v)
                         tq (select-keys sample [:base :state :name])
                         rec (record-of tq (filter #(= v (side-of tq %)) group))]
                   :when (>= (:matches rec) min-matches)]
               rec)]
    (->> rows
         (sort-by (juxt (comp - :win-rate) (comp - :matches) :team))
         (take limit)
         (mapv #(assoc % :venue (name v))))))
