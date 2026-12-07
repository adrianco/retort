(ns brazilian-soccer.format
  "Turns query results into the plain-text answers returned to the LLM."
  (:require [brazilian-soccer.query :as q]
            [clojure.string :as str]))

(defn- round-label [round]
  (cond
    (str/blank? (str round)) nil
    (re-matches #"\d+" (str/trim (str round))) (str "Round " (str/trim (str round)))
    :else (str/trim (str round))))

(defn- date-str [d] (str d))

(defn match-line
  "One line: \"2023-09-03: Flamengo 2-1 Fluminense (Brasileirão Série A, Round 22)\"."
  [m]
  (let [parts (remove nil? [(q/competition-names (:competition m)) (round-label (:round m))])]
    (format "%s: %s %d-%d %s (%s)"
            (date-str (:date m))
            (get-in m [:home :name]) (:home-goals m) (:away-goals m)
            (get-in m [:away :name])
            (str/join ", " parts))))

(defn matches-text
  [{:keys [total matches]} title]
  (if (empty? matches)
    (str title ": no matches found in the dataset.")
    (str title ":\n"
         (str/join "\n" (map match-line matches))
         (when (> total (count matches))
           (format "\n... (%d more matches in dataset)" (- total (count matches)))))))

(defn- pct [v] (if (nil? v) "n/a" (format "%.1f%%" (double v))))

(defn record-text [{:keys [team matches wins draws losses goals-for goals-against win-rate]} title]
  (if (zero? matches)
    (str title ": no matches found in the dataset.")
    (str title ":\n"
         (format "- Matches: %d\n- Wins: %d, Draws: %d, Losses: %d\n- Goals For: %d, Goals Against: %d\n- Win rate: %s"
                 matches wins draws losses goals-for goals-against (pct win-rate))
         (when team (str "\n- Team: " team)))))

(defn head-to-head-text [{:keys [matches record opponent]}]
  (let [title (format "%s vs %s" (:team record) opponent)]
    (if (empty? matches)
      (str title ": no head-to-head matches found in the dataset.")
      (str title ":\n"
           (str/join "\n" (map match-line (take 15 matches)))
           (when (> (count matches) 15) (format "\n... (%d more matches in dataset)" (- (count matches) 15)))
           (format "\n\nHead-to-head in dataset: %s %d wins, %s %d wins, %d draws"
                   (:team record) (:wins record) opponent (:losses record) (:draws record))))))

(defn standings-text [{:keys [competition season rows]}]
  (if (empty? rows)
    "No standings: no matches found for that competition and season."
    (str (format "%s %s standings (calculated from matches):\n"
                 (q/competition-names competition) (or season "all seasons"))
         (str/join "\n"
                   (map-indexed
                    (fn [i r]
                      (format "%d. %s - %d pts (%dW, %dD, %dL, GF %d, GA %d, GD %+d)"
                              (inc i) (:team r) (:points r) (:won r) (:drawn r) (:lost r)
                              (:gf r) (:ga r) (:gd r)))
                    rows)))))

(defn biggest-wins-text [ms]
  (if (empty? ms)
    "No matches found."
    (str "Biggest wins (dataset):\n"
         (str/join "\n"
                   (map-indexed
                    (fn [i m] (str (inc i) ". " (match-line m)))
                    ms)))))

(defn statistics-text [{:keys [matches goals-per-match home-win-rate draw-rate away-win-rate]}]
  (if (zero? matches)
    "No matches found for those criteria."
    (format "Matches: %d\nAverage goals per match: %.2f\nHome win rate: %s\nDraw rate: %s\nAway win rate: %s"
            matches goals-per-match (pct home-win-rate) (pct draw-rate) (pct away-win-rate))))

(defn venue-ranking-text [rows venue]
  (if (empty? rows)
    "No teams meet the criteria."
    (str (str/capitalize venue) " win-rate ranking:\n"
         (str/join "\n"
                   (map-indexed
                    (fn [i r] (format "%d. %s - %s (%d matches, %dW %dD %dL)"
                                      (inc i) (:team r) (pct (:win-rate r)) (:matches r)
                                      (:wins r) (:draws r) (:losses r)))
                    rows)))))
