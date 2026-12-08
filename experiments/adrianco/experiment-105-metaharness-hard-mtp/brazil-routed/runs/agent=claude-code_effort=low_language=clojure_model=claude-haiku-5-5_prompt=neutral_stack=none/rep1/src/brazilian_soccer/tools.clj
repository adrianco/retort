(ns brazilian-soccer.tools
  "MCP tool definitions: JSON schemas, argument handling and plain-text formatting.

  Tools return text for the LLM to read. Input problems (missing or invalid
  arguments) come back as MCP tool errors (`:isError true`) rather than
  protocol errors, so the model can correct itself and retry."
  (:require [clojure.string :as str]
            [brazilian-soccer.normalize :as n]
            [brazilian-soccer.queries :as q]))

;; --- argument handling -------------------------------------------------------

(defn- normalise-args
  "Converts snake_case JSON argument names to kebab-case keywords."
  [args]
  (into {}
        (map (fn [[k v]] [(keyword (str/replace (name k) "_" "-")) v]))
        args))

(defn- text-arg
  "Trimmed string value of `k`, or nil when absent or blank."
  [args k]
  (some-> (get args k) str n/blank->nil))

(defn- required-text [args k]
  (or (text-arg args k)
      (throw (ex-info (str "Missing required argument: " (name k)) {:argument k}))))

(defn- limit-arg [args default]
  (let [v (get args :limit)]
    (if (nil? v)
      default
      (max 1 (min 100 (long (Double/parseDouble (str v))))))))

(defn- competition-scope [args]
  (when-let [c (text-arg args :competition)]
    (or (n/parse-competition c)
        (throw (ex-info (str "Unknown competition: " c
                             ". Use Brasileirão Série A, Série B, Série C, Copa do Brasil or Copa Libertadores.")
                        {:argument :competition})))))

(defn- scope-label
  "Human-readable scope such as \"Brasileirão Série A, 2023\"."
  [args]
  (str/join ", "
            (remove nil?
                    [(if-let [c (competition-scope args)]
                       (n/competition-label c)
                       "all competitions")
                     (or (text-arg args :season) "all seasons")])))

;; --- formatting --------------------------------------------------------------

