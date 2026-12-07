(ns brazilian-soccer.mcp
  "Minimal Model Context Protocol server: newline-delimited JSON-RPC 2.0 over stdio.

  Implements initialize, ping, tools/list and tools/call. Tools answer structured
  questions about matches, teams, standings, statistics and players."
  (:require [brazilian-soccer.format :as fmt]
            [brazilian-soccer.normalize :as n]
            [brazilian-soccer.players :as players]
            [brazilian-soccer.query :as q]
            [cheshire.core :as json]
            [clojure.java.io :as io]
            [clojure.string :as str]))

(def protocol-version "2024-11-05")

(def server-info {:name "brazilian-soccer-mcp" :version "0.1.0"})

(defn- prop [type description] {:type type :description description})

(def ^:private common-props
  {"competition" (prop "string" "Brasileirão, Copa do Brasil or Libertadores (Série B/C also accepted)")
   "season" (prop "integer" "Calendar year, e.g. 2019")
   "from" (prop "string" "Start date inclusive, YYYY-MM-DD")
   "to" (prop "string" "End date inclusive, YYYY-MM-DD")})

(def tools
  [{:name "find_matches"
    :description "Find matches by team (home, away or either), opponent, competition, season and date range. Most recent first."
    :inputSchema {:type "object"
                  :properties (merge common-props
                                     {"team" (prop "string" "Team name, e.g. Flamengo, Palmeiras-SP")
                                      "opponent" (prop "string" "Second team for head-to-head style lookups")
                                      "venue" (prop "string" "home or away, relative to team")
                                      "limit" (prop "integer" "Max matches to return (default 50)")})}}
   {:name "team_record"
    :description "Win/draw/loss record, goals for/against and win rate for a team, optionally by season, competition or venue."
    :inputSchema {:type "object"
                  :required ["team"]
                  :properties (merge common-props
                                     {"team" (prop "string" "Team name")
                                      "venue" (prop "string" "home or away")})}}
   {:name "head_to_head"
    :description "Matches and record between two teams."
    :inputSchema {:type "object"
                  :required ["team" "opponent"]
                  :properties (merge common-props
                                     {"team" (prop "string" "First team")
                                      "opponent" (prop "string" "Second team")})}}
   {:name "standings"
    :description "League table for a season (calculated from match results). Defaults to Brasileirão Série A."
    :inputSchema {:type "object"
                  :required ["season"]
                  :properties (merge common-props {})}}
   {:name "biggest_wins"
    :description "Matches with the largest winning margins."
    :inputSchema {:type "object"
                  :properties (merge common-props
                                     {"team" (prop "string" "Optionally restrict to one team")
                                      "limit" (prop "integer" "How many to return (default 10)")})}}
   {:name "match_statistics"
    :description "Average goals per match and home/draw/away result rates for matching games."
    :inputSchema {:type "object"
                  :properties (merge common-props
                                     {"team" (prop "string" "Optionally restrict to one team")})}}
   {:name "venue_ranking"
    :description "Teams ranked by win rate at home or away."
    :inputSchema {:type "object"
                  :properties (merge common-props
                                     {"venue" (prop "string" "home (default) or away")
                                      "min_matches" (prop "integer" "Minimum matches at that venue (default 1)")
                                      "limit" (prop "integer" "How many teams (default 5)")})}}
   {:name "search_players"
    :description "Search FIFA player data by name, nationality, club, position group or minimum overall rating."
    :inputSchema {:type "object"
                  :properties {"name" (prop "string" "Name substring, e.g. Neymar")
                               "nationality" (prop "string" "e.g. Brazil")
                               "club" (prop "string" "Club name substring, e.g. Flamengo")
                               "position" (prop "string" "Code (ST, GK) or group: forward, midfielder, defender, goalkeeper")
                               "min_overall" (prop "integer" "Minimum overall rating")
                               "limit" (prop "integer" "Max players (default 10)")}}}
   {:name "club_squads"
    :description "Number of players and average overall rating per club for a nationality (default Brazil)."
    :inputSchema {:type "object"
                  :properties {"nationality" (prop "string" "Default Brazil")
                               "clubs" {:type "array" :items {:type "string"} :description "Optional club names to restrict to"}}}}
   {:name "player_club_record"
    :description "Cross-file lookup: a player's club and that club's match record."
    :inputSchema {:type "object"
                  :required ["player"]
                  :properties (merge common-props
                                     {"player" (prop "string" "Player name")})}}])

(defn- ->int [v]
  (cond
    (nil? v) nil
    (number? v) (long v)
    (string? v) (parse-long (str/trim v))
    :else nil))

(defn- ->date [v]
  (when (and (string? v) (not (str/blank? v)))
    (or (n/parse-date v)
        (throw (ex-info (str "Unrecognised date: " v) {:arg v})))))

(defn- require-arg [args k]
  (let [v (get args k)]
    (when (str/blank? (str v))
      (throw (ex-info (str "Missing required argument: " (name k)) {:arg k})))
    v))

(defn- common-opts [args]
  {:competition (get args :competition)
   :season (->int (get args :season))
   :from (->date (get args :from))
   :to (->date (get args :to))})

(defn- arg-opts [args] (common-opts args))

