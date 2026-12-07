(ns brazilian-soccer.players
  "Player queries over the FIFA dataset, plus one cross-file query that joins a player's club to match records."
  (:require [brazilian-soccer.normalize :as n]
            [brazilian-soccer.query :as q]
            [clojure.string :as str]))

(def position-groups
  {"forward" #{"ST" "CF" "LW" "RW" "LF" "RF" "LS" "RS"}
   "midfielder" #{"CM" "CDM" "CAM" "LM" "RM" "LCM" "RCM" "LDM" "RDM" "LAM" "RAM"}
   "defender" #{"CB" "LB" "RB" "LWB" "RWB" "LCB" "RCB"}
   "goalkeeper" #{"GK"}})

(defn- position-set [position]
  (when-not (str/blank? position)
    (get position-groups (n/fold position)
         #{(str/upper-case (str/trim position))})))

(defn- contains-folded? [haystack needle]
  (str/includes? (n/fold haystack) (n/fold needle)))

(defn search-players
  "Players matching all supplied criteria, highest overall first.
  :name (substring, accent-insensitive), :nationality (exact, folded), :club (substring),
  :position (a code such as \"ST\" or a group: forward, midfielder, defender, goalkeeper),
  :min-overall, :limit (default 10)."
  [db {:keys [name nationality club position min-overall limit] :or {limit 10}}]
  (let [pset (position-set position)
        nat (some-> nationality n/fold)
        min-ov (or min-overall 0)
        hits (->> (:players db)
                  (filter (fn [p]
                            (and (or (nil? name) (str/blank? name) (contains-folded? (:name p) name))
                                 (or (nil? nat) (= nat (some-> (:nationality p) n/fold)))
                                 (or (nil? club) (str/blank? club) (and (:club p) (contains-folded? (:club p) club)))
                                 (or (nil? pset) (contains? pset (:position p)))
                                 (>= (:overall p) min-ov)))))]
    {:total (count hits)
     :players (->> hits (sort-by (juxt (comp - :overall) :name)) (take limit) vec)}))

(defn club-summary
  "Per-club player count and average overall, for players of one nationality (default Brazil),
  largest squads first. Pass :clubs (a collection of club names) to restrict to those clubs."
  [db {:keys [nationality clubs] :or {nationality "Brazil"}}]
  (let [wanted (when (seq clubs) (set (map #(n/fold %) clubs)))
        groups (->> (:players db)
                    (filter #(= (n/fold nationality) (some-> (:nationality %) n/fold)))
                    (filter #(and (:club %) (or (nil? wanted) (contains? wanted (n/fold (:club %))))))
                    (group-by :club))]
    (->> groups
         (map (fn [[club ps]]
                {:club club
                 :players (count ps)
                 :avg-overall (double (/ (Math/round (* 10.0 (/ (reduce + (map :overall ps)) (count ps)))) 10))}))
         (sort-by (juxt (comp - :players) :club))
         vec)))

(defn player-club-record
  "Cross-file query: finds the best-rated player matching `player-name`, then the match record of their club
  (FIFA club name matched against match data) for `season` (optional)."
  [db player-name {:keys [season competition]}]
  (let [player (first (:players (search-players db {:name player-name :limit 1})))]
    (when player
      (let [club (:club player)
            record (when club
                     (q/team-record db {:team club :season season :competition competition}))]
        {:player player
         :club club
         :record (when (and record (pos? (:matches record))) record)}))))
