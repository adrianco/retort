;; Query engine over unified match/player records: filtering, head-to-head,
;; team statistics, standings, player search, and aggregate statistics.
(ns bsoccer.query
  (:require [clojure.string :as str]
            [bsoccer.normalize :as norm]))

(defn- involves? [m key] (or (= (:home-key m) key) (= (:away-key m) key)))

(defn- comp-norm
  "Lower-case, accent-stripped competition string, so 'Brasileirão' matches
   the stored 'Brasileirao Serie A'."
  [s] (some-> s norm/strip-accents str/lower-case))

(defn- comp-matches? [m query]
  (let [q (comp-norm query)]
    (or (nil? q) (str/includes? (comp-norm (:competition m)) q))))

(defn- coerce-season [s]
  (cond (integer? s) s
        (string? s) (norm/parse-int s)
        :else s))

(defn find-matches
  "Filter matches by any combination of team, opponent, competition, season,
   date range. Team names accept any spelling variant. Sorted by date."
  [{:keys [matches]} {:keys [team opponent competition season from to home-only? away-only?] :as _}]
  (let [tk (some-> team norm/team-key)
        ok (some-> opponent norm/team-key)
        season (coerce-season season)
        from-d (some-> from norm/parse-date)
        to-d (some-> to norm/parse-date)]
    (->> matches
         (filter (fn [m]
                   (and (or (nil? tk) (involves? m tk))
                        (or (nil? ok) (and (involves? m ok) (not= ok tk)))
                        (comp-matches? m competition)
                        (or (nil? season) (= (:season m) season))
                        (or (nil? from-d) (and (:date m) (not (.isBefore ^java.time.LocalDate (:date m) from-d))))
                        (or (nil? to-d) (and (:date m) (not (.isAfter ^java.time.LocalDate (:date m) to-d))))
                        (or (not home-only?) (nil? tk) (= (:home-key m) tk))
                        (or (not away-only?) (nil? tk) (= (:away-key m) tk)))))
         (sort-by :date))))

(defn- wins-for
  "Wins by the team with key k: home wins (hg>ag when home) plus away wins
   (ag>hg when away). The previous implementation only counted home wins for
   :a-wins and mislabelled :a's away wins as :b-wins."
  [ms k]
  (count (filter (fn [m]
                   (or (and (= (:home-key m) k) (:home-goals m) (:away-goals m)
                            (> (:home-goals m) (:away-goals m)))
                       (and (= (:away-key m) k) (:home-goals m) (:away-goals m)
                            (> (:away-goals m) (:home-goals m)))))
                 ms)))