(defn- round-text [r]
  (when r
    (if (re-matches #"\d+" r) (str "Round " r) r)))

(defn- match-line [m]
  (let [{:keys [date home away home-goals away-goals competition round]} m
        details (remove nil? [(n/competition-label competition) (round-text round)])]
    (format "%s: %s %d-%d %s (%s)"
            (str date)
            (n/team-label home) home-goals away-goals
            (n/team-label away)
            (str/join ", " details))))

(defn- pct-text [p] (if p (str p "%") "n/a"))

(defn- record-lines [{:keys [matches wins draws losses goals-for goals-against win-rate]}]
  [(str "- Matches: " matches)
   (str "- Wins: " wins ", Draws: " draws ", Losses: " losses)
   (str "- Goals For: " goals-for ", Goals Against: " goals-against)
   (str "- Win rate: " (pct-text win-rate))])

(defn- format-matches [{:keys [total matches]} label]
  (if (zero? total)
    (str "No matches found for " label ".")
    (str/join "\n"
              (concat [(str total " matches found for " label
                            (when (> total (count matches))
                              (str " (showing newest " (count matches) ")")) ":")]
                      (map #(str "- " (match-line %)) matches)
                      (when (> total (count matches))
                        [(str "... (" (- total (count matches)) " more matches in dataset)")])))))

;; --- tool handlers -----------------------------------------------------------

(defn- search-matches [ds args]
  (let [opts {:team        (text-arg args :team)
              :opponent    (text-arg args :opponent)
              :venue       (text-arg args :venue)
              :competition (text-arg args :competition)
              :season      (text-arg args :season)
              :date-from   (text-arg args :date-from)
              :date-to     (text-arg args :date-to)
              :stage       (text-arg args :stage)
              :limit       (limit-arg args 20)}
        label (str/join ", " (remove nil?
                                     [(some->> [(:team opts) (:opponent opts)] (remove nil?) seq (str/join " vs "))
                                      (:competition opts)
                                      (:season opts)
                                      (:stage opts)]))]
    (format-matches (q/find-matches ds opts)
                    (if (str/blank? label) "the query" label))))

(defn- team-record [ds args]
  (let [team (required-text args :team)
        scope (scope-label args)
        rec (q/team-record ds {:team        team
                               :competition (text-arg args :competition)
                               :season      (text-arg args :season)
                               :venue       (text-arg args :venue)})]
    (if-not rec
      (str "No matches found for " team " in " scope ".")
      (str/join "\n" (concat [(str (:team rec) " record (" scope
                                   (when-let [v (text-arg args :venue)] (str ", " v " matches"))
                                   "):")]
                             (record-lines rec))))))

(defn- head-to-head [ds args]
  (let [a (required-text args :team-a)
        b (required-text args :team-b)
        res (q/head-to-head ds {:team-a      a
                                :team-b      b
                                :competition (text-arg args :competition)
                                :season      (text-arg args :season)})]
    (if-not res
      (str "No matches between " a " and " b " in " (scope-label args) ".")
      (let [{:keys [team-a team-b matches a-wins b-wins draws a-goals b-goals]} res]
        (str/join "\n"
                  (concat [(str team-a " vs " team-b " head-to-head (" (scope-label args) ", "
                                (count matches) " matches):")
                           (str "- " team-a " wins: " a-wins ", " team-b " wins: " b-wins
                                ", Draws: " draws)
                           (str "- Goals: " team-a " " a-goals ", " team-b " " b-goals)
                           "Recent matches:"]
                          (map #(str "- " (match-line %)) (take 10 matches))
                          (when (> (count matches) 10)
                            [(str "... (" (- (count matches) 10) " more matches in dataset)")])))))))

(defn- standings [ds args]
  (let [season (required-text args :season)
        comp (competition-scope args)
        rows (q/standings ds {:season season :competition (text-arg args :competition)})
        title (str (n/competition-label (or comp :brasileirao-a)) " " season " standings")]
    (if (empty? rows)
      (str "No matches found for " title " (" (scope-label args) ").")
      (str/join "\n"
                (cons (str title " (calculated from match results; win = 3 pts, draw = 1 pt):")
                      (map (fn [r]
                             (format "%2d. %s - %d pts (%dW, %dD, %dL) GF %d, GA %d, GD %+d"
                                     (:position r) (:team r) (:points r)
                                     (:wins r) (:draws r) (:losses r)
                                     (:gf r) (:ga r) (:gd r)))
                           rows))))))

(defn- league-stats-text [{:keys [competition season matches goals-per-match home-win-pct
                                  draw-pct away-win-pct biggest-home-win biggest-away-win
                                  biggest-win]}]
  (str/join "\n"
            (concat [(str competition " " season " statistics:")
                     (str "- Matches: " matches)
                     (str "- Average goals per match: " (or goals-per-match "n/a"))
                     (str "- Home wins: " (pct-text home-win-pct)
                          ", Draws: " (pct-text draw-pct)
                          ", Away wins: " (pct-text away-win-pct))]
                    (when biggest-win
                      [(str "- Biggest home win: "
                            (if biggest-home-win (match-line biggest-home-win) "none"))
                       (str "- Biggest away win: "
                            (if biggest-away-win (match-line biggest-away-win) "none"))]))))

(defn- league-stats [ds args]
  (let [res (q/league-stats ds {:season      (text-arg args :season)
                                :competition (text-arg args :competition)})]
    (if (zero? (:matches res))
      (str "No matches found for " (scope-label args) ".")
      (league-stats-text res))))

(defn- compare-seasons [ds args]
  (let [a (required-text args :season-a)
        b (required-text args :season-b)
        team (text-arg args :team)
        res (q/compare-seasons ds {:season-a    a
                                   :season-b    b
                                   :team        team
                                   :competition (text-arg args :competition)
                                   :venue       (text-arg args :venue)})]
    (if team
      (str/join "\n"
                (concat [(str "Comparing " team " in seasons " a " and " b ":")]
                        (for [[label rec] [[a (:a res)] [b (:b res)]]]
                          (str/join "\n" (concat [(str label ":")]
                                                 (if rec
                                                   (record-lines rec)
                                                   ["- No matches"]))))))
      (str/join "\n\n"
                [(league-stats-text (:a res))
                 (league-stats-text (:b res))]))))

(defn- search-players [ds args]
  (let [res (q/search-players ds {:name        (text-arg args :name)
                                  :nationality (text-arg args :nationality)
                                  :club        (text-arg args :club)
                                  :position    (text-arg args :position)
                                  :min-overall (some-> (text-arg args :min-overall) parse-long)
                                  :limit       (limit-arg args 20)})]
    (if (zero? (:total res))
      "No players found matching those criteria."
      (str/join "\n"
                (cons (str (:total res) " players found (showing "
                           (count (:players res)) ", highest overall first):")
                      (map (fn [p]
                             (str "- " (:name p) " - Overall " (:overall p)
                                  ", Position " (:position p)
                                  ", Club " (:club p)
                                  ", Nationality " (:nationality p)
                                  (when (:age p) (str ", Age " (:age p)))))
                           (:players res)))))))

;; --- registry ----------------------------------------------------------------

(def ^:private string-prop {:type "string"})

(def tool-specs
  [{:name "search_matches"
    :description "Find Brazilian football matches by team, opponent, venue, competition, season, date range or stage (e.g. \"final\"). Covers Brasileirão Série A/B/C (2003-2019 and 2012-2024 data), Copa do Brasil and Copa Libertadores. Results are newest first."
    :handler search-matches
    :inputSchema {:type "object"
                  :properties {:team string-prop
                               :opponent string-prop
                               :venue {:type "string" :enum ["home" "away"]
                                       :description "Restrict the team to home or away matches"}
                               :competition string-prop
                               :season {:type "string" :description "Year, e.g. 2023"}
                               :date_from {:type "string" :description "ISO date, e.g. 2023-01-01"}
                               :date_to {:type "string" :description "ISO date"}
                               :stage {:type "string" :description "Round or stage text, e.g. final, group stage, round of 16"}
                               :limit {:type "integer" :minimum 1 :maximum 100}}}}

   {:name "team_record"
    :description "Win/draw/loss record and goals for and against for one team, optionally within a competition, season or venue."
    :handler team-record
    :inputSchema {:type "object"
                  :required ["team"]
                  :properties {:team string-prop
                               :competition string-prop
                               :season string-prop
                               :venue {:type "string" :enum ["home" "away"]}}}}

   {:name "head_to_head"
    :description "Head-to-head record between two teams: wins for each side, draws, goals and recent matches."
    :handler head-to-head
    :inputSchema {:type "object"
                  :required ["team_a" "team_b"]
                  :properties {:team_a string-prop
                               :team_b string-prop
                               :competition string-prop
                               :season string-prop}}}

   {:name "standings"
    :description "League table for a season, calculated from match results (win = 3 points, draw = 1). Defaults to Brasileirão Série A."
    :handler standings
    :inputSchema {:type "object"
                  :required ["season"]
                  :properties {:season string-prop
                               :competition string-prop}}}

   {:name "league_stats"
    :description "Competition statistics for a season: matches, average goals per match, home/draw/away percentages and biggest wins. Defaults to Brasileirão Série A."
    :handler league-stats
    :inputSchema {:type "object"
                  :properties {:season string-prop
                               :competition string-prop}}}

   {:name "compare_seasons"
    :description "Compare two seasons. With a team, compares that team's record; without, compares league statistics."
    :handler compare-seasons
    :inputSchema {:type "object"
                  :required ["season_a" "season_b"]
                  :properties {:season_a string-prop
                               :season_b string-prop
                               :team string-prop
                               :competition string-prop
                               :venue {:type "string" :enum ["home" "away"]}}}}

   {:name "search_players"
    :description "Search FIFA player ratings data by name, nationality (e.g. Brazil), club (e.g. Flamengo), position (e.g. ST, GK) or minimum overall rating. Highest overall first."
    :handler search-players
    :inputSchema {:type "object"
                  :properties {:name string-prop
                               :nationality string-prop
                               :club string-prop
                               :position string-prop
                               :min_overall {:type "integer"}
                               :limit {:type "integer" :minimum 1 :maximum 100}}}}])

(def tools-by-name
  (into {} (map (juxt :name identity)) tool-specs))

(defn tool-list
  "Tool descriptors as advertised by `tools/list` (handlers removed)."
  []
  (mapv #(select-keys % [:name :description :inputSchema]) tool-specs))

(defn- error-result [msg]
  {:content [{:type "text" :text msg}]
   :isError true})

(defn call-tool
  "Runs the named tool against `ds`. Returns an MCP tool result map."
  [ds tool-name arguments]
  (if-let [{:keys [handler]} (get tools-by-name tool-name)]
    (try
      {:content [{:type "text"
                  :text (handler ds (normalise-args (or arguments {})))}]
       :isError false}
      (catch Exception e
        (error-result (or (ex-message e) (str e)))))
    (error-result (str "Unknown tool: " tool-name))))