(defn call-tool
  "Runs a tool by name with JSON-decoded argument map `args` (keyword keys). Returns the answer text."
  [db tool-name args]
  (case tool-name
    "find_matches"
    (let [opts (assoc (arg-opts args)
                      :team (get args :team) :opponent (get args :opponent)
                      :venue (get args :venue) :limit (or (->int (get args :limit)) 50))
          res (q/find-matches db opts)]
      (fmt/matches-text res (str (or (get args :team) "All") " matches"
                                 (when (get args :opponent) (str " vs " (get args :opponent))))))

    "team_record"
    (let [team (require-arg args :team)
          rec (q/team-record db (assoc (arg-opts args) :team team :venue (get args :venue)))]
      (fmt/record-text rec (str team " record"
                               (when-let [s (->int (get args :season))] (str " (" s ")")))))

    "head_to_head"
    (let [a (require-arg args :team) b (require-arg args :opponent)]
      (fmt/head-to-head-text (q/head-to-head db a b (common-opts args))))

    "standings"
    (let [season (->int (require-arg args :season))]
      (fmt/standings-text (q/standings db {:season season :competition (get args :competition)})))

    "biggest_wins"
    (fmt/biggest-wins-text
     (q/biggest-wins db (assoc (arg-opts args) :team (get args :team)
                               :limit (or (->int (get args :limit)) 10))))

    "match_statistics"
    (fmt/statistics-text
     (q/match-statistics db (assoc (arg-opts args) :team (get args :team))))

    "venue_ranking"
    (let [venue (or (get args :venue) "home")]
      (fmt/venue-ranking-text
       (q/venue-ranking db {:venue venue
                            :competition (get args :competition)
                            :season (->int (get args :season))
                            :min-matches (or (->int (get args :min_matches)) 1)
                            :limit (or (->int (get args :limit)) 5)})
       venue))

    "search_players"
    (let [res (players/search-players
               db {:name (get args :name) :nationality (get args :nationality)
                   :club (get args :club) :position (get args :position)
                   :min-overall (->int (get args :min_overall))
                   :limit (or (->int (get args :limit)) 10)})]
      (if (empty? (:players res))
        "No players matched."
        (str (format "%d players matched (showing %d):\n" (:total res) (count (:players res)))
             (str/join "\n"
                       (map (fn [p] (format "- %s - Overall: %d, Position: %s, Club: %s, Nationality: %s, Age: %s"
                                            (:name p) (:overall p) (or (:position p) "?") (or (:club p) "?")
                                            (or (:nationality p) "?") (or (:age p) "?")))
                            (:players res))))))

    "club_squads"
    (let [rows (players/club-summary db {:nationality (or (get args :nationality) "Brazil")
                                         :clubs (get args :clubs)})]
      (if (empty? rows)
        "No players matched."
        (str/join "\n" (map #(format "- %s: %d players (avg overall %.1f)" (:club %) (:players %) (:avg-overall %)) rows))))

    "player_club_record"
    (let [player (require-arg args :player)
          res (players/player-club-record db player (arg-opts args))]
      (if (nil? res)
        (str "No player matching \"" player "\" in the dataset.")
        (str (format "%s - Overall: %d, Position: %s, Club: %s\n"
                     (get-in res [:player :name]) (get-in res [:player :overall])
                     (get-in res [:player :position]) (or (:club res) "?"))
             (if-let [r (:record res)]
               (fmt/record-text r (str (:club res) " record"))
               "No match records for that club in the dataset."))))

    (throw (ex-info (str "Unknown tool: " tool-name) {:tool tool-name}))))

(defn- ok [id result] {:jsonrpc "2.0" :id id :result result})
(defn- err [id code message] {:jsonrpc "2.0" :id id :error {:code code :message message}})

(defn handle-message
  "Handles one decoded JSON-RPC request. Returns the response map, or nil for notifications."
  [db {:keys [id method params] :as msg}]
  (let [notification? (not (contains? msg :id))]
    (cond
      (not (string? method)) (when-not notification? (err id -32600 "Invalid Request"))
      notification? nil
      :else
      (case method
        "initialize" (ok id {:protocolVersion protocol-version
                             :capabilities {:tools {}}
                             :serverInfo server-info})
        "ping" (ok id {})
        "tools/list" (ok id {:tools tools})
        "tools/call"
        (let [tool (get params :name)
              args (or (get params :arguments) {})]
          (try
            (ok id {:content [{:type "text" :text (call-tool db tool args)}]
                    :isError false})
            (catch clojure.lang.ExceptionInfo e
              (ok id {:content [{:type "text" :text (.getMessage e)}] :isError true}))
            (catch Exception e
              (ok id {:content [{:type "text" :text (str "Internal error: " (.getMessage e))}]
                      :isError true}))))
        (err id -32601 (str "Method not found: " method))))))

(defn handle-line
  "Parses one input line and returns the response as a JSON string, or nil when no reply is due."
  [db line]
  (let [resp (try
               (let [msg (json/parse-string line true)]
                 (if (map? msg)
                   (handle-message db msg)
                   (err nil -32600 "Invalid Request")))
               (catch com.fasterxml.jackson.core.JsonProcessingException _
                 (err nil -32700 "Parse error")))]
    (when resp (json/generate-string resp))))

(defn serve
  "Reads newline-delimited JSON-RPC from `in` and writes responses to `out` until EOF."
  [db in out]
  (with-open [r (io/reader in)]
    (let [w (io/writer out)]
      (doseq [line (line-seq r)
              :when (not (str/blank? line))
              :let [resp (handle-line db line)]
              :when resp]
        (.write w ^String resp)
        (.write w "\n")
        (.flush w)))))