(defn head-to-head [db a b]
  (let [ak (norm/team-key a) bk (norm/team-key b)
        ms (filter (fn [m] (and (#{ak bk} (:home-key m)) (#{ak bk} (:away-key m))
                                (not= (:home-key m) (:away-key m))))
                   (:matches db))]
    {:a a :b b :matches (vec (sort-by :date ms))
     :a-wins (wins-for ms ak)
     :b-wins (wins-for ms bk)
     :draws (count (filter #(and (:home-goals %) (:away-goals %) (= (:home-goals %) (:away-goals %))) ms))}))

(defn- empty-stats [] {:matches 0 :wins 0 :draws 0 :losses 0 :goals-for 0 :goals-against 0})

(defn team-stats
  "Record for a team, optionally restricted to a season / competition / home or away only."
  [{:keys [matches]} team & [{:keys [season competition home-only? away-only?] :as opts}]]
  (let [k (norm/team-key team)
        season (coerce-season season)]
    (reduce (fn [s m]
              (let [home? (= (:home-key m) k) away? (= (:away-key m) k)]
                (if (or (and home? (not away-only?)) (and away? (not home-only?)))
                  (let [gf (if home? (:home-goals m) (:away-goals m))
                        ga (if home? (:away-goals m) (:home-goals m))]
                    (cond-> s
                      true (update :matches inc)
                      (some? gf) (update :goals-for + gf)
                      (some? ga) (update :goals-against + ga)
                      (and (some? gf) (some? ga) (> gf ga)) (update :wins inc)
                      (and (some? gf) (some? ga) (= gf ga)) (update :draws inc)
                      (and (some? gf) (some? ga) (< gf ga)) (update :losses inc)))
                  s)))
            (empty-stats)
            (filter (fn [m] (and (or (nil? season) (= (:season m) season))
                                 (comp-matches? m competition)))
                    matches))))

(defn standings
  "Points table for a competition+season (3/1/0), sorted by pts, GD, GF, name."
  [{:keys [matches]} competition season]
  (let [season (coerce-season season)
        rows (reduce
               (fn [acc m]
                 (if (and (comp-matches? m competition)
                          (= (:season m) season) (some? (:home-goals m)) (some? (:away-goals m)))
                   (let [hg (:home-goals m) ag (:away-goals m)
                         upd (fn [acc k disp gf ga pts w d l]
                               (update acc k (fn [r]
                                               (merge (or r {:name disp})
                                                      {:played (inc (:played r 0))
                                                       :goals-for (+ (:goals-for r 0) gf)
                                                       :goals-against (+ (:goals-against r 0) ga)
                                                       :points (+ (:points r 0) pts)
                                                       :won (+ (:won r 0) w)
                                                       :drawn (+ (:drawn r 0) d)
                                                       :lost (+ (:lost r 0) l)}))))]
                     (-> acc
                         (upd (:home-key m) (:home m) hg ag (cond (> hg ag) 3 (= hg ag) 1 :else 0) (if (> hg ag) 1 0) (if (= hg ag) 1 0) (if (< hg ag) 1 0))
                         (upd (:away-key m) (:away m) ag hg (cond (> ag hg) 3 (= ag hg) 1 :else 0) (if (> ag hg) 1 0) (if (= ag hg) 1 0) (if (< ag hg) 1 0))))
                   acc))
               {} matches)]
    (->> (vals rows)
         (map (fn [r] (assoc r :goal-difference (- (:goals-for r) (:goals-against r)))))
         (sort (fn [a b]
                 (let [c (compare (:points b) (:points a))]
                   (if (zero? c)
                     (let [g (compare (:goal-difference b) (:goal-difference a))]
                       (if (zero? g)
                         (let [f (compare (:goals-for b) (:goals-for a))]
                           (if (zero? f) (compare (:name a) (:name b)) f))
                         g))
                     c))))
         (map-indexed (fn [i r] (assoc r :position (inc i)))))))

(defn latest-match [{:keys [matches]} a b]
  (let [ak (norm/team-key a) bk (some-> b norm/team-key)
        ms (if bk
             (filter #(and (#{ak bk} (:home-key %)) (#{ak bk} (:away-key %))) matches)
             (filter #(involves? % ak) matches))]
    (last (sort-by :date ms))))

(def rival-pairs
  #{["flamengo" "fluminense"] ["sao paulo" "palmeiras"] ["corinthians" "palmeiras"]
    ["gremio" "internacional"] ["atletico-mg" "cruzeiro"] ["flamengo" "vasco"]
    ["botafogo" "fluminense"] ["corinthians" "sao paulo"] ["flamengo" "palmeiras"]})

(defn derby-matches
  [{:keys [matches]} & [{:keys [season]}]]
  (->> matches
       (filter (fn [m] (let [p (sort [(:home-key m) (:away-key m)])]
                         (contains? rival-pairs (vec p)))))
       (filter #(or (nil? season) (= (:season %) season)))
       (sort-by :date)))

(defn team-competitions [{:keys [matches]} team]
  (->> matches (filter #(involves? % (norm/team-key team)))
       (group-by :competition) (sort-by (comp count second) >)))

(defn search-players [{:keys [players]} & [{:keys [name nationality club position min-overall] :as _}]]
  (->> players
       (filter (fn [p]
                 (and (or (nil? name) (str/includes? (str/lower-case (norm/strip-accents (:name p))) (str/lower-case (norm/strip-accents name))))
                      (or (nil? nationality) (= (str/lower-case (norm/strip-accents (:nationality p))) (str/lower-case (norm/strip-accents nationality))))
                      (or (nil? club) (str/includes? (str/lower-case (norm/strip-accents (or (:club p) ""))) (str/lower-case (norm/strip-accents club))))
                      (or (nil? position) (= (str/lower-case (or (:position p) "")) (str/lower-case position)))
                      (or (nil? min-overall) (and (some? (:overall p)) (>= (:overall p) min-overall))))))
       (sort-by :overall #(compare %2 %1))))

(defn top-players [{:keys [players]} & [{:keys [nationality club limit] :as opts}]]
  (->> players
       (filter (fn [p] (and (or (nil? nationality) (= (str/lower-case (norm/strip-accents (:nationality p))) (str/lower-case (norm/strip-accents nationality))))
                            (or (nil? club) (str/includes? (str/lower-case (norm/strip-accents (or (:club p) ""))) (str/lower-case (norm/strip-accents club)))))))
       (filter :overall) (sort-by :overall #(compare %2 %1)) (take (or limit 20))))

(defn biggest-wins [{:keys [matches]} & [{:keys [competition limit] :as opts}]]
  (->> matches
       (filter (fn [m] (and (some? (:home-goals m)) (some? (:away-goals m))
                            (comp-matches? m competition))))
       (sort-by (fn [m] (Math/abs (- (:home-goals m) (:away-goals m)))) #(compare %2 %1))
       (take (or limit 10))))

(defn averages [{:keys [matches]} & [{:keys [competition season] :as _}]]
  (let [season (coerce-season season)
        ms (filter (fn [m] (and (some? (:home-goals m)) (some? (:away-goals m))
                                (comp-matches? m competition)
                                (or (nil? season) (= (:season m) season))))
                   matches)
        n (count ms)]
    (when (pos? n)
      {:matches n
       :avg-goals-per-match (double (/ (reduce + (map #( + (:home-goals %) (:away-goals %)) ms)) n))
       :home-win-rate (double (/ (count (filter #(> (:home-goals %) (:away-goals %)) ms)) n))
       :draw-rate (double (/ (count (filter #(= (:home-goals %) (:away-goals %)) ms)) n))})))
