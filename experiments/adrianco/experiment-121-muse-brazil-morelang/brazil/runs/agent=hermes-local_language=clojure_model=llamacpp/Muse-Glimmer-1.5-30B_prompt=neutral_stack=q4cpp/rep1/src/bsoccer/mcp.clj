;; MCP server: JSON-RPC 2.0 over stdio (one JSON message per line, per MCP
;; spec). Implements initialize, tools/list, tools/call and ping. Tool
;; handlers delegate to bsoccer.query and return JSON text content.
(ns bsoccer.mcp
  (:require [cheshire.core :as json]
            [clojure.string :as str]
            [bsoccer.query :as q]
            [bsoccer.normalize :as norm]))

(def protocol-version "2024-11-05")

(defn- tool [name description properties required]
  {:name name :description description
   :inputSchema {:type "object" :properties properties :required (or required [])}})

(defn- prop [type desc] {:type type :description desc})
(def ^:private tools
  [(tool "find_matches" "Find matches by team, opponent, competition, season, or date range."
         {"team" (prop "string" "Team name, any spelling (e.g. Palmeiras-SP)")
          "opponent" (prop "string" "Opponent team name")
          "competition" (prop "string" "Substring, e.g. Brasileirão, Copa do Brasil, Libertadores")
          "season" (prop "integer" "Season year") "from" (prop "string" "ISO date, inclusive")
          "to" (prop "string" "ISO date, inclusive") "home_only" (prop "boolean" "Only home matches")
          "away_only" (prop "boolean" "Only away matches")} nil)
   (tool "head_to_head" "Head-to-head record between two teams, with match list."
         {"a" (prop "string" "First team") "b" (prop "string" "Second team")} ["a" "b"])
   (tool "team_stats" "Wins/draws/losses and goals for a team, optionally filtered."
         {"team" (prop "string" "Team name") "season" (prop "integer" "Season year")
          "competition" (prop "string" "Competition substring") "home_only" (prop "boolean" "Home only")
          "away_only" (prop "boolean" "Away only")} ["team"])
   (tool "standings" "Calculated points table for a competition and season."
         {"competition" (prop "string" "Competition substring") "season" (prop "integer" "Season year")}
         ["competition" "season"])
   (tool "search_players" "Search FIFA player data by name, nationality, club, position, min overall."
         {"name" (prop "string" "Name substring") "nationality" (prop "string" "e.g. Brazil")
          "club" (prop "string" "Club substring") "position" (prop "string" "e.g. ST")
          "min_overall" (prop "integer" "Minimum overall rating")} nil)
   (tool "top_players" "Highest-rated players, optionally by nationality/club."
         {"nationality" (prop "string" "e.g. Brazil") "club" (prop "string" "Club substring")
          "limit" (prop "integer" "Max results, default 20")} nil)
   (tool "biggest_wins" "Largest-margin matches, optionally by competition."
         {"competition" (prop "string" "Competition substring") "limit" (prop "integer" "Max results, default 10")} nil)
   (tool "average_stats" "Goals per match, home win rate and draw rate, optionally filtered."
         {"competition" (prop "string" "Competition substring") "season" (prop "integer" "Season year")} nil)
   (tool "latest_match" "Most recent match for a team (or between two teams)."
         {"team" (prop "string" "Team name") "opponent" (prop "string" "Optional opponent")} ["team"])
   (tool "derby_matches" "Matches between traditional rivals, optionally by season."
         {"season" (prop "integer" "Season year")} nil)
   (tool "team_competitions" "Competitions a team has played in, with match counts."
         {"team" (prop "string" "Team name")} ["team"])
   (tool "data_summary" "Counts of loaded matches/players per source file." {} nil)])

(defn- to-jsonable [x]
  (cond
    (instance? java.time.LocalDate x) (str x)
    (map? x) (into {} (map (fn [[k v]] [(name k) (to-jsonable v)]) x))
    (sequential? x) (mapv to-jsonable x)
    :else x))

(defn- limit-results [v n]
  (if (and (sequential? v) n) (take n v) v))

(defn call-tool [db name args]
  (try
    (let [args (or args {})]
      (case name
        "find_matches" {:matches (limit-results (q/find-matches db {:team (:team args) :opponent (:opponent args)
                                                                    :competition (:competition args) :season (:season args)
                                                                    :from (:from args) :to (:to args)
                                                                    :home-only? (boolean (:home_only args)) :away-only? (boolean (:away_only args))}) (:limit args))}
        "head_to_head" (q/head-to-head db (:a args) (:b args))
        "team_stats" (q/team-stats db (:team args) {:season (:season args) :competition (:competition args)
                                                    :home-only? (boolean (:home_only args)) :away-only? (boolean (:away_only args))})
        "standings" (q/standings db (:competition args) (:season args))
        "search_players" {:players (limit-results (q/search-players db {:name (:name args) :nationality (:nationality args)
                                                                        :club (:club args) :position (:position args)
                                                                        :min-overall (:min_overall args)}) (:limit args))}
        "top_players" {:players (q/top-players db {:nationality (:nationality args) :club (:club args) :limit (or (:limit args) 20)})}
        "biggest_wins" {:matches (q/biggest-wins db {:competition (:competition args) :limit (or (:limit args) 10)})}
        "average_stats" (q/averages db {:competition (:competition args) :season (:season args)})
        "latest_match" {:match (q/latest-match db (:team args) (:opponent args))}
        "derby_matches" {:matches (limit-results (q/derby-matches db {:season (:season args)}) (:limit args))}
        "team_competitions" {:competitions (vec (q/team-competitions db (:team args)))}
        "data_summary" {:matches (count (:matches db)) :players (count (:players db)) :sources (:sources db)}
        {:error (str "Unknown tool: " name)}))
    (catch Exception e {:error (.getMessage e)})))

(defn- text-result [id payload]
  {:jsonrpc "2.0" :id id
   :result {:content [{:type "text" :text (json/generate-string (to-jsonable payload))}]}})

(defn- err [id code message] {:jsonrpc "2.0" :id id :error {:code code :message message}})

(defn handle-request
  "Pure JSON-RPC dispatch. Returns a response map, or nil for notifications."
  [db {:keys [id method params] :as req}]
  (cond
    (nil? method) (err id -32600 "Invalid request")
    (and (nil? id) (str/starts-with? (str method) "notifications/")) nil
    (= method "initialize")
    {:jsonrpc "2.0" :id id
     :result {:protocolVersion protocol-version
              :capabilities {:tools {}}
              :serverInfo {:name "brazilian-soccer-mcp" :version "1.0.0"}}}
    (= method "ping") {:jsonrpc "2.0" :id id :result {}}
    (= method "tools/list") {:jsonrpc "2.0" :id id :result {:tools tools}}
    (= method "tools/call")
    (let [{:keys [name arguments]} params]
      (text-result id (call-tool db name arguments)))
    :else (err id -32601 (str "Method not found: " method))))

(defn run-stdio! [db]
  (loop []
    (when-let [line (read-line)]
      (when-not (clojure.string/blank? line)
        (try
          (when-let [resp (handle-request db (json/parse-string line true))]
            (println (json/generate-string resp)) (flush))
          (catch Exception e (binding [*out* *err*] (println "error:" (.getMessage e))))))
      (recur))))
