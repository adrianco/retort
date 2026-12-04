;; Context block
;; File:    src/soccer/mcp.clj
;; Purpose: Minimal Model Context Protocol server over stdio (newline-delimited
;;          JSON-RPC 2.0). Implements initialize, ping, tools/list, tools/call.
;;          Each tool wraps a pure query from soccer.query. The LLM client does
;;          the natural-language -> tool-call translation.
;; Used by: soccer.core (entry point), soccer.mcp-test
(ns soccer.mcp
  (:require [clojure.data.json :as json]
            [clojure.java.io :as io]
            [clojure.set :as set]
            [clojure.string :as str]
            [clojure.walk :as walk]
            [soccer.query :as q]))

(def protocol-version "2024-11-05")
(def server-info {:name "brazilian-soccer-mcp" :version "0.1.0"})

(defn- prop [type desc] {:type type :description desc})

(def ^:private team-prop (prop "string" "Team name, e.g. 'Flamengo', 'Palmeiras-SP', 'Sport Club Corinthians Paulista'"))
(def ^:private season-prop (prop "integer" "Season year, e.g. 2023"))
(def ^:private competition-prop (prop "string" "Competition, e.g. 'Brasileirao Serie A', 'Copa do Brasil', 'Libertadores'. Substring match, so 'Brasileirao' covers all series."))
(def ^:private date-prop (prop "string" "Date in YYYY-MM-DD or DD/MM/YYYY"))
(def ^:private limit-prop (prop "integer" "Maximum results (1-100)"))

(defn- schema [props required]
  {:type "object" :properties props :required (vec required)})

(def tools
  [{:name "search_matches"
    :description "Find matches by team (home, away or either), optional opponent, venue, competition, season and date range. Newest first."
    :inputSchema (schema {:team team-prop
                          :opponent team-prop
                          :venue (prop "string" "home | away | any (default any)")
                          :competition competition-prop
                          :season season-prop
                          :from date-prop :to date-prop
                          :limit limit-prop} [])
    :handler (fn [db args] (q/search-matches db (-> args (update :venue keyword))))}

   {:name "team_record"
    :description "Win/draw/loss record, goals for/against and win rate for a team, optionally filtered by season, competition and venue."
    :inputSchema (schema {:team team-prop :season season-prop
                          :competition competition-prop
                          :venue (prop "string" "home | away | any (default any)")
                          :from date-prop :to date-prop} ["team"])
    :handler (fn [db args] (q/team-record db (-> args (update :venue #(keyword (or % "any"))))))}

   {:name "head_to_head"
    :description "Head-to-head results between two teams in the dataset, with recent meetings."
    :inputSchema (schema {:team_a team-prop :team_b team-prop
                          :competition competition-prop :season season-prop}
                         ["team_a" "team_b"])
    :handler (fn [db args] (q/head-to-head db (set/rename-keys args {:team_a :team-a :team_b :team-b})))}

   {:name "standings"
    :description "League table for one season, calculated from match results (3 points per win, 1 per draw)."
    :inputSchema (schema {:season season-prop :competition competition-prop} ["season"])
    :handler (fn [db args] (q/standings db args))}

   {:name "match_statistics"
    :description "Average goals per match, home/away/draw rates; per season when no season is given."
    :inputSchema (schema {:competition competition-prop :season season-prop} [])
    :handler (fn [db args] (q/match-statistics db args))}

   {:name "biggest_wins"
    :description "Largest winning margins in the dataset, optionally filtered."
    :inputSchema (schema {:competition competition-prop :season season-prop
                          :team team-prop :limit limit-prop} [])
    :handler (fn [db args] (q/biggest-wins db args))}

   {:name "search_players"
    :description "Search FIFA player data by name, nationality, club, position and minimum overall rating. Sorted by overall."
    :inputSchema (schema {:name (prop "string" "Player name (substring)")
                          :nationality (prop "string" "Nationality, e.g. 'Brazil'")
                          :club (prop "string" "Club (substring), e.g. 'Flamengo'")
                          :position (prop "string" "Position code, e.g. 'ST', 'GK'")
                          :min_overall (prop "integer" "Minimum overall rating")
                          :limit limit-prop} [])
    :handler (fn [db args] (q/search-players db args))}])

(def ^:private tools-by-name (into {} (map (juxt :name identity)) tools))

;; ------------------------------------------------------------ JSON-RPC plumbing

(defn- rpc-result [id result] {:jsonrpc "2.0" :id id :result result})
(defn- rpc-error [id code message] {:jsonrpc "2.0" :id id :error {:code code :message message}})

(defn- tool-descriptor [t] (select-keys t [:name :description :inputSchema]))

(defn- check-required! [tool args]
  (let [missing (remove #(contains? args (keyword %)) (get-in tool [:inputSchema :required]))]
    (when (seq missing)
      (throw (ex-info (str "missing required argument(s): " (str/join ", " missing))
                      {:type :invalid-argument})))))

(defn- snake-case-keys
  "Tool output uses snake_case keys throughout, whatever the query layer's style."
  [v]
  (walk/postwalk
   (fn [x] (if (map? x)
             (update-keys x #(keyword (str/replace (name %) "-" "_")))
             x))
   v))

(defn- call-tool [db tool-name args]
  (let [tool (tools-by-name tool-name)]
    (if-not tool
      (rpc-error nil -32602 (str "Unknown tool: " tool-name))
      (try
        (let [args (update-keys (or args {}) keyword)]
          (check-required! tool args)
          {:content [{:type "text" :text (json/write-str (snake-case-keys ((:handler tool) db args)))}]
           :isError false})
        (catch Exception e
          {:content [{:type "text" :text (or (.getMessage e) "internal error")}]
           :isError true})))))

(defn handle-message
  "Handles one decoded JSON-RPC message (string-keyed map). Returns a response map,
  or nil for notifications (messages without an id)."
  [db msg]
  (let [id     (get msg "id")
        method (get msg "method")
        params (or (get msg "params") {})]
    (cond
      (not (map? msg))
      (rpc-error nil -32600 "Invalid Request")

      (not= "2.0" (get msg "jsonrpc"))
      (rpc-error id -32600 "Invalid Request: jsonrpc must be \"2.0\"")

      (not (string? method))
      (rpc-error id -32600 "Invalid Request: method missing")

      (nil? id) nil                                   ; notification, no reply

      :else
      (case method
        "initialize" (rpc-result id {:protocolVersion protocol-version
                                     :capabilities {:tools {}}
                                     :serverInfo server-info})
        "ping"       (rpc-result id {})
        "tools/list" (rpc-result id {:tools (mapv tool-descriptor tools)})
        "tools/call" (let [r (call-tool db (get params "name") (get params "arguments"))]
                       (if (:error r)
                         (rpc-error id -32602 (get-in r [:error :message]))
                         (rpc-result id r)))
        (rpc-error id -32601 (str "Method not found: " method))))))

(defn process-line
  "Turns one input line into one output line, or nil when no reply is due."
  [db line]
  (when-not (str/blank? line)
    (let [response (try
                     (handle-message db (json/read-str line))
                     (catch Exception _
                       (rpc-error nil -32700 "Parse error")))]
      (when response
        (json/write-str response)))))

(defn serve
  "Runs the request loop: read lines from `in`, write one JSON reply per line to `out`."
  [db in out]
  (doseq [line (line-seq (io/reader in))]
    (when-let [resp (process-line db line)]
      (.write ^java.io.Writer out ^String resp)
      (.write ^java.io.Writer out "\n")
      (.flush ^java.io.Writer out))))
